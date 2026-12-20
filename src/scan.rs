//! Scan orders: ways of walking a 2D grid as a 1D sequence.
//!
//! The Hilbert curve (the paper's section 3.1) keeps neighbors in the grid close
//! together in the sequence, which helps the entropy coder. Raster and Morton
//! (Z-order) scans are provided for comparison.
// Raster and Morton orders are used only through benchmarks and tests.
#![cfg_attr(not(test), allow(dead_code))]

/// The Hilbert distance of the cell `(x, y)` on a `2^order × 2^order` grid.
///
/// This is the paper's Algorithm 1. Its base case on a 2 × 2 grid visits
/// (0, 0), (0, 1), (1, 1), (1, 0) in that order.
///
/// # Panics
///
/// Panics if `order > 31`, or if `x` or `y` is not below `2^order`.
///
/// # Examples
///
/// ```
/// use idh_smc::scan::hilbert_index;
/// assert_eq!(hilbert_index(1, 0, 1), 1);
/// assert_eq!(hilbert_index(1, 1, 0), 3);
/// ```
pub fn hilbert_index(order: u32, x: u32, y: u32) -> u64 {
    assert!(order <= 31, "order {order} is above 31");
    let n: u64 = 1 << order;
    let (mut x, mut y) = (u64::from(x), u64::from(y));
    assert!(
        x < n && y < n,
        "cell ({x}, {y}) is outside the {n} x {n} grid"
    );
    let mut d = 0;
    let mut s = n / 2;
    while s > 0 {
        let rx = u64::from(x & s != 0);
        let ry = u64::from(y & s != 0);
        d += s * s * ((3 * rx) ^ ry);
        rotate(n, &mut x, &mut y, rx, ry);
        s /= 2;
    }
    d
}

/// Rotates and flips a quadrant so the curve stays connected (Algorithm 1, lines 7–13).
fn rotate(n: u64, x: &mut u64, y: &mut u64, rx: u64, ry: u64) {
    if ry == 0 {
        if rx == 1 {
            *x = n - 1 - *x;
            *y = n - 1 - *y;
        }
        core::mem::swap(x, y);
    }
}

/// The cell at Hilbert distance `d` on a `2^order × 2^order` grid; the inverse of
/// [`hilbert_index`].
///
/// # Panics
///
/// Panics if `order > 31`, or if `d` is not below `4^order`.
///
/// # Examples
///
/// ```
/// use idh_smc::scan::{hilbert_index, hilbert_point};
/// assert_eq!(hilbert_point(10, hilbert_index(10, 123, 456)), (123, 456));
/// ```
pub fn hilbert_point(order: u32, d: u64) -> (u32, u32) {
    assert!(order <= 31, "order {order} is above 31");
    let n: u64 = 1 << order;
    assert!(d < n * n, "distance {d} is outside the {n} x {n} grid");
    let (mut x, mut y, mut t) = (0u64, 0u64, d);
    let mut s = 1;
    while s < n {
        let rx = 1 & (t / 2);
        let ry = 1 & (t ^ rx);
        rotate(s, &mut x, &mut y, rx, ry);
        x += s * rx;
        y += s * ry;
        t /= 4;
        s *= 2;
    }
    (x as u32, y as u32)
}

/// A way of walking every cell of a grid exactly once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScanOrder {
    /// Row by row, left to right.
    Raster,
    /// Z-order: interleaved bits of x and y.
    Morton,
    /// The Hilbert curve.
    Hilbert,
}

impl ScanOrder {
    /// The identifier stored in image headers.
    pub(crate) fn id(self) -> u8 {
        match self {
            Self::Raster => 0,
            Self::Morton => 1,
            Self::Hilbert => 2,
        }
    }

    /// The scan order for a header identifier, if it is known.
    pub(crate) fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Raster),
            1 => Some(Self::Morton),
            2 => Some(Self::Hilbert),
            _ => None,
        }
    }
}

/// Every cell of a `width × height` grid, each exactly once, in the given order.
///
/// Morton and Hilbert walk the enclosing power-of-two square and skip the cells
/// outside the grid.
pub(crate) fn scan_positions(order: ScanOrder, width: u32, height: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::with_capacity(width as usize * height as usize);
    if order == ScanOrder::Raster {
        for y in 0..height {
            out.extend((0..width).map(|x| (x, y)));
        }
        return out;
    }
    let k = width
        .max(height)
        .max(1)
        .next_power_of_two()
        .trailing_zeros();
    for d in 0..1u64 << (2 * k) {
        let (x, y) = match order {
            ScanOrder::Hilbert => hilbert_point(k, d),
            _ => (deinterleave(d), deinterleave(d >> 1)),
        };
        if x < width && y < height {
            out.push((x, y));
        }
    }
    out
}

/// Collects the even-position bits of `v` (Morton decoding).
fn deinterleave(v: u64) -> u32 {
    let mut out = 0u32;
    for i in 0..32 {
        out |= (((v >> (2 * i)) & 1) as u32) << i;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn base_case_matches_paper() {
        assert_eq!(
            [
                hilbert_index(1, 0, 0),
                hilbert_index(1, 0, 1),
                hilbert_index(1, 1, 1),
                hilbert_index(1, 1, 0)
            ],
            [0, 1, 2, 3]
        );
    }

    #[test]
    fn hilbert_neighbors_are_adjacent() {
        for d in 0..(1u64 << 10) - 1 {
            let (a, b) = (hilbert_point(5, d), hilbert_point(5, d + 1));
            assert_eq!(a.0.abs_diff(b.0) + a.1.abs_diff(b.1), 1, "d = {d}");
        }
    }

    #[test]
    fn ids_round_trip() {
        for o in [ScanOrder::Raster, ScanOrder::Morton, ScanOrder::Hilbert] {
            assert_eq!(ScanOrder::from_id(o.id()), Some(o));
        }
        assert_eq!(ScanOrder::from_id(3), None);
    }

    #[test]
    fn raster_is_row_major() {
        assert_eq!(
            scan_positions(ScanOrder::Raster, 2, 2),
            vec![(0, 0), (1, 0), (0, 1), (1, 1)]
        );
    }

    #[test]
    #[should_panic(expected = "outside")]
    fn out_of_range_coordinate_panics() {
        hilbert_index(2, 4, 0);
    }

    proptest! {
        #[test]
        fn hilbert_bijection(x in 0u32..1024, y in 0u32..1024) {
            prop_assert_eq!(hilbert_point(10, hilbert_index(10, x, y)), (x, y));
        }

        #[test]
        fn scan_covers_every_cell_once(w in 1u32..70, h in 1u32..70, o in 0u8..3) {
            let p = scan_positions(ScanOrder::from_id(o).unwrap(), w, h);
            prop_assert_eq!(p.len(), (w * h) as usize);
            prop_assert!(p.iter().all(|&(x, y)| x < w && y < h));
            let mut s = p.clone();
            s.sort_unstable();
            s.dedup();
            prop_assert_eq!(s.len(), p.len());
        }
    }
}
