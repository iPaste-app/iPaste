//! IPC boundary for both the real writer and the disposable MP4 probe.
use super::{check_size, Mode, Rect};
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Format {
    Gif,
    Mp4,
    Avi,
}

impl Format {
    pub(super) fn extension(self) -> &'static str {
        match self {
            Self::Gif => "gif",
            Self::Mp4 => "mp4",
            Self::Avi => "avi",
        }
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Quality {
    Low,
    Standard,
    High,
    Ultra,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Effects {
    pub(super) mouse: String,
    pub(super) scale: f32,
    pub(super) color: String,
    pub(super) halo: bool,
    pub(super) halo_color: String,
    pub(super) halo_radius: f32,
    pub(super) halo_opacity: f32,
    pub(super) click: String,
    pub(super) left_color: String,
    pub(super) right_color: String,
    pub(super) middle_color: String,
    pub(super) smooth: bool,
    pub(super) trail: bool,
    pub(super) trail_color: String,
    pub(super) trail_length: u32,
    pub(super) spotlight: bool,
    pub(super) spot_radius: f32,
    pub(super) zoom: bool,
    pub(super) keys: bool,
}

impl Effects {
    fn valid(&self) -> bool {
        let colors = [
            &self.color,
            &self.halo_color,
            &self.left_color,
            &self.right_color,
            &self.middle_color,
            &self.trail_color,
        ];
        colors.iter().all(|c| {
            c.len() == 7
                && c.starts_with('#')
                && c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        }) && matches!(
            self.mouse.as_str(),
            "system" | "white" | "black" | "accent" | "dot" | "hidden"
        ) && matches!(self.click.as_str(), "off" | "ripple" | "ring" | "fade")
            && [1.0, 1.5, 2.0, 3.0].contains(&self.scale)
            && (12.0..=72.0).contains(&self.halo_radius)
            && (10.0..=80.0).contains(&self.halo_opacity)
            && (100..=800).contains(&self.trail_length)
            && (60.0..=320.0).contains(&self.spot_radius)
    }

    pub(super) fn needs_input(&self) -> bool {
        !matches!(self.mouse.as_str(), "system" | "hidden")
            || self.click != "off"
            || self.halo
            || self.trail
            || self.spotlight
            || self.zoom
            || self.keys
    }

    pub(super) fn scaled(&self, ratio: f32) -> Self {
        Self {
            scale: self.scale * ratio,
            halo_radius: self.halo_radius * ratio,
            spot_radius: self.spot_radius * ratio,
            ..self.clone()
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct Plan {
    format: Format,
    fps: u32,
    edge: u32,
    quality: Quality,
    effects: Effects,
}

#[derive(Clone)]
pub(super) struct Config {
    pub(super) format: Format,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) fps: u32,
    pub(super) quality: Quality,
    pub(super) effects: Effects,
}

impl Plan {
    pub(super) fn validate(self, mode: Mode, area: Rect) -> Result<Config, String> {
        check_size(area.width, area.height)?;
        let valid = match (mode, self.format) {
            (Mode::Gif, Format::Gif) => {
                matches!(self.fps, 5 | 8 | 10 | 15 | 20)
                    && matches!(self.edge, 0 | 480 | 720 | 1080)
                    && self.quality != Quality::Ultra
            }
            (Mode::Video, Format::Mp4 | Format::Avi) => {
                matches!(self.fps, 15 | 24 | 30 | 60)
                    && matches!(self.edge, 0 | 1280 | 1920 | 2560 | 3840)
            }
            _ => false,
        };
        if !valid || !self.effects.valid() {
            return Err("parameters".into());
        }
        let fit = |size: u32| {
            let max = area.width.max(area.height);
            let size = if self.edge != 0 && max > self.edge {
                (size * self.edge / max).max(1)
            } else {
                size
            };
            if self.format == Format::Mp4 {
                size & !1
            } else {
                size
            }
        };
        let (width, height) = (fit(area.width), fit(area.height));
        // Keep enough headroom for the screen grab, compositor, pending frame
        // and platform codec surfaces. Smaller output is still available at 8K.
        if width == 0 || height == 0 || width * height > 34 * 1024 * 1024 {
            return Err("dimensions".into());
        }
        Ok(Config {
            format: self.format,
            width,
            height,
            fps: self.fps,
            quality: self.quality,
            effects: self.effects,
        })
    }
}

impl Config {
    // Bits per pixel per frame. A lower bound keeps text crisp in small crops.
    pub(super) fn bitrate(&self) -> u32 {
        let bpp = match self.quality {
            Quality::Low => 0.045,
            Quality::Standard => 0.08,
            Quality::High => 0.135,
            Quality::Ultra => 0.22,
        };
        (f64::from(self.width * self.height) * f64::from(self.fps) * bpp)
            .clamp(400_000.0, 100_000_000.0) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plan(format: &str, fps: u32, edge: u32) -> Plan {
        serde_json::from_value(json!({
            "format": format, "fps": fps, "edge": edge, "quality": "high",
            "effects": {
                "mouse": "white", "scale": 1.5, "color": "#3779f5", "halo": true,
                "haloColor": "#528aff", "haloRadius": 30, "haloOpacity": 26, "click": "ring",
                "leftColor": "#3d83ff", "rightColor": "#fa637a", "middleColor": "#13ba99",
                "smooth": true, "trail": false, "trailColor": "#528aff", "trailLength": 300,
                "spotlight": false, "spotRadius": 160, "zoom": false, "keys": false
            }
        }))
        .unwrap()
    }

    #[test]
    fn plans_align_only_mp4_and_reject_bad_ipc_before_allocation() {
        let area = Rect {
            x: -1919,
            y: -45,
            width: 1919,
            height: 1079,
        };
        let video = plan("mp4", 60, 0).validate(Mode::Video, area).unwrap();
        assert_eq!((video.width, video.height), (1918, 1078));
        let avi = plan("avi", 24, 3840).validate(Mode::Video, area).unwrap();
        assert_eq!((avi.width, avi.height), (1919, 1079));
        assert!(plan("gif", 10, 0).validate(Mode::Video, area).is_err());
        assert!(plan("mp4", 1000, 0).validate(Mode::Video, area).is_err());
        assert!(plan("gif", 10, 3840).validate(Mode::Gif, area).is_err());
        assert!(plan("mp4", 30, 0)
            .validate(Mode::Video, Rect { height: 1, ..area })
            .is_err());
        let mut invalid = plan("gif", 10, 0);
        invalid.effects.halo_color = "#0".into();
        assert!(invalid.validate(Mode::Gif, area).is_err());
    }
}
