#[cfg(target_os = "windows")]
use crate::ocr;
#[cfg(target_os = "macos")]
use crate::platform::panel::MainPanelState;
use crate::{
    app_locale::DEFAULT_LANGUAGE, clipboard::ClipboardState, lan_share, models::AppSettings,
    tray::TrayMenu, window::MainWindowActivation, Store,
};
use std::sync::{Arc, Mutex};
#[cfg(target_os = "windows")]
use tauri::Manager;

pub(crate) struct AppState {
    pub(crate) store: Store,
    pub(crate) lan_share: lan_share::ShareManager,
    pub(crate) settings_target: Mutex<Option<String>>,
    #[cfg(target_os = "windows")]
    pub(crate) ocr_service: Arc<ocr::OcrService>,
    #[cfg(target_os = "windows")]
    pub(crate) ocr_asset_lock: Mutex<()>,
    #[cfg(target_os = "windows")]
    pub(crate) ocr_validation_cache: ocr::ValidationCache,
    pub(crate) clipboard: Arc<ClipboardState>,
    pub(crate) tray: TrayMenu,
    pub(crate) is_dragging_main_window: Mutex<bool>,
    pub(crate) target_app_bundle_id: Mutex<Option<String>>,
    pub(crate) main_window_activation: Mutex<MainWindowActivation>,
    pub(crate) active_shortcut: Mutex<String>,
    pub(crate) active_app_center_shortcut: Mutex<String>,
    pub(crate) active_document_shortcut: Mutex<String>,
    pub(crate) active_authenticator_shortcut: Mutex<String>,
    pub(crate) active_capture_shortcut: Mutex<String>,
    pub(crate) is_app_shortcut_enabled: Mutex<bool>,
    pub(crate) shortcut_operation: Mutex<()>,
    #[cfg(target_os = "macos")]
    pub(crate) main_panel_state: Arc<Mutex<Option<MainPanelState>>>,
}

impl AppState {
    pub(crate) fn new(
        app: &tauri::AppHandle,
        store: Store,
        settings: &AppSettings,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let tray = TrayMenu::new(app, settings)?;
        Ok(Self {
            tray,
            clipboard: Arc::new(ClipboardState::new(store.privacy_rules()?)),
            store,
            lan_share: lan_share::ShareManager::default(),
            settings_target: Mutex::new(None),
            #[cfg(target_os = "windows")]
            ocr_asset_lock: Mutex::new(()),
            #[cfg(target_os = "windows")]
            ocr_validation_cache: ocr::ValidationCache::default(),
            #[cfg(target_os = "windows")]
            ocr_service: Arc::new(ocr::OcrService::new(
                app.path()
                    .resource_dir()
                    .map_err(|error| error.to_string())?
                    .join("onnxruntime.dll"),
            )),
            is_dragging_main_window: Mutex::new(false),
            target_app_bundle_id: Mutex::new(None),
            main_window_activation: Mutex::new(MainWindowActivation::Activate),
            active_shortcut: Mutex::new(settings.shortcut.clone()),
            active_document_shortcut: Mutex::new(settings.document_shortcut.clone()),
            active_authenticator_shortcut: Mutex::new(settings.authenticator_shortcut.clone()),
            active_capture_shortcut: Mutex::new(settings.capture_shortcut.clone()),
            active_app_center_shortcut: Mutex::new(settings.app_center_shortcut.clone()),
            is_app_shortcut_enabled: Mutex::new(true),
            shortcut_operation: Mutex::new(()),
            #[cfg(target_os = "macos")]
            main_panel_state: Arc::new(Mutex::new(None)),
        })
    }

    pub(crate) fn language(&self) -> String {
        self.store
            .settings()
            .map(|settings| settings.language)
            .unwrap_or_else(|_| DEFAULT_LANGUAGE.to_string())
    }

    pub(crate) fn paste_target(&self) -> Result<Option<String>, String> {
        self.target_app_bundle_id
            .lock()
            .map(|target| target.clone())
            .map_err(|e| e.to_string())
    }
}
