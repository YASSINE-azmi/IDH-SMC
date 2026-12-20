//! Robustness gates for the photo decoder: each simulated condition must
//! decode at least 95 % of its photos, and no photo may ever decode to wrong
//! data. Set `IDH_FAST=1` to run 10 trials per condition instead of 60.

#![cfg(all(feature = "vision", feature = "simulate"))]

use idh_smc::simulate::{Distortion, trial};
use idh_smc::{EccLevel, Encoder, LumaView, Matrix, RenderOptions, Version, decode_photo};
use proptest::prelude::*;

fn trials() -> u64 {
    if std::env::var_os("IDH_FAST").is_some() {
        10
    } else {
        60
    }
}

fn payload(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))
        .collect()
}

fn code(version: u8, ecc: EccLevel, data: &[u8]) -> Matrix {
    Encoder::new()
        .version(Version::new(version).unwrap())
        .ecc(ecc)
        .encode_bytes(data)
        .unwrap()
}

/// Runs `n` trials with the rotation varying per seed; panics if a decode is
/// ever wrong and returns how many decoded exactly.
fn run(m: &Matrix, data: &[u8], d: &Distortion, n: u64) -> u64 {
    (0..n)
        .filter(|&seed| {
            let d = Distortion {
                rotate_deg: (seed * 37 % 360) as f32,
                ..*d
            };
            let out = trial(m, data, &d, 1000 + seed);
            if let Some(got) = &out.decoded {
                assert_eq!(
                    got.payload, data,
                    "wrong data decoded with seed {seed}: {d:?}"
                );
            }
            out.exact
        })
        .count() as u64
}

fn assert_rate_with(version: u8, ecc: EccLevel, d: Distortion, min: f64) {
    // 120 bytes fit a version 10 code at every level (High holds 131).
    let data = payload(if version == 80 { 6000 } else { 120 }, version);
    let m = code(version, ecc, &data);
    let n = trials();
    let ok = run(&m, &data, &d, n);
    assert!(ok as f64 >= min * n as f64, "{ok}/{n} decoded for {d:?}");
}

fn assert_rate(d: Distortion, min: f64) {
    assert_rate_with(10, EccLevel::Medium, d, min);
}

#[test]
fn tilt_45() {
    assert_rate(
        Distortion {
            tilt_deg: 45.0,
            ..Distortion::default()
        },
        0.95,
    );
}

#[test]
fn v80_tilt_30() {
    let d = Distortion {
        tilt_deg: 30.0,
        px_per_module: 6.0,
        ..Distortion::default()
    };
    assert_rate_with(80, EccLevel::Medium, d, 0.95);
}

#[test]
fn blur_1_5_at_5px() {
    assert_rate(
        Distortion {
            blur_sigma: 1.5,
            px_per_module: 5.0,
            ..Distortion::default()
        },
        0.95,
    );
}

#[test]
fn salt_pepper_10() {
    assert_rate(
        Distortion {
            salt_pepper: 0.10,
            ..Distortion::default()
        },
        0.95,
    );
}

#[test]
fn occlusion_20_high() {
    assert_rate_with(
        10,
        EccLevel::High,
        Distortion {
            occlusion: 0.20,
            ..Distortion::default()
        },
        0.95,
    );
}

#[test]
fn occlusion_10_quartile() {
    let d = Distortion {
        occlusion: 0.10,
        ..Distortion::default()
    };
    assert_rate_with(10, EccLevel::Quartile, d, 0.95);
}

#[test]
fn occlusion_5_medium() {
    assert_rate(
        Distortion {
            occlusion: 0.05,
            ..Distortion::default()
        },
        0.95,
    );
}

#[test]
fn gradient_40() {
    assert_rate(
        Distortion {
            gradient: 0.40,
            ..Distortion::default()
        },
        0.95,
    );
}

#[test]
fn jpeg_q70() {
    assert_rate(
        Distortion {
            jpeg_quality: Some(70),
            ..Distortion::default()
        },
        0.95,
    );
}

#[test]
fn v80_quarter_of_24mp() {
    let data = payload(6000, 80);
    let m = code(80, EccLevel::Medium, &data);
    let d = Distortion {
        canvas: Some((5657, 4243)),
        code_fraction: Some(0.25),
        ..Distortion::default()
    };
    let n = if std::env::var_os("IDH_FAST").is_some() {
        4
    } else {
        20
    };
    let ok = run(&m, &data, &d, n);
    assert!(ok * 20 >= n * 19, "{ok}/{n} decoded");
}

#[test]
fn never_wrong_data() {
    // Harsh conditions where many photos fail: a failure must be a miss,
    // never a decode with wrong data (`run` asserts it on every trial).
    let data = payload(120, 7);
    let m = code(10, EccLevel::Low, &data);
    for d in [
        Distortion {
            occlusion: 0.30,
            ..Distortion::default()
        },
        Distortion {
            salt_pepper: 0.25,
            ..Distortion::default()
        },
        Distortion {
            blur_sigma: 2.5,
            px_per_module: 4.0,
            jpeg_quality: Some(30),
            ..Distortion::default()
        },
        Distortion {
            tilt_deg: 70.0,
            noise_sigma: 25.0,
            ..Distortion::default()
        },
    ] {
        run(&m, &data, &d, trials());
    }
}

fn noise(w: u32, h: u32, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..w as usize * h as usize)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 56) as u8
        })
        .collect()
}

#[test]
fn photo_without_code_is_empty_ok() {
    let px = noise(640, 480, 3);
    assert!(
        decode_photo(&LumaView::new(640, 480, &px).unwrap())
            .unwrap()
            .is_empty()
    );
    let flat = vec![200u8; 640 * 480];
    assert!(
        decode_photo(&LumaView::new(640, 480, &flat).unwrap())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn code_cut_at_edge_is_skipped() {
    let m = Encoder::new().encode_bytes(&payload(100, 1)).unwrap();
    let img = m.render(&RenderOptions::default());
    // Keep the right 60 % of the code: 40 % falls outside the canvas.
    let cut = img.width * 2 / 5;
    let (w, h) = (img.width - cut + 40, img.height);
    let mut px = vec![255u8; (w * h) as usize];
    for y in 0..h {
        for x in cut..img.width {
            px[(y * w + x - cut) as usize] = img.data[(y * img.width + x) as usize];
        }
    }
    assert!(
        decode_photo(&LumaView::new(w, h, &px).unwrap())
            .unwrap()
            .is_empty()
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn random_photos_never_panic(w in 1u32..400, h in 1u32..400, seed: u64) {
        let px = noise(w, h, seed);
        let _ = decode_photo(&LumaView::new(w, h, &px).unwrap());
    }
}
