use super::{
    emit_ocr_install_progress,
    manifest::{
        file_sha256, manifest_total_bytes, ocr_install_status, ocr_install_status_for_manifest,
        ocr_manifest_file_installed, ocr_manifest_file_path, ocr_model_dir, ocr_root_dir,
        paddle_ocr_manifest,
    },
    OcrInstallStatus,
};
use crate::{
    settings::{clean_ocr_mode, emit_settings_changed},
    AppState,
};
use reqwest::blocking::Client;
use std::{
    fs,
    io::{Read, Write},
    sync::MutexGuard,
    time::Duration,
};
use tauri::Manager;

pub(crate) fn lock_assets(state: &AppState) -> Result<MutexGuard<'_, ()>, String> {
    state
        .ocr_asset_lock
        .try_lock()
        .map_err(|_| "OCR 模型正在处理中，请稍后重试".to_string())
}

pub(crate) fn install_assets(
    app: &tauri::AppHandle,
    mode: String,
    activate: bool,
) -> Result<OcrInstallStatus, String> {
    let state = app.state::<AppState>();
    let _guard = lock_assets(&state)?;
    if !activate {
        state.ocr_validation_cache.clear()?;
    }
    let status = install_ocr_assets_inner(app, &mode)?;
    if !status.installed {
        return Err("OCR 模型校验未通过，请重试".to_string());
    }
    if activate {
        state.ocr_service.invalidate()?;
        let settings = state.store.update_ocr_mode(mode)?;
        emit_settings_changed(app, &settings);
    }
    Ok(status)
}

pub(crate) fn remove_assets(app: &tauri::AppHandle) -> Result<OcrInstallStatus, String> {
    let state = app.state::<AppState>();
    let _guard = lock_assets(&state)?;
    let mode = state.store.settings()?.ocr_mode;
    state.ocr_service.invalidate()?;
    state.ocr_validation_cache.clear()?;
    let root = ocr_root_dir(app)?;
    if root.exists() {
        fs::remove_dir_all(&root).map_err(|error| error.to_string())?;
    }
    ocr_install_status(app, &mode)
}

fn install_ocr_assets_inner(
    app: &tauri::AppHandle,
    mode: &str,
) -> Result<OcrInstallStatus, String> {
    let mode = clean_ocr_mode(mode.to_string())?;
    emit_ocr_install_progress(app, &mode, "fetchingManifest", None, 0, 0, 0);
    let manifest = paddle_ocr_manifest(&mode)?;

    let model_dir = ocr_model_dir(app)?;
    fs::create_dir_all(&model_dir).map_err(|error| error.to_string())?;
    let total_bytes = manifest_total_bytes(&manifest);
    let mut downloaded_bytes = 0_u64;
    let mut network_bytes = 0_u64;
    let mut last_progress = std::time::Instant::now();

    emit_ocr_install_progress(
        app,
        &mode,
        "downloading",
        None,
        downloaded_bytes,
        total_bytes,
        network_bytes,
    );

    let client = Client::builder()
        .user_agent(concat!("iPaste/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|error| error.to_string())?;

    for file in &manifest.engine.files {
        if ocr_manifest_file_installed(app, file)? {
            downloaded_bytes = downloaded_bytes.saturating_add(file.size);
            emit_ocr_install_progress(
                app,
                &mode,
                "downloading",
                Some(file.name.clone()),
                downloaded_bytes.min(total_bytes),
                total_bytes,
                network_bytes,
            );
            continue;
        }

        let url = format!("{}{}", manifest.engine.base_url, file.path);
        let target_path = ocr_manifest_file_path(app, file)?;
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temp_path = target_path.with_extension("download");
        emit_ocr_install_progress(
            app,
            &mode,
            "downloading",
            Some(file.name.clone()),
            downloaded_bytes,
            total_bytes,
            network_bytes,
        );
        let mut response = client.get(url).send().map_err(|error| error.to_string())?;

        if !response.status().is_success() {
            return Err(format!(
                "{} 下载失败：{}",
                file.name,
                response.status().as_u16()
            ));
        }

        let mut output = fs::File::create(&temp_path).map_err(|error| error.to_string())?;
        let mut buffer = [0_u8; 64 * 1024];
        let file_start_bytes = downloaded_bytes;
        let mut file_bytes = 0_u64;

        loop {
            let read = response
                .read(&mut buffer)
                .map_err(|error| error.to_string())?;
            if read == 0 {
                break;
            }

            output
                .write_all(&buffer[..read])
                .map_err(|error| error.to_string())?;
            file_bytes = file_bytes.saturating_add(read as u64);
            network_bytes = network_bytes.saturating_add(read as u64);
            if last_progress.elapsed() >= Duration::from_millis(100) {
                emit_ocr_install_progress(
                    app,
                    &mode,
                    "downloading",
                    Some(file.name.clone()),
                    file_start_bytes.saturating_add(file_bytes).min(total_bytes),
                    total_bytes,
                    network_bytes,
                );
                last_progress = std::time::Instant::now();
            }
        }

        output.flush().map_err(|error| error.to_string())?;
        drop(output);
        emit_ocr_install_progress(
            app,
            &mode,
            "verifying",
            Some(file.name.clone()),
            file_start_bytes.saturating_add(file_bytes).min(total_bytes),
            total_bytes,
            network_bytes,
        );
        let hash = file_sha256(&temp_path)?;
        if !hash.eq_ignore_ascii_case(&file.sha256) {
            let _ = fs::remove_file(&temp_path);
            return Err(format!("{} 校验失败", file.name));
        }

        if target_path.exists() {
            fs::remove_file(&target_path).map_err(|error| error.to_string())?;
        }
        fs::rename(&temp_path, &target_path).map_err(|error| error.to_string())?;
        downloaded_bytes = file_start_bytes.saturating_add(file.size);
    }

    let status = ocr_install_status_for_manifest(app, &manifest, &mode)?;
    remove_legacy_tesseract_assets(app)?;
    emit_ocr_install_progress(
        app,
        &mode,
        "completed",
        None,
        status.downloaded_bytes,
        status.total_bytes,
        network_bytes,
    );
    Ok(status)
}

fn remove_legacy_tesseract_assets(app: &tauri::AppHandle) -> Result<(), String> {
    let root = ocr_root_dir(app)?;
    for directory in ["tesseract", "assets", "downloads"] {
        let path = root.join(directory);
        if path.exists() {
            fs::remove_dir_all(path).map_err(|error| error.to_string())?;
        }
    }
    for manifest in ["manifest-fast.json", "manifest-best.json"] {
        let path = root.join(manifest);
        if path.exists() {
            fs::remove_file(path).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}
