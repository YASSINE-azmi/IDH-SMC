//! Plane projective geometry shared by the simulator and the photo decoder.
// Each feature uses a different subset of this module.
#![allow(dead_code)]

/// A 3×3 projective transform (homography), row-major, normalized so the last
/// entry is 1 when possible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Homography(pub(crate) [f64; 9]);

impl Homography {
    /// The transform taking the four `src` points exactly to the four `dst`
    /// points, or `None` if they are degenerate (three in a line).
    pub(crate) fn from_4(src: [(f64, f64); 4], dst: [(f64, f64); 4]) -> Option<Self> {
        let mut a = [[0f64; 9]; 8];
        for (i, (&(x, y), &(u, v))) in src.iter().zip(&dst).enumerate() {
            a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }
        for col in 0..8 {
            let pivot = (col..8).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
            if a[pivot][col].abs() < 1e-10 {
                return None;
            }
            a.swap(col, pivot);
            for row in 0..8 {
                if row != col {
                    let f = a[row][col] / a[col][col];
                    for k in col..9 {
                        a[row][k] -= f * a[col][k];
                    }
                }
            }
        }
        let mut h = [1f64; 9];
        for (i, slot) in h.iter_mut().take(8).enumerate() {
            *slot = a[i][8] / a[i][i];
        }
        h.iter().all(|v| v.is_finite()).then_some(Self(h))
    }

    /// Maps a point.
    pub(crate) fn apply(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let h = &self.0;
        let w = h[6] * x + h[7] * y + h[8];
        (
            (h[0] * x + h[1] * y + h[2]) / w,
            (h[3] * x + h[4] * y + h[5]) / w,
        )
    }

    /// The inverse transform.
    pub(crate) fn inverse(&self) -> Self {
        let h = &self.0;
        let det = h[0] * (h[4] * h[8] - h[5] * h[7]) - h[1] * (h[3] * h[8] - h[5] * h[6])
            + h[2] * (h[3] * h[7] - h[4] * h[6]);
        let c = [
            h[4] * h[8] - h[5] * h[7],
            h[2] * h[7] - h[1] * h[8],
            h[1] * h[5] - h[2] * h[4],
            h[5] * h[6] - h[3] * h[8],
            h[0] * h[8] - h[2] * h[6],
            h[2] * h[3] - h[0] * h[5],
            h[3] * h[7] - h[4] * h[6],
            h[1] * h[6] - h[0] * h[7],
            h[0] * h[4] - h[1] * h[3],
        ];
        Self(c.map(|v| v / det))
    }
}

/// Hartley normalization: moves points to their centroid and scales them to
/// an average distance of √2. Returns the normalized points and the transform.
fn normalize(pts: &[(f64, f64)]) -> (Vec<(f64, f64)>, Homography) {
    let n = pts.len() as f64;
    let (cx, cy) = pts
        .iter()
        .fold((0.0, 0.0), |(a, b), &(x, y)| (a + x / n, b + y / n));
    let mean_dist = pts
        .iter()
        .map(|&(x, y)| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt())
        .sum::<f64>()
        / n;
    let s = if mean_dist > 1e-12 {
        std::f64::consts::SQRT_2 / mean_dist
    } else {
        1.0
    };
    let t = Homography([s, 0.0, -s * cx, 0.0, s, -s * cy, 0.0, 0.0, 1.0]);
    (pts.iter().map(|&p| t.apply(p)).collect(), t)
}

impl Homography {
    /// Least-squares homography from 4 or more correspondences (normalized
    /// direct linear transform with h₃₃ = 1, solved by Gaussian elimination on
    /// the normal equations). `None` for degenerate input.
    pub(crate) fn fit(src: &[(f64, f64)], dst: &[(f64, f64)]) -> Option<Self> {
        if src.len() < 4 || src.len() != dst.len() {
            return None;
        }
        let (ns, ts) = normalize(src);
        let (nd, td) = normalize(dst);
        // Accumulate AᵀA (8×8) and Aᵀb for rows [x, y, 1, 0, 0, 0, −ux, −uy | u], etc.
        let mut m = [[0f64; 9]; 8];
        for (&(x, y), &(u, v)) in ns.iter().zip(&nd) {
            for (row, rhs) in [
                ([x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], u),
                ([0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y], v),
            ] {
                for i in 0..8 {
                    for j in 0..8 {
                        m[i][j] += row[i] * row[j];
                    }
                    m[i][8] += row[i] * rhs;
                }
            }
        }
        for col in 0..8 {
            let pivot = (col..8).max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs()))?;
            if m[pivot][col].abs() < 1e-12 {
                return None;
            }
            m.swap(col, pivot);
            for row in 0..8 {
                if row != col {
                    let f = m[row][col] / m[col][col];
                    for k in col..9 {
                        m[row][k] -= f * m[col][k];
                    }
                }
            }
        }
        let mut h = [1f64; 9];
        for (i, slot) in h.iter_mut().take(8).enumerate() {
            *slot = m[i][8] / m[i][i];
        }
        // Undo the normalization: H = Td⁻¹ · Hn · Ts.
        let hn = Self(h);
        let full = td.inverse().compose(&hn).compose(&ts);
        full.0
            .iter()
            .all(|v| v.is_finite())
            .then_some(full.normalized())
    }

    /// `self ∘ other`: apply `other` first.
    fn compose(&self, other: &Self) -> Self {
        let (a, b) = (&self.0, &other.0);
        let mut c = [0f64; 9];
        for r in 0..3 {
            for k in 0..3 {
                c[r * 3 + k] = (0..3).map(|j| a[r * 3 + j] * b[j * 3 + k]).sum();
            }
        }
        Self(c)
    }

    fn normalized(self) -> Self {
        let s = self.0[8];
        if s.abs() > 1e-15 {
            Self(self.0.map(|v| v / s))
        } else {
            self
        }
    }

    /// Robust fit with RANSAC: repeatedly fits 4 random correspondences, keeps
    /// the model with the most inliers (reprojection error < `threshold_px`),
    /// then refits on all of its inliers. The iteration count follows the
    /// paper's equation 41 with 99 % confidence, adapted to the best inlier share
    /// so far and capped at 2,000. Deterministic for a given `seed`.
    pub(crate) fn ransac(
        src: &[(f64, f64)],
        dst: &[(f64, f64)],
        threshold_px: f64,
        seed: u64,
    ) -> Option<(Self, Vec<usize>)> {
        let n = src.len();
        if n < 4 || n != dst.len() {
            return None;
        }
        let mut state = seed | 1;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let inliers_of = |h: &Self| -> Vec<usize> {
            (0..n)
                .filter(|&i| {
                    let (x, y) = h.apply(src[i]);
                    (x - dst[i].0).hypot(y - dst[i].1) < threshold_px
                })
                .collect()
        };
        let mut best: Vec<usize> = Vec::new();
        let mut budget = 2000usize;
        let mut iter = 0;
        while iter < budget {
            iter += 1;
            let mut idx = [0usize; 4];
            let mut k = 0;
            while k < 4 {
                let c = (next() % n as u64) as usize;
                if !idx[..k].contains(&c) {
                    idx[k] = c;
                    k += 1;
                }
            }
            let s4 = idx.map(|i| src[i]);
            let d4 = idx.map(|i| dst[i]);
            let Some(h) = Self::from_4(s4, d4) else {
                continue;
            };
            let inl = inliers_of(&h);
            if inl.len() > best.len() {
                best = inl;
                let w = best.len() as f64 / n as f64;
                let p_good = w.powi(4).clamp(1e-9, 1.0 - 1e-12);
                let needed = ((1.0 - 0.99f64).ln() / (1.0 - p_good).ln()).ceil();
                budget = budget.min(needed.max(1.0) as usize);
                if best.len() == n {
                    break;
                }
            }
        }
        if best.len() < 4 {
            return None;
        }
        let s: Vec<_> = best.iter().map(|&i| src[i]).collect();
        let d: Vec<_> = best.iter().map(|&i| dst[i]).collect();
        let refined = Self::fit(&s, &d)?;
        let inliers = inliers_of(&refined);
        (inliers.len() >= 4).then_some((refined, inliers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_points_map_exactly_and_invert() {
        let src = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let dst = [(3.0, 4.0), (40.0, 7.0), (35.0, 50.0), (1.0, 33.0)];
        let h = Homography::from_4(src, dst).unwrap();
        for (s, d) in src.iter().zip(&dst) {
            let (x, y) = h.apply(*s);
            assert!((x - d.0).abs() < 1e-9 && (y - d.1).abs() < 1e-9);
            let (u, v) = h.inverse().apply(*d);
            assert!((u - s.0).abs() < 1e-9 && (v - s.1).abs() < 1e-9);
        }
    }

    fn known() -> Homography {
        Homography([1.2, 0.1, 30.0, -0.05, 0.9, 12.0, 0.0004, -0.0002, 1.0])
    }

    #[test]
    fn exact_four_points_recover_known_h() {
        let h = known();
        let src = [(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0)];
        let dst = src.map(|p| h.apply(p));
        let fit = Homography::fit(&src, &dst).unwrap();
        for p in [(10.0, 10.0), (55.0, 70.0), (99.0, 1.0)] {
            let (a, b) = (fit.apply(p), h.apply(p));
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
        }
    }

    #[test]
    fn ransac_ignores_outliers() {
        let h = known();
        let mut src: Vec<(f64, f64)> = (0..12)
            .map(|i| ((i % 4) as f64 * 30.0, (i / 4) as f64 * 25.0))
            .collect();
        let mut dst: Vec<(f64, f64)> = src.iter().map(|&p| h.apply(p)).collect();
        for (i, wild) in [
            (5.0, 900.0),
            (400.0, -30.0),
            (-80.0, 3.0),
            (1000.0, 1000.0),
            (7.0, 7.0),
        ]
        .into_iter()
        .enumerate()
        {
            src.push((i as f64 * 11.0 + 3.0, 40.0));
            dst.push(wild);
        }
        let (fit, inliers) = Homography::ransac(&src, &dst, 1.0, 42).unwrap();
        assert_eq!(inliers, (0..12).collect::<Vec<_>>());
        for &p in &src[..12] {
            let (a, b) = (fit.apply(p), h.apply(p));
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.5);
        }
    }

    #[test]
    fn collinear_points_are_rejected() {
        let src = [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (3.0, 3.0)];
        assert!(Homography::from_4(src, src).is_none());
    }
}
