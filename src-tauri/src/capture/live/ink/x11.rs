//! GTK sizes windows in whole logical pixels. Map an undecorated X11 popup, then
//! trim it to the exact root-pixel rectangle on a worker (including odd edges).
use crate::capture::{desktop::Rect, err};
use gtk::{gdk, prelude::*};
use tauri::WebviewWindow;
use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt, MapState, StackMode, Window};

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_x11_window_get_xid(window: *mut gdk::ffi::GdkWindow) -> std::ffi::c_ulong;
}

fn xid(window: &gdk::Window) -> Result<Window, String> {
    if window.type_().name() != "GdkX11Window" || window.is_destroyed() {
        return Err("Ink requires X11".into());
    }
    // SAFETY: this is a live X11 GdkWindow, borrowed on GTK's main thread.
    let id = unsafe { gdk_x11_window_get_xid(window.as_ptr()) };
    Window::try_from(id).map_err(err)
}

pub(super) struct Placement {
    ink: Window,
    bar: Window,
    area: Rect,
}

pub(super) fn show(
    ink: &WebviewWindow,
    bar: &WebviewWindow,
    area: Rect,
) -> Result<Placement, String> {
    let ink = ink.gtk_window().map_err(err)?;
    let controls = bar.gtk_window().map_err(err)?.window().ok_or("inactive")?;
    if !controls.is_viewable() || !controls.screen().is_composited() {
        return Err("Ink requires a visible toolbar and an X11 compositor".into());
    }
    let scale = ink.scale_factor().max(1);
    ink.set_accept_focus(false);
    ink.set_focus_on_map(false);
    ink.move_(area.x.div_euclid(scale), area.y.div_euclid(scale));
    ink.resize(
        area.width.div_ceil(scale as u32) as i32,
        area.height.div_ceil(scale as u32) as i32,
    );
    ink.realize();
    let surface = ink.window().ok_or("display")?;
    if surface.screen().rgba_visual().as_ref() != Some(&surface.visual()) {
        return Err("No transparent X11 visual".into());
    }
    let placement = Placement {
        ink: xid(&surface)?,
        bar: xid(&controls)?,
        area,
    };
    // Bypass WM placement, tiling, work-area clamping and focus-on-map.
    surface.set_override_redirect(true);
    ink.show_all();
    controls.raise();
    surface.display().flush();
    Ok(placement)
}

impl Placement {
    pub(super) fn align(self) -> Result<(), Box<dyn std::error::Error>> {
        let Self { ink, bar, area } = self;
        let (conn, _) = x11rb::connect(None)?;
        let visible = conn.get_window_attributes(bar)?;
        let attrs = conn.get_window_attributes(ink)?.reply()?;
        if !attrs.override_redirect
            || attrs.map_state != MapState::VIEWABLE
            || visible.reply()?.map_state != MapState::VIEWABLE
        {
            return Err("display".into());
        }
        // A reparenting WM puts the bar inside a frame. Only the frame is a
        // sibling of our popup; stacking against the client would be BadMatch.
        let mut frame = bar;
        loop {
            let tree = conn.query_tree(frame)?.reply()?;
            if tree.parent == tree.root {
                break;
            }
            frame = tree.parent;
        }
        let bounds = ConfigureWindowAux::new()
            .x(area.x)
            .y(area.y)
            .width(area.width)
            .height(area.height)
            .sibling(frame)
            .stack_mode(StackMode::BELOW);
        conn.configure_window(ink, &bounds)?.check()?;
        let actual = conn.get_geometry(ink)?.reply()?;
        if i32::from(actual.x) != area.x
            || i32::from(actual.y) != area.y
            || u32::from(actual.width) != area.width
            || u32::from(actual.height) != area.height
        {
            return Err("display".into());
        }
        Ok(())
    }
}
