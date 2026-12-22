use super::{Desktop, Rect};
use image::RgbaImage;
use std::cell::Cell;
use x11rb::{
    connection::Connection,
    protocol::{
        randr::ConnectionExt as _,
        xfixes::ConnectionExt as _,
        xproto::{AtomEnum, ConnectionExt as _, ImageFormat, MapState, Window, WindowClass},
    },
    rust_connection::RustConnection,
};

#[path = "x11/pixels.rs"]
mod pixels;

type XResult<T> = Result<T, Box<dyn std::error::Error>>;

struct Session {
    conn: RustConnection,
    screen: usize,
    xfixes: bool,
}

impl Session {
    fn connect() -> XResult<Self> {
        if crate::platform::is_wayland_session() {
            return Err("Wayland desktop capture is unsupported; use an X11 session".into());
        }
        let (conn, screen) = x11rb::connect(None)?;
        Ok(Self {
            conn,
            screen,
            xfixes: false,
        })
    }

    fn layout(&self) -> XResult<Desktop> {
        let screen = &self.conn.setup().roots[self.screen];
        let root = screen.root;
        let pointer = self.conn.query_pointer(root)?.reply()?;
        if !pointer.same_screen {
            return Err("The pointer is on a different X11 root screen".into());
        }
        let mut monitors = monitors(&self.conn, root).unwrap_or_default();
        if monitors.is_empty() {
            // A server without RandR still has one addressable root framebuffer.
            monitors.push(rect(0, 0, screen.width_in_pixels, screen.height_in_pixels));
        }
        let cursor = (pointer.root_x.into(), pointer.root_y.into());
        let windows = windows(&self.conn, root)?;
        Ok(Desktop::from_parts(monitors, windows, cursor)?)
    }

    fn read(&mut self, area: Rect, cursor: bool) -> XResult<RgbaImage> {
        let conn = &self.conn;
        let screen = &conn.setup().roots[self.screen];
        let root = screen.root;
        if cursor && !self.xfixes {
            let version = conn.xfixes_query_version(2, 0)?.reply()?;
            if version.major_version < 2 {
                return Err("Cursor capture requires XFixes 2.0".into());
            }
            self.xfixes = true;
        }
        // GetImage rejects even slightly out-of-bounds requests. The setup
        // dimensions on a reused connection can predate a resolution change.
        let geometry = conn.get_geometry(root)?.reply()?;
        let part = rect(0, 0, geometry.width, geometry.height)
            .intersection(area)
            .ok_or("Capture area is outside the desktop")?;
        let image = conn.get_image(
            ImageFormat::Z_PIXMAP,
            root,
            part.x.try_into()?,
            part.y.try_into()?,
            part.width.try_into()?,
            part.height.try_into()?,
            u32::MAX,
        )?;
        let pointer = cursor.then(|| conn.xfixes_get_cursor_image()).transpose()?;
        let image = image.reply()?;
        let format = conn
            .setup()
            .pixmap_formats
            .iter()
            .find(|f| f.depth == image.depth)
            .ok_or("Unknown X11 pixmap format")?;
        let visual = screen
            .allowed_depths
            .iter()
            .flat_map(|d| &d.visuals)
            .find(|v| v.visual_id == image.visual)
            .ok_or("Unknown X11 root visual")?;
        let mut frame = pixels::decode(
            area,
            part,
            image.data,
            format,
            visual,
            conn.setup().image_byte_order,
        )?;
        if let Some(pointer) = pointer {
            pixels::draw_cursor(&mut frame, area, &pointer.reply()?);
        }
        Ok(frame)
    }
}

fn rect(x: i16, y: i16, width: u16, height: u16) -> Rect {
    Rect {
        x: x.into(),
        y: y.into(),
        width: width.into(),
        height: height.into(),
    }
}

fn monitors(conn: &RustConnection, root: Window) -> XResult<Vec<Rect>> {
    let version = conn.randr_query_version(1, 5)?.reply()?;
    let mut screens = Vec::new();
    if (version.major_version, version.minor_version) >= (1, 5) {
        for m in conn.randr_get_monitors(root, true)?.reply()?.monitors {
            if m.width > 0 && m.height > 0 {
                screens.push(rect(m.x, m.y, m.width, m.height));
            }
        }
    } else if (version.major_version, version.minor_version) >= (1, 3) {
        let resources = conn.randr_get_screen_resources_current(root)?.reply()?;
        for crtc in resources.crtcs {
            let m = conn
                .randr_get_crtc_info(crtc, resources.config_timestamp)?
                .reply()?;
            let screen = rect(m.x, m.y, m.width, m.height);
            if m.mode != 0 && m.width > 0 && m.height > 0 && !screens.contains(&screen) {
                screens.push(screen);
            }
        }
    }
    Ok(screens)
}

fn windows(conn: &RustConnection, root: Window) -> XResult<Vec<Rect>> {
    let atom = |name: &[u8]| -> XResult<_> { Ok(conn.intern_atom(false, name)?.reply()?.atom) };
    let stacking = atom(b"_NET_CLIENT_LIST_STACKING")?;
    let extents = atom(b"_NET_FRAME_EXTENTS")?;
    let kind = atom(b"_NET_WM_WINDOW_TYPE")?;
    let desktop = atom(b"_NET_WM_WINDOW_TYPE_DESKTOP")?;
    let property = conn
        .get_property(false, root, stacking, AtomEnum::WINDOW, 0, u32::MAX)?
        .reply()?;
    let ids = match property.value32() {
        Some(ids) => ids.collect(),
        None => conn.query_tree(root)?.reply()?.children,
    };

    // Both EWMH and QueryTree give bottom-to-top order. Pipeline the requests
    // and skip windows destroyed or unmapped while the replies are in flight.
    let mut requests = Vec::with_capacity(ids.len());
    for id in ids.into_iter().rev() {
        requests.push((
            conn.get_window_attributes(id)?,
            conn.get_geometry(id)?,
            conn.translate_coordinates(id, root, 0, 0)?,
            conn.get_property(false, id, kind, AtomEnum::ATOM, 0, 16)?,
            conn.get_property(false, id, extents, AtomEnum::CARDINAL, 0, 4)?,
        ));
    }
    let mut windows = Vec::new();
    for (attributes, geometry, position, kind, extents) in requests {
        let Ok(attrs) = attributes.reply() else {
            continue;
        };
        if attrs.map_state != MapState::VIEWABLE || attrs.class != WindowClass::INPUT_OUTPUT {
            continue;
        }
        let (Ok(g), Ok(p), Ok(kind), Ok(extents)) = (
            geometry.reply(),
            position.reply(),
            kind.reply(),
            extents.reply(),
        ) else {
            continue;
        };
        if !p.same_screen
            || kind
                .value32()
                .is_some_and(|mut types| types.any(|t| t == desktop))
        {
            continue;
        }
        let mut frame = [i32::from(g.border_width); 4];
        if let Some(values) = extents.value32() {
            for (dst, value) in frame.iter_mut().zip(values) {
                *dst = value.min(u16::MAX.into()) as i32;
            }
        }
        let [left, right, top, bottom] = frame;
        let (x, y) = (i32::from(p.dst_x), i32::from(p.dst_y));
        if let Some(window) = Rect::from_edges(
            x - left,
            y - top,
            x + i32::from(g.width) + right,
            y + i32::from(g.height) + bottom,
        ) {
            windows.push(window);
        }
    }
    Ok(windows)
}

pub(super) fn layout() -> Result<Desktop, String> {
    Session::connect()
        .and_then(|s| s.layout())
        .map_err(|e| format!("X11 layout: {e}"))
}

pub(super) fn capture(area: Rect, cursor: bool) -> Result<RgbaImage, String> {
    // Reuse the authenticated connection for the recording worker, not a global
    // lock across independent captures. A failed connection is never put back.
    thread_local! {
        static SESSION: Cell<Option<Session>> = const { Cell::new(None) };
    }
    let mut session = match SESSION.take() {
        Some(session) => session,
        None => Session::connect().map_err(|e| format!("X11 connection: {e}"))?,
    };
    let frame = session
        .read(area, cursor)
        .map_err(|e| format!("X11 capture: {e}"))?;
    SESSION.set(Some(session));
    Ok(frame)
}
