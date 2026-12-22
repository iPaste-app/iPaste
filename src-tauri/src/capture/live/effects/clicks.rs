use super::{
    ease,
    raster::{coverage, radial, Color},
    Effects, Point,
};
use image::RgbaImage;
use std::{collections::VecDeque, time::Duration};

const MAX_ACTIVE: usize = 16;

enum Style {
    Off,
    Ripple,
    Ring,
    Fade,
}

struct Press {
    point: Point,
    color: Color,
    at: Duration,
}

pub(super) struct Clicks {
    style: Style,
    colors: [Color; 3],
    scale: f32,
    active: VecDeque<Press>,
}

impl Clicks {
    pub(super) fn new(options: &Effects) -> Self {
        Self {
            style: match options.click.as_str() {
                "ripple" => Style::Ripple,
                "ring" => Style::Ring,
                "fade" => Style::Fade,
                _ => Style::Off,
            },
            colors: [
                Color::hex(&options.left_color),
                Color::hex(&options.right_color),
                Color::hex(&options.middle_color),
            ],
            scale: options.scale.clamp(0.5, 3.0).sqrt(),
            active: VecDeque::with_capacity(if options.click == "off" {
                0
            } else {
                MAX_ACTIVE
            }),
        }
    }

    pub(super) fn clear(&mut self) {
        self.active.clear();
    }

    pub(super) fn push(&mut self, point: Point, button: u8, at: Duration) {
        if matches!(self.style, Style::Off) {
            return;
        }
        if self.active.len() == MAX_ACTIVE {
            self.active.pop_front();
        }
        self.active.push_back(Press {
            point,
            color: self.colors[button as usize],
            at,
        });
    }

    pub(super) fn paint(&mut self, image: &mut RgbaImage, now: Duration) {
        let duration = match self.style {
            Style::Off => return,
            Style::Ripple => 0.56,
            Style::Ring => 0.34,
            Style::Fade => 0.48,
        };
        let phase = |press: &Press| (now - press.at).as_secs_f32() / duration;
        self.active.retain(|press| phase(press) < 1.0);
        let s = self.scale;
        for press in &self.active {
            let t = phase(press);
            let color = press.color;
            let point = press.point;
            let alpha = 1.0 - ease(t);
            match self.style {
                Style::Ripple => {
                    // A second, thinner wave follows the leading edge.
                    let r = (6.0 + 32.0 * t * (2.0 - t)) * s;
                    let gap = (4.0 + 7.0 * t) * s;
                    radial(image, point, r + 1.5 * s, |px, d| {
                        let outer = coverage((d - r).abs() - (1.5 - t) * s);
                        let inner = coverage((d - r + gap).abs() - 0.8 * s);
                        color.over(px, alpha * (outer + 0.55 * ease(t * 5.0) * inner));
                    });
                }
                Style::Ring => {
                    let r = (12.0 + 4.0 * ease(t * 4.0)) * s;
                    let half = (2.3 - 1.3 * t) * s;
                    radial(image, point, r + half + 1.0, |px, d| {
                        let edge = (d - r).abs() - half;
                        Color::BLACK.over(px, 0.24 * alpha * coverage(edge - 1.0));
                        color.over(px, alpha * coverage(edge));
                        let glint = coverage((d - r + half).abs() - 0.45);
                        Color::WHITE.over(px, glint * 0.75 * alpha * alpha);
                    });
                }
                Style::Fade => {
                    let r = (14.0 + 5.0 * ease(t)) * s;
                    radial(image, point, r, |px, d| {
                        let fill = 0.72 - 0.28 * ease(d / r);
                        color.over(px, alpha * fill * coverage(d - r));
                    });
                }
                Style::Off => unreachable!(),
            }
        }
    }
}
