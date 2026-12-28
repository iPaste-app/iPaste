mod app_locale;
mod app_shortcuts;
mod capture;
mod clipboard;
mod cloud;
mod commands;
mod documents;
mod file_clipboard;
mod file_preview;
mod image_assets;
mod lan_share;
#[cfg(target_os = "linux")]
mod linux;
mod models;
mod ocr;
mod pinning;
mod platform;
mod settings;
mod state;
mod storage;
mod support;
mod tray;
mod window;

#[cfg(all(test, target_os = "windows"))]
mod clipboard_access_tests;
#[cfg(test)]
mod file_clipboard_tests;
#[cfg(test)]
mod image_capture_tests;
#[cfg(test)]
mod mfa_tests;
#[cfg(test)]
mod pinning_tests;
#[cfg(test)]
mod window_size_tests;

use platform::is_wayland_session;
use state::AppState;
use storage::Store;
use tauri::{Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;
use window::{show_main_window, MainWindowActivation};

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    app.handle()
        .plugin(tauri_plugin_updater::Builder::new().build())?;

    let db_path = app.path().app_data_dir()?.join("ipaste.sqlite3");
    let store = Store::new(db_path)?;
    let settings = store.settings()?;
    #[cfg(target_os = "macos")]
    if settings.show_dock_icon {
        app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }
    let state = AppState::new(app.handle(), store.clone(), &settings)?;
    #[cfg(target_os = "linux")]
    linux::observe_clipboard_changes();
    storage::maintenance::schedule_maintenance(store.clone());
    clipboard::spawn_clipboard_watcher(app.handle().clone(), store, state.clipboard.clone());

    app.manage(state);
    cloud::start(app.handle());
    app.state::<AppState>()
        .tray
        .build(app.handle(), &settings.language)?;
    if app_shortcuts::initialize(app.handle()) {
        app_shortcuts::open_shortcut_settings(app.handle());
    } else {
        show_main_window(app.handle(), MainWindowActivation::Activate)?;
    }
    #[cfg(windows)]
    capture::host::prewarm(app.handle().clone());
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // GTK and Tauri's window/shortcut workers can use Xlib concurrently.
    // XInitThreads must run before GTK opens its first display connection.
    #[cfg(target_os = "linux")]
    unsafe {
        x11::xlib::XInitThreads();
    }
    let builder = tauri::Builder::default();
    #[cfg(target_os = "linux")]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        let _ = show_main_window(app, MainWindowActivation::Activate);
    }));
    let app = builder
        .append_invoke_initialization_script(format!(
            "\nwindow.__IPASTE_DESKTOP__ = {{ os: '{}', wayland: {} }};",
            std::env::consts::OS,
            is_wayland_session()
        ))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(app_shortcuts::on_shortcut)
                .build(),
        )
        .manage(documents::windows::Launcher::default())
        .manage(capture::Session::default())
        .manage(capture::pins::Pins::default())
        .invoke_handler(tauri::generate_handler![
            capture::start_capture,
            capture::edit_capture_image,
            capture::host::capture_info,
            capture::host::present_capture,
            #[cfg(windows)]
            capture::host::activation::park_capture,
            #[cfg(windows)]
            capture::host::activation::capture_preview_status,
            #[cfg(windows)]
            capture::host::activation::capture_painted,
            #[cfg(windows)]
            capture::host::activation::capture_responsive,
            capture::host::release_capture,
            capture::host::capture_pixels,
            #[cfg(windows)]
            capture::host::shared::share_capture_pixels,
            #[cfg(windows)]
            capture::host::shared::accept_capture_pixels,
            #[cfg(windows)]
            capture::host::capture_regions,
            capture::retake_capture,
            capture::restore_capture,
            capture::clipboard::capture_clipboard_images,
            capture::clipboard::capture_clipboard_image,
            capture::live::live_probe,
            capture::live::ink::live_ink,
            capture::live::ink::live_ink_ready,
            capture::live::live_start,
            capture::live::live_step,
            capture::live::live_image,
            capture::live::live_save,
            capture::live::live_cancel,
            capture::pins::pin_capture_image,
            #[cfg(windows)]
            capture::pins::window::prepare_capture_pin,
            #[cfg(windows)]
            capture::pins::placement::place_capture_pin,
            capture::pins::transfer::pin_capture_pixels,
            capture::pins::transfer::capture_pin_info,
            capture::pins::transfer::take_capture_pin,
            #[cfg(windows)]
            capture::pins::transfer::share_pin_pixels,
            capture::pins::capture_pin_action,
            capture::outputs::save_capture_png,
            capture::outputs::recognize_capture_text,
            capture::outputs::save_capture_category,
            capture::outputs::insert_capture_document,
            commands::settings::update_capture_shortcut,
            commands::settings::save_main_window_size,
            commands::app::get_snapshot,
            commands::settings::get_app_settings,
            commands::settings::get_privacy_rules,
            commands::settings::update_privacy_rules,
            storage::maintenance::get_storage_usage,
            storage::maintenance::cleanup_storage,
            storage::maintenance::open_storage_directory,
            commands::history::list_clips,
            commands::categories::list_categories,
            commands::categories::list_category_items,
            commands::mfa::list_mfa_accounts,
            commands::mfa::create_mfa_account,
            commands::mfa::update_mfa_account,
            commands::mfa::delete_mfa_account,
            commands::mfa::touch_mfa_account,
            commands::categories::reorder_categories,
            commands::categories::reorder_category_items,
            commands::categories::create_category,
            commands::categories::create_category_with_clip,
            commands::categories::update_category,
            commands::categories::delete_category,
            commands::categories::add_clip_to_category,
            commands::categories::remove_category_item,
            commands::history::delete_clip,
            commands::history::rename_clip,
            commands::history::update_clip_content,
            commands::history::set_clip_pinned,
            commands::clipboard::copy_clip,
            commands::clipboard::copy_text_ephemeral,
            documents::doc_list,
            documents::doc_load,
            documents::doc_save,
            documents::doc_trash,
            documents::doc_purge,
            documents::windows::doc_prepare_library,
            documents::doc_folder,
            documents::doc_folders,
            documents::doc_image,
            documents::doc_add_image,
            documents::doc_export,
            documents::windows::doc_open,
            documents::windows::doc_set_docked,
            documents::windows::doc_take_request,
            documents::windows::doc_shortcut,
            lan_share::start_document_share,
            lan_share::start_lan_share,
            lan_share::get_lan_share,
            lan_share::stop_lan_share,
            commands::media::file_reference_size,
            commands::media::file_reference_preview,
            commands::media::image_thumbnail,
            commands::clipboard::set_listening,
            commands::clipboard::set_append_copy_enabled,
            commands::settings::update_settings,
            commands::app::get_star_prompt_state,
            commands::app::snooze_star_prompt,
            commands::app::mark_star_prompt_starred,
            commands::settings::update_append_copy_timeout,
            commands::settings::update_shortcut,
            commands::settings::update_authenticator_shortcut,
            commands::settings::update_app_center_shortcut,
            commands::settings::set_app_shortcut_enabled,
            #[cfg(target_os = "macos")]
            commands::settings::update_dock_icon,
            commands::settings::update_panel_open_behavior,
            commands::settings::update_panel_layout,
            commands::ocr::update_ocr_mode,
            commands::settings::update_language,
            cloud::update_cloud_settings,
            cloud::set_cloud_sync_enabled,
            cloud::disconnect_cloud_sync,
            cloud::test_cloud_settings,
            commands::app::get_app_info,
            commands::ocr::get_ocr_install_status,
            commands::ocr::install_ocr_assets,
            commands::ocr::remove_ocr_assets,
            commands::ocr::recognize_image_text,
            commands::media::read_clip_image_data_url,
            cloud::get_cloud_categories,
            cloud::sync_cloud_now,
            cloud::sync_cloud_in_background,
            commands::window::show_panel,
            commands::window::show_settings,
            commands::window::take_settings_target,
            commands::window::open_clip_viewer,
            commands::window::close_clip_viewer,
            commands::window::hide_panel,
            commands::window::hide_settings,
            commands::window::open_accessibility_settings,
            commands::window::set_main_window_dragging,
            commands::window::start_main_window_drag,
            commands::clipboard::apply_clip,
            commands::clipboard::apply_text_ephemeral
        ])
        .setup(setup)
        .on_window_event(window::on_window_event)
        .on_menu_event(tray::on_menu_event)
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    // Match LSUIElement before the event loop applies its default policy and calls setup.
    #[cfg(target_os = "macos")]
    let app = {
        let mut app = app;
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        app
    };

    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } => {
            if let Err(error) = show_main_window(app, MainWindowActivation::Activate) {
                eprintln!("Failed to reopen iPaste: {error}");
            }
        }
        RunEvent::Exit => {
            if let Some(state) = app.try_state::<AppState>() {
                tauri::async_runtime::block_on(state.lan_share.stop(None));
            }
        }
        _ => {}
    });
}
