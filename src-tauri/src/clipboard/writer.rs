use super::{
    access,
    capture::{captured_image_from_source, captured_item_from_file_reference, captured_text},
    native_image, ClipboardState,
};
use crate::{file_clipboard, models::CapturedClipboardItem, support::hash_text};
#[cfg(target_os = "linux")]
use crate::{linux, platform::is_wayland_session};
use arboard::Clipboard;

impl ClipboardState {
    // The caller keeps the command lock through any paste and subsequent history update.
    pub(crate) async fn write_clip(
        &self,
        clip_type: &str,
        text: String,
    ) -> Result<Option<CapturedClipboardItem>, String> {
        let item = match clip_type {
            "file" => Some(write_clipboard_file_item(text).await?),
            "image" => Some(write_clipboard_image_item(text).await?),
            _ => {
                let item = captured_text(Some(clip_type), &text);
                write_clipboard_text(&text)?;
                item
            }
        };
        self.marker
            .remember_current(item.as_ref().map(|item| item.content_hash.clone()));
        Ok(item)
    }

    // One-time codes are marked as our own writes but never recorded in history.
    pub(crate) fn write_ephemeral(&self, text: String) -> Result<(), String> {
        let text = clean_ephemeral_text(text)?;
        write_clipboard_text(&text)?;
        self.marker.remember_current(Some(hash_text(&text)));
        Ok(())
    }
}

pub(crate) fn write_clipboard_text(text: &str) -> Result<(), String> {
    let _access = access::lock();
    #[cfg(target_os = "linux")]
    if is_wayland_session() {
        return linux::write_text(text.to_owned());
    }
    let mut clipboard = Clipboard::new().map_err(|error| error.to_string())?;
    clipboard.set_text(text).map_err(|error| error.to_string())
}

pub(crate) fn write_clipboard_image(source: &str) -> Result<CapturedClipboardItem, String> {
    let started = std::time::Instant::now();
    // The captured snapshot and native writer share one read of the encoded source.
    let item = captured_image_from_source(source)?;
    let read_elapsed = started.elapsed();
    let bytes = item.image_bytes.as_deref().ok_or("图片数据为空")?;
    native_image::write_encoded(bytes)?;
    if cfg!(debug_assertions) {
        eprintln!(
            "[image paste] read={:?}, prepare_and_write={:?}",
            read_elapsed,
            started.elapsed().saturating_sub(read_elapsed),
        );
    }
    Ok(item)
}

async fn write_clipboard_image_item(source: String) -> Result<CapturedClipboardItem, String> {
    // Bound decoded-image memory while allowing the UI/runtime to keep responding.
    static PREPARATION: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let permit = PREPARATION
        .acquire()
        .await
        .map_err(|error| error.to_string())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        write_clipboard_image(&source)
    })
    .await
    .map_err(|error| format!("无法准备剪贴板图片：{error}"))?
}

async fn write_clipboard_file_item(text: String) -> Result<CapturedClipboardItem, String> {
    let reference =
        tokio::task::spawn_blocking(move || file_clipboard::write_file_reference(&text))
            .await
            .map_err(|_| file_clipboard::FILE_UNAVAILABLE.to_string())??;

    Ok(captured_item_from_file_reference(reference))
}

fn clean_ephemeral_text(text: String) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("没有可复制的内容".to_string());
    }

    Ok(text.chars().take(4096).collect())
}
