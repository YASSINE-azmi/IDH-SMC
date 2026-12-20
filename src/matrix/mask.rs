//! Data masks and the penalty used to choose one (the paper's section 4.2).

/// Whether mask `mask` (0–7) flips the module in row `i`, column `j`
/// (equations 25–32).
pub(crate) fn mask_bit(mask: u8, i: usize, j: usize) -> bool {
    match mask {
        0 => (i + j) % 2 == 0,
        1 => i % 2 == 0,
        2 => j % 3 == 0,
        3 => (i + j) % 3 == 0,
        4 => (i / 2 + j / 3) % 2 == 0,
        5 => (i * j) % 2 + (i * j) % 3 == 0,
        6 => ((i * j) % 2 + (i * j) % 3) % 2 == 0,
        _ => ((i + j) % 2 + (i * j) % 3) % 2 == 0,
    }
}

/// Flips the data modules at `positions` (`(x, y)`, so row `i = y`, column
/// `j = x`) of a row-major grid of side `size` according to `mask`. Applying the
/// same mask twice restores the grid.
pub(crate) fn apply_mask(
    modules: &mut [bool],
    positions: &[(usize, usize)],
    size: usize,
    mask: u8,
) {
    for &(x, y) in positions {
        if mask_bit(mask, y, x) {
            modules[y * size + x] ^= true;
        }
    }
}

/// Penalty N1 + N2 + N3 + N4 of a whole row-major grid (the paper's Table 1).
///
/// - N1: each run of ≥ 5 same-colored modules in a row or column costs
///   3 + (run − 5).
/// - N2: each 2×2 block of one color costs 3.
/// - N3: each `side`×`side` window whose border is entirely dark — the shape
///   the fiducial detector looks for — costs 40, beyond the 3 real markers.
/// - N4: 10 × |percentage of dark modules − 50|.
pub(crate) fn penalty(modules: &[bool], size: usize, marker_side: usize) -> u32 {
    let at = |x: usize, y: usize| modules[y * size + x];
    let mut n1 = 0u32;
    for line in 0..size {
        for horizontal in [true, false] {
            let mut run = 0usize;
            let mut last = None;
            for k in 0..=size {
                let v = (k < size).then(|| if horizontal { at(k, line) } else { at(line, k) });
                if v.is_some() && v == last {
                    run += 1;
                } else {
                    if run >= 5 {
                        n1 += 3 + (run - 5) as u32;
                    }
                    run = 1;
                    last = v;
                }
            }
        }
    }
    let mut n2 = 0u32;
    for y in 0..size - 1 {
        for x in 0..size - 1 {
            let c = at(x, y);
            if at(x + 1, y) == c && at(x, y + 1) == c && at(x + 1, y + 1) == c {
                n2 += 3;
            }
        }
    }
    let n3 = 40 * dark_frames(modules, size, marker_side).saturating_sub(3);
    let dark = modules.iter().filter(|&&m| m).count();
    let percent = (dark * 100 / modules.len()) as i64;
    let n4 = 10 * (percent - 50).unsigned_abs() as u32;
    n1 + n2 + n3 + n4
}

/// Counts `side`×`side` windows whose four edges are all dark, using prefix
/// sums along rows and columns (O(1) per window).
fn dark_frames(modules: &[bool], size: usize, side: usize) -> u32 {
    if side > size || side < 2 {
        return 0;
    }
    // row[y][x] = dark modules in row y before column x; col likewise.
    let mut row = vec![0u32; size * (size + 1)];
    let mut col = vec![0u32; size * (size + 1)];
    for y in 0..size {
        for x in 0..size {
            let d = u32::from(modules[y * size + x]);
            row[y * (size + 1) + x + 1] = row[y * (size + 1) + x] + d;
            col[x * (size + 1) + y + 1] = col[x * (size + 1) + y] + d;
        }
    }
    let row_dark = |y: usize, x0: usize| row[y * (size + 1) + x0 + side] - row[y * (size + 1) + x0];
    let col_dark = |x: usize, y0: usize| col[x * (size + 1) + y0 + side] - col[x * (size + 1) + y0];
    let full = side as u32;
    let mut count = 0;
    for y in 0..=size - side {
        for x in 0..=size - side {
            if row_dark(y, x) == full
                && row_dark(y + side - 1, x) == full
                && col_dark(x, y) == full
                && col_dark(x + side - 1, y) == full
            {
                count += 1;
            }
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_match_paper_formulas() {
        // Spot values from equations 25–32 at (i, j) = (row, column).
        assert!(mask_bit(0, 1, 1) && !mask_bit(0, 1, 2));
        assert!(mask_bit(1, 2, 5) && !mask_bit(1, 3, 5));
        assert!(mask_bit(2, 7, 3) && !mask_bit(2, 7, 4));
        assert!(mask_bit(3, 1, 2) && !mask_bit(3, 1, 1));
        assert!(mask_bit(4, 0, 0) && !mask_bit(4, 2, 0));
        assert!(mask_bit(5, 0, 7) && !mask_bit(5, 1, 1));
        assert!(mask_bit(6, 3, 2) && !mask_bit(6, 1, 3));
        assert!(mask_bit(7, 0, 0) && !mask_bit(7, 0, 1));
    }

    #[test]
    fn mask_is_involution() {
        let size = 21;
        let positions: Vec<(usize, usize)> = (0..size)
            .flat_map(|y| (0..size).map(move |x| (x, y)))
            .collect();
        let original: Vec<bool> = (0..size * size).map(|i| i % 7 == 0).collect();
        for mask in 0..8 {
            let mut m = original.clone();
            apply_mask(&mut m, &positions, size, mask);
            apply_mask(&mut m, &positions, size, mask);
            assert_eq!(m, original);
        }
    }

    #[test]
    fn penalty_terms() {
        // All dark 21×21: N1 = 42 runs of 21 (3 + 16 each), N2 = 400 blocks × 3,
        // N3 = every 6×6 window is a dark frame (16² = 256, minus 3), N4 = 10 × 50.
        let m = vec![true; 21 * 21];
        assert_eq!(penalty(&m, 21, 6), 42 * 19 + 400 * 3 + 40 * 253 + 500);
        // A checkerboard has no runs, blocks or frames and is half dark (N4 = 0
        // up to rounding: 221 of 441 dark → 50 %).
        let c: Vec<bool> = (0..21 * 21).map(|i| (i / 21 + i % 21) % 2 == 0).collect();
        assert_eq!(penalty(&c, 21, 6), 0);
    }
}
