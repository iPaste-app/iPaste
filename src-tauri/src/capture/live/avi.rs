//! Single-stream, indexed Motion JPEG AVI. The image crate supplies the codec;
//! streaming chunks to a seekable file avoids keeping a recording in the webview.
use super::{err, recording::MAX_BYTES};
use image::{codecs::jpeg::JpegEncoder, RgbaImage};
use std::{
    fs::File,
    io::{self, BufWriter, Seek, SeekFrom, Write},
    time::Duration,
};

const HEADER: u32 = 224;

pub(super) struct Avi {
    file: BufWriter<File>,
    width: u32,
    height: u32,
    fps: u32,
    quality: u8,
    index: Vec<(u32, u32)>,
    data_size: u32,
    jpeg: Vec<u8>,
}

impl Avi {
    pub fn new(file: File, width: u32, height: u32, fps: u32, quality: u8) -> io::Result<Self> {
        let mut file = BufWriter::new(file);
        file.write_all(&[0; HEADER as usize])?;
        Ok(Self {
            file,
            width,
            height,
            fps,
            quality,
            index: Vec::new(),
            data_size: 0,
            jpeg: Vec::new(),
        })
    }

    fn write_frame(&mut self) -> io::Result<()> {
        let size = self.jpeg.len() as u32;
        self.file.write_all(b"00dc")?;
        self.file.write_all(&size.to_le_bytes())?;
        self.file.write_all(&self.jpeg)?;
        if !size.is_multiple_of(2) {
            self.file.write_all(&[0])?;
        }
        // idx1 offsets are relative to the 'movi' FOURCC, not the first byte of the file.
        self.index.push((4 + self.data_size, size));
        self.data_size += 8 + size + size % 2;
        Ok(())
    }

    fn full(&self) -> bool {
        u64::from(self.data_size) + self.index.len() as u64 * 16 >= MAX_BYTES
    }

    // Reuse the last JPEG when capture/encoding takes more than one frame slot.
    // This preserves wall-clock duration, without encoding the same image twice.
    fn hold_until(&mut self, frames: usize) -> io::Result<()> {
        while !self.jpeg.is_empty() && self.index.len() < frames && !self.full() {
            self.write_frame()?;
        }
        Ok(())
    }

    pub fn push(&mut self, frame: RgbaImage, elapsed: Duration) -> Result<bool, String> {
        let slot = (elapsed.as_secs_f64() * f64::from(self.fps)).round() as usize;
        if slot < self.index.len() {
            return Ok(false);
        }
        self.hold_until(slot).map_err(err)?;
        if !self.full() {
            self.jpeg.clear();
            JpegEncoder::new_with_quality(&mut self.jpeg, self.quality)
                .encode_image(&frame)
                .map_err(err)?;
            self.write_frame().map_err(err)?;
        }
        Ok(self.full())
    }

    fn header(&self) -> Vec<u8> {
        let (w, h) = (self.width, self.height);
        let frames = self.index.len() as u32;
        let buffer = self.index.iter().map(|entry| entry.1).max().unwrap_or(0);
        let tag = |bytes: &[u8; 4]| u32::from_le_bytes(*bytes);
        // AVI 1.0: AVIMAINHEADER, one AVISTREAMHEADER and BITMAPINFOHEADER.
        #[rustfmt::skip]
        let fields = [
            tag(b"RIFF"), HEADER + self.data_size + frames * 16, tag(b"AVI "),
            tag(b"LIST"), 192, tag(b"hdrl"),
            tag(b"avih"), 56, 1_000_000 / self.fps, buffer.saturating_mul(self.fps), 0, 0x10, frames, 0,
            1, buffer, w, h, 0, 0, 0, 0,
            tag(b"LIST"), 116, tag(b"strl"),
            tag(b"strh"), 56, tag(b"vids"), tag(b"MJPG"), 0, 0, 0, 1, self.fps, 0, frames,
            buffer, u32::MAX, 0, 0, w | (h << 16),
            tag(b"strf"), 40, 40, w, h, 1 | (24 << 16), tag(b"MJPG"), w * h * 3, 0, 0, 0, 0,
            tag(b"LIST"), 4 + self.data_size, tag(b"movi"),
        ];
        fields.into_iter().flat_map(u32::to_le_bytes).collect()
    }

    pub fn finish(mut self, elapsed: Duration) -> io::Result<File> {
        self.hold_until((elapsed.as_secs_f64() * f64::from(self.fps)).round() as usize)?;
        self.file.write_all(b"idx1")?;
        self.file
            .write_all(&(self.index.len() as u32 * 16).to_le_bytes())?;
        for &(offset, size) in &self.index {
            self.file.write_all(b"00dc\x10\0\0\0")?;
            self.file.write_all(&offset.to_le_bytes())?;
            self.file.write_all(&size.to_le_bytes())?;
        }
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&self.header())?;
        self.file.into_inner().map_err(|e| e.into_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn indexed_jpegs_cover_slow_samples_and_an_odd_sized_area() {
        let mut avi = Avi::new(tempfile::tempfile().unwrap(), 55, 41, 24, 84).unwrap();
        for t in [0, 160, 400] {
            avi.push(RgbaImage::new(55, 41), Duration::from_millis(t))
                .unwrap();
        }
        let mut file = avi.finish(Duration::from_secs(1)).unwrap();
        let mut bytes = vec![];
        file.rewind().unwrap();
        file.read_to_end(&mut bytes).unwrap();
        let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!(word(4) + 8, bytes.len());
        assert_eq!(word(48), 24);
        assert_eq!(word(140), 24);
        assert_eq!(&bytes[220..224], b"movi");
        let index = 220 + word(216);
        assert_eq!(&bytes[index..index + 4], b"idx1");
        assert_eq!(word(index + 4), 24 * 16);
        for i in 0..24 {
            let entry = index + 8 + i * 16;
            let start = 220 + word(entry + 8);
            assert_eq!(&bytes[start..start + 4], b"00dc");
            let size = word(entry + 12);
            assert_eq!(size, word(start + 4));
            let decoded = image::load_from_memory(&bytes[start + 8..start + 8 + size]).unwrap();
            assert_eq!((decoded.width(), decoded.height()), (55, 41));
        }
    }
}
