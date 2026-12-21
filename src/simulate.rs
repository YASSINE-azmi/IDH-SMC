//! A deterministic photo simulator for tests, demos and robustness labs.
//!
//! [`photograph`] renders a matrix, places it on a cluttered background with a
//! perspective warp, and applies camera-like damage. The same matrix,
//! [`Distortion`] and seed always give the same photo on a given platform.

use crate::geom::Homography;
use crate::{Matrix, Point, RenderOptions};

/// What to do to the simulated photo. [`Distortion::default`] is a clean,
/// straight shot at 6 pixels per module.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Distortion {
    /// Tilt of the code away from the camera, in degrees (0 = facing it).
    pub tilt_deg: f32,
    /// Rotation of the code in the image plane, in degrees.
    pub rotate_deg: f32,
    /// Pixels per module before perspective (ignored when `code_fraction` is set).
    pub px_per_module: f32,
    /// Gaussian blur standard deviation, in pixels.
    pub blur_sigma: f32,
    /// Gaussian noise standard deviation, in gray levels.
    pub noise_sigma: f32,
    /// Fraction of pixels replaced by black or white (0–1).
    pub salt_pepper: f32,
    /// Light fall-off across the image, as a fraction of brightness (0–1).
    pub gradient: f32,
    /// Fraction of the code's area covered by flat gray disks, like a finger
    /// or a sticker (0–1). Disks never cover the three corner markers.
    pub occlusion: f32,
    /// JPEG-like quantization quality (1–100), or `None` for none.
    pub jpeg_quality: Option<u8>,
    /// Radial lens distortion coefficient (positive = barrel).
    pub radial_k1: f32,
    /// Canvas size in pixels; `None` picks a size around the code.
    pub canvas: Option<(u32, u32)>,
    /// With a canvas: the code's side as a fraction of the canvas's long side.
    pub code_fraction: Option<f32>,
}

impl Default for Distortion {
    fn default() -> Self {
        Self {
            tilt_deg: 0.0,
            rotate_deg: 0.0,
            px_per_module: 6.0,
            blur_sigma: 0.0,
            noise_sigma: 0.0,
            salt_pepper: 0.0,
            gradient: 0.0,
            occlusion: 0.0,
            jpeg_quality: None,
            radial_k1: 0.0,
            canvas: None,
            code_fraction: None,
        }
    }
}

/// A simulated grayscale photo.
///
/// Returned by [`photograph`], which has an example.
#[derive(Debug, Clone, PartialEq)]
pub struct SimPhoto {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Gray pixels, row-major.
    pub gray: Vec<u8>,
    /// Where the code's corners landed (top-left, top-right, bottom-right,
    /// bottom-left of the module grid), before radial distortion.
    pub corners: [Point; 4],
}

/// Small deterministic random source (xorshift64*).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // splitmix64 so that nearby seeds give unrelated streams.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self((z ^ (z >> 31)) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    fn gauss(&mut self) -> f64 {
        let (u, v) = (self.unit().max(1e-12), self.unit());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

/// Simulates a photo of `m`. See [`Distortion`] for the knobs. Tilt is clamped
/// to ±85° so the code never turns edge-on.
///
/// # Panics
///
/// Panics with extreme scales, if rendering the code would overflow (see
/// [`Matrix::render`]), and with a zero, negative or non-finite
/// `px_per_module` or `code_fraction`, which leave no picture to project.
///
/// # Examples
///
/// ```
/// use idh_smc::Encoder;
/// use idh_smc::simulate::{Distortion, photograph};
///
/// let code = Encoder::new().encode_bytes(b"simulate")?;
/// let photo = photograph(&code, &Distortion { tilt_deg: 30.0, ..Distortion::default() }, 7);
/// assert_eq!(photo.gray.len(), (photo.width * photo.height) as usize);
/// # Ok::<(), idh_smc::Error>(())
/// ```
#[must_use]
pub fn photograph(m: &Matrix, d: &Distortion, seed: u64) -> SimPhoto {
    let mut rng = Rng::new(seed);
    let quiet = 4u32;
    let modules = m.size() as f64 + 2.0 * f64::from(quiet);

    // Canvas and scale.
    let (cw, ch, ppm) = match (d.canvas, d.code_fraction) {
        (Some((w, h)), Some(frac)) => {
            let side = f64::from(frac) * f64::from(w.max(h));
            (w, h, side / modules)
        }
        (Some((w, h)), None) => (w, h, f64::from(d.px_per_module)),
        (None, _) => {
            let side = modules * f64::from(d.px_per_module);
            let c = (side * 1.6).ceil() as u32 + 16;
            (c, c, f64::from(d.px_per_module))
        }
    };
    let ppm = ppm.max(1.0);
    let render_px = ppm.ceil() as u32;
    let rendered = m.render(&RenderOptions {
        module_px: render_px,
        quiet_zone: quiet,
        ..RenderOptions::default()
    });
    let rs = f64::from(rendered.width);
    let mut rendered = rendered;
    if d.occlusion > 0.0 {
        occlude(
            &mut rendered.data,
            rendered.width as usize,
            m,
            quiet,
            render_px,
            d.occlusion,
            &mut rng,
        );
    }
    let side = modules * ppm;

    // Where the rendered square's corners land: rotate in plane, tilt about the
    // horizontal axis, project with a camera 2.2 code-widths away.
    let (cx, cy) = (f64::from(cw) / 2.0, f64::from(ch) / 2.0);
    let (rot, tilt) = (
        f64::from(d.rotate_deg).to_radians(),
        f64::from(d.tilt_deg.clamp(-85.0, 85.0)).to_radians(),
    );
    let dist = 2.2 * side;
    let project = |x: f64, y: f64| {
        let (xr, yr) = (x * rot.cos() - y * rot.sin(), x * rot.sin() + y * rot.cos());
        let (y3, z3) = (yr * tilt.cos(), yr * tilt.sin());
        let s = dist / (dist + z3);
        (cx + xr * s, cy + y3 * s)
    };
    let h = side / 2.0;
    let src = [(0.0, 0.0), (rs, 0.0), (rs, rs), (0.0, rs)];
    let dst = [
        project(-h, -h),
        project(h, -h),
        project(h, h),
        project(-h, h),
    ];
    let fwd = Homography::from_4(src, dst).expect("non-degenerate projection");
    let inv = fwd.inverse();
    let q = f64::from(quiet * render_px);
    let corners = [(q, q), (rs - q, q), (rs - q, rs - q), (q, rs - q)].map(|p| {
        let (x, y) = fwd.apply(p);
        Point {
            x: x as f32,
            y: y as f32,
        }
    });

    // Cluttered background.
    let (w, hgt) = (cw as usize, ch as usize);
    let mut img = vec![0f64; w * hgt];
    let base = rng.range(110.0, 170.0);
    img.fill(base);
    for _ in 0..40 {
        let (bx, by) = (rng.range(0.0, f64::from(cw)), rng.range(0.0, f64::from(ch)));
        let (bw, bh) = (
            rng.range(8.0, f64::from(cw) / 4.0),
            rng.range(8.0, f64::from(ch) / 4.0),
        );
        let g = rng.range(60.0, 220.0);
        for y in (by as usize).min(hgt)..((by + bh) as usize).min(hgt) {
            for x in (bx as usize).min(w)..((bx + bw) as usize).min(w) {
                img[y * w + x] = g;
            }
        }
    }

    // Inverse-warp the rendered code (bilinear), with optional radial distortion.
    let half_diag = (cx * cx + cy * cy).sqrt();
    let k1 = f64::from(d.radial_k1);
    let rw = rendered.width as usize;
    for y in 0..hgt {
        for x in 0..w {
            let (mut px, mut py) = (x as f64 + 0.5, y as f64 + 0.5);
            if k1 != 0.0 {
                let (dx, dy) = (px - cx, py - cy);
                let r2 = (dx * dx + dy * dy) / (half_diag * half_diag);
                px = cx + dx * (1.0 + k1 * r2);
                py = cy + dy * (1.0 + k1 * r2);
            }
            let (sx, sy) = inv.apply((px, py));
            if sx < 0.0 || sy < 0.0 || sx >= rs - 1.0 || sy >= rs - 1.0 {
                continue;
            }
            let (x0, y0) = (sx as usize, sy as usize);
            let (fx, fy) = (sx - x0 as f64, sy - y0 as f64);
            let at = |xx: usize, yy: usize| f64::from(rendered.data[yy * rw + xx]);
            img[y * w + x] = at(x0, y0) * (1.0 - fx) * (1.0 - fy)
                + at(x0 + 1, y0) * fx * (1.0 - fy)
                + at(x0, y0 + 1) * (1.0 - fx) * fy
                + at(x0 + 1, y0 + 1) * fx * fy;
        }
    }

    if d.blur_sigma > 0.0 {
        gaussian_blur(&mut img, w, hgt, f64::from(d.blur_sigma));
    }
    if d.gradient > 0.0 {
        for y in 0..hgt {
            for x in 0..w {
                img[y * w + x] *= 1.0 - f64::from(d.gradient) * x as f64 / w as f64;
            }
        }
    }
    if d.noise_sigma > 0.0 {
        for v in &mut img {
            *v += rng.gauss() * f64::from(d.noise_sigma);
        }
    }
    if d.salt_pepper > 0.0 {
        for v in &mut img {
            if rng.unit() < f64::from(d.salt_pepper) {
                *v = if rng.unit() < 0.5 { 0.0 } else { 255.0 };
            }
        }
    }
    let mut gray: Vec<u8> = img
        .iter()
        .map(|&v| v.round().clamp(0.0, 255.0) as u8)
        .collect();
    if let Some(q) = d.jpeg_quality {
        jpeg_like(&mut gray, w, hgt, q);
    }
    SimPhoto {
        width: cw,
        height: ch,
        gray,
        corners,
    }
}

/// The outcome of one simulated decoding trial.
///
/// Returned by [`trial`], which has an example.
#[cfg(feature = "vision")]
#[derive(Debug, Clone, PartialEq)]
pub struct TrialOutcome {
    /// The first code decoded from the photo, if any.
    pub decoded: Option<crate::Decoded>,
    /// A decoded code's payload equals `expected`.
    pub exact: bool,
}

/// Photographs `m` with `d` and decodes the photo, comparing against the
/// expected payload (features `simulate` and `vision`).
///
/// # Example
///
/// ```
/// use idh_smc::Encoder;
/// use idh_smc::simulate::{Distortion, trial};
///
/// let m = Encoder::new().encode_bytes(b"hello")?;
/// let tilted = Distortion { tilt_deg: 30.0, ..Distortion::default() };
/// assert!(trial(&m, b"hello", &tilted, 1).exact);
/// # Ok::<(), idh_smc::Error>(())
/// ```
///
/// # Panics
///
/// As [`photograph`].
#[cfg(feature = "vision")]
#[must_use]
pub fn trial(m: &Matrix, expected: &[u8], d: &Distortion, seed: u64) -> TrialOutcome {
    let photo = photograph(m, d, seed);
    let found = crate::LumaView::new(photo.width, photo.height, &photo.gray)
        .ok()
        .and_then(|img| crate::decode_photo(&img).ok())
        .unwrap_or_default();
    let exact = found.iter().any(|f| f.decoded.payload == expected);
    TrialOutcome {
        decoded: found.into_iter().next().map(|f| f.decoded),
        exact,
    }
}

/// Covers `fraction` of the module grid with flat, uniformly colored disks
/// (like a finger or a sticker), drawn on the printed code before the
/// perspective warp. Disks avoid the three corner markers: no reader can find a
/// code whose marker is covered, so trials measure error correction instead.
fn occlude(
    px: &mut [u8],
    side: usize,
    m: &Matrix,
    quiet: u32,
    render_px: u32,
    fraction: f32,
    rng: &mut Rng,
) {
    let s = m.size() as f64;
    let f = if m.version().number() > 40 { 2.0 } else { 1.0 };
    let unit = f64::from(render_px);
    let q = f64::from(quiet) * unit;
    let marker = 7.0 * f + 1.0; // marker + separator + one module margin
    let target = f64::from(fraction) * (s * unit).powi(2);
    let mut covered = vec![false; side * side];
    let mut area = 0.0;
    for _ in 0..400 {
        if area >= target {
            break;
        }
        let r = rng.range(0.06, 0.14) * s;
        let (cx, cy) = (rng.range(r, s - r), rng.range(r, s - r));
        let hits_marker = [(0.0, 0.0), (s - marker, 0.0), (0.0, s - marker)]
            .iter()
            .any(|&(mx, my)| {
                let nx = cx.clamp(mx, mx + marker);
                let ny = cy.clamp(my, my + marker);
                (cx - nx).hypot(cy - ny) < r
            });
        if hits_marker {
            continue;
        }
        let g = rng.range(90.0, 200.0);
        let (pcx, pcy, pr) = (q + cx * unit, q + cy * unit, r * unit);
        let y0 = (pcy - pr).max(0.0) as usize;
        let x0 = (pcx - pr).max(0.0) as usize;
        for y in y0..((pcy + pr) as usize).min(side) {
            for x in x0..((pcx + pr) as usize).min(side) {
                if (x as f64 + 0.5 - pcx).hypot(y as f64 + 0.5 - pcy) <= pr {
                    px[y * side + x] = (g + rng.gauss() * 2.0).clamp(0.0, 255.0) as u8;
                    if !covered[y * side + x] {
                        covered[y * side + x] = true;
                        area += 1.0;
                    }
                }
            }
        }
    }
}

fn gaussian_blur(img: &mut [f64], w: usize, h: usize, sigma: f64) {
    let radius = (3.0 * sigma).ceil() as isize;
    let kernel: Vec<f64> = (-radius..=radius)
        .map(|i| (-(i * i) as f64 / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f64 = kernel.iter().sum();
    let kernel: Vec<f64> = kernel.iter().map(|k| k / sum).collect();
    let mut tmp = vec![0f64; img.len()];
    let clamp = |v: isize, n: usize| v.clamp(0, n as isize - 1) as usize;
    for y in 0..h {
        for x in 0..w {
            tmp[y * w + x] = kernel
                .iter()
                .enumerate()
                .map(|(i, k)| k * img[y * w + clamp(x as isize + i as isize - radius, w)])
                .sum();
        }
    }
    for y in 0..h {
        for x in 0..w {
            img[y * w + x] = kernel
                .iter()
                .enumerate()
                .map(|(i, k)| k * tmp[clamp(y as isize + i as isize - radius, h) * w + x])
                .sum();
        }
    }
}

/// Quantizes 8×8 DCT blocks with the standard JPEG luminance table scaled for
/// `quality`, like a JPEG round trip of the luma channel.
fn jpeg_like(gray: &mut [u8], w: usize, h: usize, quality: u8) {
    const LUMA: [u16; 64] = [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69,
        56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81,
        104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ];
    let q = f64::from(quality.clamp(1, 100));
    let scale = if q < 50.0 {
        5000.0 / q
    } else {
        200.0 - 2.0 * q
    };
    let table: Vec<f64> = LUMA
        .iter()
        .map(|&t| {
            ((f64::from(t) * scale + 50.0) / 100.0)
                .floor()
                .clamp(1.0, 255.0)
        })
        .collect();
    let c = |k: usize| {
        if k == 0 {
            std::f64::consts::FRAC_1_SQRT_2
        } else {
            1.0
        }
    };
    let cosv: Vec<f64> = (0..64)
        .map(|i| (((2 * (i / 8) + 1) * (i % 8)) as f64 * std::f64::consts::PI / 16.0).cos())
        .collect();
    let cos = |x: usize, u: usize| cosv[x * 8 + u];
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            let px = |x: usize, y: usize| {
                f64::from(gray[(by + y).min(h - 1) * w + (bx + x).min(w - 1)]) - 128.0
            };
            let mut coef = [0f64; 64];
            for v in 0..8 {
                for u in 0..8 {
                    let mut s = 0.0;
                    for y in 0..8 {
                        for x in 0..8 {
                            s += px(x, y) * cos(x, u) * cos(y, v);
                        }
                    }
                    let f = 0.25 * c(u) * c(v) * s;
                    let t = table[v * 8 + u];
                    coef[v * 8 + u] = (f / t).round() * t;
                }
            }
            for y in 0..8 {
                for x in 0..8 {
                    if by + y >= h || bx + x >= w {
                        continue;
                    }
                    let mut s = 0.0;
                    for v in 0..8 {
                        for u in 0..8 {
                            s += c(u) * c(v) * coef[v * 8 + u] * cos(x, u) * cos(y, v);
                        }
                    }
                    gray[(by + y) * w + bx + x] =
                        (0.25 * s + 128.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Encoder;

    fn code() -> Matrix {
        Encoder::new().encode_bytes(b"simulated photo").unwrap()
    }

    #[test]
    fn same_seed_same_photo() {
        let d = Distortion {
            tilt_deg: 35.0,
            rotate_deg: 12.0,
            blur_sigma: 1.0,
            noise_sigma: 6.0,
            occlusion: 0.1,
            jpeg_quality: Some(70),
            ..Distortion::default()
        };
        assert_eq!(photograph(&code(), &d, 5), photograph(&code(), &d, 5));
        assert_ne!(
            photograph(&code(), &d, 5).gray,
            photograph(&code(), &d, 6).gray
        );
    }

    #[test]
    fn clean_corners_match_render() {
        let m = code();
        let photo = photograph(&m, &Distortion::default(), 1);
        let [tl, tr, _, bl] = photo.corners;
        let s = m.size();
        for y in 0..s {
            for x in 0..s {
                let (fx, fy) = ((x as f32 + 0.5) / s as f32, (y as f32 + 0.5) / s as f32);
                let px = tl.x + (tr.x - tl.x) * fx + (bl.x - tl.x) * fy;
                let py = tl.y + (tr.y - tl.y) * fx + (bl.y - tl.y) * fy;
                let v = photo.gray[py as usize * photo.width as usize + px as usize];
                assert_eq!(v < 128, m.get(x, y), "module ({x}, {y})");
            }
        }
    }

    #[test]
    fn code_fraction_sets_the_scale() {
        let m = code();
        let d = Distortion {
            canvas: Some((1000, 600)),
            code_fraction: Some(0.5),
            ..Distortion::default()
        };
        let p = photograph(&m, &d, 2);
        assert_eq!((p.width, p.height), (1000, 600));
        let side = p.corners[1].x - p.corners[0].x;
        let expected = 500.0 * m.size() as f32 / (m.size() as f32 + 8.0);
        assert!((side - expected).abs() < 2.0, "{side} vs {expected}");
    }
}
