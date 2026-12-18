use super::{collect_rows, err, Store};
use crate::{
    models::{MfaAccount, MfaAccountInput},
    support::{new_id, now},
};
use rusqlite::{params, Connection, OptionalExtension};

struct CleanMfaAccountInput {
    name: String,
    issuer: Option<String>,
    description: Option<String>,
    secret: String,
    algorithm: String,
    digits: i64,
    period: i64,
    source_uri: Option<String>,
}

impl Store {
    pub(crate) fn list_mfa_accounts(&self) -> Result<Vec<MfaAccount>, String> {
        let conn = self.connect()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, issuer, description, secret, algorithm, digits, period, source_uri, created_at, updated_at, last_used_at
                 FROM app_mfa_accounts
                 ORDER BY datetime(COALESCE(last_used_at, updated_at)) DESC, lower(name) ASC",
            )
            .map_err(err)?;

        let rows = stmt.query_map([], map_mfa_account).map_err(err)?;
        collect_rows(rows)
    }

    pub(crate) fn create_mfa_account(&self, input: MfaAccountInput) -> Result<MfaAccount, String> {
        let input = clean_mfa_account_input(input)?;
        let conn = self.connect()?;
        let timestamp = now();
        let account = MfaAccount {
            id: new_id(),
            name: input.name,
            issuer: input.issuer,
            description: input.description,
            secret: input.secret,
            algorithm: input.algorithm,
            digits: input.digits,
            period: input.period,
            source_uri: input.source_uri,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            last_used_at: None,
        };

        conn.execute(
            "INSERT INTO app_mfa_accounts (id, name, issuer, description, secret, algorithm, digits, period, source_uri, created_at, updated_at, last_used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                account.id,
                account.name,
                account.issuer,
                account.description,
                account.secret,
                account.algorithm,
                account.digits,
                account.period,
                account.source_uri,
                account.created_at,
                account.updated_at,
                account.last_used_at,
            ],
        )
        .map_err(err)?;

        Ok(account)
    }

    pub(crate) fn update_mfa_account(
        &self,
        id: String,
        input: MfaAccountInput,
    ) -> Result<MfaAccount, String> {
        let id = id.trim().to_string();
        if id.is_empty() {
            return Err("未找到 MFA 条目".to_string());
        }

        let input = clean_mfa_account_input(input)?;
        let conn = self.connect()?;
        conn.execute(
            "UPDATE app_mfa_accounts
             SET name = ?1,
                 issuer = ?2,
                 description = ?3,
                 secret = ?4,
                 algorithm = ?5,
                 digits = ?6,
                 period = ?7,
                 source_uri = ?8,
                 updated_at = ?9
             WHERE id = ?10",
            params![
                input.name,
                input.issuer,
                input.description,
                input.secret,
                input.algorithm,
                input.digits,
                input.period,
                input.source_uri,
                now(),
                id,
            ],
        )
        .map_err(err)?;

        self.get_mfa_account_with_conn(&conn, &id)
    }

    pub(crate) fn delete_mfa_account(&self, id: String) -> Result<(), String> {
        let conn = self.connect()?;
        conn.execute("DELETE FROM app_mfa_accounts WHERE id = ?1", params![id])
            .map_err(err)?;
        Ok(())
    }

    pub(crate) fn touch_mfa_account(&self, id: String) -> Result<MfaAccount, String> {
        let conn = self.connect()?;
        conn.execute(
            "UPDATE app_mfa_accounts SET last_used_at = ?1 WHERE id = ?2",
            params![now(), id],
        )
        .map_err(err)?;
        self.get_mfa_account_with_conn(&conn, &id)
    }

    fn get_mfa_account_with_conn(&self, conn: &Connection, id: &str) -> Result<MfaAccount, String> {
        conn.query_row(
            "SELECT id, name, issuer, description, secret, algorithm, digits, period, source_uri, created_at, updated_at, last_used_at
             FROM app_mfa_accounts WHERE id = ?1",
            params![id],
            map_mfa_account,
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "未找到 MFA 条目".to_string())
    }
}

fn clean_mfa_account_input(input: MfaAccountInput) -> Result<CleanMfaAccountInput, String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err("请输入 MFA 名称".to_string());
    }

    let secret = clean_mfa_secret(input.secret)?;
    let algorithm = clean_mfa_algorithm(input.algorithm)?;
    let digits = clean_mfa_digits(input.digits)?;
    let period = clean_mfa_period(input.period)?;

    Ok(CleanMfaAccountInput {
        name: name.chars().take(80).collect(),
        issuer: clean_optional_text(input.issuer, 80),
        description: clean_optional_text(input.description, 240),
        secret,
        algorithm,
        digits,
        period,
        source_uri: clean_optional_text(input.source_uri, 2048),
    })
}

fn clean_mfa_secret(secret: String) -> Result<String, String> {
    let normalized = secret
        .chars()
        .filter(|char| !char.is_whitespace() && !matches!(char, '-' | '='))
        .flat_map(|char| char.to_uppercase())
        .collect::<String>();

    if normalized.len() < 8
        || !normalized
            .chars()
            .all(|char| matches!(char, 'A'..='Z' | '2'..='7'))
    {
        return Err("MFA 密钥需为 Base32 格式".to_string());
    }

    Ok(normalized)
}

fn clean_mfa_algorithm(algorithm: Option<String>) -> Result<String, String> {
    let normalized = algorithm
        .unwrap_or_else(|| "SHA1".to_string())
        .replace('-', "")
        .to_ascii_uppercase();
    match normalized.as_str() {
        "SHA1" | "SHA256" | "SHA512" => Ok(normalized),
        _ => Err("不支持的 MFA 算法".to_string()),
    }
}

fn clean_mfa_digits(digits: Option<i64>) -> Result<i64, String> {
    let digits = digits.unwrap_or(6);
    if (6..=8).contains(&digits) {
        Ok(digits)
    } else {
        Err("MFA 验证码位数需为 6 到 8 位".to_string())
    }
}

fn clean_mfa_period(period: Option<i64>) -> Result<i64, String> {
    let period = period.unwrap_or(30);
    if (10..=120).contains(&period) {
        Ok(period)
    } else {
        Err("MFA 刷新周期需在 10 到 120 秒之间".to_string())
    }
}

fn clean_optional_text(value: Option<String>, max_chars: usize) -> Option<String> {
    value
        .map(|text| text.trim().chars().take(max_chars).collect::<String>())
        .filter(|text| !text.is_empty())
}

fn map_mfa_account(row: &rusqlite::Row<'_>) -> rusqlite::Result<MfaAccount> {
    Ok(MfaAccount {
        id: row.get(0)?,
        name: row.get(1)?,
        issuer: row.get(2)?,
        description: row.get(3)?,
        secret: row.get(4)?,
        algorithm: row.get(5)?,
        digits: row.get(6)?,
        period: row.get(7)?,
        source_uri: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        last_used_at: row.get(11)?,
    })
}
