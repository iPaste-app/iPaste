use crate::{
    documents,
    models::AppSettings,
    platform::{is_wayland_session, remember_target_app_for_paste},
    settings::{clean_shortcut, emit_settings_changed, ensure_shortcuts_differ, shortcut_matches},
    window::{show_main_window, show_settings_window, MainWindowActivation},
    AppState, Store,
};
use std::{sync::Mutex, thread};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{
    Error as RegistrationError, GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState,
};

pub(super) fn on_shortcut(app: &tauri::AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }

    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Some((target, binding)) = active_binding(&state, shortcut) else {
        return;
    };

    let panel_event = match target {
        ShortcutTarget::Panel => "ipaste://shortcut-opened",
        ShortcutTarget::AppCenter => "ipaste://app-center-shortcut-opened",
        ShortcutTarget::Authenticator => "ipaste://authenticator-shortcut-opened",
        ShortcutTarget::Capture => {
            crate::capture::launch(app.clone());
            return;
        }
        ShortcutTarget::Document => {
            let app = app.clone();
            thread::spawn(move || {
                if let Err(error) = documents::windows::open(&app, false, None) {
                    eprintln!("Open document: {error}");
                }
            });
            return;
        }
    };

    remember_target_app_for_paste(app);
    let app = app.clone();
    thread::spawn(move || {
        if show_main_window(&app, MainWindowActivation::PreserveCurrentApp).is_ok() {
            let _ = app.emit(panel_event, binding);
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ShortcutTarget {
    Panel,
    AppCenter,
    Document,
    Authenticator,
    Capture,
}

impl ShortcutTarget {
    const ALL: [Self; 5] = [
        Self::Panel,
        Self::AppCenter,
        Self::Document,
        Self::Authenticator,
        Self::Capture,
    ];

    fn configured(self, settings: &AppSettings) -> &str {
        match self {
            Self::Panel => &settings.shortcut,
            Self::Document => &settings.document_shortcut,
            Self::AppCenter => &settings.app_center_shortcut,
            Self::Authenticator => &settings.authenticator_shortcut,
            Self::Capture => &settings.capture_shortcut,
        }
    }

    fn ensure_available(self, settings: &AppSettings, shortcut: &str) -> Result<(), String> {
        for other in Self::ALL {
            if self == other {
                continue;
            }
            ensure_shortcuts_differ(shortcut, other.configured(settings)).map_err(|error| {
                let pair = [self, other];
                if pair.contains(&Self::Authenticator) || pair.contains(&Self::Capture) {
                    "SHORTCUT_CONFLICT".to_string()
                } else if pair.contains(&Self::Document) {
                    "速记快捷键不能与其他快捷键相同。".to_string()
                } else {
                    error
                }
            })?;
        }
        Ok(())
    }

    fn save(self, store: &Store, shortcut: String) -> Result<AppSettings, String> {
        match self {
            Self::Panel => store.update_shortcut(shortcut),
            Self::Document => store.update_shortcut_settings(&[("document_shortcut", &shortcut)]),
            Self::AppCenter => store.update_app_center_shortcut(shortcut),
            Self::Authenticator => {
                store.update_shortcut_settings(&[("authenticator_shortcut", &shortcut)])
            }
            Self::Capture => store.update_shortcut_settings(&[("capture_shortcut", &shortcut)]),
        }
    }

    fn clear(self, store: &Store, settings: &AppSettings) -> Result<AppSettings, String> {
        let (panel, app_center) = match self {
            Self::Document | Self::Authenticator | Self::Capture => {
                return self.save(store, String::new())
            }
            Self::Panel => ("", settings.app_center_shortcut.as_str()),
            Self::AppCenter => (settings.shortcut.as_str(), ""),
        };
        // Freeze the other effective binding as well: legacy defaults can depend
        // on the value being cleared. Save both values in the same transaction.
        store.update_shortcut_settings(&[
            ("shortcut", panel),
            ("app_center_shortcut", app_center),
            ("document_shortcut", &settings.document_shortcut),
            ("authenticator_shortcut", &settings.authenticator_shortcut),
            ("capture_shortcut", &settings.capture_shortcut),
        ])
    }

    fn active(self, state: &AppState) -> &Mutex<String> {
        match self {
            Self::Panel => &state.active_shortcut,
            Self::Document => &state.active_document_shortcut,
            Self::AppCenter => &state.active_app_center_shortcut,
            Self::Authenticator => &state.active_authenticator_shortcut,
            Self::Capture => &state.active_capture_shortcut,
        }
    }

    fn set_active(self, state: &AppState, shortcut: &str) -> Result<(), String> {
        *self
            .active(state)
            .lock()
            .map_err(|error| error.to_string())? = shortcut.to_string();
        Ok(())
    }
}

fn active_binding(state: &AppState, shortcut: &Shortcut) -> Option<(ShortcutTarget, String)> {
    ShortcutTarget::ALL.into_iter().find_map(|target| {
        let binding = target.active(state).lock().ok()?;
        shortcut_matches(shortcut, &binding).then(|| (target, binding.clone()))
    })
}

struct RegistrationOutcome {
    settings: AppSettings,
    errors: Vec<(ShortcutTarget, String)>,
}

impl RegistrationOutcome {
    fn needs_settings(&self) -> bool {
        // A failed screenshot shortcut must not redirect normal startup to Settings.
        self.errors
            .iter()
            .any(|(target, _)| *target != ShortcutTarget::Capture)
    }

    fn active_shortcut(&self, target: ShortcutTarget) -> &str {
        if self.errors.iter().any(|(failed, _)| *failed == target) {
            ""
        } else {
            target.configured(&self.settings)
        }
    }
}

// Shared by startup and recording recovery. Each binding is attempted independently.
fn register_configured_shortcuts(
    store: &Store,
    mut register: impl FnMut(&str) -> Result<(), RegistrationError>,
) -> Result<RegistrationOutcome, String> {
    let mut settings = store.settings()?;
    let mut errors = Vec::new();
    for target in ShortcutTarget::ALL {
        let shortcut = target.configured(&settings);
        if shortcut.is_empty() {
            continue;
        }
        if let Err(error) = register(shortcut) {
            errors.push((target, registration_error(shortcut, &error)));
            // The plugin erases global-hotkey's error enum into this string.
            // Only a confirmed conflict should erase a user's saved binding.
            if matches!(&error, RegistrationError::GlobalHotkey(message)
                if message.starts_with("HotKey already registered:"))
            {
                match target.clear(store, &settings) {
                    Ok(updated) => settings = updated,
                    Err(error) => errors.push((target, error)),
                }
            }
        }
    }
    Ok(RegistrationOutcome { settings, errors })
}

fn register(app: &tauri::AppHandle, shortcut: &str) -> Result<(), RegistrationError> {
    if shortcut.is_empty() || app.global_shortcut().is_registered(shortcut) {
        return Ok(());
    }
    app.global_shortcut().register(shortcut)
}

fn unregister(app: &tauri::AppHandle, shortcut: &str) -> Result<(), String> {
    if shortcut.is_empty() || !app.global_shortcut().is_registered(shortcut) {
        return Ok(());
    }
    app.global_shortcut()
        .unregister(shortcut)
        .map_err(|error| error.to_string())
}

fn accelerator(shortcut: &str) -> Option<&str> {
    (!shortcut.is_empty()).then_some(shortcut)
}

fn restore(app: &tauri::AppHandle, state: &AppState) -> Result<bool, String> {
    let outcome = register_configured_shortcuts(&state.store, |shortcut| register(app, shortcut))?;
    for target in ShortcutTarget::ALL {
        target.set_active(state, outcome.active_shortcut(target))?;
    }
    *state
        .is_app_shortcut_enabled
        .lock()
        .map_err(|error| error.to_string())? = true;
    let panel_shortcut = &outcome.settings.shortcut;
    let menu_shortcut = app
        .global_shortcut()
        .is_registered(panel_shortcut.as_str())
        .then_some(panel_shortcut.as_str());
    if let Err(error) = state.tray.show.set_accelerator(menu_shortcut) {
        eprintln!("Failed to update shortcut menu: {error}");
    }
    emit_settings_changed(app, &outcome.settings);
    for (_, error) in &outcome.errors {
        eprintln!("{error}");
    }
    Ok(outcome.needs_settings())
}

pub(super) fn open_shortcut_settings(app: &tauri::AppHandle) {
    let app = app.clone();
    // Creating a WebView from setup or a synchronous Windows callback can deadlock.
    std::thread::spawn(move || {
        if let Err(error) = show_settings_window(&app, Some("shortcuts")) {
            eprintln!("Failed to open shortcut settings: {error}");
        }
    });
}

pub(super) fn initialize(app: &tauri::AppHandle) -> bool {
    if is_wayland_session() {
        return false;
    }
    let state = app.state::<AppState>();
    match restore(app, &state) {
        Ok(needs_settings) => needs_settings,
        Err(error) => {
            eprintln!("Failed to restore shortcuts: {error}");
            true
        }
    }
}

pub(super) fn set_enabled(
    app: &tauri::AppHandle,
    state: &AppState,
    enabled: bool,
) -> Result<AppSettings, String> {
    let _operation = state
        .shortcut_operation
        .lock()
        .map_err(|error| error.to_string())?;
    if enabled {
        if restore(app, state)? {
            open_shortcut_settings(app);
        }
    } else {
        let settings = state.store.settings()?;
        let result = ShortcutTarget::ALL
            .into_iter()
            .try_for_each(|target| unregister(app, target.configured(&settings)));
        if let Err(error) = result {
            if restore(app, state)? {
                open_shortcut_settings(app);
            }
            return Err(error);
        }
        *state
            .is_app_shortcut_enabled
            .lock()
            .map_err(|error| error.to_string())? = false;
    }
    state.store.settings()
}

pub(super) fn update(
    app: &tauri::AppHandle,
    state: &AppState,
    target: ShortcutTarget,
    shortcut: String,
) -> Result<AppSettings, String> {
    let shortcut = clean_shortcut(shortcut)?;
    let _operation = state
        .shortcut_operation
        .lock()
        .map_err(|error| error.to_string())?;
    if !*state
        .is_app_shortcut_enabled
        .lock()
        .map_err(|error| error.to_string())?
    {
        return Err("请先结束快捷键录制，再保存快捷键。".to_string());
    }
    let previous_settings = state.store.settings()?;
    let previous = target.configured(&previous_settings);
    target.ensure_available(&previous_settings, &shortcut)?;
    let same_binding = previous == shortcut
        || previous
            .parse::<Shortcut>()
            .ok()
            .zip(shortcut.parse::<Shortcut>().ok())
            .is_some_and(|(left, right)| left.id() == right.id());
    // Keep the working binding registered until the replacement is accepted and saved.
    register(app, &shortcut).map_err(|error| registration_error(&shortcut, error))?;
    let settings = match target.save(&state.store, shortcut.clone()) {
        Ok(settings) => settings,
        Err(error) => {
            if !same_binding {
                let _ = unregister(app, &shortcut);
            }
            return Err(error);
        }
    };
    if !same_binding {
        if let Err(error) = unregister(app, previous) {
            let _ = unregister(app, &shortcut);
            target.save(&state.store, previous.to_string())?;
            return Err(error);
        }
    }
    target.set_active(state, &shortcut)?;
    if matches!(target, ShortcutTarget::Panel) {
        if let Err(error) = state.tray.show.set_accelerator(accelerator(&shortcut)) {
            eprintln!("Failed to update shortcut menu: {error}");
        }
    }
    emit_settings_changed(app, &settings);
    Ok(settings)
}

fn registration_error(shortcut: &str, error: impl std::fmt::Display) -> String {
    format!("无法注册快捷键 {shortcut}：{error}。请换一个未被系统或其他应用占用的组合。")
}

#[cfg(test)]
#[path = "app_shortcuts_tests.rs"]
mod tests;
