use crate::{
    app_locale::localized_text,
    capture::pins::PinTray,
    clipboard::{self, ClipboardState},
    models::AppSettings,
    platform::is_wayland_session,
    window::{show_main_window, show_settings_window, MainWindowActivation},
    AppState,
};
use std::thread;
use tauri::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};

pub(crate) struct TrayMenu {
    pub(crate) show: MenuItem<tauri::Wry>,
    pub(crate) append_copy: MenuItem<tauri::Wry>,
    pub(crate) pins: PinTray,
    pause: MenuItem<tauri::Wry>,
    settings: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

impl TrayMenu {
    pub(crate) fn new(app: &tauri::AppHandle, settings: &AppSettings) -> tauri::Result<Self> {
        let item = |id: &str, key: &str, accelerator: Option<&str>| {
            MenuItem::with_id(
                app,
                id,
                localized_text(&settings.language, key),
                true,
                accelerator,
            )
        };
        let shortcut = (!is_wayland_session() && !settings.shortcut.is_empty())
            .then_some(settings.shortcut.as_str());
        Ok(Self {
            show: item("show", "open_ipaste", shortcut)?,
            append_copy: item("append-copy", "enable_append_copy", None)?,
            pins: PinTray::new(app, &settings.language)?,
            pause: item("pause", "pause_capture", None)?,
            settings: item("settings", "settings", None)?,
            quit: item("quit", "quit_ipaste", None)?,
        })
    }

    pub(crate) fn update_listening(&self, language: &str, listening: bool) {
        let key = if listening {
            "pause_capture"
        } else {
            "resume_capture"
        };
        let _ = self.pause.set_text(localized_text(language, key));
    }

    pub(crate) fn update_append_copy(&self, language: &str, enabled: bool) {
        let key = if enabled {
            "disable_append_copy"
        } else {
            "enable_append_copy"
        };
        let _ = self.append_copy.set_text(localized_text(language, key));
    }

    pub(crate) fn apply_language(&self, clipboard: &ClipboardState, language: &str) {
        self.pins.apply_language(language);
        let _ = self.show.set_text(localized_text(language, "open_ipaste"));
        let _ = self.settings.set_text(localized_text(language, "settings"));
        let _ = self.quit.set_text(localized_text(language, "quit_ipaste"));
        self.update_append_copy(language, clipboard.append_copy_enabled().unwrap_or(false));
        self.update_listening(language, clipboard.is_listening().unwrap_or(true));
    }

    pub(crate) fn build(&self, app: &tauri::AppHandle, language: &str) -> tauri::Result<()> {
        let Self {
            show,
            append_copy,
            pins,
            pause,
            settings,
            quit,
        } = self;
        let separator = PredefinedMenuItem::separator(app)?;
        let menu = Menu::with_items(
            app,
            &[
                show,
                append_copy,
                &pins.menu,
                settings,
                pause,
                &separator,
                quit,
            ],
        )?;

        let mut tray = TrayIconBuilder::with_id("ipaste")
            .tooltip(localized_text(language, "tray_tooltip"))
            .menu(&menu)
            .icon_as_template(false)
            .show_menu_on_left_click(cfg!(target_os = "linux"))
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let _ = show_main_window(tray.app_handle(), MainWindowActivation::Activate);
                }
            });

        if let Some(icon) = tray_icon().or_else(|| app.default_window_icon().cloned()) {
            tray = tray.icon(icon.clone());
        }

        tray.build(app)?;
        Ok(())
    }
}

pub(crate) fn tray_icon() -> Option<tauri::image::Image<'static>> {
    #[cfg(target_os = "windows")]
    let bytes = include_bytes!("../icons/tray-icon-windows.png");

    #[cfg(not(target_os = "windows"))]
    let bytes = include_bytes!("../icons/tray-icon.png");

    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(tauri::image::Image::new_owned(
        image.into_raw(),
        width,
        height,
    ))
}

pub(crate) fn on_menu_event(app: &tauri::AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        "show" => {
            let _ = show_main_window(app, MainWindowActivation::Activate);
        }
        "settings" => {
            let app = app.clone();
            thread::spawn(move || {
                let _ = show_settings_window(&app, None);
            });
        }
        "append-copy" => {
            if let Some(state) = app.try_state::<AppState>() {
                let enabled = !state.clipboard.append_copy_enabled().unwrap_or(false);
                let _ = clipboard::append::set_enabled(app, &state, enabled);
            }
        }
        "pause" => {
            if let Some(state) = app.try_state::<AppState>() {
                let _ = clipboard::update_listening(app, &state, |listening| !listening);
            }
        }
        "quit" => app.exit(0),
        id if id.starts_with("capture-pins-") => PinTray::on_menu_event(app, id),
        _ => {}
    }
}
