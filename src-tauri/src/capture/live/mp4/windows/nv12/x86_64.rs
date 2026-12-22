//! Fused luma and chroma for two RGBA rows. No intermediate planes or row copies.
use super::{scalar, Kernel, Rows, U, V, Y};
use std::arch::x86_64::*;

// Select once per frame. Keep the target-feature entry points private so even
// tests exercising a specific kernel go through the same CPU/OS checks.
pub(super) fn select(width: u32) -> Kernel {
    match width {
        0..=3 => scalar,
        4..=7 => sse2().unwrap_or(scalar),
        _ => avx2().or_else(sse2).unwrap_or(scalar),
    }
}

pub(super) fn avx2() -> Option<Kernel> {
    if std::is_x86_feature_detected!("avx2") {
        Some(|rows| unsafe { avx2_rows(rows) })
    } else {
        None
    }
}

pub(super) fn sse2() -> Option<Kernel> {
    if std::is_x86_feature_detected!("sse2") {
        Some(|rows| unsafe { sse2_rows(rows) })
    } else {
        None
    }
}

// Each pixel becomes two pairs of i16 lanes: (R,B) and (G,A). PMADDWD
// multiplies each pair and adds into i32. Alpha always has a zero weight.
const fn words(a: i16, b: i16, c: i16, d: i16) -> i64 {
    (a as u16 as i64) | ((b as u16 as i64) << 16) | ((c as u16 as i64) << 32) | ((d as i64) << 48)
}

const Y_RB: i64 = words(Y[0], Y[2], Y[0], Y[2]);
const Y_GA: i64 = words(Y[1], 0, Y[1], 0);
const UV_RB: i64 = words(U[0], U[2], V[0], V[2]);
const UV_GA: i64 = words(U[1], 0, V[1], 0);
const SWAP_NEIGHBORS: i32 = 0b10_11_00_01;

// Fold the limited-range offsets into the rounding biases. Even the most
// negative chroma dot product (-7196 * 1020) is positive after adding UV_BIAS.
const Y_BIAS: i32 = (16 << 14) + 8_192;
const UV_BIAS: i32 = (128 << 16) + 32_768;

#[target_feature(enable = "avx2")]
unsafe fn avx2_rows(rows: Rows<'_>) {
    let (blocks, tail) = rows.blocks::<8>();
    let mask = _mm256_set1_epi32(0x00ff_00ff);
    let y_rb = _mm256_set1_epi64x(Y_RB);
    let y_ga = _mm256_set1_epi64x(Y_GA);
    let uv_rb = _mm256_set1_epi64x(UV_RB);
    let uv_ga = _mm256_set1_epi64x(UV_GA);
    let y_bias = _mm256_set1_epi32(Y_BIAS);
    let uv_bias = _mm256_set1_epi32(UV_BIAS);
    let order = _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7);

    for (top, bottom, y0, y1, uv) in blocks {
        // SAFETY: each input is exactly eight [u8; 4] pixels, unaligned is OK.
        let a = unsafe { _mm256_loadu_si256(top.as_ptr().cast()) };
        let b = unsafe { _mm256_loadu_si256(bottom.as_ptr().cast()) };
        let rb0 = _mm256_and_si256(a, mask);
        let ga0 = _mm256_srli_epi16::<8>(a);
        let rb1 = _mm256_and_si256(b, mask);
        let ga1 = _mm256_srli_epi16::<8>(b);
        let y_top = _mm256_add_epi32(_mm256_madd_epi16(rb0, y_rb), _mm256_madd_epi16(ga0, y_ga));
        let y_bottom = _mm256_add_epi32(_mm256_madd_epi16(rb1, y_rb), _mm256_madd_epi16(ga1, y_ga));
        let y_top = _mm256_srli_epi32::<14>(_mm256_add_epi32(y_top, y_bias));
        let y_bottom = _mm256_srli_epi32::<14>(_mm256_add_epi32(y_bottom, y_bias));

        // Add vertically, then swap and add adjacent pixels. Each 2x2 sum
        // (<= 1020) now occurs twice: the even lane computes U, the odd lane V.
        let rb = _mm256_add_epi16(rb0, rb1);
        let ga = _mm256_add_epi16(ga0, ga1);
        let rb = _mm256_add_epi16(rb, _mm256_shuffle_epi32::<SWAP_NEIGHBORS>(rb));
        let ga = _mm256_add_epi16(ga, _mm256_shuffle_epi32::<SWAP_NEIGHBORS>(ga));
        let c = _mm256_add_epi32(_mm256_madd_epi16(rb, uv_rb), _mm256_madd_epi16(ga, uv_ga));
        let c = _mm256_srli_epi32::<16>(_mm256_add_epi32(c, uv_bias));

        // PACK operates in 128-bit halves: each has four bytes each of Y0,
        // Y1, UV, UV. Join matching dwords before the three 8-byte stores.
        let y = _mm256_packs_epi32(y_top, y_bottom);
        let packed = _mm256_packus_epi16(y, _mm256_packs_epi32(c, c));
        let packed = _mm256_permutevar8x32_epi32(packed, order);
        let ys = _mm256_castsi256_si128(packed);
        let cs = _mm256_extracti128_si256::<1>(packed);
        // SAFETY: the three distinct output arrays each contain exactly eight bytes.
        unsafe {
            _mm_storeu_si64(y0.as_mut_ptr().cast(), ys);
            _mm_storeu_si64(y1.as_mut_ptr().cast(), _mm_srli_si128::<8>(ys));
            _mm_storeu_si64(uv.as_mut_ptr().cast(), cs);
        }
    }
    if !tail.top.is_empty() {
        scalar(tail);
    }
}

#[target_feature(enable = "sse2")]
unsafe fn sse2_rows(rows: Rows<'_>) {
    let (blocks, tail) = rows.blocks::<4>();
    let mask = _mm_set1_epi32(0x00ff_00ff);
    let y_rb = _mm_set1_epi64x(Y_RB);
    let y_ga = _mm_set1_epi64x(Y_GA);
    let uv_rb = _mm_set1_epi64x(UV_RB);
    let uv_ga = _mm_set1_epi64x(UV_GA);
    let y_bias = _mm_set1_epi32(Y_BIAS);
    let uv_bias = _mm_set1_epi32(UV_BIAS);

    for (top, bottom, y0, y1, uv) in blocks {
        // SAFETY: four RGBA pixels per input array, no alignment requirement.
        let a = unsafe { _mm_loadu_si128(top.as_ptr().cast()) };
        let b = unsafe { _mm_loadu_si128(bottom.as_ptr().cast()) };
        let rb0 = _mm_and_si128(a, mask);
        let ga0 = _mm_srli_epi16::<8>(a);
        let rb1 = _mm_and_si128(b, mask);
        let ga1 = _mm_srli_epi16::<8>(b);
        let y_top = _mm_add_epi32(_mm_madd_epi16(rb0, y_rb), _mm_madd_epi16(ga0, y_ga));
        let y_bottom = _mm_add_epi32(_mm_madd_epi16(rb1, y_rb), _mm_madd_epi16(ga1, y_ga));
        let y_top = _mm_srli_epi32::<14>(_mm_add_epi32(y_top, y_bias));
        let y_bottom = _mm_srli_epi32::<14>(_mm_add_epi32(y_bottom, y_bias));

        let rb = _mm_add_epi16(rb0, rb1);
        let ga = _mm_add_epi16(ga0, ga1);
        let rb = _mm_add_epi16(rb, _mm_shuffle_epi32::<SWAP_NEIGHBORS>(rb));
        let ga = _mm_add_epi16(ga, _mm_shuffle_epi32::<SWAP_NEIGHBORS>(ga));
        let c = _mm_add_epi32(_mm_madd_epi16(rb, uv_rb), _mm_madd_epi16(ga, uv_ga));
        let c = _mm_srli_epi32::<16>(_mm_add_epi32(c, uv_bias));

        let y = _mm_packs_epi32(y_top, y_bottom);
        let packed = _mm_packus_epi16(y, _mm_packs_epi32(c, c));
        // SAFETY: four bytes per output array; the fourth dword is redundant.
        unsafe {
            _mm_storeu_si32(y0.as_mut_ptr().cast(), packed);
            _mm_storeu_si32(y1.as_mut_ptr().cast(), _mm_srli_si128::<4>(packed));
            _mm_storeu_si32(uv.as_mut_ptr().cast(), _mm_srli_si128::<8>(packed));
        }
    }
    if !tail.top.is_empty() {
        scalar(tail);
    }
}
