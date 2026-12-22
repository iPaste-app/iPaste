use super::{Rect, XResult};
use image::{Rgba, RgbaImage};
use x11rb::protocol::{
    xfixes::GetCursorImageReply,
    xproto::{Format, ImageOrder, VisualClass, Visualtype},
};

pub(super) fn decode(
    area: Rect,
    part: Rect,
    mut data: Vec<u8>,
    format: &Format,
    visual: &Visualtype,
    order: ImageOrder,
) -> XResult<RgbaImage> {
    let masks = [visual.red_mask, visual.green_mask, visual.blue_mask];
    if visual.class != VisualClass::TRUE_COLOR
        || masks.contains(&0)
        || !matches!(format.bits_per_pixel, 16 | 24 | 32)
        || !matches!(format.scanline_pad, 8 | 16 | 32)
    {
        return Err("Unsupported X11 visual; expected 16/24/32-bit TrueColor pixels".into());
    }
    let bytes = usize::from(format.bits_per_pixel / 8);
    let pad = usize::from(format.scanline_pad / 8);
    let row = part.width as usize * bytes;
    let stride = row.next_multiple_of(pad);
    if data.len() < stride * part.height as usize {
        return Err("Incomplete X11 image".into());
    }
    let little = order == ImageOrder::LSB_FIRST;
    if part == area && bytes == 4 && little && masks == [0xff0000, 0xff00, 0xff] {
        // Common ZPixmap format: own the reply buffer instead of copying it again.
        for pixel in data.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        return RgbaImage::from_raw(area.width, area.height, data)
            .ok_or_else(|| "Invalid X11 image".into());
    }

    let mut frame = RgbaImage::from_pixel(area.width, area.height, Rgba([0, 0, 0, 255]));
    let x = (part.x - area.x) as usize;
    let y = (part.y - area.y) as usize;
    for (dy, src) in data
        .chunks_exact(stride)
        .take(part.height as usize)
        .enumerate()
    {
        let offset = ((dy + y) * area.width as usize + x) * 4;
        let dst = &mut frame.as_mut()[offset..];
        for (raw, dst) in src[..row].chunks_exact(bytes).zip(dst.chunks_exact_mut(4)) {
            let mut word = [0; 4];
            let value = if little {
                word[..bytes].copy_from_slice(raw);
                u32::from_le_bytes(word)
            } else {
                word[4 - bytes..].copy_from_slice(raw);
                u32::from_be_bytes(word)
            };
            for (out, mask) in dst.iter_mut().zip(masks) {
                let channel = u64::from(value & mask);
                *out = ((channel * 255 + u64::from(mask) / 2) / u64::from(mask)) as u8;
            }
        }
    }
    Ok(frame)
}

pub(super) fn draw_cursor(frame: &mut RgbaImage, area: Rect, cursor: &GetCursorImageReply) {
    let bounds = Rect {
        x: i32::from(cursor.x) - i32::from(cursor.xhot),
        y: i32::from(cursor.y) - i32::from(cursor.yhot),
        width: cursor.width.into(),
        height: cursor.height.into(),
    };
    let Some(part) = area.intersection(bounds) else {
        return;
    };
    for y in part.y..part.bottom() {
        for x in part.x..part.right() {
            let index = (y - bounds.y) as usize * bounds.width as usize + (x - bounds.x) as usize;
            let Some(pixel) = cursor.cursor_image.get(index) else {
                return;
            };
            // XFixes supplies premultiplied ARGB, including partially transparent edges.
            let [alpha, r, g, b] = pixel.to_be_bytes();
            let dst = frame.get_pixel_mut((x - area.x) as u32, (y - area.y) as u32);
            for (out, source) in dst.0.iter_mut().zip([r, g, b]) {
                let background = (u16::from(*out) * u16::from(255 - alpha) + 127) / 255;
                *out = source.saturating_add(background as u8);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_endian_rgb565_respects_padding_and_crop_offset() {
        let area = Rect {
            x: -1,
            y: 0,
            width: 2,
            height: 2,
        };
        let part = Rect {
            x: 0,
            width: 1,
            ..area
        };
        let format = Format {
            depth: 16,
            bits_per_pixel: 16,
            scanline_pad: 32,
        };
        let visual = Visualtype {
            class: VisualClass::TRUE_COLOR,
            red_mask: 0xf800,
            green_mask: 0x07e0,
            blue_mask: 0x1f,
            ..Default::default()
        };
        let data = vec![0xf8, 0, 1, 1, 0x07, 0xe0, 2, 2];
        let image = decode(area, part, data, &format, &visual, ImageOrder::MSB_FIRST).unwrap();
        assert_eq!(image[(0, 0)].0, [0, 0, 0, 255]);
        assert_eq!(image[(1, 0)].0, [255, 0, 0, 255]);
        assert_eq!(image[(1, 1)].0, [0, 255, 0, 255]);
    }

    #[test]
    fn partially_visible_cursor_blends_premultiplied_pixels_once() {
        let area = Rect {
            x: 10,
            y: 20,
            width: 2,
            height: 1,
        };
        let cursor = GetCursorImageReply {
            x: 10,
            y: 20,
            xhot: 1,
            width: 2,
            height: 1,
            cursor_image: vec![0xffffffff, 0x80800000],
            ..Default::default()
        };
        let mut image = RgbaImage::from_pixel(2, 1, Rgba([0, 0, 255, 255]));
        draw_cursor(&mut image, area, &cursor);
        assert_eq!(image[(0, 0)].0, [128, 0, 127, 255]);
        assert_eq!(image[(1, 0)].0, [0, 0, 255, 255]);
    }
}
