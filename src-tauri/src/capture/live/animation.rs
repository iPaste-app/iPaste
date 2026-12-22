use super::{err, recording::MAX_BYTES};
use gif::{Encoder, Frame, Repeat};
use image::RgbaImage;
use std::{fs::File, io::BufWriter, time::Duration};

pub(super) struct Animation {
    encoder: Encoder<BufWriter<File>>,
    speed: i32,
    pending: Frame<'static>,
    // A bounded last-frame cache avoids repeating NeuQuant for idle screens.
    previous: Option<RgbaImage>,
    since: Duration,
}

impl Animation {
    fn frame(image: &mut RgbaImage, speed: i32) -> Frame<'static> {
        Frame::from_rgba_speed(
            image.width() as u16,
            image.height() as u16,
            image.as_mut(),
            speed,
        )
    }

    pub(super) fn new(file: File, mut image: RgbaImage, speed: i32) -> Result<Self, String> {
        let pending = Self::frame(&mut image, speed);
        let mut encoder =
            Encoder::new(BufWriter::new(file), pending.width, pending.height, &[]).map_err(err)?;
        encoder.set_repeat(Repeat::Infinite).map_err(err)?;
        Ok(Self {
            encoder,
            pending,
            previous: (image.as_raw().len() <= 8 * 1024 * 1024).then_some(image),
            speed,
            since: Duration::ZERO,
        })
    }

    // A GIF stores duration on the preceding frame, so hold one frame back.
    fn flush(&mut self, now: Duration) -> Result<(), String> {
        let ticks = |t: Duration| (t.as_millis() + 5) / 10;
        self.pending.delay = ticks(now)
            .saturating_sub(ticks(self.since))
            .clamp(2, u16::MAX as u128) as u16;
        self.encoder.write_frame(&self.pending).map_err(err)?;
        self.since = now;
        Ok(())
    }

    pub(super) fn push(&mut self, mut image: RgbaImage, now: Duration) -> Result<bool, String> {
        if now - self.since < Duration::from_secs(600) && self.previous.as_ref() == Some(&image) {
            return Ok(false);
        }
        let frame = Self::frame(&mut image, self.speed);
        if self.previous.is_some() {
            self.previous = Some(image);
        }
        if frame.buffer != self.pending.buffer
            || frame.palette != self.pending.palette
            || now - self.since >= Duration::from_secs(600)
        {
            self.flush(now)?;
            self.pending = frame;
        }
        let writer = self.encoder.get_ref();
        Ok(
            writer.get_ref().metadata().map_err(err)?.len() + writer.buffer().len() as u64
                >= MAX_BYTES,
        )
    }

    pub(super) fn finish(mut self, now: Duration) -> Result<File, String> {
        self.flush(now)?;
        self.encoder
            .into_inner()
            .map_err(err)?
            .into_inner()
            .map_err(err)
    }
}
