use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
};

use gtk::{gdk, prelude::*};

pub(super) fn is_wayland_session() -> bool {
    match std::env::var("XDG_SESSION_TYPE").as_deref() {
        Ok("wayland") => true,
        Ok("x11") => false,
        _ => std::env::var_os("WAYLAND_DISPLAY").is_some(),
    }
}

// XFixes reports clipboard changes even while all of our windows are hidden.
// Self-writes are also identified by hash because notification is asynchronous.
static CLIPBOARD_GENERATION: AtomicU64 = AtomicU64::new(0);

pub(super) fn observe_clipboard_changes() {
    if is_wayland_session() {
        return;
    }
    use x11rb::{
        connection::Connection,
        protocol::{
            xfixes::{ConnectionExt as _, SelectionEventMask},
            xproto::ConnectionExt as _,
            Event,
        },
    };

    let subscribe = || -> Result<_, Box<dyn std::error::Error>> {
        let (conn, screen) = x11rb::connect(None)?;
        conn.xfixes_query_version(1, 0)?.reply()?;
        let clipboard = conn.intern_atom(false, b"CLIPBOARD")?.reply()?.atom;
        let mask = SelectionEventMask::SET_SELECTION_OWNER
            | SelectionEventMask::SELECTION_WINDOW_DESTROY
            | SelectionEventMask::SELECTION_CLIENT_CLOSE;
        conn.xfixes_select_selection_input(conn.setup().roots[screen].root, clipboard, mask)?
            .check()?;
        Ok(conn)
    };
    if let Ok(conn) = subscribe() {
        CLIPBOARD_GENERATION.store(1, Ordering::Relaxed);
        std::thread::spawn(move || {
            while let Ok(event) = conn.wait_for_event() {
                if matches!(event, Event::XfixesSelectionNotify(_)) {
                    CLIPBOARD_GENERATION.fetch_add(1, Ordering::Relaxed);
                }
            }
            // Fall back to content-based polling if the X server disconnects.
            CLIPBOARD_GENERATION.store(0, Ordering::Relaxed);
        });
    }
}

pub(super) fn clipboard_generation() -> Option<u64> {
    let generation = CLIPBOARD_GENERATION.load(Ordering::Relaxed);
    (generation != 0).then_some(generation)
}

// Some X11 owners (including xclip) answer a request for an unoffered format
// with their default type. arboard 3.6 reports that mismatch as Unknown.
pub(super) fn unoffered_format(error: &arboard::Error) -> bool {
    matches!(error, arboard::Error::Unknown { description } if description == "incorrect type received from clipboard")
}

// A focused Wayland client can offer a selection through GTK, even without
// a data-control protocol or XWayland. GTK must receive it on the UI thread.
fn write_selection(
    write: impl FnOnce(&gtk::Clipboard) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let write = move || write(&gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD));
    if gtk::is_initialized_main_thread() {
        return write();
    }
    let (sent, received) = mpsc::channel();
    gtk::glib::idle_add_once(move || {
        let _ = sent.send(write());
    });
    received.recv().map_err(|e| e.to_string())?
}

pub(super) fn write_text(text: String) -> Result<(), String> {
    write_selection(move |clipboard| {
        clipboard.set_text(&text);
        Ok(())
    })
}

pub(super) fn write_image(image: image::RgbaImage) -> Result<(), String> {
    use gtk::{
        gdk_pixbuf::{Colorspace, Pixbuf},
        glib::Bytes,
    };
    let (width, height) = image.dimensions();
    write_selection(move |clipboard| {
        let pixels = Bytes::from_owned(image.into_raw());
        let pixbuf = Pixbuf::from_bytes(
            &pixels,
            Colorspace::Rgb,
            true,
            8,
            width as i32,
            height as i32,
            width as i32 * 4,
        );
        clipboard.set_image(&pixbuf);
        Ok(())
    })
}

pub(super) fn write_file(path: PathBuf) -> Result<(), String> {
    write_selection(move |clipboard| {
        let uri = gtk::gio::File::for_path(path).uri();
        let target = gtk::TargetEntry::new("text/uri-list", gtk::TargetFlags::empty(), 0);
        if clipboard.set_with_data(&[target], move |_, selection, _| {
            selection.set_uris(&[uri.as_str()]);
        }) {
            Ok(())
        } else {
            Err(crate::file_clipboard::FILE_CLIPBOARD_WRITE.to_owned())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::{
        capture::image_png_bytes,
        reader::{read_clipboard_item, ClipboardRead},
        writer::{write_clipboard_image, write_clipboard_text},
    };
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    #[test]
    #[ignore = "requires an isolated X11 clipboard, xvfb-run and xclip"]
    fn x11_clipboard_round_trip() {
        observe_clipboard_changes();
        let initial = clipboard_generation().expect("XFixes selection notifications");
        // The desktop clipboard plugin normally holds this handle for the life of the app.
        let _owner = arboard::Clipboard::new().unwrap();
        let mut writer = Command::new("xclip")
            .args(["-selection", "clipboard", "-in"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        writer
            .stdin
            .take()
            .unwrap()
            .write_all(b"from another app")
            .unwrap();
        assert!(writer.wait().unwrap().success());
        for _ in 0..100 {
            if clipboard_generation() != Some(initial) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_ne!(clipboard_generation(), Some(initial));
        let ClipboardRead::Item(item) = read_clipboard_item().unwrap() else {
            panic!("expected external clipboard text");
        };
        assert_eq!(item.text, "from another app");

        write_clipboard_text("written by iPaste").unwrap();
        assert_eq!(read_xclip("UTF8_STRING"), b"written by iPaste");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image space.png");
        let png = image_png_bytes(1, 1, vec![12, 34, 56, 255]).unwrap();
        std::fs::write(&path, &png).unwrap();
        write_clipboard_image(path.to_str().unwrap()).unwrap();
        let decoded = image::load_from_memory(&read_xclip("image/png")).unwrap();
        assert_eq!(decoded.to_rgba8().as_raw(), &[12, 34, 56, 255]);
        crate::file_clipboard::write_file_reference(path.to_str().unwrap()).unwrap();
        let uri = String::from_utf8(read_xclip("text/uri-list")).unwrap();
        assert_eq!(
            gtk::gio::File::for_uri(uri.trim()).path().as_deref(),
            Some(path.as_path())
        );
    }

    fn read_xclip(target: &str) -> Vec<u8> {
        let output = Command::new("xclip")
            .args(["-selection", "clipboard", "-out", "-target", target])
            .output()
            .unwrap();
        assert!(output.status.success(), "xclip could not read {target}");
        output.stdout
    }
}
