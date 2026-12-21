//! The demo's logic in plain Rust, tested natively. The `wasm_bindgen`
//! wrappers in the crate root only move JSON strings and byte arrays.
#![forbid(unsafe_code)]

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use idh_smc::image::{Channels, ImageView, decompress};
use idh_smc::simulate::{Distortion, photograph};
use idh_smc::{
    Decoded, EccLevel, Encoder, LumaView, Matrix, PayloadKind, RenderOptions, Version,
    decode_matrix, decode_photo,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use web_time::Instant;

/// Largest simulated photo side, in pixels, the lab accepts.
const MAX_PHOTO_SIDE: f64 = 4000.0;
/// Largest photo returned to the page, so the lab canvas stays light.
const PREVIEW_MAX: (u32, u32) = (1600, 1200);

/// What the lab encodes: raw bytes, or an RGB image stored losslessly.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum LabInput {
    /// Arbitrary bytes, base64-encoded.
    Bytes {
        /// The bytes, base64-encoded.
        bytes_b64: String,
    },
    /// An 8-bit RGB image.
    Rgb {
        /// The image.
        rgb: RgbJson,
    },
}

/// An 8-bit RGB image with base64-encoded pixel data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RgbJson {
    /// Width in pixels.
    pub w: u32,
    /// Height in pixels.
    pub h: u32,
    /// `w × h × 3` bytes, row by row, base64-encoded.
    pub data_b64: String,
}

/// The simulator's [`Distortion`], as the page sends it. Missing fields take
/// the defaults of a clean, straight shot.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
#[allow(missing_docs)] // same fields and meaning as `Distortion`
pub struct DistortionJson {
    pub tilt_deg: f32,
    pub rotate_deg: f32,
    pub px_per_module: f32,
    pub blur_sigma: f32,
    pub noise_sigma: f32,
    pub salt_pepper: f32,
    pub gradient: f32,
    pub occlusion: f32,
    pub jpeg_quality: Option<u8>,
    pub radial_k1: f32,
}

impl Default for DistortionJson {
    fn default() -> Self {
        let d = Distortion::default();
        Self {
            tilt_deg: d.tilt_deg,
            rotate_deg: d.rotate_deg,
            px_per_module: d.px_per_module,
            blur_sigma: d.blur_sigma,
            noise_sigma: d.noise_sigma,
            salt_pepper: d.salt_pepper,
            gradient: d.gradient,
            occlusion: d.occlusion,
            jpeg_quality: d.jpeg_quality,
            radial_k1: d.radial_k1,
        }
    }
}

/// Side of the photo `simulate::photograph` makes without a canvas: the code
/// plus its 4-module quiet zone, with 60 % margin and 16 px.
/// Computed in f64, as the simulator does, so the two agree to the pixel.
fn photo_side(code_side: usize, px_per_module: f32) -> f64 {
    ((code_side as f64 + 8.0) * f64::from(px_per_module) * 1.6).ceil() + 16.0
}

impl DistortionJson {
    /// Checks every field against the range the simulator handles, so input
    /// from the page can't make it panic or allocate a huge photo.
    fn to_distortion(self, code_side: usize) -> Result<Distortion, String> {
        let checks: [(&str, f32, f32, f32); 9] = [
            ("tilt_deg", self.tilt_deg, 0.0, 80.0),
            ("rotate_deg", self.rotate_deg, -360.0, 360.0),
            ("px_per_module", self.px_per_module, 1.0, 20.0),
            ("blur_sigma", self.blur_sigma, 0.0, 10.0),
            ("noise_sigma", self.noise_sigma, 0.0, 100.0),
            ("salt_pepper", self.salt_pepper, 0.0, 1.0),
            ("gradient", self.gradient, 0.0, 1.0),
            ("occlusion", self.occlusion, 0.0, 1.0),
            ("radial_k1", self.radial_k1, -0.5, 0.5),
        ];
        for (name, v, lo, hi) in checks {
            if !(lo..=hi).contains(&v) {
                return Err(format!("{name} must be between {lo} and {hi}"));
            }
        }
        if self.jpeg_quality.is_some_and(|q| !(1..=100).contains(&q)) {
            return Err("jpeg_quality must be between 1 and 100".into());
        }
        if photo_side(code_side, self.px_per_module) > MAX_PHOTO_SIDE {
            return Err(format!(
                "px_per_module too large for this version (photo side over {MAX_PHOTO_SIDE} px)"
            ));
        }
        Ok(Distortion {
            tilt_deg: self.tilt_deg,
            rotate_deg: self.rotate_deg,
            px_per_module: self.px_per_module,
            blur_sigma: self.blur_sigma,
            noise_sigma: self.noise_sigma,
            salt_pepper: self.salt_pepper,
            gradient: self.gradient,
            occlusion: self.occlusion,
            jpeg_quality: self.jpeg_quality,
            radial_k1: self.radial_k1,
            ..Distortion::default()
        })
    }
}

/// One lab run: encode, photograph with damage, decode, compare.
#[derive(Debug, Clone, Deserialize)]
pub struct LabParams {
    /// What to encode.
    pub input: LabInput,
    /// Code version 1–80, or `None` for the smallest that fits.
    pub version: Option<u8>,
    /// Error-correction level: `"L"`, `"M"`, `"Q"` or `"H"`.
    pub ecc: String,
    /// Damage applied to the simulated photo.
    #[serde(default)]
    pub distortion: DistortionJson,
    /// Seed of the simulator's random choices.
    #[serde(default)]
    pub seed: u64,
}

/// Milliseconds spent in each stage of a lab run.
#[derive(Debug, Clone, Serialize)]
pub struct Timings {
    /// Encoding.
    pub encode: f64,
    /// Simulating the photo.
    pub simulate: f64,
    /// Decoding the photo.
    pub decode: f64,
}

/// A grayscale photo with base64-encoded pixels.
#[derive(Debug, Clone, Serialize)]
pub struct GrayJson {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width × height` bytes, base64-encoded.
    pub gray_b64: String,
}

/// The result of a lab run.
#[derive(Debug, Clone, Serialize)]
pub struct LabReport {
    /// The decoded content is identical to the input.
    pub bit_exact: bool,
    /// SHA-256 of the input bytes, or of the input image's pixels.
    pub input_sha256: String,
    /// SHA-256 of what was decoded, or `None` when nothing was.
    pub output_sha256: Option<String>,
    /// Version of the encoded code.
    pub version: u8,
    /// Error-correction level of the encoded code.
    pub ecc: String,
    /// Symbols the error correction changed.
    pub corrected: usize,
    /// Symbols read as erasures.
    pub erasures: usize,
    /// Time per stage.
    pub timings_ms: Timings,
    /// The simulated photo, downscaled to at most 1600 × 1200.
    pub photo: GrayJson,
}

/// One point of a robustness sweep.
#[derive(Debug, Clone, Serialize)]
pub struct SweepPoint {
    /// Value of the swept parameter.
    pub x: f64,
    /// Trials that decoded bit-exact.
    pub successes: u32,
    /// Trials run.
    pub trials: u32,
}

/// A robustness sweep, as the page's backend reports it.
#[derive(Debug, Clone, Serialize)]
pub struct SweepReport {
    /// One entry per swept value.
    pub points: Vec<SweepPoint>,
    /// The user stopped the sweep before the last point.
    pub cancelled: bool,
}

/// One code read from a photo.
#[derive(Debug, Clone, Serialize)]
pub struct DecodeReport {
    /// `"bytes"` or `"image"`.
    pub kind: &'static str,
    /// SHA-256 of the payload as stored in the code.
    pub payload_sha256: String,
    /// Code version.
    pub version: u8,
    /// Error-correction level.
    pub ecc: String,
    /// Symbols the error correction changed.
    pub corrected: usize,
    /// Symbols read as erasures.
    pub erasures: usize,
    /// Time to decode the whole photo, in milliseconds.
    pub ms: f64,
    /// The decoded image as RGB, for image payloads.
    pub image: Option<RgbJson>,
    /// The payload, base64-encoded, for byte payloads.
    pub bytes_b64: Option<String>,
}

/// Encode and decode times of one benchmark run.
#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    /// Encoding, in milliseconds.
    pub encode_ms: f64,
    /// Decoding the module grid, in milliseconds.
    pub decode_ms: f64,
}

/// Parses `"L"`, `"M"`, `"Q"` or `"H"`.
///
/// # Errors
///
/// Any other string.
pub fn parse_ecc(s: &str) -> Result<EccLevel, String> {
    match s {
        "L" => Ok(EccLevel::Low),
        "M" => Ok(EccLevel::Medium),
        "Q" => Ok(EccLevel::Quartile),
        "H" => Ok(EccLevel::High),
        _ => Err(format!("unknown error-correction level {s:?}")),
    }
}

fn ecc_letter(e: EccLevel) -> String {
    match e {
        EccLevel::Low => "L",
        EccLevel::Medium => "M",
        EccLevel::Quartile => "Q",
        EccLevel::High => "H",
    }
    .into()
}

fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// The content a code carries, decoded to what the user put in: bytes as
/// they are, images as RGB pixels.
fn content(d: &Decoded) -> Result<(Vec<u8>, Option<RgbJson>), String> {
    match d.kind {
        PayloadKind::Bytes => Ok((d.payload.clone(), None)),
        PayloadKind::Image => {
            let img = decompress(&d.payload).map_err(|e| e.to_string())?;
            let rgb = match img.channels {
                Channels::Rgb8 => img.data,
                Channels::Luma8 => img.data.iter().flat_map(|&g| [g, g, g]).collect(),
            };
            let json = RgbJson {
                w: img.width,
                h: img.height,
                data_b64: B64.encode(&rgb),
            };
            Ok((rgb, Some(json)))
        }
    }
}

/// Downscales by the smallest whole factor that fits [`PREVIEW_MAX`].
fn preview(w: u32, h: u32, gray: &[u8]) -> GrayJson {
    let f = w
        .div_ceil(PREVIEW_MAX.0)
        .max(h.div_ceil(PREVIEW_MAX.1))
        .max(1);
    let (pw, ph) = (w / f, h / f);
    let px = (0..ph)
        .flat_map(|y| (0..pw).map(move |x| gray[((y * f) * w + x * f) as usize]))
        .collect::<Vec<u8>>();
    GrayJson {
        width: pw,
        height: ph,
        gray_b64: B64.encode(px),
    }
}

/// Encodes the input; returns the code and the content it must decode back to.
fn encode_input(
    input: &LabInput,
    version: Option<u8>,
    ecc: EccLevel,
) -> Result<(Matrix, Vec<u8>), String> {
    let mut enc = Encoder::new().ecc(ecc);
    if let Some(v) = version {
        enc = enc.version(Version::new(v).map_err(|e| e.to_string())?);
    }
    match input {
        LabInput::Bytes { bytes_b64 } => {
            let bytes = B64.decode(bytes_b64).map_err(|e| e.to_string())?;
            Ok((enc.encode_bytes(&bytes).map_err(|e| e.to_string())?, bytes))
        }
        LabInput::Rgb { rgb } => {
            let data = B64.decode(&rgb.data_b64).map_err(|e| e.to_string())?;
            let view = ImageView::rgb8(rgb.w, rgb.h, &data).map_err(|e| e.to_string())?;
            Ok((enc.encode_image(&view).map_err(|e| e.to_string())?, data))
        }
    }
}

/// A rendered code, ready to draw or save.
#[derive(Debug, Clone, Serialize)]
pub struct EncodeReport {
    /// Code version.
    pub version: u8,
    /// Error-correction level.
    pub ecc: String,
    /// Modules per side.
    pub modules: usize,
    /// The rendered code: 4 pixels per module and a 4-module quiet zone.
    pub image: GrayJson,
}

/// Encodes and renders the input, for display and download.
///
/// # Errors
///
/// As [`lab_run`], without the distortion checks.
pub fn encode(input: &LabInput, version: Option<u8>, ecc: &str) -> Result<EncodeReport, String> {
    let ecc = parse_ecc(ecc)?;
    let (m, _) = encode_input(input, version, ecc)?;
    let pic = m.render(&RenderOptions {
        module_px: 4,
        ..RenderOptions::default()
    });
    Ok(EncodeReport {
        version: m.version().number(),
        ecc: ecc_letter(ecc),
        modules: m.size(),
        image: GrayJson {
            width: pic.width,
            height: pic.height,
            gray_b64: B64.encode(&pic.data),
        },
    })
}

/// Encodes the input, photographs the code with the requested damage and
/// decodes the photo.
///
/// `bit_exact` is true only when a code was decoded and its content hashes
/// to the input's hash.
///
/// # Errors
///
/// Invalid parameters (bad base64, an image whose data doesn't match its
/// size, an unknown level, a version out of range, a distortion field out of
/// range) or an input too large for the chosen version.
pub fn lab_run(p: &LabParams) -> Result<LabReport, String> {
    let ecc = parse_ecc(&p.ecc)?;
    let t = Instant::now();
    let (matrix, input) = encode_input(&p.input, p.version, ecc)?;
    let encode = ms_since(t);

    let d = p.distortion.to_distortion(matrix.size())?;
    let t = Instant::now();
    let photo = photograph(&matrix, &d, p.seed);
    let simulate = ms_since(t);

    let t = Instant::now();
    let found = LumaView::new(photo.width, photo.height, &photo.gray)
        .and_then(|img| decode_photo(&img))
        .unwrap_or_default();
    let decode = ms_since(t);

    let input_sha256 = sha256_hex(&input);
    let first = found.first().map(|f| &f.decoded);
    let output_sha256 = first
        .and_then(|d| content(d).ok())
        .map(|(c, _)| sha256_hex(&c));
    Ok(LabReport {
        bit_exact: output_sha256.as_deref() == Some(input_sha256.as_str()),
        input_sha256,
        output_sha256,
        version: matrix.version().number(),
        ecc: ecc_letter(ecc),
        corrected: first.map_or(0, |d| d.corrected_symbols),
        erasures: first.map_or(0, |d| d.erasures),
        timings_ms: Timings {
            encode,
            simulate,
            decode,
        },
        photo: preview(photo.width, photo.height, &photo.gray),
    })
}

/// Decodes every code in an 8-bit grayscale photo. A photo with no readable
/// code, or with invalid dimensions, gives an empty list.
#[must_use]
pub fn decode_gray(w: u32, h: u32, gray: &[u8]) -> Vec<DecodeReport> {
    let t = Instant::now();
    let found = LumaView::new(w, h, gray)
        .and_then(|img| decode_photo(&img))
        .unwrap_or_default();
    let ms = ms_since(t);
    found
        .into_iter()
        .filter_map(|f| {
            let d = f.decoded;
            let (_, image) = content(&d).ok()?;
            Some(DecodeReport {
                kind: match d.kind {
                    PayloadKind::Bytes => "bytes",
                    PayloadKind::Image => "image",
                },
                payload_sha256: sha256_hex(&d.payload),
                version: d.version.number(),
                ecc: ecc_letter(d.ecc),
                corrected: d.corrected_symbols,
                erasures: d.erasures,
                ms,
                bytes_b64: image.is_none().then(|| B64.encode(&d.payload)),
                image,
            })
        })
        .collect()
}

/// Trials per sweep point the browser runs: large versions take longer to
/// simulate, so they get fewer.
#[must_use]
pub fn sweep_cap(trials: u32, version: u8) -> u32 {
    trials.min(if version >= 65 { 20 } else { 50 })
}

/// Times encoding a full code of `version` at `ecc` and decoding its module
/// grid. With `damage`, about 80 % of the error budget is spent on flipped
/// modules before decoding.
///
/// # Errors
///
/// A version out of range, or a decode failure (which would be a bug).
pub fn bench(version: u8, ecc: EccLevel, damage: bool) -> Result<BenchReport, String> {
    let v = Version::new(version).map_err(|e| e.to_string())?;
    let cap = Encoder::capacity(ecc, v);
    let payload: Vec<u8> = (0..cap).map(|i| (i * 131 + 7) as u8).collect();

    let t = Instant::now();
    let m = Encoder::new()
        .ecc(ecc)
        .version(v)
        .encode_bytes(&payload)
        .map_err(|e| e.to_string())?;
    let encode_ms = ms_since(t);

    let m = if damage {
        flip_modules(&m, ecc, cap)?
    } else {
        m
    };
    let t = Instant::now();
    let d = decode_matrix(&m).map_err(|e| e.to_string())?;
    let decode_ms = ms_since(t);
    if d.payload != payload {
        return Err("decoded payload differs".into());
    }
    Ok(BenchReport {
        encode_ms,
        decode_ms,
    })
}

/// Flips one module in each of about 40 % of the parity-symbol count of
/// symbols (each error costs two parity symbols, so 80 % of the budget),
/// spread evenly over the grid.
fn flip_modules(m: &Matrix, ecc: EccLevel, cap: usize) -> Result<Matrix, String> {
    let p = f64::from(ecc.parity_percent()) / 100.0;
    let data_symbols = cap as f64 / 2.0;
    let parity = data_symbols * p / (1.0 - p);
    let flips = (parity * 0.4) as usize;
    let mut modules = m.modules().to_vec();
    // Odd stride over all modules; spacing ≥ 17 keeps flips in distinct symbols.
    let stride = (modules.len() / flips.max(1)).max(17) | 1;
    for i in (0..modules.len()).step_by(stride).take(flips) {
        modules[i] = !modules[i];
    }
    Matrix::from_modules(m.size(), modules).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(text: &[u8], occlusion: f32) -> LabParams {
        LabParams {
            input: LabInput::Bytes {
                bytes_b64: B64.encode(text),
            },
            version: Some(10),
            ecc: "Q".into(),
            distortion: DistortionJson {
                occlusion,
                ..DistortionJson::default()
            },
            seed: 1,
        }
    }

    #[test]
    fn lab_clean_run_is_bit_exact() {
        let r = lab_run(&params(b"Water point B-12", 0.0)).unwrap();
        assert!(r.bit_exact);
        assert_eq!(r.output_sha256.as_deref(), Some(r.input_sha256.as_str()));
        assert_eq!((r.version, r.ecc.as_str()), (10, "Q"));
        assert!(r.photo.width > 0 && r.photo.width <= PREVIEW_MAX.0);
    }

    #[test]
    fn lab_image_run_is_bit_exact() {
        let data: Vec<u8> = (0..16 * 16 * 3).map(|i| (i * 7 % 251) as u8).collect();
        let p = LabParams {
            input: LabInput::Rgb {
                rgb: RgbJson {
                    w: 16,
                    h: 16,
                    data_b64: B64.encode(&data),
                },
            },
            version: None,
            ecc: "M".into(),
            distortion: DistortionJson::default(),
            seed: 2,
        };
        let r = lab_run(&p).unwrap();
        assert!(r.bit_exact);
        assert_eq!(r.input_sha256, sha256_hex(&data));
    }

    #[test]
    fn lab_heavy_damage_is_never_a_false_bit_exact() {
        let r = lab_run(&params(b"Water point B-12", 0.6)).unwrap();
        assert!(!r.bit_exact);
        assert_ne!(r.output_sha256.as_deref(), Some(r.input_sha256.as_str()));
    }

    #[test]
    fn lab_rejects_bad_input() {
        let mut p = params(b"x", 0.0);
        p.ecc = "Z".into();
        assert!(lab_run(&p).is_err());
        let mut p = params(b"x", 0.0);
        p.distortion.px_per_module = 0.0;
        assert!(lab_run(&p).is_err());
        let mut p = params(b"x", 0.0);
        p.version = Some(80);
        p.distortion.px_per_module = 20.0;
        assert!(lab_run(&p).is_err(), "photo side over the cap");
        let p: Result<LabParams, _> = serde_json::from_str(
            r#"{"input":{"rgb":{"w":4,"h":4,"data_b64":"AAAA"}},"version":null,"ecc":"L","seed":0}"#,
        );
        assert!(
            lab_run(&p.unwrap()).is_err(),
            "pixel data shorter than w × h × 3"
        );
    }

    #[test]
    fn largest_accepted_photo_stays_under_the_cap() {
        let m = Encoder::new()
            .version(Version::new(80).unwrap())
            .encode_bytes(b"x")
            .unwrap();
        let mut ppm = 20.0_f32;
        while photo_side(m.size(), ppm) > MAX_PHOTO_SIDE {
            ppm -= 0.25;
        }
        let d = DistortionJson {
            px_per_module: ppm,
            ..DistortionJson::default()
        };
        let photo = photograph(&m, &d.to_distortion(m.size()).unwrap(), 0);
        assert!(
            f64::from(photo.width) <= MAX_PHOTO_SIDE && f64::from(photo.height) <= MAX_PHOTO_SIDE
        );
        let over = DistortionJson {
            px_per_module: ppm + 0.25,
            ..d
        };
        assert!(over.to_distortion(m.size()).is_err());
    }

    #[test]
    fn photo_side_matches_the_simulator() {
        // Off-grid values included: f32 math once disagreed by 1 px at V25, 19.92 px/module.
        for (v, ppm) in [(1, 6.0), (25, 19.92), (25, 7.37), (40, 3.3), (80, 1.0)] {
            let m = Encoder::new()
                .version(Version::new(v).unwrap())
                .encode_bytes(b"x")
                .unwrap();
            let d = Distortion {
                px_per_module: ppm,
                ..Distortion::default()
            };
            assert_eq!(
                f64::from(photograph(&m, &d, 0).width),
                photo_side(m.size(), ppm),
                "v{v} ppm {ppm}"
            );
        }
    }

    #[test]
    fn params_parse_from_page_json() {
        let p: LabParams = serde_json::from_str(
            r#"{"input":{"bytes_b64":"aGk="},"version":null,"ecc":"H","distortion":{"tilt_deg":20},"seed":3}"#,
        )
        .unwrap();
        assert_eq!(p.distortion.tilt_deg, 20.0);
        assert_eq!(p.distortion.px_per_module, 6.0);
        assert!(lab_run(&p).unwrap().bit_exact);
    }

    #[test]
    fn encode_renders_a_decodable_code() {
        let input = LabInput::Bytes {
            bytes_b64: B64.encode(b"Clinic 3"),
        };
        let r = encode(&input, None, "H").unwrap();
        let expected = Encoder::new()
            .ecc(EccLevel::High)
            .encode_bytes(b"Clinic 3")
            .unwrap();
        assert_eq!(
            (r.version, r.ecc.as_str()),
            (expected.version().number(), "H")
        );
        let gray = B64.decode(&r.image.gray_b64).unwrap();
        assert_eq!(r.image.width as usize, (r.modules + 8) * 4);
        let found = decode_gray(r.image.width, r.image.height, &gray);
        assert_eq!(found[0].payload_sha256, sha256_hex(b"Clinic 3"));
    }

    #[test]
    fn sweep_caps() {
        assert_eq!(sweep_cap(500, 80), 20);
        assert_eq!(sweep_cap(500, 30), 50);
        assert_eq!(sweep_cap(10, 80), 10);
    }

    #[test]
    fn decode_report_hash_matches_payload() {
        let m = Encoder::new().encode_bytes(b"Shelter 7").unwrap();
        let pic = m.render(&idh_smc::RenderOptions::default());
        let r = decode_gray(pic.width, pic.height, &pic.data);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].kind, "bytes");
        assert_eq!(r[0].payload_sha256, sha256_hex(b"Shelter 7"));
        assert_eq!(
            r[0].bytes_b64.as_deref(),
            Some(B64.encode(b"Shelter 7").as_str())
        );
        assert!(decode_gray(0, 0, &[]).is_empty());
    }

    #[test]
    fn bench_damage_is_corrected_not_skipped() {
        let v = Version::new(40).unwrap();
        let cap = Encoder::capacity(EccLevel::Medium, v);
        let m = Encoder::new()
            .ecc(EccLevel::Medium)
            .version(v)
            .encode_bytes(&vec![7; cap])
            .unwrap();
        let d = decode_matrix(&flip_modules(&m, EccLevel::Medium, cap).unwrap()).unwrap();
        assert!(d.corrected_symbols > 0);
    }

    #[test]
    fn bench_survives_damage() {
        for v in [10, 40, 80] {
            for ecc in [EccLevel::Low, EccLevel::High] {
                bench(v, ecc, true).unwrap_or_else(|e| panic!("v{v} {ecc:?}: {e}"));
            }
        }
    }
}
