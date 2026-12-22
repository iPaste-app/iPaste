use super::err;
use rusqlite::{Connection, TransactionBehavior};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

pub(super) struct Asset {
    path: PathBuf,
    pub(super) size: u64,
}

impl Asset {
    pub(super) fn referenced(&self, live: &HashSet<String>) -> bool {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .is_none_or(|n| live.contains(n))
    }

    fn remove(&self) -> Result<(), String> {
        // Do not follow a directory replaced with a link since the scan.
        let parent = self.path.parent().ok_or("STORAGE_DIRECTORY")?;
        if !directory(parent)? {
            return Ok(());
        }
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(err(e)),
            _ => Ok(()),
        }
    }
}

pub(super) fn regular(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return false;
        }
    }
    !meta.is_symlink()
}

pub(super) fn directory(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(regular(&meta) && meta.is_dir()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(err(e)),
    }
}

fn visit(
    path: &Path,
    mut f: impl FnMut(PathBuf, fs::Metadata) -> Result<(), String>,
) -> Result<(), String> {
    if !directory(path)? {
        return Ok(());
    }
    for entry in fs::read_dir(path).map_err(err)? {
        let entry = entry.map_err(err)?;
        match entry.metadata() {
            Ok(meta) if regular(&meta) => f(entry.path(), meta)?,
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(err(e)),
            _ => (),
        }
    }
    Ok(())
}

#[cfg(windows)]
pub(super) fn directory_size(path: &Path) -> Result<u64, String> {
    let mut total = 0;
    visit(path, |p, meta| {
        if meta.is_dir() {
            total += directory_size(&p)?;
        } else if meta.is_file() {
            total += meta.len();
        }
        Ok(())
    })?;
    Ok(total)
}

fn assets(path: &Path, matches: impl Fn(&str) -> bool) -> Result<Vec<Asset>, String> {
    let mut result = Vec::new();
    visit(path, |path, meta| {
        if meta.is_file()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(&matches)
        {
            result.push(Asset {
                path,
                size: meta.len(),
            });
        }
        Ok(())
    })?;
    Ok(result)
}

fn hex(s: &str, length: usize) -> bool {
    s.len() == length
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(super) fn image_name(name: &str) -> bool {
    name.split_once('.').is_some_and(|(hash, ext)| {
        hex(hash, 64) && matches!(ext, "png" | "jpg" | "webp" | "gif" | "ico")
    })
}

pub(super) fn images(dir: &Path) -> Result<Vec<Asset>, String> {
    assets(dir, image_name)
}

pub(super) fn cache(dir: &Path) -> Result<Vec<Asset>, String> {
    if !directory(dir)? {
        return Ok(Vec::new());
    }
    let mut files = assets(&dir.join("thumbnails"), |n| {
        n.strip_suffix(".png").is_some_and(image_name)
    })?;
    files.extend(assets(&dir.join("file-previews"), |name| {
        let Some((stem, "png" | "failed")) = name.split_once('.') else {
            return false;
        };
        stem.strip_prefix("v1-")
            .and_then(|s| s.split_once('-'))
            .is_some_and(|(hash, version)| hex(hash, 64) && hex(version, 32))
    })?);
    Ok(files)
}

pub(super) fn clear_cache(dir: &Path) -> Result<(), String> {
    for file in cache(dir)? {
        if !directory(dir)? {
            break;
        }
        file.remove()?;
    }
    Ok(())
}

pub(super) fn references(conn: &Connection) -> Result<HashSet<String>, String> {
    // Keep basenames even after a data-directory move. A file clip can also point at an image.
    let mut stmt = conn
        .prepare(
            "SELECT text FROM clips WHERE clip_type IN ('image','file')
        UNION ALL SELECT text FROM category_items WHERE clip_type IN ('image','file')",
        )
        .map_err(err)?;
    let mut live = HashSet::new();
    let mut rows = stmt.query([]).map_err(err)?;
    while let Some(row) = rows.next().map_err(err)? {
        let path: String = row.get(0).map_err(err)?;
        if let Some(name) = path.rsplit(['/', '\\']).next() {
            live.insert(name.to_ascii_lowercase());
        }
    }
    Ok(live)
}

pub(super) fn collect_images(dir: &Path, conn: &mut Connection) -> Result<(), String> {
    let files = images(dir)?;
    if files.is_empty() {
        return Ok(());
    }
    // Scan outside the writer lock; refresh references if another connection committed.
    let version = |db: &Connection| {
        db.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))
            .map_err(err)
    };
    let mut revision = version(conn)?;
    let mut live = references(conn)?;
    let candidates: Vec<_> = files.into_iter().filter(|f| !f.referenced(&live)).collect();
    for batch in candidates.chunks(64) {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let current = version(&tx)?;
        if current != revision {
            live = references(&tx)?;
            revision = current;
        }
        for file in batch {
            if !file.referenced(&live) {
                file.remove()?;
            }
        }
        tx.commit().map_err(err)?;
    }
    Ok(())
}
