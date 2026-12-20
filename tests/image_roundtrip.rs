//! Round trips and failure modes of the lossless image codec.

use idh_smc::Error;
use idh_smc::image::{Channels, ImageView, OwnedImage, compress, decompress};
use proptest::prelude::*;

fn random_image(w: u32, h: u32, rgb: bool, seed: u64) -> OwnedImage {
    let channels = if rgb { Channels::Rgb8 } else { Channels::Luma8 };
    let mut s = seed | 1;
    // Smooth-ish content (a drifting walk) plus noise, so both paths of the
    // coder get exercised.
    let mut level: i32 = 128;
    let data = (0..w as usize * h as usize * channels.count())
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            level = (level + (s % 9) as i32 - 4).clamp(0, 255);
            if s % 5 == 0 {
                (s >> 8) as u8
            } else {
                level as u8
            }
        })
        .collect();
    OwnedImage {
        width: w,
        height: h,
        channels,
        data,
    }
}

fn gradient(w: u32, h: u32) -> OwnedImage {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            data.extend([(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8]);
        }
    }
    OwnedImage {
        width: w,
        height: h,
        channels: Channels::Rgb8,
        data,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn random_images_round_trip(w in 1u32..300, h in 1u32..300, rgb: bool, seed: u64) {
        let img = random_image(w, h, rgb, seed);
        let packed = compress(&img.view()).unwrap();
        prop_assert_eq!(decompress(&packed).unwrap(), img);
    }

    #[test]
    fn corrupt_data_never_panics(data in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = decompress(&data);
    }

    #[test]
    fn corrupted_payload_is_an_error_not_wrong_pixels(seed: u64, pos in 0usize..10_000, bit in 0u8..8) {
        let img = random_image(40, 30, true, seed);
        let mut packed = compress(&img.view()).unwrap();
        let i = pos % packed.len();
        packed[i] ^= 1 << bit;
        if let Ok(out) = decompress(&packed) {
            prop_assert_eq!(out, img);
        }
    }
}

#[test]
fn tiny_header_claiming_a_huge_image_is_rejected_before_decoding() {
    // A valid header for a 4096 x 4096 RGB image with no coefficient data.
    let img = random_image(1, 1, true, 3);
    let mut packed = compress(&img.view()).unwrap();
    packed.truncate(17);
    packed[5..9].copy_from_slice(&[0x00, 0x10, 0x00, 0x10]);
    packed.extend([0u8; 16]);
    // Rejected from the header alone, before any allocation.
    assert!(matches!(decompress(&packed), Err(Error::Corrupt(_))));
}

#[test]
fn largest_all_zero_image_still_decodes() {
    // The most compressible valid image must stay under the size guard.
    let img = OwnedImage {
        width: 4096,
        height: 4096,
        channels: Channels::Luma8,
        data: vec![0; 4096 * 4096],
    };
    let packed = compress(&img.view()).unwrap();
    assert_eq!(decompress(&packed).unwrap(), img);
}

#[test]
fn gradient_compresses_well() {
    let img = gradient(64, 64);
    let len = compress(&img.view()).unwrap().len();
    assert!(len < 64 * 64 * 3 / 8, "{len} bytes");
}

#[test]
fn single_pixel_images_round_trip() {
    for (channels, data) in [
        (Channels::Luma8, vec![7]),
        (Channels::Rgb8, vec![1, 2, 255]),
    ] {
        let img = OwnedImage {
            width: 1,
            height: 1,
            channels,
            data,
        };
        assert_eq!(decompress(&compress(&img.view()).unwrap()).unwrap(), img);
    }
}

#[test]
fn wrong_buffer_length_is_invalid_input() {
    assert!(matches!(
        ImageView::rgb8(4, 4, &[0; 10]),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        ImageView::luma8(0, 4, &[]),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn truncated_stream_is_an_error_or_exact() {
    let img = random_image(32, 32, false, 9);
    let packed = compress(&img.view()).unwrap();
    // Cutting into the header always fails.
    for cut in [0, 5, 16] {
        assert!(decompress(&packed[..cut]).is_err(), "cut at {cut}");
    }
    // Cutting the coefficient stream either fails or, when only flush bytes were
    // lost, still yields the exact image: never different pixels.
    for cut in 17..packed.len() {
        if let Ok(out) = decompress(&packed[..cut]) {
            assert_eq!(out, img, "cut at {cut}");
        }
    }
    assert!(decompress(&packed[..packed.len() / 2]).is_err());
}

#[test]
fn tiny_image_bytes_are_pinned() {
    // FORMAT.md §9 quotes these bytes; any change to them is a format change.
    let pixels = [0u8, 64, 128, 255];
    let packed = compress(&ImageView::luma8(2, 2, &pixels).unwrap()).unwrap();
    let hex: String = packed.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        hex,
        "494448490102000200010000021a255f470060ff7d98b6521eac67b13277bcb0"
    );
    assert_eq!(decompress(&packed).unwrap().data, pixels);
}

#[test]
fn size_guard_boundary_is_exact() {
    // 64 x 64 gray = 4096 samples needs at least ceil(4096 / 1024) = 4 stream bytes.
    let img = random_image(1, 1, false, 5);
    let mut header = compress(&img.view()).unwrap();
    header.truncate(17);
    header[5..9].copy_from_slice(&[64, 0, 64, 0]);
    header[11] = 0; // no wavelet levels, so the level check passes
    let guard = |stream_len: usize| {
        let mut p = header.clone();
        p.extend(vec![0u8; stream_len]);
        decompress(&p)
    };
    assert!(matches!(
        guard(3),
        Err(Error::Corrupt("image size too large for its data"))
    ));
    // Exactly at the bound the guard lets it through; decoding then fails later.
    assert!(!matches!(
        guard(4),
        Err(Error::Corrupt("image size too large for its data"))
    ));
}
