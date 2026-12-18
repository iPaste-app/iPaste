use crate::{
    platform::{is_wayland_session, prepare_target_for_paste},
    window::{hide_main_window, show_main_window, MainWindowActivation},
};
use enigo::{
    Direction::{Click, Press, Release},
    Enigo, Key, Keyboard, Settings,
};

pub(crate) fn paste_to_previous_app(
    app: &tauri::AppHandle,
    target_app_bundle_id: Option<String>,
) -> Result<(), String> {
    let _ = hide_main_window(app);
    if is_wayland_session() {
        // The user pastes from the prepared clipboard in the destination application.
        return Ok(());
    }
    if let Err(error) =
        prepare_target_for_paste(app, target_app_bundle_id).and_then(|()| send_paste_shortcut())
    {
        let _ = show_main_window(app, MainWindowActivation::Activate);
        return Err(error);
    }

    Ok(())
}

fn send_paste_shortcut() -> Result<(), String> {
    let mut enigo = Enigo::new(&Settings::default()).map_err(permission_error)?;

    #[cfg(target_os = "macos")]
    {
        enigo.key(Key::Meta, Press).map_err(permission_error)?;
        let paste_result = enigo.key(Key::Other(9), Click).map_err(permission_error);
        let release_result = enigo.key(Key::Meta, Release).map_err(permission_error);
        paste_result?;
        release_result?;
    }

    #[cfg(not(target_os = "macos"))]
    {
        enigo.key(Key::Control, Press).map_err(permission_error)?;
        let paste_result = enigo
            .key(Key::Unicode('v'), Click)
            .map_err(permission_error);
        let release_result = enigo.key(Key::Control, Release).map_err(permission_error);
        paste_result?;
        release_result?;
    }

    Ok(())
}

fn permission_error(error: impl ToString) -> String {
    let message = error.to_string();
    if cfg!(target_os = "macos") && message.to_lowercase().contains("permission") {
        "无法自动粘贴：请在 macOS「系统设置 > 隐私与安全性 > 辅助功能」中允许当前安装的 iPaste 控制电脑。若已授权，请移除旧的 iPaste 项后重新添加当前 App。"
            .to_string()
    } else {
        message
    }
}
