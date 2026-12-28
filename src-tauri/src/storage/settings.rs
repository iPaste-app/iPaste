use super::{err, Store};
use crate::{
    app_locale::{clean_language, DEFAULT_LANGUAGE},
    clipboard::privacy::PrivacyRules,
    models::AppSettings,
    settings::{
        clean_append_copy_timeout_minutes, clean_ocr_mode, clean_panel_layout,
        clean_panel_open_behavior, clean_retention_days, clean_shortcut, ensure_shortcuts_differ,
        APPEND_COPY_TIMEOUT_OPTIONS, DEFAULT_APPEND_COPY_TIMEOUT_MINUTES,
        DEFAULT_APP_CENTER_SHORTCUT, DEFAULT_AUTHENTICATOR_SHORTCUT, DEFAULT_CAPTURE_SHORTCUT,
        DEFAULT_DOCUMENT_SHORTCUT, DEFAULT_OCR_MODE, DEFAULT_PANEL_LAYOUT,
        DEFAULT_PANEL_OPEN_BEHAVIOR, DEFAULT_RETENTION_DAYS, DEFAULT_SHORTCUT,
        FALLBACK_APP_CENTER_SHORTCUT, RETENTION_OPTIONS,
    },
    window::geometry::MainWindowSize,
};
use rusqlite::{params, Connection, OptionalExtension};

pub(super) fn write_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(err)?;
    Ok(())
}

impl Store {
    // Keep private keywords out of app snapshots, cloud settings and broadcast events.
    pub(crate) fn privacy_rules(&self) -> Result<PrivacyRules, String> {
        let Some(json) = self.setting_value_with_conn(&self.connect()?, "privacy_rules")? else {
            return Ok(PrivacyRules::default());
        };
        serde_json::from_str::<PrivacyRules>(&json)
            .map_err(|_| "Invalid privacy rules".to_string())?
            .validated()
    }

    pub(crate) fn save_privacy_rules(&self, rules: &PrivacyRules) -> Result<(), String> {
        write_setting(
            &self.connect()?,
            "privacy_rules",
            &serde_json::to_string(rules).map_err(err)?,
        )
    }

    pub(crate) fn settings(&self) -> Result<AppSettings, String> {
        let conn = self.connect()?;
        self.settings_with_conn(&conn)
    }

    pub(crate) fn settings_with_conn(&self, conn: &Connection) -> Result<AppSettings, String> {
        let binding = |key: &str, default: &str| -> Result<String, String> {
            Ok(self
                .setting_value_with_conn(conn, key)?
                .and_then(|value| clean_shortcut(value).ok())
                .unwrap_or_else(|| default.to_owned()))
        };
        let shortcut = binding("shortcut", DEFAULT_SHORTCUT)?;
        let mut app_center_shortcut = binding("app_center_shortcut", DEFAULT_APP_CENTER_SHORTCUT)?;
        if ensure_shortcuts_differ(&shortcut, &app_center_shortcut).is_err() {
            app_center_shortcut =
                if ensure_shortcuts_differ(&shortcut, DEFAULT_APP_CENTER_SHORTCUT).is_err() {
                    FALLBACK_APP_CENTER_SHORTCUT.to_string()
                } else {
                    DEFAULT_APP_CENTER_SHORTCUT.to_string()
                };
        }
        let retention_days = self
            .setting_value_with_conn(conn, "retention_days")?
            .and_then(|value| value.parse::<i64>().ok())
            .filter(|value| RETENTION_OPTIONS.contains(value))
            .unwrap_or(DEFAULT_RETENTION_DAYS);
        let append_copy_timeout_minutes = self
            .setting_value_with_conn(conn, "append_copy_timeout_minutes")?
            .and_then(|value| value.parse::<i64>().ok())
            .filter(|value| APPEND_COPY_TIMEOUT_OPTIONS.contains(value))
            .unwrap_or(DEFAULT_APPEND_COPY_TIMEOUT_MINUTES);
        let panel_open_behavior = self
            .setting_value_with_conn(conn, "panel_open_behavior")?
            .filter(|value| value == "history" || value == "last_selected")
            .unwrap_or_else(|| DEFAULT_PANEL_OPEN_BEHAVIOR.to_string());
        let panel_layout = self
            .setting_value_with_conn(conn, "panel_layout")?
            .filter(|value| value == "top" || value == "side")
            .unwrap_or_else(|| DEFAULT_PANEL_LAYOUT.to_string());
        let ocr_mode = self
            .setting_value_with_conn(conn, "ocr_mode")?
            .and_then(|value| clean_ocr_mode(value).ok())
            .unwrap_or_else(|| DEFAULT_OCR_MODE.to_string());
        let language = self
            .setting_value_with_conn(conn, "language")?
            .and_then(|value| clean_language(value).ok())
            .unwrap_or_else(|| DEFAULT_LANGUAGE.to_string());

        // Older bindings take precedence over newly introduced defaults.
        let app_binding = |key, default, existing: &[&str]| -> Result<String, String> {
            let mut value = binding(key, default)?;
            if existing
                .iter()
                .any(|other| ensure_shortcuts_differ(other, &value).is_err())
            {
                value.clear();
            }
            Ok(value)
        };
        let document_shortcut = app_binding(
            "document_shortcut",
            DEFAULT_DOCUMENT_SHORTCUT,
            &[&shortcut, &app_center_shortcut],
        )?;
        let authenticator_shortcut = app_binding(
            "authenticator_shortcut",
            DEFAULT_AUTHENTICATOR_SHORTCUT,
            &[&shortcut, &app_center_shortcut, &document_shortcut],
        )?;
        let capture_shortcut = app_binding(
            "capture_shortcut",
            DEFAULT_CAPTURE_SHORTCUT,
            &[
                &shortcut,
                &app_center_shortcut,
                &document_shortcut,
                &authenticator_shortcut,
            ],
        )?;
        Ok(AppSettings {
            shortcut,
            document_shortcut,
            app_center_shortcut,
            authenticator_shortcut,
            capture_shortcut,
            retention_days,
            append_copy_timeout_minutes,
            #[cfg(target_os = "macos")]
            show_dock_icon: self
                .setting_value_with_conn(conn, "show_dock_icon")?
                .as_deref()
                == Some("true"),
            panel_open_behavior,
            panel_layout,
            ocr_mode,
            language,
            cloud: self.cloud_settings_with_conn(conn)?,
        })
    }

    pub(crate) fn setting_value_with_conn(
        &self,
        conn: &Connection,
        key: &str,
    ) -> Result<Option<String>, String> {
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(err)
    }

    fn update_setting(&self, key: &str, value: &str) -> Result<AppSettings, String> {
        let conn = self.connect()?;
        write_setting(&conn, key, value)?;
        self.settings_with_conn(&conn)
    }

    pub(crate) fn update_shortcut(&self, shortcut: String) -> Result<AppSettings, String> {
        self.update_shortcut_settings(&[("shortcut", &shortcut)])
    }

    pub(crate) fn update_app_center_shortcut(
        &self,
        shortcut: String,
    ) -> Result<AppSettings, String> {
        self.update_shortcut_settings(&[("app_center_shortcut", &shortcut)])
    }

    pub(crate) fn update_shortcut_settings(
        &self,
        shortcuts: &[(&str, &str)],
    ) -> Result<AppSettings, String> {
        let mut conn = self.connect()?;
        let transaction = conn.transaction().map_err(err)?;
        for (key, shortcut) in shortcuts {
            let shortcut = clean_shortcut(shortcut.to_string())?;
            write_setting(&transaction, key, &shortcut)?;
        }
        let settings = self.settings_with_conn(&transaction)?;
        transaction.commit().map_err(err)?;
        Ok(settings)
    }

    pub(crate) fn update_settings(
        &self,
        retention_days: i64,
        confirmed_count: usize,
    ) -> Result<AppSettings, String> {
        let retention_days = clean_retention_days(retention_days)?;
        let mut db = self.connect()?;
        let conn = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let shortening = retention_days < self.settings_with_conn(&conn)?.retention_days;
        write_setting(&conn, "retention_days", &retention_days.to_string())?;
        if shortening && self.prune_expired_with_conn(&conn, retention_days)? != confirmed_count {
            return Err("STORAGE_HISTORY_CHANGED".into());
        }
        let settings = self.settings_with_conn(&conn)?;
        conn.commit().map_err(err)?;
        Ok(settings)
    }

    pub(crate) fn update_append_copy_timeout_minutes(
        &self,
        minutes: i64,
    ) -> Result<AppSettings, String> {
        let minutes = clean_append_copy_timeout_minutes(minutes)?;
        self.update_setting("append_copy_timeout_minutes", &minutes.to_string())
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn update_dock_icon(&self, visible: bool) -> Result<AppSettings, String> {
        self.update_setting("show_dock_icon", &visible.to_string())
    }

    pub(crate) fn update_panel_open_behavior(
        &self,
        behavior: String,
    ) -> Result<AppSettings, String> {
        let behavior = clean_panel_open_behavior(behavior)?;
        self.update_setting("panel_open_behavior", &behavior)
    }

    pub(crate) fn update_panel_layout(&self, layout: String) -> Result<AppSettings, String> {
        let layout = clean_panel_layout(layout)?;
        self.update_setting("panel_layout", &layout)
    }

    pub(crate) fn update_ocr_mode(&self, mode: String) -> Result<AppSettings, String> {
        let mode = clean_ocr_mode(mode)?;
        self.update_setting("ocr_mode", &mode)
    }

    pub(crate) fn update_language(&self, language: String) -> Result<AppSettings, String> {
        let language = clean_language(language)?;
        self.update_setting("language", &language)
    }

    pub(crate) fn main_window_size(&self) -> Result<Option<MainWindowSize>, String> {
        let conn = self.connect()?;
        Ok(self
            .setting_value_with_conn(&conn, "main_window_size")?
            .and_then(|value| serde_json::from_str::<MainWindowSize>(&value).ok())
            .filter(|size| size.is_valid()))
    }

    pub(crate) fn save_main_window_size(&self, size: MainWindowSize) -> Result<(), String> {
        if !size.is_valid() {
            return Err("无效的主窗口尺寸".to_string());
        }
        let value = serde_json::to_string(&size).map_err(err)?;
        self.connect()?
            .execute(
                "INSERT INTO settings (key, value) VALUES ('main_window_size', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value WHERE value != excluded.value",
                params![value],
            )
            .map_err(err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Store;

    #[cfg(target_os = "macos")]
    #[test]
    fn dock_icon_defaults_to_hidden_and_survives_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.sqlite");
        let store = Store::new(path.clone()).unwrap();
        assert!(!store.settings().unwrap().show_dock_icon);
        for visible in [true, false] {
            assert_eq!(
                store.update_dock_icon(visible).unwrap().show_dock_icon,
                visible
            );
            let reopened = Store::new(path.clone()).unwrap();
            assert_eq!(reopened.settings().unwrap().show_dock_icon, visible);
        }
    }

    #[test]
    fn independent_settings_survive_reopening_and_invalid_edits() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.sqlite");
        let store = Store::new(path.clone()).unwrap();
        store.update_panel_layout(" side ".into()).unwrap();
        store
            .update_panel_open_behavior("last_selected".into())
            .unwrap();
        store.update_append_copy_timeout_minutes(5).unwrap();
        store.update_ocr_mode("best".into()).unwrap();
        store.update_language("zh-CN".into()).unwrap();
        store.update_settings(90, 0).unwrap();

        assert!(store.update_panel_layout("other".into()).is_err());
        assert!(store.update_panel_open_behavior("other".into()).is_err());
        assert!(store.update_append_copy_timeout_minutes(9).is_err());
        assert!(store.update_ocr_mode("other".into()).is_err());
        assert!(store.update_language("unknown".into()).is_err());

        let settings = Store::new(path).unwrap().settings().unwrap();
        assert_eq!(settings.panel_layout, "side");
        assert_eq!(settings.panel_open_behavior, "last_selected");
        assert_eq!(settings.append_copy_timeout_minutes, 5);
        assert_eq!(settings.ocr_mode, "best");
        assert_eq!(settings.language, "zh-CN");
        assert_eq!(settings.retention_days, 90);
    }
}
