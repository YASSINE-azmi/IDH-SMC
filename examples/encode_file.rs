//! Encodes a file into a matrix code and saves it as a PNG:
//!
//! ```text
//! cargo run --example encode_file -- <input> <output.png> [L|M|Q|H]
//! ```
//!
//! The smallest version that fits is chosen; files up to 10,131 bytes fit at
//! the default level, Medium.

use idh_smc::{EccLevel, Encoder, RenderOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, rest @ ..] = args.as_slice() else {
        return Err("usage: encode_file <input> <output.png> [L|M|Q|H]".into());
    };
    let ecc = match rest.first().map(String::as_str) {
        None | Some("M") => EccLevel::Medium,
        Some("L") => EccLevel::Low,
        Some("Q") => EccLevel::Quartile,
        Some("H") => EccLevel::High,
        Some(other) => return Err(format!("unknown level {other}; use L, M, Q or H").into()),
    };

    let data = std::fs::read(input)?;
    let code = Encoder::new().ecc(ecc).encode_bytes(&data)?;
    let picture = code.render(&RenderOptions::default());
    image::GrayImage::from_raw(picture.width, picture.height, picture.data)
        .ok_or("rendered image has the wrong size")?
        .save(output)?;
    eprintln!(
        "{} bytes → version {} ({}×{} modules), {}×{} px",
        data.len(),
        code.version().number(),
        code.size(),
        code.size(),
        picture.width,
        picture.height
    );
    Ok(())
}
