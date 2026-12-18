use super::{engine, ocr_platform, OcrInstallStatus, OCR_DIR};
use crate::{settings::clean_ocr_mode, AppState};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use tauri::Manager;

const OCR_MODEL_DIR: &str = "models";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OcrManifest {
    pub(super) engine: OcrManifestEngine,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OcrManifestEngine {
    pub(super) id: String,
    pub(super) version: String,
    pub(super) platform: String,
    #[serde(default)]
    pub(super) mode: Option<String>,
    pub(super) base_url: String,
    pub(super) files: Vec<OcrManifestFile>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OcrManifestFile {
    pub(super) role: String,
    pub(super) name: String,
    pub(super) path: String,
    pub(super) size: u64,
    pub(super) sha256: String,
}

pub(super) fn paddle_ocr_manifest(mode: &str) -> Result<OcrManifest, String> {
    let mode = clean_ocr_mode(mode.to_string())?;
    let files = engine::assets_for_mode(&mode)?
        .into_iter()
        .map(|asset| OcrManifestFile {
            role: asset.role.to_string(),
            name: asset.name.to_string(),
            path: asset.path.to_string(),
            size: asset.size,
            sha256: asset.sha256.to_string(),
        })
        .collect();
    let manifest = OcrManifest {
        engine: OcrManifestEngine {
            id: engine::ENGINE_ID.to_string(),
            version: engine::ENGINE_VERSION.to_string(),
            platform: ocr_platform().to_string(),
            mode: Some(mode.clone()),
            base_url: engine::MODEL_BASE_URL.to_string(),
            files,
        },
    };
    validate_ocr_manifest(&manifest, &mode)?;
    Ok(manifest)
}

fn validate_ocr_manifest(manifest: &OcrManifest, mode: &str) -> Result<(), String> {
    if manifest.engine.id != engine::ENGINE_ID {
        return Err("OCR manifest 引擎不受支持".to_string());
    }
    if manifest.engine.mode.as_deref().unwrap_or(mode) != mode {
        return Err(format!("OCR manifest 模式不匹配：{mode}"));
    }
    if manifest.engine.platform != ocr_platform() {
        return Err(format!(
            "OCR manifest 平台不匹配：{}",
            manifest.engine.platform
        ));
    }
    if !manifest.engine.base_url.starts_with("https://") {
        return Err("OCR manifest 下载地址不安全".to_string());
    }
    if manifest.engine.files.is_empty() {
        return Err("OCR manifest 没有文件".to_string());
    }
    for file in &manifest.engine.files {
        if file.name.contains('/') || file.name.contains('\\') || file.name.contains("..") {
            return Err(format!("OCR 文件名不安全：{}", file.name));
        }
        if file.path.contains("..") {
            return Err(format!("OCR 文件路径不安全：{}", file.path));
        }
        if !matches!(
            file.role.as_str(),
            "detection" | "classification" | "recognition" | "dictionary"
        ) {
            return Err(format!("OCR 文件角色不受支持：{}", file.role));
        }
    }
    Ok(())
}

pub(crate) fn ocr_install_status(
    app: &tauri::AppHandle,
    mode: &str,
) -> Result<OcrInstallStatus, String> {
    let mode = clean_ocr_mode(mode.to_string())?;
    let manifest = paddle_ocr_manifest(&mode)?;
    ocr_install_status_for_manifest(app, &manifest, &mode)
}

pub(super) fn ocr_install_status_for_manifest(
    app: &tauri::AppHandle,
    manifest: &OcrManifest,
    mode: &str,
) -> Result<OcrInstallStatus, String> {
    let mode = clean_ocr_mode(mode.to_string())?;
    let install_dir = ocr_model_dir(app)?;
    let has_resources = install_dir
        .read_dir()
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false);
    let mut downloaded_bytes = 0_u64;
    let mut missing_files = Vec::new();
    let mut has_model_resources = false;

    for file in &manifest.engine.files {
        // The classifier is shared; its presence does not mean this model was downloaded.
        if file.role != "classification" {
            let path = install_dir.join(&file.name);
            has_model_resources |= path.is_file() || path.with_extension("download").is_file();
        }
        if ocr_manifest_file_installed(app, file)? {
            downloaded_bytes = downloaded_bytes.saturating_add(file.size);
        } else {
            missing_files.push(file.name.clone());
        }
    }

    let total_bytes = manifest_total_bytes(manifest);
    Ok(OcrInstallStatus {
        installed: missing_files.is_empty() && !manifest.engine.files.is_empty(),
        needs_repair: has_model_resources && !missing_files.is_empty(),
        has_resources,
        engine_id: manifest.engine.id.clone(),
        engine_version: Some(manifest.engine.version.clone()),
        mode: mode.clone(),
        platform: manifest.engine.platform.clone(),
        manifest_url: engine::MODEL_SOURCE_URL.to_string(),
        install_dir: install_dir.to_string_lossy().to_string(),
        downloaded_bytes,
        total_bytes,
        missing_files,
    })
}

pub(super) fn manifest_total_bytes(manifest: &OcrManifest) -> u64 {
    manifest.engine.files.iter().map(|file| file.size).sum()
}

pub(super) fn ocr_manifest_file_installed(
    app: &tauri::AppHandle,
    file: &OcrManifestFile,
) -> Result<bool, String> {
    let target_path = ocr_manifest_file_path(app, file)?;
    app.state::<AppState>()
        .ocr_validation_cache
        .is_valid(&target_path, &file.sha256, file_sha256)
}

pub(super) fn ocr_manifest_file_path(
    app: &tauri::AppHandle,
    file: &OcrManifestFile,
) -> Result<PathBuf, String> {
    Ok(ocr_model_dir(app)?.join(&file.name))
}

pub(super) fn file_sha256(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];

    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}

pub(super) fn ocr_root_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|error| error.to_string())
        .map(|path| path.join(OCR_DIR))
}

pub(super) fn ocr_model_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(ocr_root_dir(app)?.join(OCR_MODEL_DIR))
}
