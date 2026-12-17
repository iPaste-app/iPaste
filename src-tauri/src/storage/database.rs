use super::err;
use rusqlite::Connection;
use std::{fs, io, path::Path};

pub(super) fn size(db: &Path) -> Result<u64, String> {
    let mut total = 0;
    for suffix in ["", "-wal", "-shm"] {
        let mut path = db.as_os_str().to_owned();
        path.push(suffix);
        match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_file() => total += meta.len(),
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(err(e)),
        }
    }
    Ok(total)
}

pub(super) fn free(conn: &Connection) -> Result<u64, String> {
    conn.query_row(
        "SELECT page_size * freelist_count FROM pragma_page_size, pragma_freelist_count",
        [],
        |r| r.get(0),
    )
    .map_err(err)
}

fn checkpoint(conn: &Connection) -> Result<(), String> {
    let busy: i64 = conn
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))
        .map_err(err)?;
    if busy != 0 {
        return Err("STORAGE_BUSY".into());
    }
    Ok(())
}

pub(super) fn compact(conn: &Connection, db: &Path) -> Result<(), String> {
    if free(conn)? == 0 {
        return Ok(());
    }
    conn.busy_timeout(std::time::Duration::from_millis(300))
        .map_err(err)?;
    checkpoint(conn)?;
    let required = fs::metadata(db).map_err(err)?.len().saturating_mul(2);
    if available(db.parent().ok_or("STORAGE_DIRECTORY")?).map_err(err)? < required {
        return Err("STORAGE_DISK_FULL".into());
    }
    conn.execute_batch("VACUUM").map_err(err)?;
    checkpoint(conn)
}

#[cfg(windows)]
fn available(dir: &Path) -> io::Result<u64> {
    use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    // SAFETY: path is NUL-terminated; the only requested output is writable.
    if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut bytes, null_mut(), null_mut()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(bytes)
}

#[cfg(unix)]
fn available(dir: &Path) -> io::Result<u64> {
    use std::{ffi::CString, mem::MaybeUninit, os::unix::ffi::OsStrExt};
    let path = CString::new(dir.as_os_str().as_bytes())?;
    let mut stats = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: statvfs initializes stats on success, with a valid C string as input.
    let stats = unsafe {
        if libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) != 0 {
            return Err(io::Error::last_os_error());
        }
        stats.assume_init()
    };
    Ok((stats.f_bavail as u64).saturating_mul(stats.f_frsize as u64))
}
