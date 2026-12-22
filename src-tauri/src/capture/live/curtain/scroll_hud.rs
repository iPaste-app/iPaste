//! The scroll indicator is two independent click-through surfaces, never a web
//! view spanning the capture hole. Placement uses signed physical desktop pixels.
use super::super::{Scroll, ScrollHints, Status};
use super::{
    bar::{bottom, contains, intersects, right},
    native::{Layer, Windows},
    Rect,
};

#[derive(Clone, Copy, Debug)]
struct Slot {
    bounds: Rect,
    left: bool,
}

impl Slot {
    fn fit(self, width: u32, height: u32) -> Rect {
        let r = self.bounds;
        let factor = (r.width as f64 / width as f64)
            .min(r.height as f64 / height as f64)
            .min(1.0);
        let w = (width as f64 * factor).round().max(1.0) as u32;
        let h = (height as f64 * factor).round().max(1.0) as u32;
        Rect {
            x: if self.left { right(r) - w as i32 } else { r.x },
            y: bottom(r) - h as i32,
            width: w,
            height: h,
        }
    }
}

#[derive(Default)]
pub(super) struct Layout {
    preview: Option<Slot>,
    hint: Option<Rect>,
}

impl Layout {
    pub(super) fn new(area: Rect, bar: Rect, screens: &[Rect], scales: &[f64]) -> Self {
        let mut layout = Self::default();
        // A nearby edge on the current screen takes priority over a wider gap
        // on another monitor. Never bridge the gap between physical displays.
        for (&screen, &scale) in screens
            .iter()
            .zip(scales)
            .filter(|(s, _)| intersects(area, **s))
        {
            let px = |v: f64| (v * scale).round() as i32;
            let gap = px(10.0);
            let safe =
                |r: &Rect| contains(screen, *r) && !intersects(area, *r) && !intersects(bar, *r);
            let hint_w = px(230.0).min(screen.width as i32);
            let hint_h = px(24.0);
            let start = area.x.clamp(screen.x, right(screen) - hint_w);
            if layout.hint.is_none() {
                layout.hint = [area.y - px(7.0) - hint_h, bottom(area) + gap]
                    .into_iter()
                    .map(|y| Rect {
                        x: start,
                        y,
                        width: hint_w as u32,
                        height: hint_h as u32,
                    })
                    .find(safe);
            }
            if layout.preview.is_some() {
                continue;
            }
            let target = (area.width as i32 / 5).clamp(px(96.0), px(248.0));
            let base = bottom(area).min(bottom(screen) - gap);
            let free = |r: &Rect| safe(r) && layout.hint.is_none_or(|h| !intersects(h, *r));
            for left in [false, true] {
                let edge = if left {
                    area.x - gap
                } else {
                    right(area) + gap
                };
                let room = if left {
                    edge - screen.x
                } else {
                    right(screen) - edge
                } - gap;
                let width = target.min(room);
                if width < px(60.0) {
                    continue;
                }
                let x = if left { edge - width } else { edge };
                let mut top = screen.y + gap;
                let mut end = base;
                for avoid in [Some(bar), layout.hint].into_iter().flatten() {
                    if x < right(avoid)
                        && x + width > avoid.x
                        && end > avoid.y
                        && top < bottom(avoid)
                    {
                        if avoid.y - top >= end - bottom(avoid) {
                            end = avoid.y - gap;
                        } else {
                            top = bottom(avoid) + gap;
                        }
                    }
                }
                if end - top < px(60.0) {
                    continue;
                }
                let bounds = Rect {
                    x,
                    y: top,
                    width: width as u32,
                    height: (end - top) as u32,
                };
                if free(&bounds)
                    && layout
                        .preview
                        .is_none_or(|slot| slot.bounds.width < bounds.width)
                {
                    layout.preview = Some(Slot { bounds, left });
                }
            }
            // A wide selection can leave no side margin at all. Fit a smaller
            // overview above/below, rather than covering any selected pixels.
            if layout.preview.is_none() {
                for (top, end) in [
                    (screen.y + gap, area.y - gap),
                    (bottom(area) + gap, bottom(screen) - gap),
                ] {
                    if end - top < px(72.0) {
                        continue;
                    }
                    for x in [right(screen) - target - gap, screen.x + gap] {
                        let bounds = Rect {
                            x,
                            y: top,
                            width: target as u32,
                            height: (end - top) as u32,
                        };
                        if free(&bounds) {
                            layout.preview = Some(Slot {
                                bounds,
                                left: false,
                            });
                            break;
                        }
                    }
                    if layout.preview.is_some() {
                        break;
                    }
                }
            }
        }
        layout
    }
}

pub(super) struct Hud {
    preview: Option<(Layer, Slot)>,
    hint: Option<(Layer, Rect)>,
    last_hint: String,
    thumbnail: Vec<u8>,
    viewport: Option<(usize, usize)>,
}

impl Hud {
    pub(super) fn new(windows: &mut Windows, bar: usize, layout: Layout) -> Result<Self, String> {
        Ok(Self {
            preview: layout
                .preview
                .map(|slot| windows.layer(bar).map(|id| (id, slot)))
                .transpose()?,
            hint: layout
                .hint
                .map(|rect| windows.layer(bar).map(|id| (id, rect)))
                .transpose()?,
            last_hint: String::new(),
            thumbnail: Vec::new(),
            viewport: None,
        })
    }

    pub(super) fn update(
        &mut self,
        scroll: &Scroll,
        area: Rect,
        status: &Status,
        hints: &ScrollHints,
        changed: bool,
    ) -> Option<Paint> {
        let text = if status.limited {
            &hints.limit
        } else if status.paused {
            &hints.paused
        } else if status.missed {
            &hints.missed
        } else {
            &hints.scroll
        };
        let hint = self
            .hint
            .filter(|_| text != &self.last_hint)
            .map(|(layer, rect)| {
                self.last_hint.clone_from(text);
                (layer, rect, text.clone())
            });
        let image = self.preview.and_then(|(layer, slot)| {
            if status.height == 0 {
                return None;
            }
            let rect = slot.fit(area.width, status.height as u32);
            let viewport = (status.height > area.height as usize && !status.missed).then(|| {
                let h = rect.height as usize;
                let top = status.viewport_top * h / status.height;
                let end =
                    ((status.viewport_top + area.height as usize) * h).div_ceil(status.height);
                (top, end.min(h))
            });
            // Returning to a captured region changes only the translucent thumb.
            // Reuse the clean miniature; the marker never touches export pixels.
            if changed || self.thumbnail.is_empty() {
                self.thumbnail = scroll.thumbnail(rect.width, rect.height);
            } else if self.viewport == viewport {
                return None;
            }
            self.viewport = viewport;
            let mut pixels = self.thumbnail.clone();
            if let Some((top, end)) = viewport {
                mark_viewport(&mut pixels, rect.width as usize, top, end);
            }
            Some((layer, rect, pixels))
        });
        (hint.is_some() || image.is_some()).then_some(Paint { hint, image })
    }
}

// Composite a borderless, neutral minimap thumb onto a copy of the opaque
// BGRA preview. The same 3/8 gray wash works on both light and dark pages.
fn mark_viewport(pixels: &mut [u8], width: usize, top: usize, end: usize) {
    for pixel in pixels[top * width * 4..end * width * 4].chunks_exact_mut(4) {
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * 5 + 128 * 3 + 4) / 8) as u8;
        }
    }
}

pub(super) struct Paint {
    image: Option<(Layer, Rect, Vec<u8>)>,
    hint: Option<(Layer, Rect, String)>,
}

impl Paint {
    pub(super) fn show(self) -> Result<(), String> {
        if let Some((layer, rect, text)) = self.hint {
            layer.text(rect, &text)?;
        }
        if let Some((layer, rect, pixels)) = self.image {
            layer.image(rect, &pixels)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimap_wash_preserves_detail_and_has_no_outline() {
        let mut pixels = [0, 0, 0, 255, 255, 255, 255, 255].repeat(4);
        let clean = pixels.clone();
        mark_viewport(&mut pixels, 2, 1, 3);
        assert_eq!(&pixels[..8], &clean[..8]);
        assert_eq!(&pixels[24..], &clean[24..]);
        assert_eq!(&pixels[8..16], &[48, 48, 48, 255, 207, 207, 207, 255]);
        assert_eq!(&pixels[8..16], &pixels[16..24]);
    }

    #[test]
    fn bottom_anchored_preview_grows_up_and_then_shrinks_proportionally() {
        let screen = Rect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
        };
        let area = Rect {
            x: 692,
            y: 420,
            width: 2481,
            height: 1305,
        };
        let bar = Rect {
            x: 2737,
            y: 1745,
            width: 436,
            height: 108,
        };
        let layout = Layout::new(area, bar, &[screen], &[2.0]);
        let hint = layout.hint.unwrap();
        assert_eq!((hint.x, bottom(hint)), (692, 406));
        let slot = layout.preview.unwrap();
        let first = slot.fit(area.width, area.height);
        assert_eq!((first.x, first.width, first.height), (3193, 496, 261));
        let next = slot.fit(area.width, 4904);
        assert!(next.y < first.y && next.width == first.width);
        let tall = slot.fit(area.width, 23000);
        assert!(tall.width < next.width);
        for r in [first, next, tall] {
            assert_eq!(bottom(r), bottom(area));
            assert!(contains(screen, r) && !intersects(area, r) && !intersects(bar, r));
        }
    }

    #[test]
    fn right_edge_flips_left_on_negative_origin_without_overlapping_controls() {
        let screen = Rect {
            x: -1920,
            y: -145,
            width: 1920,
            height: 1080,
        };
        let area = Rect {
            x: -920,
            y: 0,
            width: 910,
            height: 720,
        };
        let bar = Rect {
            x: -228,
            y: 730,
            width: 218,
            height: 54,
        };
        let slot = Layout::new(area, bar, &[screen], &[1.0]).preview.unwrap();
        let r = slot.fit(area.width, 1000);
        assert_eq!((right(r), bottom(r)), (-930, 720));
        assert!(contains(screen, r) && !intersects(area, r) && !intersects(bar, r));
        let full = Layout::new(screen, bar, &[screen], &[1.0]);
        assert!(full.preview.is_none() && full.hint.is_none());
    }
}
