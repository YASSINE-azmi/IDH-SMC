//! Prints compression results on the test corpus as Markdown tables:
//! scan order × color transform per image, and the card image budgets.
//!
//! Run with `cargo run --release --example compression_report`.

use idh_smc::__private::compress_with_scan;
use idh_smc::image::{ImageView, compress};
use image::imageops::FilterType;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/corpus");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    files.sort();

    println!("### Scan order and color transform (bytes; ratio vs raw)\n");
    println!("| Image | Size | Raw | Raster | Morton | Hilbert | Hilbert, no RCT |");
    println!("|---|---|---|---|---|---|---|");
    for path in &files {
        let img = image::open(path).unwrap();
        let name = path.file_stem().unwrap().to_string_lossy();
        let gray = img.color().channel_count() == 1;
        let (data, ch) = if gray {
            (img.to_luma8().into_raw(), 1)
        } else {
            (img.to_rgb8().into_raw(), 3)
        };
        let (w, h) = (img.width(), img.height());
        let view = if ch == 1 {
            ImageView::luma8(w, h, &data).unwrap()
        } else {
            ImageView::rgb8(w, h, &data).unwrap()
        };
        let raw = data.len();
        let size = |scan, rct| compress_with_scan(&view, scan, rct).unwrap().len();
        let cell = |n: usize| format!("{n} ({:.2}:1)", raw as f64 / n as f64);
        let rct = !gray;
        println!(
            "| {name} | {w}×{h}{} | {raw} | {} | {} | {} | {} |",
            if gray { " gray" } else { "" },
            cell(size(0, rct)),
            cell(size(1, rct)),
            cell(size(2, rct)),
            if gray {
                "—".to_string()
            } else {
                cell(size(2, false))
            }
        );
    }

    println!("\n### Card image budgets (compressed bytes, default settings)\n");
    println!("| Image | Kind | Side | Raw | Compressed |");
    println!("|---|---|---|---|---|");
    for path in &files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let img = image::open(path).unwrap();
        let (kind, sides, gray): (&str, &[u32], bool) = if name.starts_with("portrait-") {
            ("portrait RGB", &[48, 56, 64], false)
        } else if name.starts_with("xray-") {
            ("medical gray", &[64, 80, 96], true)
        } else {
            continue;
        };
        let s = img.width().min(img.height());
        let square = img.crop_imm((img.width() - s) / 2, (img.height() - s) / 2, s, s);
        for &side in sides {
            let small = square.resize_exact(side, side, FilterType::Lanczos3);
            let (data, raw) = if gray {
                let d = small.to_luma8().into_raw();
                let n = d.len();
                (d, n)
            } else {
                let d = small.to_rgb8().into_raw();
                let n = d.len();
                (d, n)
            };
            let view = if gray {
                ImageView::luma8(side, side, &data).unwrap()
            } else {
                ImageView::rgb8(side, side, &data).unwrap()
            };
            let n = compress(&view).unwrap().len();
            println!("| {name} | {kind} | {side} | {raw} | {n} |");
        }
    }
}
