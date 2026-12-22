//! Top-down RGBA to limited-range BT.709 NV12, directly into a per-sample MF buffer.
#[cfg(test)]
mod tests;
#[cfg(target_arch = "x86_64")]
mod x86_64;

use super::{mf, Api};
use image::RgbaImage;
use std::{iter::zip, mem::MaybeUninit, ptr, slice};

pub(super) struct Layout {
    pub(super) size: (u32, u32),
    pub(super) stride: u32,
    pub(super) bytes: u32,
}

impl Layout {
    pub(super) fn new(api: &Api, width: u32, height: u32) -> Result<Self, String> {
        if width == 0 || height == 0 || (width | height) & 1 != 0 {
            return Err(format!(
                "NV12 requires positive even dimensions, got {width}x{height}"
            ));
        }
        // MF's system-memory pitch can include padding. Both NV12 planes use it;
        // the declared frame size remains the visible image, not the padded width.
        let stride = api
            .nv12_stride(width)
            .map_err(|e| format!("Get NV12 stride for width {width}: {e}"))?;
        if stride <= 0 || (stride as u32) < width {
            return Err(format!("Invalid NV12 stride {stride} for width {width}"));
        }
        let stride = stride as u32;
        let bytes = stride
            .checked_mul(height)
            .and_then(|y| y.checked_add(y / 2))
            .filter(|&len| len as usize <= isize::MAX as usize)
            .ok_or_else(|| format!("NV12 frame too large: {width}x{height}"))?;
        Ok(Self {
            size: (width, height),
            stride,
            bytes,
        })
    }

    pub(super) fn encode(
        &self,
        api: &Api,
        image: &RgbaImage,
    ) -> Result<mf::IMFMediaBuffer, String> {
        if image.dimensions() != self.size {
            let (w, h) = self.size;
            let (iw, ih) = image.dimensions();
            return Err(format!("H.264 expected {w}x{h}, got {iw}x{ih}"));
        }
        // The writer may retain buffers after WriteSample returns. Never recycle one here.
        let buffer = api
            .buffer(self.bytes)
            .map_err(|e| format!("Allocate NV12 buffer ({} bytes): {e}", self.bytes))?;
        self.fill(&buffer, image)?;
        unsafe { buffer.SetCurrentLength(self.bytes) }
            .map_err(|e| format!("Set NV12 buffer length: {e}"))?;
        Ok(buffer)
    }

    fn fill(&self, buffer: &mf::IMFMediaBuffer, image: &RgbaImage) -> Result<(), String> {
        let mut data = ptr::null_mut();
        let mut capacity = 0;
        unsafe { buffer.Lock(&mut data, Some(&mut capacity), None) }
            .map_err(|e| format!("Lock NV12 buffer: {e}"))?;
        let mut lock = Lock(Some(buffer));
        if data.is_null() || capacity < self.bytes {
            return Err("Invalid Media Foundation buffer allocation".into());
        }
        // This new buffer has not been shared. Lock grants writable storage, not
        // initialized bytes. The slice is used only until Unlock, including on unwind.
        let pixels = unsafe { slice::from_raw_parts_mut(data.cast(), self.bytes as usize) };
        convert(image, self.stride as usize, pixels);
        lock.unlock()
            .map_err(|e| format!("Unlock NV12 buffer: {e}"))
    }
}

struct Lock<'a>(Option<&'a mf::IMFMediaBuffer>);

impl Lock<'_> {
    fn unlock(&mut self) -> ::windows::core::Result<()> {
        if let Some(buffer) = self.0.take() {
            unsafe { buffer.Unlock()? };
        }
        Ok(())
    }
}

impl Drop for Lock<'_> {
    fn drop(&mut self) {
        let _ = self.unlock();
    }
}

// BT.709 with 14 fractional bits, including the 219/255 (Y) or 224/255 (UV) scale.
const Y: [i16; 3] = [2_991, 10_064, 1_016];
const U: [i16; 3] = [-1_649, -5_547, 7_196];
const V: [i16; 3] = [7_196, -6_536, -660];

type Pixel = [u8; 4];
type Byte = MaybeUninit<u8>;
type Kernel = for<'a> fn(Rows<'a>);

struct Rows<'a> {
    top: &'a [Pixel],
    bottom: &'a [Pixel],
    y0: &'a mut [Byte],
    y1: &'a mut [Byte],
    uv: &'a mut [Byte],
}

type Block<'a, const N: usize> = (
    &'a [Pixel; N],
    &'a [Pixel; N],
    &'a mut [Byte; N],
    &'a mut [Byte; N],
    &'a mut [Byte; N],
);

impl<'a> Rows<'a> {
    // Only complete, disjoint blocks reach the vector loads/stores. The remainder
    // is always a whole number of 2x2 chroma samples, even for an odd MF pitch.
    #[inline(always)]
    fn blocks<const N: usize>(self) -> (impl Iterator<Item = Block<'a, N>>, Self) {
        let (a, top) = self.top.as_chunks::<N>();
        let (b, bottom) = self.bottom.as_chunks::<N>();
        let (luma0, y0) = self.y0.as_chunks_mut::<N>();
        let (luma1, y1) = self.y1.as_chunks_mut::<N>();
        let (chroma, uv) = self.uv.as_chunks_mut::<N>();
        let blocks = zip(a, b)
            .zip(zip(luma0, luma1))
            .zip(chroma)
            .map(|(((a, b), (y0, y1)), uv)| (a, b, y0, y1, uv));
        (
            blocks,
            Self {
                top,
                bottom,
                y0,
                y1,
                uv,
            },
        )
    }
}

fn convert(image: &RgbaImage, stride: usize, dst: &mut [Byte]) {
    #[cfg(target_arch = "x86_64")]
    let kernel = x86_64::select(image.width());
    #[cfg(not(target_arch = "x86_64"))]
    let kernel = scalar;
    convert_with(image, stride, dst, kernel);
}

fn convert_with(image: &RgbaImage, stride: usize, dst: &mut [Byte], kernel: Kernel) {
    let width = image.width() as usize;
    let (y, uv) = dst.split_at_mut(stride * image.height() as usize);
    let (pixels, _) = image.as_raw().as_chunks::<4>();
    let rows = pixels.chunks_exact(2 * width);
    for ((rgba, ys), uv) in rows
        .zip(y.chunks_exact_mut(2 * stride))
        .zip(uv.chunks_exact_mut(stride))
    {
        let (top, bottom) = rgba.split_at(width);
        let (y0, y1) = ys.split_at_mut(stride);
        let (y0, pad0) = y0.split_at_mut(width);
        let (y1, pad1) = y1.split_at_mut(width);
        let (uv, pad_uv) = uv.split_at_mut(width);
        if stride != width {
            pad0.fill(Byte::new(16));
            pad1.fill(Byte::new(16));
            pad_uv.fill(Byte::new(128));
        }
        kernel(Rows {
            top,
            bottom,
            y0,
            y1,
            uv,
        });
    }
}

#[inline]
fn dot([kr, kg, kb]: [i16; 3], r: i32, g: i32, b: i32) -> i32 {
    i32::from(kr) * r + i32::from(kg) * g + i32::from(kb) * b
}

#[inline]
fn luma([r, g, b, _]: Pixel) -> u8 {
    (16 + ((dot(Y, r.into(), g.into(), b.into()) + 8_192) >> 14)) as u8
}

fn scalar(rows: Rows<'_>) {
    let (blocks, tail) = rows.blocks::<2>();
    debug_assert!(tail.top.is_empty());
    for (a, b, y0, y1, uv) in blocks {
        y0[0].write(luma(a[0]));
        y0[1].write(luma(a[1]));
        y1[0].write(luma(b[0]));
        y1[1].write(luma(b[1]));

        // Sum first: the two extra fractional bits divide by four without rounding twice.
        let sum = |c: usize| {
            i32::from(a[0][c]) + i32::from(a[1][c]) + i32::from(b[0][c]) + i32::from(b[1][c])
        };
        let (r, g, b) = (sum(0), sum(1), sum(2));
        uv[0].write((128 + ((dot(U, r, g, b) + 32_768) >> 16)) as u8);
        uv[1].write((128 + ((dot(V, r, g, b) + 32_768) >> 16)) as u8);
    }
}
