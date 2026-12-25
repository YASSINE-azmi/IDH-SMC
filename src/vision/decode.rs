//! The photo decoder: multi-scale marker detection, grouping, rectification,
//! sampling and matrix decoding (the paper's section 5).

use super::LumaView;
use super::fiducials::{Corner, FiducialHit, detect_fiducials};
use super::threshold::{Rect, binarize, min_contrast};
use crate::geom::Homography;
use crate::matrix::layout::{Reserved, alignment_centers, reserved_map};
use crate::matrix::{decode_matrix, decode_matrix_with_erasures};
use crate::{Decoded, Matrix, Point, Result, Version};

/// A code found and decoded in a photo.
///
/// See [`decode_photo`] and the [crate example](crate#example).
#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    /// The decoded, verified content.
    pub decoded: Decoded,
    /// The code's corners in photo pixels: top-left, top-right, bottom-right,
    /// bottom-left of the module grid.
    pub corners: [Point; 4],
}

/// Long side of the pyramid levels searched for markers.
const LEVEL_MIN: u32 = 800;
const LEVEL_MAX: u32 = 3200;

/// An owned grayscale level of the pyramid.
struct Level {
    scale: f64,
    width: u32,
    height: u32,
    data: Vec<u8>,
}

/// Halves an image with a 2×2 box filter.
fn halve(w: u32, h: u32, data: &[u8]) -> (u32, u32, Vec<u8>) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity(nw as usize * nh as usize);
    for y in 0..nh as usize {
        for x in 0..nw as usize {
            let at = |xx: usize, yy: usize| {
                u32::from(data[yy.min(h as usize - 1) * w as usize + xx.min(w as usize - 1)])
            };
            let (x2, y2) = (2 * x, 2 * y);
            out.push(
                ((at(x2, y2) + at(x2 + 1, y2) + at(x2, y2 + 1) + at(x2 + 1, y2 + 1) + 2) / 4) as u8,
            );
        }
    }
    (nw, nh, out)
}

/// Pyramid levels whose long side lies in [800, 3200] pixels (or the full
/// image if it is smaller), finest first.
fn detection_levels(img: &LumaView<'_>) -> Vec<Level> {
    let mut levels = Vec::new();
    let (mut w, mut h, mut data, mut scale) = (img.width, img.height, img.data.to_vec(), 1.0);
    loop {
        let long = w.max(h);
        if long <= LEVEL_MAX && (long >= LEVEL_MIN || levels.is_empty()) {
            levels.push(Level {
                scale,
                width: w,
                height: h,
                data: data.clone(),
            });
        }
        if long / 2 < LEVEL_MIN || w < 2 || h < 2 {
            break;
        }
        (w, h, data) = halve(w, h, &data);
        scale *= 2.0;
    }
    levels
}

fn center(h: &FiducialHit) -> (f64, f64) {
    let (sx, sy) = h
        .corners
        .iter()
        .fold((0.0, 0.0), |(a, b), &(x, y)| (a + x, b + y));
    (sx / 4.0, sy / 4.0)
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Finds markers on every detection level, refines coarse ones at full
/// resolution and merges duplicates.
fn find_markers(img: &LumaView<'_>) -> Vec<FiducialHit> {
    let mut hits: Vec<FiducialHit> = Vec::new();
    for level in detection_levels(img) {
        let view = LumaView {
            width: level.width,
            height: level.height,
            data: &level.data,
        };
        let roi = Rect {
            x: 0,
            y: 0,
            w: level.width,
            h: level.height,
        };
        let b = binarize(&view, roi, 4.0, 12);
        let (w, h) = (level.width as usize, level.height as usize);
        let mut found = detect_fiducials(&b.bits, w, h);
        if found.len() < 3 {
            // Specks (salt-and-pepper noise, dust) break markers apart; a 3×3
            // majority vote removes isolated pixels and keeps module shapes.
            found.extend(detect_fiducials(&majority3(&b.bits, w, h), w, h));
        }
        for mut hit in found {
            hit.corners = hit.corners.map(|(x, y)| (x * level.scale, y * level.scale));
            hit.module_px *= level.scale;
            if level.scale > 1.0 {
                hit = refine(img, &hit).unwrap_or(hit);
            }
            let side = hit.module_px * 6.0 * f64::from(hit.scale);
            let duplicate = hits.iter().any(|o| {
                o.corner == hit.corner
                    && o.scale == hit.scale
                    && dist(center(o), center(&hit)) < side
            });
            if !duplicate {
                hits.push(hit);
            }
        }
    }
    hits
}

/// Each pixel takes the majority value of its 3×3 neighborhood (edges use the
/// pixels that exist).
fn majority3(bits: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut out = vec![false; bits.len()];
    for y in 0..h {
        for x in 0..w {
            let (mut dark, mut n) = (0, 0);
            for yy in y.saturating_sub(1)..(y + 2).min(h) {
                for xx in x.saturating_sub(1)..(x + 2).min(w) {
                    dark += usize::from(bits[yy * w + xx]);
                    n += 1;
                }
            }
            out[y * w + x] = dark * 2 > n;
        }
    }
    out
}

/// Re-detects a marker found on a coarse level in a full-resolution window.
fn refine(img: &LumaView<'_>, hit: &FiducialHit) -> Option<FiducialHit> {
    let side = hit.module_px * 6.0 * f64::from(hit.scale);
    let (cx, cy) = center(hit);
    let half = side * 1.2;
    let x0 = (cx - half).max(0.0) as u32;
    let y0 = (cy - half).max(0.0) as u32;
    let x1 = ((cx + half) as u32).min(img.width);
    let y1 = ((cy + half) as u32).min(img.height);
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return None;
    }
    let roi = Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    };
    let b = binarize(img, roi, hit.module_px as f32, 12);
    detect_fiducials(&b.bits, roi.w as usize, roi.h as usize)
        .into_iter()
        .map(|mut h| {
            h.corners = h
                .corners
                .map(|(x, y)| (x + f64::from(x0), y + f64::from(y0)));
            h
        })
        .filter(|h| h.corner == hit.corner && h.scale == hit.scale)
        .min_by(|a, b| dist(center(a), (cx, cy)).total_cmp(&dist(center(b), (cx, cy))))
}

/// Candidate (top-left, top-right, bottom-left) triples, best geometry first.
fn group(hits: &[FiducialHit]) -> Vec<[usize; 3]> {
    let mut triples = Vec::new();
    let of = |c: Corner| hits.iter().enumerate().filter(move |(_, h)| h.corner == c);
    for (i, tl) in of(Corner::TopLeft) {
        for (j, tr) in of(Corner::TopRight) {
            for (k, bl) in of(Corner::BottomLeft) {
                if tl.scale != tr.scale || tl.scale != bl.scale {
                    continue;
                }
                if tl.mirrored != tr.mirrored || tl.mirrored != bl.mirrored {
                    continue;
                }
                let (c0, c1, c2) = (center(tl), center(tr), center(bl));
                let (v1, v2) = ((c1.0 - c0.0, c1.1 - c0.1), (c2.0 - c0.0, c2.1 - c0.1));
                let (l1, l2) = (v1.0.hypot(v1.1), v2.0.hypot(v2.1));
                if l1 < 1.0 || l2 < 1.0 {
                    continue;
                }
                let cos = (v1.0 * v2.0 + v1.1 * v2.1) / (l1 * l2);
                let ratio = l1 / l2;
                let cross = v1.0 * v2.1 - v1.1 * v2.0;
                let handed = if tl.mirrored {
                    cross < 0.0
                } else {
                    cross > 0.0
                };
                let sizes = [tl.module_px, tr.module_px, bl.module_px];
                let (smin, smax) = sizes
                    .iter()
                    .fold((f64::MAX, 0f64), |(a, b), &s| (a.min(s), b.max(s)));
                if cos.abs() < 0.6 && (0.5..=2.0).contains(&ratio) && handed && smax <= 2.0 * smin {
                    triples.push((cos.abs() + ratio.ln().abs(), [i, j, k]));
                }
            }
        }
    }
    triples.sort_by(|a, b| a.0.total_cmp(&b.0));
    triples.into_iter().map(|(_, t)| t).collect()
}

/// Decodes every code found in a grayscale photo.
///
/// Returns an empty list when no code can be read; codes that are found but
/// fail verification are left out, never returned with unverified content.
///
/// # Errors
///
/// None today; the `Result` leaves room for future limits.
///
/// # Examples
///
/// ```
/// use idh_smc::{decode_photo, Encoder, LumaView, RenderOptions};
///
/// let code = Encoder::new().encode_bytes(b"photo")?;
/// let img = code.render(&RenderOptions::default());
/// let found = decode_photo(&LumaView::new(img.width, img.height, &img.data)?)?;
/// assert_eq!(found[0].decoded.payload, b"photo");
/// # Ok::<(), idh_smc::Error>(())
/// ```
pub fn decode_photo(img: &LumaView<'_>) -> Result<Vec<Detection>> {
    let hits = find_markers(img);
    let mut used = vec![false; hits.len()];
    let mut out = Vec::new();
    for triple in group(&hits) {
        if triple.iter().any(|&i| used[i]) {
            continue;
        }
        let [tl, tr, bl] = triple.map(|i| &hits[i]);
        if let Some(d) = decode_triple(img, tl, tr, bl) {
            for i in triple {
                used[i] = true;
            }
            out.push(d);
        }
    }
    Ok(out)
}

fn decode_triple(
    img: &LumaView<'_>,
    tl: &FiducialHit,
    tr: &FiducialHit,
    bl: &FiducialHit,
) -> Option<Detection> {
    let f = usize::from(tl.scale);
    let module = (tl.module_px + tr.module_px + bl.module_px) / 3.0;
    let span = (dist(center(tl), center(tr)) + dist(center(tl), center(bl))) / 2.0;
    let size = span / module + 6.0 * f as f64;
    let estimate = ((size - 17.0) / 4.0).round() as i64;
    let (lo, hi) = if f == 1 { (1, 40) } else { (41, 80) };
    for delta in [0i64, -1, 1, -2, 2] {
        let v = estimate + delta;
        if !(lo..=hi).contains(&v) {
            continue;
        }
        let version = Version::new(v as u8).ok()?;
        if let Some(d) = decode_version(img, version, [tl, tr, bl], module) {
            return Some(d);
        }
    }
    None
}

/// Per-module sampling transform: a global homography plus optional local
/// homographies for the cells between alignment marks. The outer cells also
/// serve the modules beyond the outermost marks, so bent paper is followed up
/// to the edge of the code.
struct Mapping {
    global: Homography,
    centers: Vec<usize>,
    cells: Vec<Option<Homography>>,
}

impl Mapping {
    fn at(&self, mx: f64, my: f64) -> Homography {
        let n = self.centers.len();
        if n >= 2 {
            let find = |m: f64| {
                (1..n - 1)
                    .rev()
                    .find(|&i| m >= self.centers[i] as f64 + 0.5)
                    .unwrap_or(0)
            };
            if let Some(h) = self.cells[find(my) * (n - 1) + find(mx)] {
                return h;
            }
        }
        self.global
    }
}

fn decode_version(
    img: &LumaView<'_>,
    v: Version,
    hits: [&FiducialHit; 3],
    module: f64,
) -> Option<Detection> {
    let s = v.size();
    let f = if v.number() > 40 { 2.0 } else { 1.0 };
    let side = 6.0 * f;
    let sf = s as f64;
    let origins = [(0.0, 0.0), (sf - side, 0.0), (0.0, sf - side)];
    let mut src = Vec::with_capacity(12);
    let mut dst = Vec::with_capacity(12);
    for (hit, (ox, oy)) in hits.iter().zip(origins) {
        let unit = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)];
        for (u, &c) in unit.iter().zip(&hit.corners) {
            src.push((ox + u.0, oy + u.1));
            dst.push(c);
        }
    }
    let (global, _) = Homography::ransac(&src, &dst, 0.6 * module, 0x1D4)?;

    // Contrast from the top-left marker's dark border and its light separator.
    let gray = |p: (f64, f64)| -> Option<u8> {
        let (x, y) = (p.0.floor(), p.1.floor());
        (x >= 0.0 && y >= 0.0 && (x as u32) < img.width && (y as u32) < img.height)
            .then(|| img.data[y as usize * img.width as usize + x as usize])
    };
    let mean = |pts: Vec<(f64, f64)>| {
        let vals: Vec<u32> = pts
            .into_iter()
            .filter_map(|p| gray(global.apply(p)))
            .map(u32::from)
            .collect();
        (!vals.is_empty()).then(|| (vals.iter().sum::<u32>() / vals.len() as u32) as u8)
    };
    let dark = mean(
        (0..s.min(6 * f as usize))
            .map(|y| (0.5, y as f64 + 0.5))
            .collect(),
    )?;
    let light = mean(
        (0..6 * f as usize)
            .map(|y| (side + 0.5, y as f64 + 0.5))
            .collect(),
    )?;
    let floor = min_contrast(dark, light);

    let mapping = align(
        img,
        v,
        global,
        &src,
        &dst,
        (f64::from(dark), f64::from(light)),
    );
    let global = mapping.global;

    // Binarize the code's region at full resolution.
    let corners = [
        (-1.0, -1.0),
        (sf + 1.0, -1.0),
        (sf + 1.0, sf + 1.0),
        (-1.0, sf + 1.0),
    ]
    .map(|p| global.apply(p));
    let x0 = corners
        .iter()
        .map(|p| p.0)
        .fold(f64::MAX, f64::min)
        .max(0.0) as u32;
    let y0 = corners
        .iter()
        .map(|p| p.1)
        .fold(f64::MAX, f64::min)
        .max(0.0) as u32;
    let x1 = (corners.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as u32).min(img.width);
    let y1 = (corners.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as u32).min(img.height);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let roi = Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    };
    let b = binarize(img, roi, module as f32, floor);
    let lookup = |p: (f64, f64)| -> Option<(bool, bool)> {
        let (x, y) = (p.0.floor(), p.1.floor());
        if x < f64::from(roi.x) || y < f64::from(roi.y) {
            return None;
        }
        let (xi, yi) = (x as u32 - roi.x, y as u32 - roi.y);
        (xi < roi.w && yi < roi.h).then(|| {
            let i = yi as usize * roi.w as usize + xi as usize;
            (b.bits[i], b.reliable[i])
        })
    };

    // Covered modules. A code never shows a uniform 5×5-module patch, so a
    // window whose module centers span less than half the code's own contrast
    // (and at least the contrast floor) is covered
    // (a finger, a sticker, paper). And true modules read near the dark or light
    // end of their window, while a flat occluder's gray sits mid-range. Both
    // become erasures: an erasure costs one parity symbol, a wrong guess two.
    let center_gray: Vec<i32> = (0..s * s)
        .map(|i| {
            let (mx, my) = ((i % s) as f64 + 0.5, (i / s) as f64 + 0.5);
            gray(mapping.at(mx, my).apply((mx, my))).map_or(-1, i32::from)
        })
        .collect();
    let span = i32::from(floor).max((i32::from(light) - i32::from(dark)) / 2);
    let covered = |x: usize, y: usize| -> bool {
        let g = center_gray[y * s + x];
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for yy in y.saturating_sub(2)..(y + 3).min(s) {
            for xx in x.saturating_sub(2)..(x + 3).min(s) {
                let v = center_gray[yy * s + xx];
                if v >= 0 {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        if g < 0 || hi - lo < span {
            return true;
        }
        // A window's extremes stand for the code's dark and light only if they
        // are near the levels measured on its marker: one stray code module
        // beside an occluder must not make the occluder's gray look dark.
        let (d, l) = (i32::from(dark), i32::from(light));
        let lo = lo.min(d + (l - d) / 4);
        let hi = hi.max(l - (l - d) / 2);
        (2 * g - lo - hi).abs() < (hi - lo) / 2
    };
    let mut modules = vec![false; s * s];
    let mut unreliable = vec![false; s * s];
    for y in 0..s {
        for x in 0..s {
            let (mx, my) = (x as f64 + 0.5, y as f64 + 0.5);
            let h = mapping.at(mx, my);
            let (mut votes, mut seen, mut weak) = (0, 0, false);
            // Samples 0.18 module from the center stay inside the module under
            // blur and small misalignment.
            let off = 0.18;
            for dy in [-off, 0.0, off] {
                for dx in [-off, 0.0, off] {
                    match lookup(h.apply((mx + dx, my + dy))) {
                        Some((bit, ok)) => {
                            votes += usize::from(bit);
                            seen += 1;
                            weak |= !ok;
                        }
                        None => weak = true,
                    }
                }
            }
            modules[y * s + x] = votes * 2 > seen;
            let agreement = votes.max(seen - votes);
            unreliable[y * s + x] = weak || seen < 9 || agreement < 6 || covered(x, y);
        }
    }
    let m = Matrix::from_modules(s, modules).ok()?;
    // Blur can mark far more modules unreliable than are wrong, and erasures
    // alone can then use up the parity. The bits themselves may still be good.
    let decoded = decode_matrix_with_erasures(&m, &unreliable)
        .or_else(|_| decode_matrix(&m))
        .ok()?;
    let grid = [(0.0, 0.0), (sf, 0.0), (sf, sf), (0.0, sf)].map(|p| {
        let (x, y) = global.apply(p);
        Point {
            x: x as f32,
            y: y as f32,
        }
    });
    Some(Detection {
        decoded,
        corners: grid,
    })
}

/// Locates the alignment marks of a version (from 7 up) and builds per-cell
/// homographies between them.
///
/// Marks are searched nearest-to-a-marker first, and the homography is refit
/// (marker corners plus every mark found so far) after each one. Marker
/// corners alone sit in three corners of the code, so they pin its perspective
/// poorly and the far corner can be off by several modules; each mark found
/// corrects the prediction for the next.
fn align(
    img: &LumaView<'_>,
    v: Version,
    global: Homography,
    src: &[(f64, f64)],
    dst: &[(f64, f64)],
    (dark, light): (f64, f64),
) -> Mapping {
    let centers = alignment_centers(v);
    let n = centers.len();
    let mut mapping = Mapping {
        global,
        centers: centers.clone(),
        cells: Vec::new(),
    };
    if n < 2 {
        return mapping;
    }
    let s = v.size();
    let map = reserved_map(v);
    let placed = |cx: usize, cy: usize| {
        map[cy * s + cx] == Reserved::Fixed(true)
            && map[cy * s + cx + 1] == Reserved::Fixed(false)
            && map[cy * s + cx + 2] == Reserved::Fixed(true)
    };
    let gray = |p: (f64, f64)| -> f64 {
        let (x, y) = (p.0.floor(), p.1.floor());
        if x >= 0.0 && y >= 0.0 && (x as u32) < img.width && (y as u32) < img.height {
            f64::from(img.data[y as usize * img.width as usize + x as usize])
        } else {
            128.0
        }
    };
    // A mark is trusted only if its best match is at least 70 % of the way from
    // the worst to the perfect score for this code's measured contrast; an
    // occluded mark is predicted from the nearest known position.
    let perfect = 16.0 * (255.0 - dark) + 8.0 * light;
    let worst = 16.0 * (255.0 - light) + 8.0 * dark;
    let accept = worst + 0.7 * (perfect - worst);
    let sf = s as f64;
    let mut order: Vec<(usize, usize)> = (0..n).flat_map(|j| (0..n).map(move |i| (i, j))).collect();
    order.sort_by(|&(i, j), &(k, l)| {
        let near = |a: usize, b: usize| {
            let (x, y) = (centers[a] as f64, centers[b] as f64);
            [(0.0, 0.0), (sf, 0.0), (0.0, sf)]
                .iter()
                .map(|&(mx, my)| (x - mx).hypot(y - my))
                .fold(f64::MAX, f64::min)
        };
        near(i, j).total_cmp(&near(k, l))
    });
    // Known positions, code to photo: the markers' centers, then every mark found.
    let mid = |q: &[(f64, f64)]| {
        let (x, y) = q.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        (x / q.len() as f64, y / q.len() as f64)
    };
    let mut known: Vec<_> = src
        .chunks(4)
        .zip(dst.chunks(4))
        .map(|(a, b)| (mid(a), mid(b)))
        .collect();
    let (mut src, mut dst) = (src.to_vec(), dst.to_vec());
    let mut cur = global;
    // Found image position of each lattice point; the rest are predicted.
    let mut found: Vec<Option<(f64, f64)>> = vec![None; n * n];
    for (i, j) in order {
        let (cx, cy) = (centers[i], centers[j]);
        {
            let (px, py) = (cx as f64 + 0.5, cy as f64 + 0.5);
            if !placed(cx, cy) {
                continue;
            }
            // Lens distortion bends the code smoothly, which no homography
            // follows: shift the prediction by the nearest found mark's residual.
            let mut shift = (0.0, 0.0);
            let mut nearest = usize::MAX;
            for (k, f) in found.iter().enumerate() {
                if let Some(at) = f {
                    let (a, b) = (k % n, k / n);
                    let d = a.abs_diff(i).max(b.abs_diff(j));
                    if d < nearest {
                        nearest = d;
                        let p = cur.apply((centers[a] as f64 + 0.5, centers[b] as f64 + 0.5));
                        shift = (at.0 - p.0, at.1 - p.1);
                    }
                }
            }
            let predict = |q: (f64, f64)| {
                let r = cur.apply(q);
                (r.0 + shift.0, r.1 + shift.1)
            };
            // Every shift that keeps the 25 samples inside the right modules
            // scores the same, so take the centroid of the near-best plateau
            // rather than its first point.
            let mut scores = Vec::with_capacity(169);
            for sy in -6..=6 {
                for sx in -6..=6 {
                    let (ox, oy) = (f64::from(sx) * 0.25, f64::from(sy) * 0.25);
                    let mut score = 0.0;
                    for dy in -2i32..=2 {
                        for dx in -2i32..=2 {
                            let ring = dx.unsigned_abs().max(dy.unsigned_abs());
                            let g =
                                gray(predict((px + ox + f64::from(dx), py + oy + f64::from(dy))));
                            score += if ring == 1 { g } else { 255.0 - g };
                        }
                    }
                    scores.push((score, ox, oy));
                }
            }
            let top = scores.iter().map(|s| s.0).fold(f64::MIN, f64::max);
            let near: Vec<_> = scores
                .iter()
                .filter(|s| s.0 >= top - 0.01 * top.abs())
                .collect();
            let count = near.len() as f64;
            let best = (
                top,
                near.iter().map(|s| s.1).sum::<f64>() / count,
                near.iter().map(|s| s.2).sum::<f64>() / count,
            );
            if best.0 >= accept {
                let at = predict((px + best.1, py + best.2));
                found[j * n + i] = Some(at);
                known.push(((px, py), at));
                src.push((px, py));
                dst.push(at);
                cur = Homography::fit(&src, &dst).unwrap_or(cur);
            }
        }
    }
    mapping.global = cur;
    let found: Vec<(f64, f64)> = (0..n * n)
        .map(|k| {
            found[k].unwrap_or_else(|| {
                // No mark here (a marker covers the spot, or it was not found):
                // the prediction, shifted by the nearest known position's residual.
                let q = (centers[k % n] as f64 + 0.5, centers[k / n] as f64 + 0.5);
                let p = cur.apply(q);
                known
                    .iter()
                    .min_by(|a, b| dist(a.0, q).total_cmp(&dist(b.0, q)))
                    .map_or(p, |&(code, at)| {
                        let c = cur.apply(code);
                        (p.0 + at.0 - c.0, p.1 + at.1 - c.1)
                    })
            })
        })
        .collect();
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let code = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                .map(|(a, b)| (centers[a] as f64 + 0.5, centers[b] as f64 + 0.5));
            let image =
                [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(a, b)| found[b * n + a]);
            mapping.cells.push(Homography::from_4(code, image));
        }
    }
    mapping
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Encoder, RenderOptions};

    #[test]
    fn decodes_clean_render() {
        let m = Encoder::new().encode_bytes(b"clean render").unwrap();
        let img = m.render(&RenderOptions::default());
        let found =
            decode_photo(&LumaView::new(img.width, img.height, &img.data).unwrap()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].decoded.payload, b"clean render");
    }

    #[test]
    fn large_photos_skip_the_full_resolution_level() {
        // A 24-megapixel frame is searched on halved copies only; full
        // resolution is visited just in small windows around found markers.
        let px = vec![200u8; 5657 * 4243];
        let levels = detection_levels(&LumaView::new(5657, 4243, &px).unwrap());
        assert!(!levels.is_empty());
        assert!(
            levels
                .iter()
                .all(|l| l.scale > 1.0 && l.width.max(l.height) <= LEVEL_MAX)
        );
        // A small photo is searched as it is.
        let small = vec![200u8; 640 * 480];
        let levels = detection_levels(&LumaView::new(640, 480, &small).unwrap());
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].scale, 1.0);
    }

    #[test]
    fn decodes_two_codes_in_one_photo() {
        let a = Encoder::new()
            .encode_bytes(b"first")
            .unwrap()
            .render(&RenderOptions::default());
        let b = Encoder::new()
            .encode_bytes(b"second code")
            .unwrap()
            .render(&RenderOptions::default());
        let (w, h) = (a.width + b.width + 40, a.height.max(b.height) + 40);
        let mut canvas = vec![255u8; (w * h) as usize];
        for (img, ox) in [(&a, 20u32), (&b, 20 + a.width)] {
            for y in 0..img.height {
                for x in 0..img.width {
                    canvas[((y + 20) * w + x + ox) as usize] =
                        img.data[(y * img.width + x) as usize];
                }
            }
        }
        let mut payloads: Vec<Vec<u8>> = decode_photo(&LumaView::new(w, h, &canvas).unwrap())
            .unwrap()
            .into_iter()
            .map(|d| d.decoded.payload)
            .collect();
        payloads.sort();
        assert_eq!(payloads, vec![b"first".to_vec(), b"second code".to_vec()]);
    }

    #[cfg(feature = "simulate")]
    mod simulated {
        use super::*;
        use crate::EccLevel;
        use crate::simulate::{Distortion, photograph, trial};

        #[test]
        fn decodes_tilted_and_rotated() {
            let m = Encoder::new().encode_bytes(b"tilt").unwrap();
            let d = Distortion {
                tilt_deg: 40.0,
                rotate_deg: 25.0,
                ..Distortion::default()
            };
            assert!(trial(&m, b"tilt", &d, 11).exact);
        }

        #[test]
        fn decodes_v80_with_barrel_distortion() {
            let data = vec![0xA5u8; 6000];
            let m = Encoder::new()
                .version(Version::new(80).unwrap())
                .encode_bytes(&data)
                .unwrap();
            let d = Distortion {
                radial_k1: 0.02,
                px_per_module: 5.0,
                ..Distortion::default()
            };
            assert!(trial(&m, &data, &d, 4).exact);
        }

        #[test]
        fn v80_in_24mp_frame() {
            let data = vec![0x3Cu8; 6000];
            let m = Encoder::new()
                .version(Version::new(80).unwrap())
                .encode_bytes(&data)
                .unwrap();
            let d = Distortion {
                canvas: Some((5657, 4243)),
                code_fraction: Some(0.25),
                ..Distortion::default()
            };
            assert!(trial(&m, &data, &d, 8).exact);
        }

        #[test]
        fn flat_occlusion_becomes_erasures() {
            // 10 % flat occlusion at ECC Quartile: the covered modules must come
            // back as erasures (an erasure costs one parity symbol, a wrong guess two).
            let data = vec![7u8; 300];
            let m = Encoder::new()
                .ecc(EccLevel::Quartile)
                .version(Version::new(20).unwrap())
                .encode_bytes(&data)
                .unwrap();
            let d = Distortion {
                occlusion: 0.10,
                ..Distortion::default()
            };
            let photo = photograph(&m, &d, 21);
            let found =
                decode_photo(&LumaView::new(photo.width, photo.height, &photo.gray).unwrap())
                    .unwrap();
            assert_eq!(found.len(), 1, "not decoded");
            assert_eq!(found[0].decoded.payload, data);
            let total = crate::matrix::layout::data_capacity_bits(Version::new(20).unwrap()) / 16;
            assert!(
                found[0].decoded.erasures * 10 >= total,
                "{} erasures of {total}",
                found[0].decoded.erasures
            );
        }
    }
}
