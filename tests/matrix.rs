//! Encoding and decoding matrices through the public API.

use idh_smc::image::{Channels, ImageView, OwnedImage, decompress};
use idh_smc::{EccLevel, Encoder, Error, Matrix, PayloadKind, Version, decode_matrix};
use proptest::prelude::*;

fn ecc_from(i: u8) -> EccLevel {
    [
        EccLevel::Low,
        EccLevel::Medium,
        EccLevel::Quartile,
        EccLevel::High,
    ][usize::from(i % 4)]
}

fn flip(m: &Matrix, positions: &[(usize, usize)]) -> Matrix {
    let s = m.size();
    let mut modules = m.modules().to_vec();
    for &(x, y) in positions {
        modules[y * s + x] ^= true;
    }
    Matrix::from_modules(s, modules).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn bytes_round_trip(data in prop::collection::vec(any::<u8>(), 0..3000), ecc in 0u8..4) {
        let m = Encoder::new().ecc(ecc_from(ecc)).encode_bytes(&data).unwrap();
        let d = decode_matrix(&m).unwrap();
        prop_assert_eq!(d.payload, data);
        prop_assert_eq!(d.kind, PayloadKind::Bytes);
        prop_assert_eq!(d.ecc, ecc_from(ecc));
        prop_assert_eq!(d.corrected_symbols, 0);
    }

    #[test]
    fn survives_damage_blobs(seed: u64) {
        // ECC High, 2 KB payload, three square blobs flipping about 12 % of all modules.
        let data: Vec<u8> = (0..2048).map(|i| (i * 31 + seed as usize) as u8).collect();
        let m = Encoder::new().ecc(EccLevel::High).encode_bytes(&data).unwrap();
        let s = m.size();
        let side = ((s * s) as f64 * 0.04).sqrt() as usize;
        let mut blob = Vec::new();
        for k in 0..3usize {
            let x0 = ((seed as usize >> (8 * k)) % (s - side)).max(1);
            let y0 = ((seed as usize >> (8 * k + 4)) % (s - side)).max(1);
            for y in y0..y0 + side {
                for x in x0..x0 + side {
                    blob.push((x, y));
                }
            }
        }
        let d = decode_matrix(&flip(&m, &blob));
        if let Ok(d) = d {
            prop_assert_eq!(d.payload, data);
        } else {
            // Blobs hitting both format copies or a fiducial may make the code
            // unreadable, but it must never decode to different data.
            let unreadable = matches!(d, Err(Error::Corrupt(_) | Error::TooDamaged { .. }));
            prop_assert!(unreadable);
        }
    }

    #[test]
    fn random_grids_never_panic(v in 1u8..20, seed: u64) {
        let size = Version::new(v).unwrap().size();
        let mut s = seed | 1;
        let modules = (0..size * size).map(|_| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s & 1 == 1 }).collect();
        let _ = decode_matrix(&Matrix::from_modules(size, modules).unwrap());
    }
}

#[test]
fn damage_within_capacity_is_always_corrected() {
    // Deterministic: 12 % of data modules flipped in three blobs away from the
    // format areas, at ECC High.
    let data = vec![0x5Au8; 2048];
    let m = Encoder::new()
        .ecc(EccLevel::High)
        .encode_bytes(&data)
        .unwrap();
    let s = m.size();
    let side = ((s * s) as f64 * 0.04).sqrt() as usize;
    let mut blob = Vec::new();
    for (x0, y0) in [(s / 4, s / 4), (s / 2, s / 2 + 5), (s / 2 + 10, s / 5)] {
        for y in y0..(y0 + side).min(s - 1) {
            for x in x0..(x0 + side).min(s - 1) {
                blob.push((x, y));
            }
        }
    }
    let d = decode_matrix(&flip(&m, &blob)).unwrap();
    assert_eq!(d.payload, data);
    assert!(d.corrected_symbols > 0);
}

#[test]
fn too_large_reports_sizes() {
    let e = Encoder::new().encode_bytes(&vec![0; 200_000]).unwrap_err();
    assert!(matches!(e, Error::PayloadTooLarge { needed, available } if needed > available));
}

#[test]
fn max_version_is_respected() {
    let six_kb = vec![1u8; 6000];
    let v50 = Version::new(50).unwrap();
    assert!(matches!(
        Encoder::new().max_version(v50).encode_bytes(&six_kb),
        Err(Error::PayloadTooLarge { .. })
    ));
    let m = Encoder::new()
        .max_version(Version::new(80).unwrap())
        .encode_bytes(&six_kb)
        .unwrap();
    assert!(m.version().number() > 50);
    // The smallest version that fits is chosen.
    let below = Version::new(m.version().number() - 1).unwrap();
    assert!(Encoder::capacity(EccLevel::Medium, below) < 6000);
    assert!(Encoder::capacity(EccLevel::Medium, m.version()) >= 6000);
}

#[test]
fn fixed_version_is_used() {
    let v = Version::new(12).unwrap();
    let m = Encoder::new().version(v).encode_bytes(b"hi").unwrap();
    assert_eq!(m.version(), v);
}

#[test]
fn image_payload_round_trip() {
    let mut data = Vec::new();
    for y in 0..48u32 {
        for x in 0..48u32 {
            data.extend([(x * 5) as u8, (y * 5) as u8, ((x + y) * 2) as u8]);
        }
    }
    let img = OwnedImage {
        width: 48,
        height: 48,
        channels: Channels::Rgb8,
        data,
    };
    let m = Encoder::new()
        .encode_image(&ImageView::rgb8(48, 48, &img.data).unwrap())
        .unwrap();
    let d = decode_matrix(&m).unwrap();
    assert_eq!(d.kind, PayloadKind::Image);
    assert_eq!(decompress(&d.payload).unwrap(), img);
}
