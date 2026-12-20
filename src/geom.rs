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

    #[test]
    fn collinear_points_are_rejected() {
        let src = [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (3.0, 3.0)];
        assert!(Homography::from_4(src, src).is_none());
    }
}
