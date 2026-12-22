//! Extend either end only when moving content gives a unique vertical alignment. Screen
//! coordinates are not useful here: fixed toolbars need not scroll with the page.
use super::err;
#[cfg(not(windows))]
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder, RgbaImage};
use std::collections::{vec_deque::Drain, VecDeque};

const SAMPLES: usize = 96;
const MAX_HEIGHT: usize = 32_767;
const MAX_PIXELS: usize = 64 * 1024 * 1024;
const HISTORY_BYTES: usize = 64 * 1024 * 1024;
type Row = [u8; SAMPLES];

fn profile(frame: &RgbaImage) -> Vec<Row> {
    sample_rows(frame.width() as usize, frame.as_raw())
}

fn sample_rows(width: usize, pixels: &[u8]) -> Vec<Row> {
    // Stay clear of the scrollbar. Luma samples tolerate small differences in
    // text rasterization and keep the match independent of the capture width.
    let xs: [usize; SAMPLES] = std::array::from_fn(|i| width * (i + 2) / (SAMPLES + 4) * 4);
    pixels
        .chunks_exact(width * 4)
        .map(|line| {
            xs.map(|x| ((line[x] as u16 + 2 * line[x + 1] as u16 + line[x + 2] as u16) / 4) as u8)
        })
        .collect()
}

mod alignment;
mod landmarks;
use alignment::{align, Alignment};

struct Undo {
    head: bool,
    inserted: usize,
    viewport_top: usize,
    replaced: Vec<u8>,
    rows: Vec<Row>,
}

impl Undo {
    fn bytes(&self) -> usize {
        self.replaced.len() + self.rows.len() * SAMPLES
    }
}

#[derive(Default)]
pub(super) struct Scroll {
    width: usize,
    // A deque can grow at the top without moving the whole image per wheel tick.
    pixels: VecDeque<u8>,
    // One signature per output row (at most 3 MiB), independent of the undo
    // budget. An arbitrary old position remains searchable after history eviction.
    page: VecDeque<Row>,
    pub viewport_top: usize,
    rows: Vec<Row>,
    ignored: Vec<Row>,
    history: VecDeque<Undo>,
    history_bytes: usize,
    pub missed: bool,
    pub full: bool,
}

impl Scroll {
    pub fn height(&self) -> usize {
        self.pixels.len() / (self.width.max(1) * 4)
    }
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn push(&mut self, frame: RgbaImage) -> bool {
        let rows = profile(&frame);
        if self.pixels.is_empty() {
            self.width = frame.width() as usize;
            self.pixels = frame.into_raw().into();
            self.page.extend(&rows);
            self.rows = rows;
            return true;
        }
        // Avoid re-scoring an unchanged animation frame or missed jump.
        if rows == self.ignored {
            return false;
        }
        let old_top = self.viewport_top;
        // After a miss even a plausible local step must compete against old
        // page locations before the next write. Never chain untrusted frames.
        let alignment = align(
            self.page.make_contiguous(),
            &self.rows,
            old_top,
            &rows,
            self.missed,
        );
        self.missed = alignment == Alignment::Unknown;
        let (head, added, seam) = match alignment {
            Alignment::Still | Alignment::Unknown => {
                // An unlocated frame must never become the next motion reference.
                self.ignored = rows;
                return false;
            }
            Alignment::Known(top) => {
                // Only move the viewport. Reversing direction, even across many
                // screens, must not edit the output or add an undo step.
                self.viewport_top = top;
                self.rows = rows;
                self.ignored.clear();
                return false;
            }
            Alignment::Extend { head, added, seam } => (head, added, seam),
        };
        self.ignored.clear();
        let next = self.height() + added;
        if next > MAX_HEIGHT || self.width * next > MAX_PIXELS {
            self.full = true;
            return false;
        }
        // The cut replaces only the seam and any sticky bar. Growth is the
        // overhang beyond the page, not the distance since the last frame.
        let pitch = self.width * 4;
        let band = if head { 0..seam } else { seam..rows.len() };
        let Some(remove) = band.len().checked_sub(added) else {
            self.missed = true;
            return false;
        };
        let pixels = &frame.as_raw()[band.start * pitch..band.end * pitch];
        let replaced = self.take_band(head, remove).collect();
        self.add_band(head, pixels, &rows[band]);
        let undo = Undo {
            head,
            inserted: pixels.len() / pitch,
            viewport_top: old_top,
            replaced,
            rows: std::mem::replace(&mut self.rows, rows),
        };
        self.viewport_top = if head { 0 } else { next - self.rows.len() };
        self.history_bytes += undo.bytes();
        self.history.push_back(undo);
        while self.history_bytes > HISTORY_BYTES && self.history.len() > 1 {
            self.history_bytes -= self.history.pop_front().unwrap().bytes();
        }
        true
    }

    // Save only the overwritten seam on extension. Undo discards the inserted
    // strip in place, without allocating a potentially multi-megabyte copy.
    fn take_band(&mut self, head: bool, count: usize) -> Drain<'_, u8> {
        let start = if head { 0 } else { self.page.len() - count };
        let pitch = self.width * 4;
        drop(self.page.drain(start..start + count));
        self.pixels.drain(start * pitch..(start + count) * pitch)
    }

    fn add_band(&mut self, head: bool, pixels: &[u8], rows: &[Row]) {
        self.pixels.extend(pixels);
        self.page.extend(rows);
        if head {
            self.pixels.rotate_right(pixels.len());
            self.page.rotate_right(rows.len());
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(step) = self.history.pop_back() else {
            return false;
        };
        self.history_bytes -= step.bytes();
        drop(self.take_band(step.head, step.inserted));
        let restored = sample_rows(self.width, &step.replaced);
        self.add_band(step.head, &step.replaced, &restored);
        self.viewport_top = step.viewport_top;
        self.rows = step.rows;
        self.ignored.clear();
        self.full = false;
        self.missed = false;
        true
    }

    #[cfg(windows)]
    pub fn thumbnail(&self, width: u32, height: u32) -> Vec<u8> {
        // Produce premultiplied BGRA directly from the deque. Four taps per
        // output pixel keep narrow text legible without resizing the entire PNG.
        let (w, h) = (width as usize, height as usize);
        let mut out = Vec::with_capacity(w * h * 4);
        let xs: Vec<_> = (0..w)
            .map(|x| [1, 3].map(|k| (4 * x + k) * self.width / (4 * w) * 4))
            .collect();
        for y in 0..h {
            let [a, b] = [1, 3].map(|k| (4 * y + k) * self.height() / (4 * h) * self.width * 4);
            for &[left, right] in &xs {
                for c in [2, 1, 0] {
                    let top = u16::from(self.pixels[a + left + c])
                        + u16::from(self.pixels[a + right + c]);
                    let bottom = u16::from(self.pixels[b + left + c])
                        + u16::from(self.pixels[b + right + c]);
                    out.push(((top + bottom + 2) / 4) as u8);
                }
                out.push(255);
            }
        }
        out
    }

    #[cfg(not(windows))]
    pub fn preview(&self) -> Result<String, String> {
        use image::codecs::jpeg::JpegEncoder;
        // Bound preview work independently of the stitched length. The viewer
        // uses the true aspect ratio, not this transport bitmap's dimensions.
        let height = self.height();
        let w = self.width.min(384);
        let h = (height * w / self.width).clamp(1, 1280);
        let small = RgbaImage::from_fn(w as u32, h as u32, |x, y| {
            let i = (y as usize * height / h * self.width + x as usize * self.width / w) * 4;
            image::Rgba(std::array::from_fn(|n| self.pixels[i + n]))
        });
        let mut bytes = Vec::new();
        JpegEncoder::new(&mut bytes)
            .encode_image(&small)
            .map_err(err)?;
        Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)))
    }

    pub fn png(&mut self) -> Result<Vec<u8>, String> {
        if self.pixels.is_empty() {
            return Err("empty".into());
        }
        let mut bytes = Vec::new();
        let height = self.height() as u32;
        PngEncoder::new(&mut bytes)
            .write_image(
                self.pixels.make_contiguous(),
                self.width as u32,
                height,
                ExtendedColorType::Rgba8,
            )
            .map_err(err)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn page(start: u32) -> RgbaImage {
        RgbaImage::from_fn(142, 220, |x, y| {
            let v = if y < 30 {
                35
            } else if y >= 197 {
                234
            } else {
                let row = y + start;
                ((x * 193 + row * 71 + row * x + row / 113 * 31) % 251) as u8
            };
            Rgba([v, v, v, 255])
        })
    }

    #[test]
    fn stitches_through_fixed_bars_and_restores_the_exact_previous_seam() {
        let mut s = Scroll::default();
        assert!(s.push(page(0)));
        assert!(s.push(page(47)));
        assert!(!s.push(page(47)));
        let previous = s.pixels.clone();
        assert!(s.push(page(151)));
        assert_eq!(s.height(), 371);
        let result = image::load_from_memory(&s.png().unwrap())
            .unwrap()
            .into_rgba8();
        let mut expected = page(0).into_raw();
        expected.truncate(197 * 142 * 4);
        expected.extend_from_slice(&page(151).as_raw()[46 * 142 * 4..]);
        assert_eq!(result.into_raw(), expected);
        assert!(s.undo());
        assert_eq!(s.pixels, previous);
        assert!(s.undo());
        assert_eq!(s.pixels, page(0).into_raw());
        assert!(!s.undo());
    }

    #[test]
    fn sparse_text_matches_beside_a_stationary_sidebar() {
        let viewport = |start: u32| {
            RgbaImage::from_fn(800, 560, |x, y| {
                let row = if x < 260 { y } else { y + start };
                let ink = (row % 28) < 13 && (x * 29 + row * 167 + x * row) % 83 < 24;
                let v = if ink { 24 } else { 250 };
                Rgba([v, v, v, 255])
            })
        };
        let mut s = Scroll::default();
        assert!(s.push(viewport(0)));
        assert!(s.push(viewport(123)));
        assert!(s.push(viewport(126)));
        assert_eq!(s.height(), 686);
        assert!(!s.push(viewport(126)));
    }

    #[test]
    fn walks_back_through_the_preview_and_grows_at_either_edge_without_duplicates() {
        let mut s = Scroll::default();
        assert!(s.push(page(96)));
        assert!(s.push(page(151)));
        let previous = s.pixels.clone();
        assert!(!s.push(page(123)));
        assert!(!s.missed);
        assert_eq!(s.viewport_top, 27);
        assert!(s.push(page(62)));
        assert_eq!((s.height(), s.viewport_top), (309, 0));
        assert!(s.push(page(0)));
        assert_eq!((s.height(), s.viewport_top), (371, 0));
        assert!(!s.push(page(70)));
        assert!(!s.push(page(148)));
        assert_eq!(s.viewport_top, 148);
        let mut expected = page(0).into_raw();
        expected.truncate(197 * 142 * 4);
        expected.extend_from_slice(&page(151).as_raw()[46 * 142 * 4..]);
        assert_eq!(
            image::load_from_memory(&s.png().unwrap())
                .unwrap()
                .into_rgba8()
                .into_raw(),
            expected
        );
        assert!(s.push(page(184)));
        assert_eq!((s.height(), s.viewport_top), (404, 184));
        assert!(s.undo());
        assert_eq!(s.pixels, expected);
        assert!(s.undo());
        assert!(s.undo());
        assert_eq!(s.pixels, previous);
        assert_eq!(s.viewport_top, 27);
        assert!(s.undo());
        assert_eq!(s.pixels, page(96).into_raw());
    }

    #[test]
    fn a_missed_frame_can_be_retried_after_recovering_the_overlap() {
        let mut s = Scroll::default();
        s.push(page(0));
        assert!(!s.push(page(180)));
        assert!(!s.push(page(180)));
        assert!(s.missed && !s.can_undo());
        assert!(s.push(page(90)));
        assert!(!s.missed);
        assert!(s.push(page(180)));
        assert_eq!((s.viewport_top, s.height()), (180, 400));
        assert!(s.undo());
        assert!(s.undo());
        assert_eq!(s.history_bytes, 0);
        assert_eq!(s.pixels, page(0).into_raw());
    }

    #[test]
    fn moving_widget_does_not_extend_a_still_page_or_veto_a_real_scroll() {
        let view = |start: u32, phase: u32| {
            RgbaImage::from_fn(620, 420, |x, y| {
                let row = y + start;
                let ink = if x > 332 && (60..340).contains(&y) {
                    (x * 17 + y * 31 + phase * 11) % 73 < 9
                } else {
                    row % 29 < 13 && (x * 11 + row * 7 + row * x) % 83 < 27
                };
                let v = if ink { 36 } else { 248 };
                Rgba([v, v, v, 255])
            })
        };
        let mut s = Scroll::default();
        assert!(s.push(view(0, 0)));
        assert!(!s.push(view(0, 1)));
        assert!(!s.missed && !s.can_undo());
        assert!(s.push(view(165, 2)));
        assert!(s.push(view(341, 3)));
        assert_eq!(s.height(), 761);
        assert!(!s.push(view(165, 4)));
        assert_eq!((s.viewport_top, s.height()), (165, 761));
        assert!(!s.missed);
    }

    #[cfg(windows)]
    #[test]
    fn native_thumbnail_preserves_channel_order_and_both_ends() {
        let mut s = Scroll::default();
        let mut frame = page(0);
        for y in 0..30 {
            for x in 0..142 {
                frame.put_pixel(x, y, Rgba([23, 42, 119, 255]));
            }
        }
        s.push(frame);
        assert!(s.push(page(56)));
        let pixels = s.thumbnail(70, 130);
        assert_eq!(pixels.len(), 70 * 130 * 4);
        assert_eq!(pixels[..4], [119, 42, 23, 255]);
        assert_eq!(pixels[pixels.len() - 4..], [234, 234, 234, 255]);
    }

    #[test]
    fn repeated_wheel_bursts_track_both_ends_without_duplicating_rows() {
        let mut scroll = Scroll::default();
        let mut lo = 620;
        let mut hi = lo;
        scroll.push(page(lo));
        for top in [
            635, 677, 681, 744, 810, 931, 1015, 1080, 1164, 1288, 1203, 1175, 941, 804, 677, 639,
            580, 506, 421, 349, 264, 131, 29, 141, 529, 776, 1288, 1370, 1199, 360, 29, 0,
        ] {
            let changed = top < lo || top > hi;
            lo = lo.min(top);
            hi = hi.max(top);
            assert_eq!(scroll.push(page(top)), changed, "at {top}");
            assert!(!scroll.missed, "at {top}");
            assert_eq!(scroll.viewport_top, (top - lo) as usize);
            assert_eq!(scroll.height(), (hi - lo) as usize + 220);
            assert!(!scroll.push(page(top)));
        }
        let mut expected = page(lo).into_raw();
        expected.truncate(197 * 142 * 4);
        for offset in (0..hi - lo).step_by(100) {
            let count = (hi - lo - offset).min(100) as usize;
            let image = page(lo + offset + 167);
            expected.extend_from_slice(&image.as_raw()[30 * 142 * 4..(30 + count) * 142 * 4]);
        }
        expected.extend_from_slice(&page(hi).as_raw()[197 * 142 * 4..]);
        assert_eq!(scroll.pixels, expected);
    }

    #[test]
    fn rejects_fast_jumps_and_repeating_stripes() {
        let mut s = Scroll::default();
        s.push(page(30));
        assert!(!s.push(page(207)));
        assert!(s.missed);
        assert_eq!(s.height(), 220);
        let stripes =
            |start| RgbaImage::from_fn(128, 300, |_, y| Rgba([(((y + start) % 14) * 16) as u8; 4]));
        let first = profile(&stripes(0));
        assert_eq!(
            align(&first, &first, 0, &profile(&stripes(7)), false),
            Alignment::Unknown
        );
    }
}
