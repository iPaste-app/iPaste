use super::*;
use crate::settings::{
    DEFAULT_APP_CENTER_SHORTCUT, DEFAULT_AUTHENTICATOR_SHORTCUT, DEFAULT_CAPTURE_SHORTCUT,
    DEFAULT_DOCUMENT_SHORTCUT, DEFAULT_SHORTCUT, FALLBACK_APP_CENTER_SHORTCUT,
};
use crate::support::new_id;

const DEFAULT_BINDINGS: [&str; 5] = [
    DEFAULT_SHORTCUT,
    DEFAULT_APP_CENTER_SHORTCUT,
    DEFAULT_DOCUMENT_SHORTCUT,
    DEFAULT_AUTHENTICATOR_SHORTCUT,
    DEFAULT_CAPTURE_SHORTCUT,
];

struct Fixture(Store);

impl Fixture {
    fn new() -> Self {
        let store = Store {
            db_path: std::env::temp_dir().join(format!("ipaste-shortcuts-{}.sqlite", new_id())),
        };
        store.migrate(&store.connect().unwrap()).unwrap();
        Self(store)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0.db_path);
        let _ = std::fs::remove_file(self.0.db_path.with_extension("sqlite-wal"));
        let _ = std::fs::remove_file(self.0.db_path.with_extension("sqlite-shm"));
    }
}

fn conflict() -> RegistrationError {
    RegistrationError::GlobalHotkey("HotKey already registered: test binding".into())
}

#[test]
fn shortcuts_without_saved_values_keep_the_defaults() {
    let fixture = Fixture::new();
    let mut attempted = Vec::new();
    let outcome = register_configured_shortcuts(&fixture.0, |shortcut| {
        attempted.push(shortcut.to_string());
        Ok(())
    })
    .unwrap();
    assert!(outcome.errors.is_empty());
    assert_eq!(attempted, DEFAULT_BINDINGS);
}

#[test]
fn shortcuts_clear_only_the_conflicting_binding_and_stay_unset_after_restart() {
    for conflicting in DEFAULT_BINDINGS {
        let fixture = Fixture::new();
        let mut attempted = Vec::new();
        let outcome = register_configured_shortcuts(&fixture.0, |shortcut| {
            attempted.push(shortcut.to_string());
            if shortcut == conflicting {
                Err(conflict())
            } else {
                Ok(())
            }
        })
        .unwrap();
        assert_eq!(outcome.errors.len(), 1);
        assert_eq!(
            outcome.needs_settings(),
            conflicting != DEFAULT_CAPTURE_SHORTCUT
        );
        assert_eq!(attempted, DEFAULT_BINDINGS);
        for (target, default) in ShortcutTarget::ALL.into_iter().zip(DEFAULT_BINDINGS) {
            assert_eq!(
                target.configured(&outcome.settings),
                if conflicting == default { "" } else { default },
            );
        }

        let reopened = Store {
            db_path: fixture.0.db_path.clone(),
        };
        reopened.migrate(&reopened.connect().unwrap()).unwrap();
        attempted.clear();
        let restored = register_configured_shortcuts(&reopened, |shortcut| {
            attempted.push(shortcut.to_string());
            Ok(())
        })
        .unwrap();
        assert!(restored.errors.is_empty());
        assert_eq!(
            attempted,
            DEFAULT_BINDINGS
                .into_iter()
                .filter(|binding| *binding != conflicting)
                .collect::<Vec<_>>(),
        );
    }
}

#[test]
fn shortcuts_can_all_be_unset_and_later_configured_independently() {
    let fixture = Fixture::new();
    let outcome = register_configured_shortcuts(&fixture.0, |_| Err(conflict())).unwrap();
    assert_eq!(outcome.errors.len(), DEFAULT_BINDINGS.len());
    for target in ShortcutTarget::ALL {
        assert!(target.configured(&outcome.settings).is_empty());
    }
    assert!(ensure_shortcuts_differ("", "").is_ok());
    register_configured_shortcuts(&fixture.0, |_| {
        panic!("unset shortcuts must not be registered")
    })
    .unwrap();

    fixture
        .0
        .update_app_center_shortcut("Control+Alt+M".into())
        .unwrap();
    let mut attempted = Vec::new();
    let restored = register_configured_shortcuts(&fixture.0, |shortcut| {
        attempted.push(shortcut.to_string());
        Ok(())
    })
    .unwrap();
    assert!(restored.settings.shortcut.is_empty());
    assert_eq!(restored.settings.app_center_shortcut, "Control+Alt+M");
    assert_eq!(attempted, ["Control+Alt+M"]);
}

#[test]
fn migration_preserves_existing_bindings_that_use_the_authenticator_default() {
    for (key, target) in [
        ("shortcut", ShortcutTarget::Panel),
        ("app_center_shortcut", ShortcutTarget::AppCenter),
        ("document_shortcut", ShortcutTarget::Document),
    ] {
        let fixture = Fixture::new();
        let conn = fixture.0.connect().unwrap();
        conn.execute(
            "DELETE FROM settings WHERE key = 'authenticator_shortcut'",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            (key, DEFAULT_AUTHENTICATOR_SHORTCUT),
        )
        .unwrap();

        fixture.0.migrate(&conn).unwrap();
        let settings = fixture.0.settings().unwrap();
        assert_eq!(target.configured(&settings), DEFAULT_AUTHENTICATOR_SHORTCUT);
        assert_eq!(settings.authenticator_shortcut, "");
        assert_eq!(
            fixture
                .0
                .setting_value_with_conn(&conn, "authenticator_shortcut")
                .unwrap(),
            Some(String::new()),
        );
    }
}

#[test]
fn capture_shortcut_conflicts_are_checked_in_both_directions() {
    let fixture = Fixture::new();
    let settings = fixture.0.settings().unwrap();
    assert_eq!(settings.capture_shortcut, "Alt+S");
    for target in ShortcutTarget::ALL {
        if target == ShortcutTarget::Capture {
            continue;
        }
        assert_eq!(
            target
                .ensure_available(&settings, "Option+KeyS")
                .unwrap_err(),
            "SHORTCUT_CONFLICT"
        );
        assert_eq!(
            ShortcutTarget::Capture
                .ensure_available(&settings, target.configured(&settings))
                .unwrap_err(),
            "SHORTCUT_CONFLICT"
        );
    }
}

#[test]
fn migration_keeps_older_alt_s_bindings_and_leaves_capture_unset() {
    for target in ShortcutTarget::ALL {
        if target == ShortcutTarget::Capture {
            continue;
        }
        let fixture = Fixture::new();
        let conn = fixture.0.connect().unwrap();
        conn.execute("DELETE FROM settings WHERE key = 'capture_shortcut'", [])
            .unwrap();
        target.save(&fixture.0, "Option+KeyS".into()).unwrap();
        fixture.0.migrate(&conn).unwrap();
        let settings = fixture.0.settings().unwrap();
        assert_eq!(target.configured(&settings), "Option+KeyS");
        assert!(settings.capture_shortcut.is_empty());
        target.save(&fixture.0, "Alt+X".into()).unwrap();
        assert!(fixture.0.settings().unwrap().capture_shortcut.is_empty());
    }
}

#[test]
fn capture_registration_failure_preserves_custom_binding_without_redirecting_startup() {
    let fixture = Fixture::new();
    ShortcutTarget::Capture
        .save(&fixture.0, "Alt+X".into())
        .unwrap();
    let outcome = register_configured_shortcuts(&fixture.0, |shortcut| {
        if shortcut == "Alt+X" {
            Err(RegistrationError::GlobalHotkey("unavailable".into()))
        } else {
            Ok(())
        }
    })
    .unwrap();
    assert!(!outcome.needs_settings());
    assert!(outcome.active_shortcut(ShortcutTarget::Capture).is_empty());
    assert_eq!(
        outcome.active_shortcut(ShortcutTarget::Panel),
        DEFAULT_SHORTCUT
    );
    let restored = register_configured_shortcuts(&fixture.0, |_| Ok(())).unwrap();
    assert_eq!(restored.active_shortcut(ShortcutTarget::Capture), "Alt+X");
}

#[test]
fn shortcuts_preserve_the_other_legacy_binding_when_clearing_a_conflict() {
    let fixture = Fixture::new();
    fixture
        .0
        .update_shortcut(DEFAULT_APP_CENTER_SHORTCUT.into())
        .unwrap();
    assert_eq!(
        fixture.0.settings().unwrap().app_center_shortcut,
        FALLBACK_APP_CENTER_SHORTCUT
    );
    let mut attempted = Vec::new();
    let outcome = register_configured_shortcuts(&fixture.0, |shortcut| {
        attempted.push(shortcut.to_string());
        if shortcut == DEFAULT_APP_CENTER_SHORTCUT {
            Err(conflict())
        } else {
            Ok(())
        }
    })
    .unwrap();
    assert_eq!(
        attempted,
        [
            DEFAULT_APP_CENTER_SHORTCUT,
            FALLBACK_APP_CENTER_SHORTCUT,
            DEFAULT_DOCUMENT_SHORTCUT,
            DEFAULT_AUTHENTICATOR_SHORTCUT,
            DEFAULT_CAPTURE_SHORTCUT,
        ]
    );
    assert!(outcome.settings.shortcut.is_empty());
    assert_eq!(
        outcome.settings.app_center_shortcut,
        FALLBACK_APP_CENTER_SHORTCUT
    );
    assert_eq!(
        fixture.0.settings().unwrap().app_center_shortcut,
        FALLBACK_APP_CENTER_SHORTCUT
    );
}

#[test]
fn shortcuts_do_not_erase_configuration_for_unrelated_registration_errors() {
    let fixture = Fixture::new();
    let outcome = register_configured_shortcuts(&fixture.0, |_| {
        Err(RegistrationError::GlobalHotkey(
            "operating system unavailable".into(),
        ))
    })
    .unwrap();
    assert_eq!(outcome.errors.len(), DEFAULT_BINDINGS.len());
    assert_eq!(outcome.settings.shortcut, DEFAULT_SHORTCUT);
    assert_eq!(
        outcome.settings.app_center_shortcut,
        DEFAULT_APP_CENTER_SHORTCUT
    );
}

#[test]
fn shortcuts_still_try_the_other_binding_when_clearing_a_conflict_cannot_be_saved() {
    let fixture = Fixture::new();
    fixture
        .0
        .connect()
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail_shortcut_write BEFORE INSERT ON settings
         BEGIN SELECT RAISE(FAIL, 'settings are read only'); END;",
        )
        .unwrap();
    let mut attempted = Vec::new();
    let outcome = register_configured_shortcuts(&fixture.0, |shortcut| {
        attempted.push(shortcut.to_string());
        if shortcut == DEFAULT_SHORTCUT {
            Err(conflict())
        } else {
            Ok(())
        }
    })
    .unwrap();
    assert_eq!(attempted, DEFAULT_BINDINGS);
    assert_eq!(outcome.errors.len(), 2);
    assert_eq!(fixture.0.settings().unwrap().shortcut, DEFAULT_SHORTCUT);
}
