//! Phone photos of printed codes decode to the exact payload.
//!
//! The pages come from `examples/real_photo_kit.rs`, printed on office paper
//! and photographed by hand with a Samsung Galaxy A27. The photos in
//! `tests/data/real` are scaled to 3000 pixels and carry no metadata.
#![cfg(feature = "vision")]

use idh_smc::{LumaView, decode_photo, rgb_to_luma};
use sha2::{Digest, Sha256};

const STANDARD: &str = "56dedde203f700a43b1b60b8e24005f08307d9ece38cfb6051293e2eeb775141";
const HIGH: &str = "f125a0bf6ae6f252497706b0a71eac170e21cdca9d443ca61ceb71aef3729618";
const FULL: &str = "9d49b0aef5c7a45a1131bacee9a5c68d73135941d2860b69212a65b55f751208";

#[test]
fn every_real_photo_decodes() {
    let photos = [
        ("1-clean", STANDARD),
        ("2-tilted", STANDARD),
        ("3-covered", HIGH),
        ("4-full-clean", FULL),
        ("5-full-tilted", FULL),
        ("6-full-shadow", FULL),
    ];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/real");
    let mut failed = Vec::new();
    for (name, sha256) in photos {
        let rgb = image::open(dir.join(name).with_extension("jpg"))
            .unwrap()
            .to_rgb8();
        let gray = rgb_to_luma(rgb.as_raw());
        let view = LumaView::new(rgb.width(), rgb.height(), &gray).unwrap();
        let payloads: Vec<String> = decode_photo(&view)
            .unwrap()
            .iter()
            .map(|d| {
                Sha256::digest(&d.decoded.payload)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect()
            })
            .collect();
        if payloads != [sha256] {
            failed.push((name, payloads));
        }
    }
    assert!(failed.is_empty(), "not decoded: {failed:?}");
}
