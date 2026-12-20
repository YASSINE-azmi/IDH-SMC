//! Reporting suite: success rates beyond the gates, and decode time on large
//! photos. Prints a table instead of asserting. Run it with
//! `cargo test --release --all-features --test vision_report -- --ignored --nocapture`.

#![cfg(all(feature = "vision", feature = "simulate"))]

use idh_smc::simulate::{Distortion, photograph, trial};
use idh_smc::{EccLevel, Encoder, LumaView, Matrix, Version, decode_photo};
use std::time::{Duration, Instant};

const TRIALS: u64 = 40;

fn code(version: u8, ecc: EccLevel, data: &[u8]) -> Matrix {
    Encoder::new()
        .version(Version::new(version).unwrap())
        .ecc(ecc)
        .encode_bytes(data)
        .unwrap()
}

fn rate(name: &str, version: u8, ecc: EccLevel, d: Distortion) {
    let len = if version == 80 { 6000 } else { 120 };
    let data: Vec<u8> = (0..len).map(|i| (i * 31 + 7) as u8).collect();
    let m = code(version, ecc, &data);
    let ok = (0..TRIALS)
        .filter(|&s| {
            let d = Distortion {
                rotate_deg: (s * 37 % 360) as f32,
                ..d
            };
            trial(&m, &data, &d, 5000 + s).exact
        })
        .count();
    println!("| {name} | V{version} {ecc:?} | {ok}/{TRIALS} |");
}

fn median_time(name: &str, canvas: (u32, u32)) {
    let data: Vec<u8> = (0..6000).map(|i| (i * 13 + 1) as u8).collect();
    let m = code(80, EccLevel::Medium, &data);
    let mut times: Vec<Duration> = (0..5)
        .map(|s| {
            let d = Distortion {
                canvas: Some(canvas),
                code_fraction: Some(0.3),
                ..Distortion::default()
            };
            let p = photograph(&m, &d, 9000 + s);
            let img = LumaView::new(p.width, p.height, &p.gray).unwrap();
            let start = Instant::now();
            let found = decode_photo(&img).unwrap();
            let took = start.elapsed();
            assert!(
                found.iter().any(|f| f.decoded.payload == data),
                "{name}: not decoded"
            );
            took
        })
        .collect();
    times.sort();
    println!(
        "| {name} ({}×{}) | V80 Medium | {:.0} ms |",
        canvas.0,
        canvas.1,
        times[2].as_secs_f64() * 1e3
    );
}

#[test]
#[ignore = "slow reporting suite; run with --ignored at group checks and before release"]
fn report() {
    let base = Distortion::default();
    println!("| Condition | Code | Decoded |\n|---|---|---|");
    rate(
        "tilt 60°",
        10,
        EccLevel::Medium,
        Distortion {
            tilt_deg: 60.0,
            ..base
        },
    );
    rate(
        "tilt 75°",
        10,
        EccLevel::Medium,
        Distortion {
            tilt_deg: 75.0,
            ..base
        },
    );
    rate(
        "tilt 45°",
        80,
        EccLevel::Medium,
        Distortion {
            tilt_deg: 45.0,
            ..base
        },
    );
    rate(
        "occlusion 30 %",
        10,
        EccLevel::High,
        Distortion {
            occlusion: 0.30,
            ..base
        },
    );
    rate(
        "occlusion 40 %",
        10,
        EccLevel::High,
        Distortion {
            occlusion: 0.40,
            ..base
        },
    );
    rate(
        "combined mild (tilt 25°, blur 1, noise 8, gradient 20 %, JPEG 80)",
        10,
        EccLevel::Medium,
        Distortion {
            tilt_deg: 25.0,
            blur_sigma: 1.0,
            noise_sigma: 8.0,
            gradient: 0.2,
            jpeg_quality: Some(80),
            ..base
        },
    );
    println!("\n| Photo | Code | Median decode time |\n|---|---|---|");
    median_time("12 MP", (4000, 3000));
    median_time("48 MP", (8000, 6000));
}
