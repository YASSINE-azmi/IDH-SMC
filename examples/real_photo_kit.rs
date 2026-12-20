//! Writes a printable test kit for checking the decoder on real phone photos:
//! three 600 dpi page PNGs, `expected.json` and `PRINT.txt`.
//!
//! ```text
//! cargo run --release --example real_photo_kit -- <out_dir>
//! ```
//!
//! - page 1: a corpus portrait at ECC Medium, the smallest version up to 65;
//! - page 2: the same portrait at ECC High, shrunk until it fits;
//! - page 3: a grayscale X-ray at ECC Quartile, version 80.

use idh_smc::image::ImageView;
use idh_smc::{
    EccLevel, Encoder, LumaView, Matrix, RenderOptions, Version, decode_matrix, decode_photo,
};
use image::imageops::FilterType;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const DPI: f64 = 600.0;
/// 13 pixels at 600 dpi: a 0.550 mm module, inside the 0.55–0.65 mm range.
const MODULE_PX: u32 = 13;
const QUIET: u32 = 4;
const PORTRAIT: &str = "portrait-sally-ride.png";
const XRAY: &str = "xray-chest-pa.png";

type Res<T> = Result<T, Box<dyn Error>>;

/// A square, Lanczos-resized crop of a corpus image, as stored on cards.
fn card_image(name: &str, side: u32, gray: bool) -> Res<(Vec<u8>, bool)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/corpus")
        .join(name);
    let img = image::open(path)?;
    let s = img.width().min(img.height());
    let small = img
        .crop_imm((img.width() - s) / 2, (img.height() - s) / 2, s, s)
        .resize_exact(side, side, FilterType::Lanczos3);
    Ok(if gray {
        (small.to_luma8().into_raw(), true)
    } else {
        (small.to_rgb8().into_raw(), false)
    })
}

struct Choice {
    label: &'static str,
    side: u32,
    gray: bool,
    max_version: u8,
}

struct Page {
    file: String,
    matrix: Matrix,
    ecc: EccLevel,
    image: String,
    side: u32,
    gray: bool,
    sha256: String,
    paper: &'static str,
}

/// Encodes the first choice that fits.
fn encode_first(
    file: &str,
    name: &str,
    ecc: EccLevel,
    choices: &[Choice],
    exact_version: Option<u8>,
) -> Res<Page> {
    for c in choices {
        let (px, gray) = card_image(name, c.side, c.gray)?;
        let view = if gray {
            ImageView::luma8(c.side, c.side, &px)?
        } else {
            ImageView::rgb8(c.side, c.side, &px)?
        };
        let enc = Encoder::new().ecc(ecc);
        let enc = match exact_version {
            Some(v) => enc.version(Version::new(v)?),
            None => enc.max_version(Version::new(c.max_version)?),
        };
        match enc.encode_image(&view) {
            Ok(matrix) => {
                let payload = decode_matrix(&matrix)?.payload;
                let sha256 = Sha256::digest(&payload)
                    .iter()
                    .fold(String::new(), |mut s, b| {
                        let _ = write!(s, "{b:02x}");
                        s
                    });
                println!(
                    "{file}: {} ({} bytes) at version {}",
                    c.label,
                    payload.len(),
                    matrix.version().number()
                );
                return Ok(Page {
                    file: file.to_owned(),
                    paper: paper_for(&matrix),
                    matrix,
                    ecc,
                    image: name.to_owned(),
                    side: c.side,
                    gray,
                    sha256,
                });
            }
            Err(e) => println!("{file}: {} does not fit ({e})", c.label),
        }
    }
    Err(format!("{file}: no option fits").into())
}

/// A5 when the code and its quiet zone fit 138 mm, else A4.
fn paper_for(m: &Matrix) -> &'static str {
    let mm = f64::from(m.size() as u32 + 2 * QUIET) * f64::from(MODULE_PX) * 25.4 / DPI;
    if mm <= 138.0 { "A5" } else { "A4" }
}

/// Renders the code centered on a white page and writes it as a 600 dpi PNG.
fn write_page(dir: &Path, page: &Page) -> Res<()> {
    let (w_mm, h_mm) = if page.paper == "A5" {
        (148.0, 210.0)
    } else {
        (210.0, 297.0)
    };
    let (pw, ph) = ((w_mm / 25.4 * DPI) as u32, (h_mm / 25.4 * DPI) as u32);
    let code = page.matrix.render(&RenderOptions {
        module_px: MODULE_PX,
        quiet_zone: QUIET,
        ..RenderOptions::default()
    });
    assert!(
        code.width <= pw && code.height <= ph,
        "code larger than the page"
    );
    let mut px = vec![255u8; pw as usize * ph as usize];
    let (ox, oy) = ((pw - code.width) / 2, (ph - code.height) / 2);
    for y in 0..code.height {
        let row = &code.data[(y * code.width) as usize..((y + 1) * code.width) as usize];
        let at = ((oy + y) * pw + ox) as usize;
        px[at..at + code.width as usize].copy_from_slice(row);
    }

    // Each page must decode from its own pixels before it is printed.
    let found = decode_photo(&LumaView::new(pw, ph, &px)?)?;
    let want = decode_matrix(&page.matrix)?.payload;
    assert!(
        found.len() == 1 && found[0].decoded.payload == want,
        "{} does not decode",
        page.file
    );

    let file = std::fs::File::create(dir.join(&page.file))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pw, ph);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    let ppm = (DPI / 0.0254).round() as u32;
    enc.set_pixel_dims(Some(png::PixelDimensions {
        xppu: ppm,
        yppu: ppm,
        unit: png::Unit::Meter,
    }));
    enc.write_header()?.write_image_data(&px)?;
    Ok(())
}

fn main() -> Res<()> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: real_photo_kit <out_dir>")?,
    );
    std::fs::create_dir_all(&dir)?;
    let rgb = |label, side, max_version| Choice {
        label,
        side,
        gray: false,
        max_version,
    };
    let pages = [
        encode_first(
            "page1-standard-m.png",
            PORTRAIT,
            EccLevel::Medium,
            &[
                rgb("64×64 RGB", 64, 65),
                rgb("56×56 RGB", 56, 65),
                rgb("48×48 RGB", 48, 65),
            ],
            None,
        )?,
        encode_first(
            "page2-standard-h.png",
            PORTRAIT,
            EccLevel::High,
            &[
                rgb("64×64 RGB", 64, 65),
                rgb("48×48 RGB", 48, 65),
                Choice {
                    label: "48×48 grayscale",
                    side: 48,
                    gray: true,
                    max_version: 65,
                },
                rgb("48×48 RGB up to version 80", 48, 80),
            ],
            None,
        )?,
        encode_first(
            "page3-full.png",
            XRAY,
            EccLevel::Quartile,
            &[Choice {
                label: "96×96 grayscale",
                side: 96,
                gray: true,
                max_version: 80,
            }],
            Some(80),
        )?,
    ];

    let mut json = String::from("{\n  \"module_mm\": ");
    let _ = write!(
        json,
        "{:.3},\n  \"pages\": [\n",
        f64::from(MODULE_PX) * 25.4 / DPI
    );
    for (i, p) in pages.iter().enumerate() {
        write_page(&dir, p)?;
        let _ = writeln!(
            json,
            "    {{ \"file\": \"{}\", \"paper\": \"{}\", \"version\": {}, \"ecc\": \"{:?}\", \"image\": \"{}\", \"side\": {}, \"channels\": \"{}\", \"payload_sha256\": \"{}\" }}{}",
            p.file,
            p.paper,
            p.matrix.version().number(),
            p.ecc,
            p.image,
            p.side,
            if p.gray { "gray" } else { "rgb" },
            p.sha256,
            if i + 1 < pages.len() { "," } else { "" }
        );
    }
    json.push_str("  ]\n}\n");
    std::fs::write(dir.join("expected.json"), json)?;

    let mut print = String::from(
        "Print each page at actual size (100 %, no \"fit to page\"), on plain white office paper.\n\
         Each PNG is tagged 600 dpi; check that a module measures about 0.55 mm.\n\n",
    );
    for p in &pages {
        let _ = writeln!(
            print,
            "{}: {} paper, version {}, ECC {:?}",
            p.file,
            p.paper,
            p.matrix.version().number(),
            p.ecc
        );
    }
    std::fs::write(dir.join("PRINT.txt"), print)?;
    println!("kit written to {}", dir.display());
    Ok(())
}
