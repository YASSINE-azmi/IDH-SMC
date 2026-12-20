//! The licensed test corpus round-trips bit-exactly in every scan order, with
//! and without the color transform.

use idh_smc::__private::compress_with_scan;
use idh_smc::image::{ImageView, decompress};
use std::path::PathBuf;

fn corpus() -> Vec<(String, image::DynamicImage)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/corpus");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("tests/data/corpus exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, image::open(&p).unwrap())
        })
        .collect()
}

#[test]
fn corpus_round_trips_bit_exact() {
    let images = corpus();
    assert!(images.len() >= 8, "corpus has {} images", images.len());
    for (name, img) in images {
        let (owned_gray, owned_rgb);
        let view = if img.color().channel_count() == 1 {
            owned_gray = img.to_luma8();
            ImageView::luma8(owned_gray.width(), owned_gray.height(), owned_gray.as_raw()).unwrap()
        } else {
            owned_rgb = img.to_rgb8();
            ImageView::rgb8(owned_rgb.width(), owned_rgb.height(), owned_rgb.as_raw()).unwrap()
        };
        for scan in 0..3 {
            for rct in [false, true] {
                let packed = compress_with_scan(&view, scan, rct).unwrap();
                let out = decompress(&packed).unwrap();
                assert_eq!(out.data, view.data(), "{name} scan {scan} rct {rct}");
            }
        }
    }
}
