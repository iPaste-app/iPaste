use super::{apply_to_all, PinAction};
use crate::app_locale::pin_tray_text;
use tauri::{
    menu::{MenuItem, PredefinedMenuItem, Submenu},
    AppHandle, Wry,
};

const ACTIONS: [(&str, PinAction); 4] = [
    ("capture-pins-hide", PinAction::HideAll),
    ("capture-pins-show", PinAction::ShowAll),
    ("capture-pins-interactive", PinAction::RestoreMouse),
    ("capture-pins-close", PinAction::CloseAll),
];

pub(crate) struct PinTray {
    pub(crate) menu: Submenu<Wry>,
    items: Vec<MenuItem<Wry>>,
}

impl PinTray {
    pub(crate) fn new(app: &AppHandle, language: &str) -> tauri::Result<Self> {
        let (title, labels) = pin_tray_text(language);
        let menu = Submenu::new(app, title, false)?;
        let mut items = Vec::new();
        for ((id, action), label) in ACTIONS.into_iter().zip(labels) {
            if matches!(action, PinAction::CloseAll) {
                menu.append(&PredefinedMenuItem::separator(app)?)?;
            }
            let item = MenuItem::with_id(app, id, label, true, None::<&str>)?;
            menu.append(&item)?;
            items.push(item);
        }
        Ok(Self { menu, items })
    }

    pub(crate) fn set_enabled(&self, enabled: bool) {
        let _ = self.menu.set_enabled(enabled);
    }

    pub(crate) fn apply_language(&self, language: &str) {
        let (title, labels) = pin_tray_text(language);
        let _ = self.menu.set_text(title);
        for (item, label) in self.items.iter().zip(labels) {
            let _ = item.set_text(label);
        }
    }

    pub(crate) fn on_menu_event(app: &AppHandle, id: &str) {
        if let Some((_, action)) = ACTIONS.iter().find(|(key, _)| *key == id) {
            if let Err(error) = apply_to_all(app, *action) {
                eprintln!("{id}: {error}");
            }
        }
    }
}
