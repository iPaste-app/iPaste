use super::{
    access,
    capture::{
        captured_item_from_encoded_image, captured_item_from_file_list, captured_item_from_image,
        captured_text,
    },
    png,
};
#[cfg(target_os = "linux")]
use crate::linux;
use crate::models::CapturedClipboardItem;
use arboard::{Clipboard, Error as ClipboardError};

pub(crate) enum ClipboardRead {
    Empty,
    Occupied,
    Item(CapturedClipboardItem),
}

pub(crate) fn read_clipboard_item() -> Result<ClipboardRead, String> {
    let mut clipboard = Clipboard::new().map_err(|error| error.to_string())?;

    if let Some(read) = read_clipboard_file_list(&mut clipboard)? {
        return Ok(read);
    }

    if let Some(bytes) = png::read_png()? {
        // Fall back to the platform decoder if the PNG metadata cannot be read.
        if let Ok(item) = captured_item_from_encoded_image(bytes) {
            return Ok(ClipboardRead::Item(item));
        }
    }

    let image = {
        let _access = access::lock();
        clipboard.get_image()
    };
    match image {
        Ok(image) => return captured_item_from_image(image).map(ClipboardRead::Item),
        Err(ClipboardError::ContentNotAvailable) => {}
        #[cfg(target_os = "linux")]
        Err(ref error) if linux::unoffered_format(error) => {}
        Err(ClipboardError::ClipboardOccupied) => return Ok(ClipboardRead::Occupied),
        Err(error) => return Err(error.to_string()),
    }

    let text = {
        let _access = access::lock();
        clipboard.get_text()
    };
    match text {
        Ok(text) => {
            return Ok(captured_text(None, &text)
                .map(ClipboardRead::Item)
                .unwrap_or(ClipboardRead::Empty));
        }
        Err(ClipboardError::ContentNotAvailable) => {}
        #[cfg(target_os = "linux")]
        Err(ref error) if linux::unoffered_format(error) => {}
        Err(ClipboardError::ClipboardOccupied) => return Ok(ClipboardRead::Occupied),
        Err(error) => return Err(error.to_string()),
    }

    Ok(ClipboardRead::Empty)
}

fn read_clipboard_file_list(clipboard: &mut Clipboard) -> Result<Option<ClipboardRead>, String> {
    let paths = {
        let _access = access::lock();
        clipboard.get().file_list()
    };
    match paths {
        Ok(paths) => Ok(Some(
            captured_item_from_file_list(&paths)?
                .map(ClipboardRead::Item)
                .unwrap_or(ClipboardRead::Empty),
        )),
        Err(ClipboardError::ContentNotAvailable) => Ok(None),
        #[cfg(target_os = "linux")]
        Err(ref error) if linux::unoffered_format(error) => Ok(None),
        Err(ClipboardError::ClipboardOccupied) => Ok(Some(ClipboardRead::Occupied)),
        Err(error) => Err(error.to_string()),
    }
}
