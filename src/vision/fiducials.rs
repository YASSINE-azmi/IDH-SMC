//! Finding and reading the corner fiducials (see `docs/FORMAT.md` §2).

use super::components::{components, quad_area};
use crate::geom::Homography;
use crate::matrix::fiducial::FID_IDS;

/// Which corner of the code a marker belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
}

/// A marker found in a bit image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FiducialHit {
    pub(crate) corner: Corner,
    /// 1 for versions 1–40, 2 for versions 41–80.
    pub(crate) scale: u8,
    /// The marker's own corners (its top-left, top-right, bottom-right,
    /// bottom-left in code orientation), in image pixels.
    pub(crate) corners: [(f64, f64); 4],
    /// Estimated size of one module, in pixels.
    pub(crate) module_px: f64,
    /// The photo shows the code mirrored.
    pub(crate) mirrored: bool,
}

/// Finds every marker in a `w × h` bit image (`true` = dark).
///
/// A marker's dark border ring and its dark inner cells form one component
/// whose outline is a quadrilateral filling 55–92 % of its area. Each candidate
/// is read through the 8 possible corner orderings; an ordering whose 16 inner
/// cells match a marker identifier within one cell gives the corner, scale and
/// orientation.
pub(crate) fn detect_fiducials(bits: &[bool], w: usize, h: usize) -> Vec<FiducialHit> {
    let max_area = (w * h) / 4;
    let mut hits = Vec::new();
    for c in components(bits, w, h, 36, max_area.max(36)) {
        let area = quad_area(&c.quad);
        if area < 36.0 {
            continue;
        }
        let fill = c.area as f64 / area;
        if !(0.55..=0.92).contains(&fill) {
            continue;
        }
        let sides: Vec<f64> = (0..4)
            .map(|i| dist(c.quad[i], c.quad[(i + 1) % 4]))
            .collect();
        let (lo, hi) = sides
            .iter()
            .fold((f64::MAX, 0f64), |(a, b), &s| (a.min(s), b.max(s)));
        if hi > 4.0 * lo {
            continue;
        }
        if let Some(hit) = read_marker(bits, w, h, c.quad) {
            hits.push(hit);
        }
    }
    hits
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Tries the 8 corner orderings of `quad` and returns the first that reads as a
/// known marker.
fn read_marker(bits: &[bool], w: usize, h: usize, quad: [(f64, f64); 4]) -> Option<FiducialHit> {
    let unit = [(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)];
    for mirrored in [false, true] {
        for shift in 0..4 {
            let order: [(f64, f64); 4] = std::array::from_fn(|k| {
                let i = if mirrored {
                    (shift + 4 - k) % 4
                } else {
                    (shift + k) % 4
                };
                quad[i]
            });
            let Some(hm) = Homography::from_4(unit, order) else {
                continue;
            };
            let sample = |cx: usize, cy: usize| -> Option<bool> {
                let (x, y) = hm.apply((cx as f64 + 0.5, cy as f64 + 0.5));
                let (xi, yi) = (x.floor(), y.floor());
                (xi >= 0.0 && yi >= 0.0 && (xi as usize) < w && (yi as usize) < h)
                    .then(|| bits[yi as usize * w + xi as usize])
            };
            // The border ring must read dark.
            let ring_dark = (0..6)
                .flat_map(|i| [(i, 0), (i, 5), (0, i), (5, i)])
                .filter(|&(x, y)| sample(x, y) == Some(true))
                .count();
            if ring_dark < 18 {
                continue;
            }
            let mut id = 0u16;
            for r in 0..4 {
                for col in 0..4 {
                    if sample(col + 1, r + 1)? {
                        id |= 1 << (r * 4 + col);
                    }
                }
            }
            for (tier, ids) in FID_IDS.iter().enumerate() {
                for (k, &candidate) in ids.iter().enumerate() {
                    if (candidate ^ id).count_ones() <= 1 {
                        let corner = [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft][k];
                        let scale = tier as u8 + 1;
                        let side = (0..4)
                            .map(|i| dist(order[i], order[(i + 1) % 4]))
                            .sum::<f64>()
                            / 4.0;
                        return Some(FiducialHit {
                            corner,
                            scale,
                            corners: order,
                            module_px: side / (6.0 * f64::from(scale)),
                            mirrored,
                        });
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Encoder, RenderOptions, Version};

    fn bits_of(m: &crate::Matrix, px: u32) -> (Vec<bool>, usize, usize) {
        let img = m.render(&RenderOptions {
            module_px: px,
            ..RenderOptions::default()
        });
        let bits = img.data.iter().map(|&v| v < 128).collect();
        (bits, img.width as usize, img.height as usize)
    }

    #[test]
    fn finds_three_markers_on_clean_render() {
        for v in [10u8, 60] {
            let m = Encoder::new()
                .version(Version::new(v).unwrap())
                .encode_bytes(b"markers")
                .unwrap();
            let (bits, w, h) = bits_of(&m, 4);
            let hits = detect_fiducials(&bits, w, h);
            let scale = if v > 40 { 2 } else { 1 };
            for corner in [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft] {
                let found: Vec<_> = hits.iter().filter(|h| h.corner == corner).collect();
                assert_eq!(found.len(), 1, "v{v} {corner:?}: {hits:?}");
                assert_eq!(found[0].scale, scale);
                assert!(!found[0].mirrored);
                assert!(
                    (found[0].module_px - 4.0).abs() < 0.2,
                    "{}",
                    found[0].module_px
                );
            }
            let tl = hits.iter().find(|h| h.corner == Corner::TopLeft).unwrap();
            let q = 16.0; // 4-module quiet zone at 4 px
            assert!((tl.corners[0].0 - q).abs() < 1.0 && (tl.corners[0].1 - q).abs() < 1.0);
        }
    }

    #[cfg(feature = "simulate")]
    #[test]
    fn finds_markers_at_45_degrees() {
        use crate::simulate::{Distortion, photograph};
        use crate::vision::LumaView;
        use crate::vision::threshold::{Rect, binarize};
        let m = Encoder::new().encode_bytes(b"tilted markers").unwrap();
        let d = Distortion {
            tilt_deg: 45.0,
            rotate_deg: 20.0,
            px_per_module: 8.0,
            ..Distortion::default()
        };
        let p = photograph(&m, &d, 3);
        let img = LumaView::new(p.width, p.height, &p.gray).unwrap();
        let roi = Rect {
            x: 0,
            y: 0,
            w: p.width,
            h: p.height,
        };
        let b = binarize(&img, roi, 8.0, 12);
        let hits = detect_fiducials(&b.bits, p.width as usize, p.height as usize);
        for corner in [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft] {
            assert!(
                hits.iter().any(|h| h.corner == corner),
                "missing {corner:?}: {hits:?}"
            );
        }
    }

    #[test]
    fn rejects_plain_squares() {
        let (w, h) = (120, 120);
        let mut bits = vec![false; w * h];
        // A solid square and a hollow ring with nothing inside.
        for y in 10..40 {
            for x in 10..40 {
                bits[y * w + x] = true;
            }
        }
        for y in 60..96 {
            for x in 60..96 {
                let ring = !(66..90).contains(&x) || !(66..90).contains(&y);
                bits[y * w + x] = ring;
            }
        }
        assert!(detect_fiducials(&bits, w, h).is_empty());
    }

    #[test]
    fn mirrored_code_is_detected_as_mirrored() {
        let m = Encoder::new().encode_bytes(b"mirror").unwrap();
        let (bits, w, h) = bits_of(&m, 4);
        let flipped: Vec<bool> = (0..w * h)
            .map(|i| bits[(i / w) * w + (w - 1 - i % w)])
            .collect();
        let hits = detect_fiducials(&flipped, w, h);
        assert_eq!(hits.len(), 3);
        assert!(hits.iter().all(|h| h.mirrored));
    }
}
