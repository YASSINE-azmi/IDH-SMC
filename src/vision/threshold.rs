//! Tiled adaptive Otsu binarization with a minimum-contrast guard (the paper's
//! section 5.3, see `docs/DECISIONS.md` D7).

use super::LumaView;

/// A rectangle of pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) w: u32,
    pub(crate) h: u32,
}

/// The result of binarizing a region: one entry per pixel of the region,
/// row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Binarized {
    /// `true` = dark.
    pub(crate) bits: Vec<bool>,
    /// `false` where the pixel's tile had too little contrast to decide.
    pub(crate) reliable: Vec<bool>,
}

/// Tile side for a given module size: at least 32 pixels and 8 modules, so a
/// tile over a properly masked data area always holds both colors.
pub(crate) fn tile_size(module_px: f32) -> usize {
    ((8.0 * module_px).round() as usize).max(32)
}

/// The contrast floor for a code whose fiducials read `dark` and `light`:
/// max(12, 0.3 × (light − dark)).
pub(crate) fn min_contrast(fiducial_dark: u8, fiducial_light: u8) -> u8 {
    let c = f32::from(fiducial_light.saturating_sub(fiducial_dark)) * 0.3;
    (c.round() as u8).max(12)
}

/// Otsu's threshold of a histogram, with the means of the two classes
/// (pixels ≤ threshold, pixels above). `None` for an empty histogram.
fn otsu(hist: &[u32; 256]) -> Option<(u8, f64, f64)> {
    let total: u64 = hist.iter().map(|&c| u64::from(c)).sum();
    if total == 0 {
        return None;
    }
    let sum_all: f64 = hist
        .iter()
        .enumerate()
        .map(|(i, &c)| i as f64 * f64::from(c))
        .sum();
    let (mut w0, mut sum0) = (0f64, 0f64);
    let mut best = (0u8, -1f64, 0f64, 0f64);
    for (t, &count) in hist.iter().enumerate() {
        w0 += f64::from(count);
        sum0 += t as f64 * f64::from(count);
        let w1 = total as f64 - w0;
        if w0 == 0.0 || w1 == 0.0 {
            continue;
        }
        let (m0, m1) = (sum0 / w0, (sum_all - sum0) / w1);
        let between = w0 * w1 * (m0 - m1) * (m0 - m1);
        if between > best.1 {
            best = (t as u8, between, m0, m1);
        }
    }
    if best.1 < 0.0 {
        // A single gray level: both "classes" share it.
        let level = sum_all / total as f64;
        return Some((level as u8, level, level));
    }
    Some((best.0, best.2, best.3))
}

/// Binarizes `roi` of `img` with tiled Otsu thresholds.
///
/// Tiles are [`tile_size`] wide with 50 % overlap; each pixel's threshold is
/// interpolated bilinearly between the four surrounding tile centers. A tile
/// whose class means differ by less than `min_contrast` has no threshold of its
/// own (it borrows the mean of the good tiles) and its pixels are marked
/// unreliable.
pub(crate) fn binarize(
    img: &LumaView<'_>,
    roi: Rect,
    module_px: f32,
    min_contrast: u8,
) -> Binarized {
    let (rw, rh) = (roi.w as usize, roi.h as usize);
    let t = tile_size(module_px).min(rw.max(rh)).max(1);
    let step = (t / 2).max(1);
    let count = |n: usize| {
        if n <= t {
            1
        } else {
            (n - t).div_ceil(step) + 1
        }
    };
    let (nx, ny) = (count(rw), count(rh));
    let origin = |i: usize, n: usize| (i * step).min(n.saturating_sub(t));

    // Per tile: threshold and whether its contrast is enough.
    let mut thresholds = vec![0f64; nx * ny];
    let mut good = vec![false; nx * ny];
    for ty in 0..ny {
        for tx in 0..nx {
            let (x0, y0) = (origin(tx, rw), origin(ty, rh));
            let mut hist = [0u32; 256];
            for y in y0..(y0 + t).min(rh) {
                let row = (roi.y as usize + y) * img.width as usize + roi.x as usize;
                for x in x0..(x0 + t).min(rw) {
                    hist[usize::from(img.data[row + x])] += 1;
                }
            }
            if let Some((thr, m0, m1)) = otsu(&hist) {
                thresholds[ty * nx + tx] = f64::from(thr);
                good[ty * nx + tx] = m1 - m0 >= f64::from(min_contrast);
            }
        }
    }
    let good_count = good.iter().filter(|&&g| g).count();
    let fallback = if good_count == 0 {
        127.0
    } else {
        thresholds
            .iter()
            .zip(&good)
            .filter(|&(_, &g)| g)
            .map(|(t, _)| t)
            .sum::<f64>()
            / good_count as f64
    };
    for (thr, &g) in thresholds.iter_mut().zip(&good) {
        if !g {
            *thr = fallback;
        }
    }

    // Per pixel: bilinear threshold between tile centers, reliability from the
    // nearest tile.
    let center = |i: usize, n: usize| origin(i, n) as f64 + t.min(n) as f64 / 2.0;
    let locate = |p: usize, n: usize, tiles: usize| -> (usize, usize, f64) {
        let pf = p as f64 + 0.5;
        let mut i = 0;
        while i + 1 < tiles && center(i + 1, n) <= pf {
            i += 1;
        }
        let j = (i + 1).min(tiles - 1);
        let (c0, c1) = (center(i, n), center(j, n));
        let f = if j == i || c1 <= c0 {
            0.0
        } else {
            ((pf - c0) / (c1 - c0)).clamp(0.0, 1.0)
        };
        (i, j, f)
    };
    let xs: Vec<(usize, usize, f64)> = (0..rw).map(|x| locate(x, rw, nx)).collect();
    let mut bits = vec![false; rw * rh];
    let mut reliable = vec![false; rw * rh];
    for y in 0..rh {
        let (y0, y1, fy) = locate(y, rh, ny);
        let row = (roi.y as usize + y) * img.width as usize + roi.x as usize;
        for (x, &(x0, x1, fx)) in xs.iter().enumerate() {
            let thr = |tx: usize, ty: usize| thresholds[ty * nx + tx];
            let top = thr(x0, y0) * (1.0 - fx) + thr(x1, y0) * fx;
            let bottom = thr(x0, y1) * (1.0 - fx) + thr(x1, y1) * fx;
            let threshold = top * (1.0 - fy) + bottom * fy;
            bits[y * rw + x] = f64::from(img.data[row + x]) <= threshold;
            let (nxt, nyt) = (
                if fx < 0.5 { x0 } else { x1 },
                if fy < 0.5 { y0 } else { y1 },
            );
            reliable[y * rw + x] = good[nyt * nx + nxt];
        }
    }
    Binarized { bits, reliable }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(w: u32, h: u32, data: &[u8]) -> LumaView<'_> {
        LumaView::new(w, h, data).unwrap()
    }

    fn checkerboard(w: usize, h: usize, sq: usize, gradient: f64) -> Vec<u8> {
        (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let base = if (x / sq + y / sq) % 2 == 0 {
                    30.0
                } else {
                    220.0
                };
                (base * (1.0 - gradient * x as f64 / w as f64)) as u8
            })
            .collect()
    }

    #[test]
    fn otsu_splits_bimodal_tile() {
        let mut hist = [0u32; 256];
        hist[40] = 500;
        hist[200] = 300;
        let (t, m0, m1) = otsu(&hist).unwrap();
        assert!((40..200).contains(&t), "{t}");
        assert_eq!((m0, m1), (40.0, 200.0));
    }

    #[test]
    fn gradient_lit_checkerboard_binarizes() {
        let (w, h, sq) = (256, 256, 8);
        let data = checkerboard(w, h, sq, 0.4);
        let b = binarize(
            &view(w as u32, h as u32, &data),
            Rect {
                x: 0,
                y: 0,
                w: 256,
                h: 256,
            },
            4.0,
            12,
        );
        let (mut ok, mut all) = (0, 0);
        for cy in (sq / 2..h).step_by(sq) {
            for cx in (sq / 2..w).step_by(sq) {
                all += 1;
                let dark = (cx / sq + cy / sq) % 2 == 0;
                ok += usize::from(b.bits[cy * w + cx] == dark);
            }
        }
        assert!(ok * 100 >= all * 99, "{ok}/{all}");
    }

    #[test]
    fn flat_patch_is_unreliable() {
        let (w, h, sq) = (256, 256, 8);
        let mut data = checkerboard(w, h, sq, 0.0);
        let (p0, p1) = (70, 185); // about 20 % of the area
        for y in p0..p1 {
            for x in p0..p1 {
                data[y * w + x] = 128;
            }
        }
        let b = binarize(
            &view(w as u32, h as u32, &data),
            Rect {
                x: 0,
                y: 0,
                w: 256,
                h: 256,
            },
            4.0,
            12,
        );
        let t = tile_size(4.0);
        for y in p0 + t..p1 - t {
            for x in p0 + t..p1 - t {
                assert!(
                    !b.reliable[y * w + x],
                    "patch pixel ({x},{y}) marked reliable"
                );
            }
        }
        let (mut good, mut all) = (0, 0);
        for y in 0..h {
            for x in 0..w {
                let far = x + t < p0 || x > p1 + t || y + t < p0 || y > p1 + t;
                if far && x % sq == sq / 2 && y % sq == sq / 2 {
                    all += 1;
                    let dark = (x / sq + y / sq) % 2 == 0;
                    good += usize::from(b.reliable[y * w + x] && b.bits[y * w + x] == dark);
                }
            }
        }
        assert!(good * 100 >= all * 99, "{good}/{all}");
    }

    #[test]
    fn tile_size_scales_with_module_size() {
        assert_eq!(tile_size(10.0), 80);
        assert_eq!(tile_size(2.0), 32);
    }

    #[test]
    fn contrast_floor() {
        assert_eq!(min_contrast(20, 220), 60);
        assert_eq!(min_contrast(100, 120), 12);
        assert_eq!(min_contrast(200, 100), 12);
    }
}
