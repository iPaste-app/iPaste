//! DXGI mapped surfaces may have padded rows; GDI DIBs are tightly packed.
//! Fuse the copy, channel swap and opaque alpha into one pass in either case.
use image::RgbaImage;

pub(super) fn copy_bgra(input: &[u8], pitch: usize, output: &mut RgbaImage) {
    let width = output.width() as usize * 4;
    let height = output.height() as usize;
    assert!(width > 0 && height > 0 && pitch >= width);
    assert!(input.len() >= pitch * (height - 1) + width);
    let target = output.as_mut();
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: the CPU supports the required shuffle instructions. The
        // inner loop only processes whole 32-byte chunks in the current row.
        unsafe { avx2(input, pitch, target, width) };
        return;
    }
    for (src, dst) in input.chunks(pitch).zip(target.chunks_exact_mut(width)) {
        scalar(&src[..width], dst);
    }
}

#[inline]
fn scalar(input: &[u8], output: &mut [u8]) {
    let (src, _) = input.as_chunks::<4>();
    let (dst, _) = output.as_chunks_mut::<4>();
    for (&[b, g, r, _], pixel) in src.iter().zip(dst) {
        *pixel = [r, g, b, 255];
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx2(input: &[u8], pitch: usize, output: &mut [u8], width: usize) {
    use std::arch::x86_64::*;
    let mask = _mm256_setr_epi8(
        2, 1, 0, 3, 6, 5, 4, 7, 10, 9, 8, 11, 14, 13, 12, 15, 2, 1, 0, 3, 6, 5, 4, 7, 10, 9, 8, 11,
        14, 13, 12, 15,
    );
    let alpha = _mm256_set1_epi32(-0x0100_0000);
    for (src, dst) in input.chunks(pitch).zip(output.chunks_exact_mut(width)) {
        let (src, tail) = src[..width].as_chunks::<32>();
        let (dst, rest) = dst.as_chunks_mut::<32>();
        for (from, to) in src.iter().zip(dst) {
            // SAFETY: non-overlapping full chunks, no alignment requirement.
            unsafe {
                let bgra = _mm256_loadu_si256(from.as_ptr().cast());
                let rgb = _mm256_shuffle_epi8(bgra, mask);
                _mm256_storeu_si256(to.as_mut_ptr().cast(), _mm256_or_si256(rgb, alpha));
            }
        }
        scalar(tail, rest);
    }
}

#[cfg(test)]
#[test]
fn padded_rows_and_odd_tails_never_include_padding_or_carry_alpha() {
    for width in [1, 7, 8, 9, 24, 59] {
        let stride = width * 4 + 13;
        let bytes = (0..stride * 3 - 13).map(|i| i as u8).collect::<Vec<_>>();
        let mut image = RgbaImage::new(width as u32, 3);
        copy_bgra(&bytes, stride, &mut image);
        for (x, y, pixel) in image.enumerate_pixels() {
            let i = y as usize * stride + x as usize * 4;
            assert_eq!(pixel.0, [bytes[i + 2], bytes[i + 1], bytes[i], 255]);
        }
    }
}
