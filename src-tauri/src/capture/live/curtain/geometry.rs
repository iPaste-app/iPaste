//! Disjoint, half-open physical rectangles. No HWND, including its transparent
//! pixels, should ever have to overlap a sample read by BitBlt(CAPTUREBLT).
use super::Rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tone {
    Shade,
    ScrollShade,
    Keyline,
    Blue,
}

impl Bounds {
    fn new(r: Rect) -> Result<Self, String> {
        // Each window's size must also fit the signed Win32 dimensions.
        if r.width == 0 || r.height == 0 || r.width.max(r.height) > i32::MAX as u32 {
            return Err("display".into());
        }
        Ok(Self {
            left: r.x,
            top: r.y,
            right: r.x.checked_add_unsigned(r.width).ok_or("display")?,
            bottom: r.y.checked_add_unsigned(r.height).ok_or("display")?,
        })
    }

    fn expand(self, pixels: i32) -> Self {
        Self {
            left: self.left.saturating_sub(pixels),
            top: self.top.saturating_sub(pixels),
            right: self.right.saturating_add(pixels),
            bottom: self.bottom.saturating_add(pixels),
        }
    }

    // Emit the outside exactly once (including corners), returning the inside
    // for the next band. A display wholly outside the frame needs one window.
    fn carve(self, hole: Self, mut emit: impl FnMut(Self)) -> Option<Self> {
        let left = self.left.max(hole.left);
        let top = self.top.max(hole.top);
        let right = self.right.min(hole.right);
        let bottom = self.bottom.min(hole.bottom);
        if left >= right || top >= bottom {
            emit(self);
            return None;
        }
        if self.top < top {
            emit(Self {
                bottom: top,
                ..self
            });
        }
        if bottom < self.bottom {
            emit(Self {
                top: bottom,
                ..self
            });
        }
        if self.left < left {
            emit(Self {
                top,
                bottom,
                right: left,
                ..self
            });
        }
        if right < self.right {
            emit(Self {
                top,
                bottom,
                left: right,
                ..self
            });
        }
        Some(Self {
            left,
            top,
            right,
            bottom,
        })
    }
}

#[cfg(test)]
pub(super) fn plan(
    area: Rect,
    monitors: &[Rect],
    scales: &[f64],
) -> Result<Vec<(Bounds, Tone)>, String> {
    panes(area, monitors, scales, false)
}

pub(super) fn panes(
    area: Rect,
    monitors: &[Rect],
    scales: &[f64],
    scroll: bool,
) -> Result<Vec<(Bounds, Tone)>, String> {
    if monitors.is_empty() || monitors.len() != scales.len() {
        return Err("display".into());
    }
    let area = Bounds::new(area)?;
    let mut panes = Vec::new();
    for (i, (&screen, &scale)) in monitors.iter().zip(scales).enumerate() {
        if monitors[..i].contains(&screen) {
            continue; // Cloned outputs must not darken the same desktop twice.
        }
        let mut remaining = Bounds::new(screen)?;
        if scroll {
            remaining.carve(area, |r| panes.push((r, Tone::ScrollShade)));
            continue;
        }
        // Only line weight is in DIPs. Expand BEFORE clipping so there is no
        // line along a monitor seam and no inward fallback at a screen edge.
        let width = ((2.0 * scale).round() as i32).clamp(2, 12);
        for (margin, tone) in [
            (width + 1, Tone::Shade),
            (width, Tone::Keyline),
            (0, Tone::Blue),
        ] {
            let Some(inner) = remaining.carve(area.expand(margin), |r| panes.push((r, tone)))
            else {
                break;
            };
            remaining = inner;
        }
    }
    Ok(panes)
}
