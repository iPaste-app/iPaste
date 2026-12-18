use super::{err, Store, IMAGE_DIR};
use crate::{file_clipboard, file_preview, image_assets};
use base64::{engine::general_purpose, Engine as _};
use rusqlite::params;
use std::{
    fs,
    path::{Path, PathBuf},
};

impl Store {
    pub(super) fn save_image_bytes(
        &self,
        content_hash: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let dir = self.image_dir()?;
        let format = image::guess_format(bytes).map_err(err)?;
        let extension = image_assets::extension(format)?;
        let filename = format!("{}.{}", safe_filename(content_hash), extension);
        let path = dir.join(filename);
        image_assets::write_if_absent(&path, bytes)?;
        Ok(path.to_string_lossy().to_string())
    }

    pub(crate) fn read_clip_image_data_url(&self, image_path: String) -> Result<String, String> {
        if image_path.starts_with("data:image/") {
            return Ok(image_path);
        }
        let path = Path::new(&image_path).canonicalize().map_err(err)?;
        let root = self.image_dir()?.canonicalize().map_err(err)?;
        if !path.starts_with(root) {
            return Err("只能读取 iPaste 剪贴板图片".to_string());
        }
        let bytes = image_assets::read_encoded_file(&path)?;
        let mime_type = image::guess_format(&bytes).map_err(err)?.to_mime_type();
        Ok(format!(
            "data:{mime_type};base64,{}",
            general_purpose::STANDARD.encode(bytes)
        ))
    }

    pub(crate) fn image_thumbnail(&self, source: &str) -> Result<String, String> {
        let root = self.image_dir()?.canonicalize().map_err(err)?;
        let source = Path::new(source).canonicalize().map_err(err)?;
        if source.parent() != Some(root.as_path()) || !source.is_file() {
            return Err("只能读取 iPaste 剪贴板图片".to_string());
        }
        let filename = source
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "图片文件名无效".to_string())?;
        let thumbnail = root.join("thumbnails").join(format!("{filename}.png"));
        image_assets::ensure_thumbnail(&source, &thumbnail)?;
        Ok(thumbnail.to_string_lossy().to_string())
    }

    pub(crate) fn file_reference_preview(
        &self,
        source: &str,
    ) -> Result<file_preview::FilePreview, String> {
        // External paths may be previewed only while retained as file references.
        // Expose the generated thumbnail through the existing app-owned asset scope.
        let retained: bool = self
            .connect()?
            .query_row(
                "SELECT EXISTS(
                SELECT 1 FROM clips WHERE clip_type = 'file' AND text = ?1
                UNION ALL
                SELECT 1 FROM category_items WHERE clip_type = 'file' AND text = ?1
            )",
                params![source],
                |row| row.get(0),
            )
            .map_err(err)?;
        if !retained {
            return Err(file_clipboard::FILE_UNAVAILABLE.to_string());
        }
        file_preview::preview(source, &self.image_dir()?.join("file-previews"))
    }

    pub(crate) fn image_dir(&self) -> Result<PathBuf, String> {
        let dir = self
            .db_path
            .parent()
            .ok_or_else(|| "无法定位应用数据目录".to_string())?
            .join(IMAGE_DIR);
        fs::create_dir_all(&dir).map_err(err)?;
        Ok(dir)
    }
}

fn safe_filename(value: &str) -> String {
    value
        .chars()
        .filter(|char| char.is_ascii_alphanumeric() || matches!(char, '-' | '_'))
        .collect::<String>()
}
