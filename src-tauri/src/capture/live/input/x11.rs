use super::{relative, Chords, Sampler};
use std::os::{fd::AsFd, unix::net::UnixStream};
use x11::keysym::{XK_Alt_L, XK_Alt_R, XK_Control_L, XK_Control_R, XK_Tab, XK_c, XK_s, XK_v, XK_z};
use x11rb::{
    connection::Connection,
    protocol::xproto::{ConnectionExt, KeyButMask as Mask, Keycode, Window},
    rust_connection::RustConnection,
};

pub(super) struct Source {
    conn: RustConnection,
    root: Window,
    codes: Option<Codes>,
}

impl Source {
    pub(super) fn open(_: bool) -> Result<Self, String> {
        if crate::platform::is_wayland_session() {
            return Err("Desktop input requires X11".into());
        }
        // Explicit Unix transport: never follow a forwarded display or allow
        // the default connection's fallback to a TCP socket.
        let display = std::env::var("DISPLAY").map_err(|_| "No X11 display")?;
        let Some(("" | "unix" | "unix/", number)) = display.split_once(':') else {
            return Err("Desktop input requires a local X11 display".into());
        };
        if !number.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return Err("Invalid X11 display".into());
        }
        let (conn, screen) = x11rb::connect(Some(&format!("unix/:{number}")))
            .map_err(|_| "X11 input unavailable")?;
        let root = conn.setup().roots[screen].root;
        Ok(Self {
            conn,
            root,
            codes: None,
        })
    }

    // Interrupt a pending reply before joining, even if an X client has
    // grabbed the server. This socket belongs only to this recording segment.
    pub(super) fn interrupt_handle(&self) -> Result<UnixStream, String> {
        self.conn
            .stream()
            .as_fd()
            .try_clone_to_owned()
            .map(UnixStream::from)
            .map_err(|e| e.to_string())
    }

    pub(super) fn poll(&mut self, sampler: &mut Sampler) {
        let reply = self
            .conn
            .query_pointer(self.root)
            .ok()
            .and_then(|c| c.reply().ok());
        let Some(p) = reply.filter(|p| p.same_screen) else {
            self.codes = None;
            sampler.update(None, [false; 3], Chords::default);
            return;
        };
        let position = relative(sampler.area, p.root_x.into(), p.root_y.into());
        if position.is_none() {
            self.codes = None;
        }
        let buttons = [Mask::BUTTON1, Mask::BUTTON3, Mask::BUTTON2]
            .map(|b| position.is_some() && p.mask.contains(b));
        sampler.update(position, buttons, || self.shortcuts(p.mask));
    }

    fn shortcuts(&mut self, mask: Mask) -> Chords {
        let ctrl = mask.contains(Mask::CONTROL);
        let alt = mask.contains(Mask::MOD1);
        if ctrl == alt || mask.intersects(Mask::SHIFT | Mask::MOD3 | Mask::MOD4 | Mask::MOD5) {
            self.codes = None;
            return Chords::default();
        }
        if self.codes.is_none() {
            self.codes = Codes::resolve(&self.conn);
        }
        let Some(codes) = &self.codes else {
            return Chords::default();
        };
        // Core X11 has no per-key state request. Only after the pointer and
        // modifier gates, inspect the permitted bits of one transient reply.
        // Check the modifier again in that reply; do not subscribe to events.
        let Some(state) = self.conn.query_keymap().ok().and_then(|c| c.reply().ok()) else {
            return Chords::default();
        };
        let down = |code: Option<Keycode>| {
            code.is_some_and(|k| state.keys[usize::from(k / 8)] & (1 << (k % 8)) != 0)
        };
        if ctrl && codes.ctrl.into_iter().any(down) {
            let [c, v, z, s] = codes.edit.map(down);
            [c, v, z, s, false]
        } else if alt && codes.alt.into_iter().any(down) {
            [false, false, false, false, down(codes.tab)]
        } else {
            Chords::default()
        }
    }
}

// Keycodes are server-specific. Resolve only the unshifted whitelist and
// modifiers from the layout, not hard-coded evdev offsets or typed text.
struct Codes {
    edit: [Option<Keycode>; 4],
    tab: Option<Keycode>,
    ctrl: [Option<Keycode>; 2],
    alt: [Option<Keycode>; 2],
}

impl Codes {
    fn resolve(conn: &RustConnection) -> Option<Self> {
        let first = conn.setup().min_keycode;
        let count = conn
            .setup()
            .max_keycode
            .checked_sub(first)?
            .checked_add(1)?;
        let map = conn.get_keyboard_mapping(first, count).ok()?.reply().ok()?;
        let stride = usize::from(map.keysyms_per_keycode);
        if stride == 0 {
            return None;
        }
        let code = |symbol| {
            let i = map
                .keysyms
                .chunks_exact(stride)
                .position(|row| row[0] == symbol)?;
            first.checked_add(u8::try_from(i).ok()?)
        };
        Some(Self {
            edit: [XK_c, XK_v, XK_z, XK_s].map(code),
            tab: code(XK_Tab),
            ctrl: [XK_Control_L, XK_Control_R].map(code),
            alt: [XK_Alt_L, XK_Alt_R].map(code),
        })
    }
}
