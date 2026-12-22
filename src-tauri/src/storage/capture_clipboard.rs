//! Bounded, chronological history for the capture editor. Never consult favorites,
//! file references or the system clipboard, even when an image is still on disk.
use super::{err, files, Store, IMAGE_DIR};
use crate::image_assets;
use rusqlite::{params, Connection, OpenFlags};
use std::{
    fs,
    io::{self, Cursor, Read},
    path::Path,
};

#[cfg(test)]
mod tests;

const UNAVAILABLE: &str = "Clipboard image unavailable";

pub(crate) const CLIPBOARD_TOO_LARGE: &str = "CAPTURE_CLIPBOARD_TOO_LARGE";
const ORIGINAL_LIMIT: u64 = 64 * 1024 * 1024;

// clips deletes rows outright. Non-images still occupy a slot in the chronological
// window, but neither their IDs nor their contents leave the database.
const RECENT: &str = "SELECT CASE WHEN clip_type = 'image' THEN id END FROM clips
    ORDER BY julianday(last_captured_at) DESC, id ASC LIMIT ?1";

impl Store {
    fn capture_history(&self, limit: u32) -> Result<Connection, String> {
        if !matches!(limit, 20 | 30 | 50 | 100) {
            return Err("Invalid history limit".into());
        }
        Connection::open_with_flags(&self.db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)
    }

    pub(crate) fn capture_clipboard_images(&self, limit: u32) -> Result<Vec<String>, String> {
        let conn = self.capture_history(limit)?;
        let mut stmt = conn.prepare(RECENT).map_err(err)?;
        let rows = stmt
            .query_map([limit], |row| row.get::<_, Option<String>>(0))
            .map_err(err)?;
        rows.filter_map(Result::transpose)
            .collect::<Result<_, _>>()
            .map_err(err)
    }

    pub(crate) fn capture_clipboard_image(
        &self,
        limit: u32,
        id: &str,
        thumbnail: bool,
        max_bytes: u64,
    ) -> Result<Vec<u8>, String> {
        let conn = self.capture_history(limit)?;
        let mut stmt = conn
            .prepare(&format!(
                "SELECT text, content_hash FROM clips WHERE id = ?2 AND id IN ({RECENT})"
            ))
            .map_err(err)?;
        let mut lookup = || {
            stmt.query_row(params![limit, id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|_| UNAVAILABLE)
        };
        let entry = lookup()?;
        let root = self.db_path.parent().ok_or(UNAVAILABLE)?.join(IMAGE_DIR);
        let bytes = read_asset(&root, Path::new(&entry.0), &entry.1, thumbnail, max_bytes)?;
        // Decoding can take time. Don't hold a read transaction through it, and
        // don't return a cached asset after deletion, replacement or expiry.
        if lookup()? != entry {
            return Err(UNAVAILABLE.into());
        }
        Ok(bytes)
    }
}

fn read_asset(
    root: &Path,
    source: &Path,
    hash: &str,
    thumbnail: bool,
    max_bytes: u64,
) -> Result<Vec<u8>, String> {
    let name = source
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or(UNAVAILABLE)?;
    // Check the stored reference before touching the filesystem (including UNC
    // paths). Only open the app-owned, content-addressed file, never an alias.
    if source.parent() != Some(root)
        || !files::image_name(name)
        || source.file_stem().and_then(|s| s.to_str()) != Some(hash)
        || !files::directory(root)?
    {
        return Err(UNAVAILABLE.into());
    }
    let source = root.join(name);
    let meta = fs::symlink_metadata(&source).map_err(err)?;
    if !meta.is_file() || !files::regular(&meta) {
        return Err(UNAVAILABLE.into());
    }
    if !thumbnail {
        return original(&source, meta.len(), max_bytes.min(ORIGINAL_LIMIT));
    }

    // Reuse the existing atomic thumbnail cache, but never follow a redirected
    // cache directory or a link in place of a generated PNG.
    let cache = root.join("thumbnails");
    match fs::symlink_metadata(&cache) {
        Ok(meta) if meta.is_dir() && files::regular(&meta) => (),
        Err(error) if error.kind() == io::ErrorKind::NotFound => (),
        _ => return Err(UNAVAILABLE.into()),
    }
    let path = cache.join(format!("{name}.png"));
    image_assets::ensure_thumbnail(&source, &path)?;
    let meta = fs::symlink_metadata(&path).map_err(err)?;
    if !meta.is_file() || !files::regular(&meta) || meta.len() > 2 * 1024 * 1024 {
        return Err(UNAVAILABLE.into());
    }
    let bytes = image_assets::read_encoded_file(&path)?;
    let (format, width, height) = image_assets::encoded_image_info(&bytes)?;
    if format != image::ImageFormat::Png || width.max(height) > 480 {
        return Err(UNAVAILABLE.into());
    }
    Ok(bytes)
}

// Bound the read itself as well as the transfer, even if a file grows after stat.
fn original(path: &Path, size: u64, budget: u64) -> Result<Vec<u8>, String> {
    if size > budget {
        return Err(CLIPBOARD_TOO_LARGE.into());
    }
    let mut bytes = Vec::with_capacity(size as usize);
    fs::File::open(path)
        .map_err(err)?
        .take(budget + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() as u64 > budget {
        return Err(CLIPBOARD_TOO_LARGE.into());
    }
    let (format, _, _) = image_assets::encoded_image_info(&bytes)?;
    if format == image::ImageFormat::Ico {
        // Studio accepts common raster formats, not icon containers. Convert
        // only on explicit import and count the encoded PNG against the budget.
        let mut png = Cursor::new(Vec::new());
        image_assets::decode(&bytes)?
            .write_to(&mut png, image::ImageFormat::Png)
            .map_err(err)?;
        bytes = png.into_inner();
        if bytes.len() as u64 > budget {
            return Err(CLIPBOARD_TOO_LARGE.into());
        }
    }
    Ok(bytes)
}
