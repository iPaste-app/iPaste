#[cfg(target_os = "windows")]
mod asset_cache;
#[cfg(target_os = "windows")]
mod engine;
mod error;
#[cfg(target_os = "windows")]
mod installer;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod manifest;
#[cfg(target_os = "windows")]
mod windows;

pub(crate) use error::ImageOcrError;
#[cfg(target_os = "macos")]
pub(crate) use macos::{
    macos_ocr_install_status, recognize_image_bytes, recognize_image_text_macos,
};
#[cfg(target_os = "windows")]
pub(crate) use {
    asset_cache::ValidationCache,
    engine::OcrService,
    installer::{install_assets, lock_assets, remove_assets},
    manifest::ocr_install_status,
    windows::{recognize_image_bytes, recognize_image_text_inner},
};

#[cfg(any(target_os = "windows", target_os = "macos"))]
enum ImageSource<'a> {
    File(&'a std::path::Path),
    Encoded(&'a [u8]),
}

use serde::Serialize;
#[cfg(any(target_os = "windows", target_os = "macos"))]
use tauri::Emitter;

#[cfg(target_os = "windows")]
pub(crate) const OCR_DIR: &str = "ocr";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OcrInstallStatus {
    pub(crate) installed: bool,
    needs_repair: bool,
    has_resources: bool,
    engine_id: String,
    engine_version: Option<String>,
    mode: String,
    platform: String,
    manifest_url: String,
    install_dir: String,
    downloaded_bytes: u64,
    total_bytes: u64,
    missing_files: Vec<String>,
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct OcrInstallProgress {
    mode: String,
    phase: String,
    file_name: Option<String>,
    downloaded_bytes: u64,
    total_bytes: u64,
    network_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImageOcrResult {
    text: String,
    engine: String,
    language: String,
    words: Vec<ImageOcrWord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ImageOcrWord {
    text: String,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    confidence: f64,
    block_index: i64,
    paragraph_index: i64,
    line_index: i64,
    word_index: i64,
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn ocr_platform() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        return "macos-system";
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "windows-x64"
    }
    #[cfg(not(any(
        target_os = "macos",
        all(target_os = "windows", target_arch = "x86_64")
    )))]
    {
        "unsupported"
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub(crate) fn emit_ocr_install_progress(
    app: &tauri::AppHandle,
    mode: &str,
    phase: &str,
    file_name: Option<String>,
    downloaded_bytes: u64,
    total_bytes: u64,
    network_bytes: u64,
) {
    let _ = app.emit(
        "ipaste://ocr-install-progress",
        OcrInstallProgress {
            mode: mode.to_string(),
            phase: phase.to_string(),
            file_name,
            downloaded_bytes,
            total_bytes,
            network_bytes,
        },
    );
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn is_cjk_char(char: char) -> bool {
    matches!(
        char as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3040..=0x30FF
            | 0xAC00..=0xD7AF
    )
}
