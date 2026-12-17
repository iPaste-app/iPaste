use keyring::{credential::CredentialPersistence, Credential, Error};
use std::sync::Mutex;

const SERVICE: &str = "com.ipaste.desktop.cloud";
const UNAVAILABLE: &str = "KEYRING_UNAVAILABLE";

pub(super) fn save(account: &str, key: &str) -> Result<(), String> {
    if key.trim().is_empty() || key.contains('\0') {
        return Err("INVALID_KEY".into());
    }
    access(account, |entry| entry.set_password(key))
}

pub(super) fn load(account: &str) -> Result<String, String> {
    access(account, |entry| entry.get_password())
}

pub(super) fn remove(account: &str) -> Result<(), String> {
    access(account, delete)
}

fn delete(entry: &Credential) -> keyring::Result<()> {
    match entry.delete_credential() {
        Err(Error::NoEntry) => Ok(()),
        result => result,
    }
}

fn access<T>(
    account: &str,
    operation: impl FnOnce(&Credential) -> keyring::Result<T>,
) -> Result<T, String> {
    // Serialize native operations, including Secret Service's lookup-then-create.
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().map_err(|_| UNAVAILABLE)?;
    let builder = keyring::default::default_credential_builder();
    // With no applicable platform feature keyring defaults to a nonpersistent mock.
    if !matches!(builder.persistence(), CredentialPersistence::UntilDelete)
        || account.trim().is_empty()
        || account.contains('\0')
    {
        return Err(UNAVAILABLE.into());
    }
    let entry = builder
        .build(None, SERVICE, account)
        .map_err(|_| UNAVAILABLE)?;
    operation(&*entry).map_err(error_code)
}

fn error_code(error: Error) -> String {
    match error {
        Error::NoEntry => "KEY_NOT_FOUND",
        _ => UNAVAILABLE,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyring::{credential::CredentialApi, mock::MockCredential};

    #[test]
    fn desktop_backend_is_persistent_without_opening_the_store() {
        assert!(matches!(
            keyring::default::default_credential_builder().persistence(),
            CredentialPersistence::UntilDelete
        ));
    }

    #[test]
    fn only_deletion_tolerates_missing_credentials() {
        let entry = MockCredential::default();
        entry.set_password("value").unwrap();
        delete(&entry).unwrap();
        delete(&entry).unwrap();
        assert_eq!(
            error_code(entry.get_password().unwrap_err()),
            "KEY_NOT_FOUND"
        );

        entry.set_error(Error::Invalid("attribute".into(), "private details".into()));
        assert_eq!(error_code(delete(&entry).unwrap_err()), UNAVAILABLE);
    }

    #[test]
    fn invalid_input_never_reaches_the_store() {
        assert_eq!(save("account", "").unwrap_err(), "INVALID_KEY");
        assert_eq!(load("account\0alias").unwrap_err(), UNAVAILABLE);
        assert_eq!(remove("").unwrap_err(), UNAVAILABLE);
    }
}
