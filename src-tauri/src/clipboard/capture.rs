use crate::{
    file_clipboard, image_assets,
    models::CapturedClipboardItem,
    support::{hash_bytes, hash_text},
};
use arboard::ImageData;
use base64::{engine::general_purpose, Engine as _};
use image::{ImageBuffer, ImageEncoder, Rgba};
use std::path::{Path, PathBuf};

fn detect_clip_type(text: &str) -> String {
    let lower = text.trim().to_lowercase();
    if is_color(text) {
        "color".to_string()
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        "link".to_string()
    } else {
        "text".to_string()
    }
}

fn is_color(text: &str) -> bool {
    let value = text.trim();
    if let Some(hex) = value.strip_prefix('#') {
        return (hex.len() == 3 || hex.len() == 6 || hex.len() == 8)
            && hex.chars().all(|char| char.is_ascii_hexdigit());
    }

    value.starts_with("rgb(") || value.starts_with("rgba(")
}

pub(crate) fn preview(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(180).collect()
}

pub(crate) fn captured_item_from_image(
    image: ImageData<'static>,
) -> Result<CapturedClipboardItem, String> {
    let width = image.width;
    let height = image.height;
    let bytes = image.bytes.into_owned();
    let png = image_png_bytes(width, height, bytes)?;
    Ok(image_snapshot(png, width, height))
}

pub(crate) fn captured_item_from_encoded_image(
    bytes: Vec<u8>,
) -> Result<CapturedClipboardItem, String> {
    let (_, width, height) = image_assets::encoded_image_info(&bytes)?;
    Ok(image_snapshot(bytes, width as usize, height as usize))
}

fn image_snapshot(bytes: Vec<u8>, width: usize, height: usize) -> CapturedClipboardItem {
    CapturedClipboardItem {
        clip_type: "image".to_string(),
        content_hash: hash_bytes(&bytes),
        preview_text: format!("{} x {}", width, height),
        text: String::new(),
        image_bytes: Some(bytes),
    }
}

pub(crate) fn captured_item_from_file_list(
    paths: &[PathBuf],
) -> Result<Option<CapturedClipboardItem>, String> {
    let Some(reference) = file_clipboard::classify_file_list(paths) else {
        return Ok(None);
    };

    // Native file-list data expresses a file copy, including image files.
    // Image-only clipboard data is captured separately as an owned image snapshot.
    Ok(Some(captured_item_from_file_reference(reference)))
}

pub(crate) fn captured_item_from_file_reference(
    reference: file_clipboard::FileReference,
) -> CapturedClipboardItem {
    CapturedClipboardItem {
        clip_type: "file".to_string(),
        content_hash: reference.content_hash,
        preview_text: reference.file_name,
        text: reference.text,
        image_bytes: None,
    }
}

pub(crate) fn captured_image_from_source(source: &str) -> Result<CapturedClipboardItem, String> {
    captured_item_from_encoded_image(image_bytes_from_source(source)?)
}

pub(super) fn captured_text(clip_type: Option<&str>, text: &str) -> Option<CapturedClipboardItem> {
    let normalized = text.trim();
    if normalized.is_empty() {
        return None;
    }

    let clip_type = match clip_type {
        Some(kind @ ("text" | "link" | "color" | "html")) => kind.to_string(),
        _ => detect_clip_type(normalized),
    };

    Some(CapturedClipboardItem {
        clip_type,
        content_hash: hash_text(normalized),
        preview_text: preview(normalized),
        text: normalized.to_string(),
        image_bytes: None,
    })
}

pub(crate) fn image_png_bytes(
    width: usize,
    height: usize,
    rgba: Vec<u8>,
) -> Result<Vec<u8>, String> {
    let expected_len = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "图片尺寸过大".to_string())?;
    if rgba.len() != expected_len {
        return Err("图片数据不完整".to_string());
    }

    let image = ImageBuffer::<Rgba<u8>, _>::from_raw(width as u32, height as u32, rgba)
        .ok_or_else(|| "无法读取图片数据".to_string())?;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(
            image.as_raw(),
            width as u32,
            height as u32,
            image::ColorType::Rgba8.into(),
        )
        .map_err(|error| error.to_string())?;

    Ok(png)
}

pub(crate) fn image_bytes_from_data_url(data_url: &str) -> Result<Vec<u8>, String> {
    let (_, encoded) = data_url
        .split_once(";base64,")
        .ok_or_else(|| "不支持的图片格式".to_string())?;
    general_purpose::STANDARD
        .decode(encoded)
        .map_err(|error| error.to_string())
}

pub(crate) fn image_bytes_from_source(source: &str) -> Result<Vec<u8>, String> {
    if source.starts_with("data:image/") {
        image_bytes_from_data_url(source)
    } else {
        image_assets::read_encoded_file(Path::new(source))
    }
}

#[cfg(test)]
pub(crate) fn image_from_source(source: &str) -> Result<ImageData<'static>, String> {
    image_from_bytes(&image_bytes_from_source(source)?)
}

#[cfg(test)]
pub(crate) fn image_from_source_path(path: &Path) -> Result<ImageData<'static>, String> {
    let bytes = image_assets::read_encoded_file(path)?;
    image_from_bytes(&bytes)
}

#[cfg(test)]
fn image_from_bytes(bytes: &[u8]) -> Result<ImageData<'static>, String> {
    let decoded = image_assets::decode(bytes)?.to_rgba8();
    let width = decoded.width() as usize;
    let height = decoded.height() as usize;

    Ok(ImageData {
        width,
        height,
        bytes: decoded.into_raw().into(),
    })
}

#[cfg(test)]
mod tests {
    use super::captured_text;
    use crate::Store;

    #[test]
    fn external_text_and_manual_recopy_share_a_single_history_record() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("history.sqlite")).unwrap();
        let first = captured_text(None, "  https://example.org/clip\r\n").unwrap();
        let copied = captured_text(Some("link"), "https://example.org/clip").unwrap();
        assert_eq!(first.clip_type, "link");
        assert_eq!(first.content_hash, copied.content_hash);
        let inserted = store.insert_captured_item(first).unwrap();
        let repeated = store.insert_captured_item(copied).unwrap();
        assert!(inserted.was_inserted);
        assert!(!repeated.was_inserted);
        assert_eq!(inserted.clip.id, repeated.clip.id);
        assert_eq!(inserted.clip_total_count, repeated.clip_total_count);
        let event = serde_json::to_value(&repeated).unwrap();
        assert_eq!(event["clip"]["clipType"], "link");
        assert_eq!(event["clipTotalCount"], inserted.clip_total_count);
        assert_eq!(event["wasInserted"], false);
    }

    #[test]
    fn explicit_text_kind_is_preserved_while_unknown_kinds_are_detected() {
        assert!(captured_text(None, " \r\n").is_none());
        assert_eq!(captured_text(None, " #abc ").unwrap().clip_type, "color");
        assert_eq!(
            captured_text(Some("text"), " #abc ").unwrap().clip_type,
            "text"
        );
        assert_eq!(
            captured_text(Some("unknown"), " #abc ").unwrap().clip_type,
            "color"
        );
        let html = captured_text(Some("html"), "  a\n b  ").unwrap();
        assert_eq!(html.clip_type, "html");
        assert_eq!(html.text, "a\n b");
        assert_eq!(html.preview_text, "a b");
    }
}
