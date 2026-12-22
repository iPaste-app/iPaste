use super::*;
use image::Rgba;

fn pattern(width: u32, height: u32) -> RgbaImage {
    // Deterministic, varying all four channels across pixels and row pairs.
    let mut state = 0x4281_f57b_u32;
    RgbaImage::from_fn(width, height, |_, _| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        Rgba(state.to_le_bytes())
    })
}

fn render(image: &RgbaImage, stride: usize, kernel: Option<Kernel>) -> Vec<u8> {
    // Offset the first row too: neither the planes nor their pitches need be aligned.
    const GUARD: usize = 17;
    const SENTINEL: u8 = 0xff;
    let height = image.height() as usize;
    let len = stride * (height + height / 2);
    let mut storage = vec![Byte::new(SENTINEL); GUARD + len + GUARD];
    let dst = &mut storage[GUARD..GUARD + len];
    match kernel {
        Some(kernel) => convert_with(image, stride, dst, kernel),
        None => convert(image, stride, dst),
    }
    // SAFETY: the entire allocation was initialized before conversion, including guards.
    let bytes = unsafe { slice::from_raw_parts(storage.as_ptr().cast::<u8>(), storage.len()) };
    assert_eq!(&bytes[..GUARD], &[SENTINEL; GUARD]);
    assert_eq!(&bytes[GUARD + len..], &[SENTINEL; GUARD]);
    let frame = &bytes[GUARD..GUARD + len];
    assert!(!frame.contains(&SENTINEL), "unwritten or out-of-range byte");
    for (index, row) in frame.chunks_exact(stride).enumerate() {
        let pad = if index < height { 16 } else { 128 };
        assert!(row[image.width() as usize..].iter().all(|&x| x == pad));
    }
    frame.to_vec()
}

fn check_kernels(image: &RgbaImage, stride: usize) -> Vec<u8> {
    let expected = render(image, stride, Some(scalar));
    let check = |name: &str, actual: &[u8]| {
        if let Some(i) = zip(&expected, actual).position(|(a, b)| a != b) {
            panic!(
                "{name} {:?}, stride {stride}, byte {i}: {} != {}",
                image.dimensions(),
                actual[i],
                expected[i]
            );
        }
    };
    let actual = render(image, stride, None);
    check("dispatch", &actual);
    // Exercise SSE2 even on AVX2 hosts, including widths smaller than a vector.
    #[cfg(target_arch = "x86_64")]
    for (name, kernel) in [("sse2", x86_64::sse2()), ("avx2", x86_64::avx2())] {
        if let Some(kernel) = kernel {
            check(name, &render(image, stride, Some(kernel)));
        }
    }
    actual
}

#[test]
fn nv12_preserves_row_order_and_averages_chroma_without_alpha_or_padding() {
    let red = [255, 0, 0, 0];
    let green = [0, 255, 0, 255];
    let blue = [0, 0, 255, 255];
    let white = [255; 4];
    let top = [red, red, blue, blue, red, green];
    let bottom = [red, red, blue, blue, blue, white];
    let image = RgbaImage::from_raw(6, 2, [top.concat(), bottom.concat()].concat()).unwrap();
    let bytes = check_kernels(&image, 8);
    assert_eq!(bytes[..8], [63, 63, 32, 32, 63, 173, 16, 16]);
    assert_eq!(bytes[8..16], [63, 63, 32, 32, 32, 235, 16, 16]);
    assert_eq!(bytes[16..], [102, 240, 240, 118, 128, 128, 128, 128]);
}

#[test]
fn kernels_match_scalar_at_block_edges_and_odd_pitches() {
    for width in (2..=34)
        .step_by(2)
        .chain([62, 64, 66, 638, 1378, 1918, 3838, 3842, 4096])
    {
        let image = pattern(width, 6);
        for padding in [0, 1, 7, 32] {
            check_kernels(&image, width as usize + padding);
        }
    }
    check_kernels(&pattern(2, 2), 2);
}

#[test]
fn full_4k_frame_matches_scalar() {
    check_kernels(&pattern(3840, 2160), 3840);
}

#[test]
fn rounds_once_at_luma_and_signed_chroma_half_steps() {
    let black = [0; 4];
    let top = [
        [17, 0, 235, 0],
        black,
        [17, 0, 236, 255],
        black,
        [218, 235, 0, 0],
        black,
        [218, 235, 1, 255],
        black,
        [32, 0, 187, 0],
        [32, 0, 188, 255],
        black,
        [255; 4],
        [0, 0, 5, 0],
        black,
        [5, 0, 0, 0],
        black,
    ];
    let image = RgbaImage::from_raw(16, 2, [top.concat(), [black; 16].concat()].concat()).unwrap();
    let bytes = check_kernels(&image, 16);
    assert_eq!(bytes[8..12], [33, 34, 16, 235]);
    // V products are -32768, -33428, 32768 and 32108 before the rounding bias.
    assert_eq!(bytes[32..40], [153, 128, 153, 127, 103, 129, 103, 128]);
    // Rounding the RGB average first would lose both one-step chroma changes.
    assert_eq!(bytes[44..48], [129, 128, 128, 129]);
}

#[test]
fn limited_range_endpoints_ignore_alpha() {
    let colors = [
        [0, 0, 0],
        [255, 255, 255],
        [255, 0, 0],
        [0, 255, 255],
        [0, 255, 0],
        [255, 0, 255],
        [0, 0, 255],
        [255, 255, 0],
    ];
    let image = RgbaImage::from_fn(16, 2, |x, y| {
        let [r, g, b] = colors[x as usize / 2];
        let alpha = if (x + y) & 1 == 0 { 0 } else { 255 };
        Rgba([r, g, b, alpha])
    });
    let bytes = check_kernels(&image, 16);
    assert_eq!(
        bytes[..16],
        [16, 16, 235, 235, 63, 63, 188, 188, 173, 173, 78, 78, 32, 32, 219, 219]
    );
    assert_eq!(bytes[..16], bytes[16..32]);
    assert_eq!(
        bytes[32..],
        [128, 128, 128, 128, 102, 240, 154, 16, 42, 26, 214, 230, 240, 118, 16, 138]
    );
}
