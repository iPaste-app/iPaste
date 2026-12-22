use super::{relative, Chords, Click, Rect, Sampler, INTERVAL};
use std::{
    cell::OnceCell,
    ptr::{null, null_mut},
    sync::mpsc::SyncSender,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, POINT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, VIRTUAL_KEY, VK_C, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MBUTTON,
            VK_MENU, VK_RBUTTON, VK_RWIN, VK_S, VK_SHIFT, VK_TAB, VK_V, VK_Z,
        },
        WindowsAndMessaging::{
            CallNextHookEx, GetPhysicalCursorPos, GetSystemMetrics, MsgWaitForMultipleObjectsEx,
            PeekMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, HHOOK, MSG,
            MSLLHOOKSTRUCT, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, SM_SWAPBUTTON,
            WH_MOUSE_LL, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN,
        },
    },
};

// WH_MOUSE_LL runs on the installing thread. Keep its work independent of
// the frame consumer: no blocking send, shared-state lock or keyboard access.
thread_local! {
    static SINK: OnceCell<(Rect, SyncSender<Click>)> = const { OnceCell::new() };
}

unsafe extern "system" fn mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && data != 0 {
        let button = match message as u32 {
            WM_LBUTTONDOWN => Some(0),
            WM_RBUTTONDOWN => Some(1),
            WM_MBUTTONDOWN => Some(2),
            _ => None,
        };
        if let Some(button) = button {
            // Valid only during this callback; pt is per-monitor aware.
            let pt = unsafe { (*(data as *const MSLLHOOKSTRUCT)).pt };
            let _ = SINK.try_with(|sink| {
                if let Some((area, send)) = sink.get() {
                    if let Some((x, y)) = relative(*area, pt.x, pt.y) {
                        let _ = send.try_send((x, y, button));
                    }
                }
            });
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

pub(super) struct Source(HHOOK);

impl Source {
    pub(super) fn install(area: Rect, send: SyncSender<Click>) -> Self {
        // RegisterRawInputDevices would replace Tao's process-wide mouse target.
        SINK.with(|sink| {
            let _ = sink.set((area, send));
        });
        let module = unsafe { GetModuleHandleW(null()) };
        Self(unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0) })
    }

    pub(super) fn poll(&mut self, sampler: &mut Sampler) {
        let mut pt = POINT::default();
        let position = (unsafe { GetPhysicalCursorPos(&mut pt) } != 0)
            .then(|| relative(sampler.area, pt.x, pt.y))
            .flatten();
        // Never merge two button sources: fall back to edges only if the
        // desktop refused the mouse hook. These states are physical buttons.
        let mut buttons = [false; 3];
        if self.0.is_null() && position.is_some() {
            buttons = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(down);
            if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 {
                buttons.swap(0, 1);
            }
        }
        sampler.update(position, buttons, shortcuts);
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { UnhookWindowsHookEx(self.0) };
        }
    }
}

// PeekMessage dispatches sent hook notifications on this windowless worker.
// Pump promptly even at high mouse report rates, but keep key probes periodic.
pub(super) fn pump() {
    let deadline = Instant::now() + INTERVAL;
    let mut msg = MSG::default();
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let ms = left.as_millis().max(1) as u32;
        unsafe {
            MsgWaitForMultipleObjectsEx(0, null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE);
        }
    }
}

fn down(key: VIRTUAL_KEY) -> bool {
    // Only the current down bit, never the unreliable historical press bit.
    unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
}

fn shortcuts() -> Chords {
    let ctrl = down(VK_CONTROL);
    let alt = down(VK_MENU);
    if ctrl == alt || down(VK_SHIFT) || down(VK_LWIN) || down(VK_RWIN) {
        return Chords::default();
    }
    if ctrl {
        [down(VK_C), down(VK_V), down(VK_Z), down(VK_S), false]
    } else {
        [false, false, false, false, down(VK_TAB)]
    }
}
