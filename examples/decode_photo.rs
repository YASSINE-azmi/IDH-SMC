//! Reads the first matrix code in a photo and writes its payload to stdout:
//!
//! ```text
//! cargo run --example decode_photo -- <photo> > payload
//! ```
//!
//! A byte payload is written as is; an image payload is written as a PNG.

use idh_smc::image::{Channels, decompress};
use idh_smc::{LumaView, PayloadKind, decode_photo};
use image::ImageEncoder;
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: decode_photo <photo> > payload")?;
    let gray = image::open(&path)?.to_luma8();
    let photo = LumaView::new(gray.width(), gray.height(), gray.as_raw())?;
    let found = decode_photo(&photo)?;
    let first = found.first().ok_or("no readable code in the photo")?;
    let d = &first.decoded;
    eprintln!(
        "version {}, {:?}, {} corrected, {} erased, {} codes in the photo",
        d.version.number(),
        d.ecc,
        d.corrected_symbols,
        d.erasures,
        found.len()
    );

    let mut out = std::io::stdout().lock();
    match d.kind {
        PayloadKind::Bytes => out.write_all(&d.payload)?,
        PayloadKind::Image => {
            let img = decompress(&d.payload)?;
            let color = match img.channels {
                Channels::Rgb8 => image::ExtendedColorType::Rgb8,
                Channels::Luma8 => image::ExtendedColorType::L8,
            };
            let mut png = Vec::new();
            image::codecs::png::PngEncoder::new(&mut png)
                .write_image(&img.data, img.width, img.height, color)?;
            out.write_all(&png)?;
        }
    }
    Ok(())
}
