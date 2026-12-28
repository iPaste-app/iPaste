use crate::models::CapturedClipboardItem;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::LazyLock};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PrivacyRules {
    api_keys: bool,
    tokens: bool,
    pub(super) sensitive: bool,
    credentials: bool,
    private_keys: bool,
    random_passwords: bool,
    codes: bool,
    custom: Vec<Keyword>,
}

impl Default for PrivacyRules {
    fn default() -> Self {
        Self {
            api_keys: true,
            tokens: true,
            sensitive: true,
            credentials: true,
            private_keys: true,
            random_passwords: false,
            codes: false,
            custom: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct Keyword {
    mode: MatchMode,
    value: String,
    enabled: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "camelCase")]
enum MatchMode {
    Contains,
    StartsWith,
    EndsWith,
}

// Match embedded credentials too (e.g. a copied .env file or curl command).
static API_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?:^|[^a-zA-Z0-9_])(?:sk-[_a-zA-Z0-9-]{16,}|AIza[a-zA-Z0-9_-]{35}|",
        r"(?:sk|rk)_(?:live|test)_[a-zA-Z0-9]{16,}|(?:AKIA|ASIA)[A-Z0-9]{16}|",
        r"(?:xai-|gsk_|SG\.)[a-zA-Z0-9_.-]{20,})"
    ))
    .unwrap()
});
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?:^|[^a-zA-Z0-9_])(?:(?:gh[pousr]_|github_pat_|glpat-|xox[baprs]-|hf_)[a-zA-Z0-9_-]{16,}|",
        r"(?i:bearer)[ \t]+[a-zA-Z0-9._~+/-]{12,}|eyJ[a-zA-Z0-9_-]{6,}\.eyJ[a-zA-Z0-9_-]{4,}\.[a-zA-Z0-9_-]{8,})"
    )).unwrap()
});
static CREDENTIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:(?:^|[^a-z0-9])(?:password|passwd|pwd|client_secret)|密码|密碼)["']?[ \t]*[:=：][ \t]*["']?[^\s"',;}=]"#).unwrap()
});
static PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"-----BEGIN (?:(?:RSA|EC|DSA|OPENSSH|ENCRYPTED) PRIVATE KEY|PRIVATE KEY|PGP PRIVATE KEY BLOCK)-----").unwrap()
});

impl PrivacyRules {
    pub(crate) fn validated(mut self) -> Result<Self, String> {
        let mut seen = HashSet::new();
        for rule in &mut self.custom {
            rule.value = rule.value.trim().to_owned();
            if rule.value.is_empty()
                || rule.value.chars().count() > 256
                || !seen.insert((rule.mode, rule.value.to_lowercase()))
            {
                return Err("Invalid keyword".into());
            }
        }
        Ok(self)
    }

    pub(super) fn ignores(&self, item: &CapturedClipboardItem) -> bool {
        !matches!(item.clip_type.as_str(), "image" | "file") && self.ignores_text(&item.text)
    }

    pub(super) fn ignores_text(&self, text: &str) -> bool {
        let text = text.trim();
        (self.api_keys && API_KEY.is_match(text))
            || (self.tokens && TOKEN.is_match(text))
            || (self.credentials && CREDENTIAL.is_match(text))
            || (self.private_keys && PRIVATE_KEY.is_match(text))
            || (self.codes
                && (4..=8).contains(&text.len())
                && text.bytes().all(|b| b.is_ascii_digit()))
            || (self.random_passwords && looks_random(text))
            || self.matches_keyword(text)
    }

    fn matches_keyword(&self, text: &str) -> bool {
        let mut lower = None;
        self.custom.iter().filter(|rule| rule.enabled).any(|rule| {
            let value = rule.value.to_lowercase();
            let text = lower.get_or_insert_with(|| text.to_lowercase());
            match rule.mode {
                MatchMode::Contains => text.contains(&value),
                MatchMode::StartsWith => text.starts_with(&value),
                MatchMode::EndsWith => text.ends_with(&value),
            }
        })
    }
}

fn looks_random(text: &str) -> bool {
    (12..=128).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_graphic())
        && text.bytes().any(|b| b.is_ascii_uppercase())
        && text.bytes().any(|b| b.is_ascii_lowercase())
        && text.bytes().any(|b| b.is_ascii_digit())
        && text.bytes().any(|b| b.is_ascii_punctuation())
        && !text.contains("://")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{clipboard::capture::captured_text, Store};
    use serde_json::json;

    #[test]
    fn default_rules_match_embedded_secrets_and_can_be_disabled_individually() {
        for (key, sample) in [
            ("apiKeys", "export KEY='sk-proj-1234567890aBCdEF_987654321'"),
            ("apiKeys", "sk-1234567890abcdef1234567890abcdef"),
            ("apiKeys", "sk-ant-api03-abcdefghijklmnop12345678"),
            (
                "apiKeys",
                "https://example.org/?key=AIza12345678901234567890123456789012345",
            ),
            ("tokens", "ghp_0123456789abcdefghijklmnopqrstuvwxyz"),
            ("tokens", "Authorization: Bearer Abcdefghijkl123456"),
            (
                "tokens",
                "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.abcdefghijklmnop",
            ),
            ("credentials", r#"{"password": "123abc"}"#),
            ("credentials", "我的密码：abc"),
            ("credentials", "DB_PASSWORD=abc"),
            (
                "privateKeys",
                "before\n-----BEGIN OPENSSH PRIVATE KEY-----\nafter",
            ),
        ] {
            let item = captured_text(None, sample).unwrap();
            assert!(PrivacyRules::default().ignores(&item), "{key}");
            let rules: PrivacyRules = serde_json::from_value(json!({(key): false})).unwrap();
            assert!(!rules.ignores(&item), "{key}");
        }
    }

    #[test]
    fn ambiguous_cases_stay_opt_in() {
        let defaults = PrivacyRules::default();
        let strict = PrivacyRules {
            codes: true,
            random_passwords: true,
            ..Default::default()
        };
        for sample in ["1234", "12345678", "P6#mF98!cZ3q"] {
            assert!(!defaults.ignores_text(sample));
            assert!(strict.ignores_text(sample));
        }
        for sample in [
            "123",
            "123456789",
            "订单 123456",
            "sk-",
            "sk-short",
            "task-1234567890abcdefg",
            "password=",
            "if (password === other)",
            "密码：",
            "-----BEGIN PUBLIC KEY-----",
            "https://example.com/Abcd1234",
        ] {
            assert!(!strict.ignores_text(sample));
        }
    }

    #[test]
    fn local_keywords_round_trip_and_match_literal_text_only() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("rules.sqlite")).unwrap();
        assert_eq!(store.privacy_rules().unwrap(), PrivacyRules::default());
        let rules: PrivacyRules = serde_json::from_value(json!({"custom": [
            {"mode":"contains", "value":"  内部.*  ", "enabled":true},
            {"mode":"startsWith", "value":"TEAM-", "enabled":true},
            {"mode":"endsWith", "value":"@site.dev", "enabled":true},
            {"mode":"contains", "value":"disabled", "enabled":false}
        ]}))
        .unwrap();
        let rules = rules.validated().unwrap();
        store.save_privacy_rules(&rules).unwrap();
        let loaded = store.privacy_rules().unwrap();
        assert_eq!(loaded, rules);
        for sample in ["只限内部.*使用", " team-alpha", "a@SITE.dev "] {
            assert!(loaded.ignores_text(sample));
        }
        for sample in ["内部文件", "my team-alpha", "a@site.dev.io", "disabled"] {
            assert!(!loaded.ignores_text(sample));
        }
        let mut duplicate = loaded.clone();
        duplicate.custom.push(Keyword {
            mode: MatchMode::StartsWith,
            value: "team-".into(),
            enabled: true,
        });
        assert!(duplicate.validated().is_err());
        let mut empty = loaded;
        empty.custom[0].value = "  ".into();
        assert!(empty.validated().is_err());
    }
}
