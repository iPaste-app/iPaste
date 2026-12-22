use super::{relative, Chords, Sampler};
use crate::capture::desktop::coordinate_scale;
use objc2_core_graphics::{
    CGEvent, CGEventFlags as Flags, CGEventSource, CGEventSourceStateID, CGMouseButton,
    CGPreflightListenEventAccess,
};

const SESSION: CGEventSourceStateID = CGEventSourceStateID::CombinedSessionState;

pub(super) struct Source {
    scale: f64,
    can_hint: bool,
}

impl Source {
    pub(super) fn open(keys: bool) -> Result<Self, String> {
        // Use the same primary-display grid as desktop::capture, including on
        // mixed-DPI desktops. Never request Input Monitoring or install a tap.
        Ok(Self {
            scale: coordinate_scale()?,
            can_hint: keys && (!objc2::available!(macos = 10.15) || CGPreflightListenEventAccess()),
        })
    }

    pub(super) fn poll(&mut self, sampler: &mut Sampler) {
        let position = CGEvent::new(None).and_then(|event| {
            let pt = CGEvent::location(Some(&event));
            let px = |value: f64| (value * self.scale).round() as i32;
            relative(sampler.area, px(pt.x), px(pt.y))
        });
        let buttons = [
            CGMouseButton::Left,
            CGMouseButton::Right,
            CGMouseButton::Center,
        ]
        .map(|button| position.is_some() && CGEventSource::button_state(SESSION, button));
        sampler.update(position, buttons, || {
            if !self.can_hint {
                return Chords::default();
            }
            let flags = CGEventSource::flags_state(SESSION);
            if !flags.contains(Flags::MaskCommand)
                || flags.intersects(
                    Flags::MaskControl
                        | Flags::MaskAlternate
                        | Flags::MaskShift
                        | Flags::MaskSecondaryFn,
                )
            {
                return Chords::default();
            }
            // Fixed virtual keys: ANSI C, V, Z, S and Tab. No text translation.
            [0x08, 0x09, 0x06, 0x01, 0x30].map(|key| CGEventSource::key_state(SESSION, key))
        });
    }
}
