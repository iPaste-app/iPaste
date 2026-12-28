//! Fallback for browsers without a render HWND and XAML taskbars. Never walk
//! the desktop or a document's contents, and never request text or values.
use super::{add_content, split_tray, Kind, Rect, Target};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::HWND,
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    },
    UI::Accessibility::{
        CUIAutomation8, IUIAutomation2, TreeScope_Children, UIA_AutomationIdPropertyId,
        UIA_BoundingRectanglePropertyId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId,
        UIA_CustomControlTypeId, UIA_DocumentControlTypeId, UIA_GroupControlTypeId,
        UIA_IsOffscreenPropertyId, UIA_PaneControlTypeId, UIA_ToolBarControlTypeId,
        UIA_WindowControlTypeId, UIA_CONTROLTYPE_ID,
    },
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

pub(super) fn regions(target: Target) -> Vec<Rect> {
    // All interfaces and cached elements are dropped before leaving this MTA.
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return vec![];
    }
    let _apartment = Apartment;
    scan(target).unwrap_or_default()
}

fn container(role: UIA_CONTROLTYPE_ID, taskbar: bool) -> bool {
    [
        UIA_PaneControlTypeId,
        UIA_GroupControlTypeId,
        UIA_CustomControlTypeId,
        UIA_WindowControlTypeId,
    ]
    .contains(&role)
        || taskbar && role == UIA_ToolBarControlTypeId
}

// XAML may expose only individual notification controls. Use their union if
// no valid tray container appears, ignoring full-bar stretch wrappers.
fn tray_parts(
    bar: Rect,
    region: Rect,
    class: &str,
    id: &str,
    icons: &mut Option<Rect>,
) -> Option<Vec<Rect>> {
    if matches!(class, "SystemTray.SystemTrayFrame" | "TrayNotifyWnd") || id == "SystemTrayFrame" {
        let parts = split_tray(bar, region);
        return (!parts.is_empty()).then_some(parts);
    }
    if class.starts_with("SystemTray.") || matches!(id, "DateTimeButton" | "SystemTrayIcon") {
        let combined = match *icons {
            None => region,
            Some(a) => Rect::from_edges(
                a.x.min(region.x),
                a.y.min(region.y),
                a.right().max(region.right()),
                a.bottom().max(region.bottom()),
            )?,
        };
        if !split_tray(bar, combined).is_empty() {
            *icons = Some(combined);
        }
    }
    None
}

fn scan(target: Target) -> windows::core::Result<Vec<Rect>> {
    let deadline = Instant::now() + Duration::from_millis(350);
    let taskbar = target.kind == Kind::Taskbar;
    let mut areas = Vec::new();
    let mut icons: Option<Rect> = None;
    // SAFETY: the HWND is a validated, session-owned identifier. UIA still
    // returns an error if the window disappears. All COM objects stay local.
    unsafe {
        let api: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        api.SetConnectionTimeout(150)?;
        api.SetTransactionTimeout(150)?;
        let root = api.ElementFromHandle(HWND(target.hwnd as _))?;
        let all = api.CreateTrueCondition()?;
        let cache = api.CreateCacheRequest()?;
        for key in [
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsOffscreenPropertyId,
        ] {
            cache.AddProperty(key)?;
        }
        if taskbar {
            cache.AddProperty(UIA_ClassNamePropertyId)?;
            cache.AddProperty(UIA_AutomationIdPropertyId)?;
        }
        let mut queue = VecDeque::from([(root, 0)]);
        for _ in 0..24 {
            let Some((parent, depth)) = queue.pop_front() else {
                break;
            };
            if Instant::now() >= deadline {
                break;
            }
            let Ok(children) = parent.FindAllBuildCache(TreeScope_Children, &all, &cache) else {
                continue;
            };
            for i in 0..children.Length()?.min(64) {
                let child = children.GetElement(i)?;
                if child.CachedIsOffscreen().is_ok_and(|v| v.as_bool()) {
                    continue;
                }
                let Ok(role) = child.CachedControlType() else {
                    continue;
                };
                let area = child
                    .CachedBoundingRectangle()
                    .ok()
                    .and_then(|r| Rect::from_edges(r.left, r.top, r.right, r.bottom))
                    .and_then(|r| r.intersection(target.clipped));
                if role == UIA_DocumentControlTypeId {
                    if !taskbar {
                        if let Some(r) = area {
                            add_content(&mut areas, target.clipped, r);
                        }
                    }
                    continue; // Never descend into the page, even when the bounds are missing.
                }
                if taskbar {
                    if let Some(r) = area {
                        let class = child.CachedClassName().unwrap_or_default().to_string();
                        let id = child.CachedAutomationId().unwrap_or_default().to_string();
                        if let Some(parts) = tray_parts(target.clipped, r, &class, &id, &mut icons)
                        {
                            return Ok(parts);
                        }
                    }
                } else if area.is_some_and(|r| r.width < 96 || r.height < 64) {
                    continue;
                }
                if depth < 9 && queue.len() < 32 && container(role, taskbar) {
                    queue.push_back((child, depth + 1));
                }
            }
            if !areas.is_empty() {
                break;
            }
        }
    }
    Ok(icons.map_or(areas, |r| split_tray(target.clipped, r)))
}
