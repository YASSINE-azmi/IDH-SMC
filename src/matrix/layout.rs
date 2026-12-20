//! Function patterns and data module order (see `docs/FORMAT.md` §1–§6).
//!
//! Coordinates are `(x, y)` with `x` to the right and `y` down, both in
//! `0..size`. A version's layout is fixed: fiducials with separators, timing
//! tracks, two format-information areas and alignment marks are *reserved*; every
//! other module carries data.

use super::Version;
use super::fiducial::FID_IDS;
use crate::scan::hilbert_point;

/// What a reserved module is part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reserved {
    /// Not reserved: a data module.
    Data,
    /// Fiducial, separator, timing or alignment module with a fixed color.
    Fixed(bool),
    /// Format information, copy `copy` (0 or 1), bit `bit` (0..15).
    Format { copy: u8, bit: u8 },
}

/// The scale of fiducial cells: 1 for versions 1–40, 2 for versions 41–80.
pub(crate) fn fiducial_scale(v: Version) -> usize {
    if v.number() <= 40 { 1 } else { 2 }
}

/// Alignment mark centers along one axis (empty below version 7).
pub(crate) fn alignment_centers(v: Version) -> Vec<usize> {
    if v.number() < 7 {
        return Vec::new();
    }
    let f = fiducial_scale(v);
    let (first, last) = (6 * f + 2, v.size() - 7);
    let n = (last - first).div_ceil(28) + 1;
    (0..n)
        .map(|i| first + (i * (last - first) + (n - 1) / 2) / (n - 1))
        .collect()
}

/// Positions of the 15 format bits for each of the two copies, bit 0 first.
pub(crate) fn format_positions(v: Version) -> [[(usize, usize); 15]; 2] {
    let s = v.size();
    let r = 7 * fiducial_scale(v);
    // Copy 0 wraps the top-left marker: row r from x = 0, then column r upward.
    let mut a = [(0, 0); 15];
    let around_tl = (0..=r).map(|x| (x, r)).chain((0..r).rev().map(|y| (r, y)));
    for (slot, p) in a.iter_mut().zip(around_tl) {
        *slot = p;
    }
    // Copy 1: 8 bits under the top-right marker, 7 beside the bottom-left one.
    let mut b = [(0, 0); 15];
    let split = (0..8)
        .map(|i| (s - 1 - i, r))
        .chain((0..7).map(|i| (r, s - 1 - i)));
    for (slot, p) in b.iter_mut().zip(split) {
        *slot = p;
    }
    [a, b]
}

/// The reserved map of a version: one entry per module, row-major.
pub(crate) fn reserved_map(v: Version) -> Vec<Reserved> {
    let s = v.size();
    let f = fiducial_scale(v);
    let mut map = vec![Reserved::Data; s * s];
    let mut set = |x: usize, y: usize, r: Reserved| map[y * s + x] = r;

    // Fiducials (6f × 6f) plus a light separator f wide on their inner sides.
    let [tl, tr, bl] = FID_IDS[f - 1];
    for (ox, oy, id) in [(0, 0, tl), (s - 6 * f, 0, tr), (0, s - 6 * f, bl)] {
        let (rx0, ry0) = (ox.saturating_sub(f), oy.saturating_sub(f));
        let (rx1, ry1) = ((ox + 7 * f).min(s), (oy + 7 * f).min(s));
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                set(x, y, Reserved::Fixed(false));
            }
        }
        for y in 0..6 * f {
            for x in 0..6 * f {
                let (cx, cy) = (x / f, y / f);
                let dark = if cx == 0 || cy == 0 || cx == 5 || cy == 5 {
                    true
                } else {
                    (id >> ((cy - 1) * 4 + (cx - 1))) & 1 == 1
                };
                set(ox + x, oy + y, Reserved::Fixed(dark));
            }
        }
    }

    // Format information (two copies).
    for (copy, positions) in format_positions(v).iter().enumerate() {
        for (bit, &(x, y)) in positions.iter().enumerate() {
            set(
                x,
                y,
                Reserved::Format {
                    copy: copy as u8,
                    bit: bit as u8,
                },
            );
        }
    }

    // Timing tracks along the last marker row and column, between the markers.
    let t = 6 * f - 1;
    for i in (7 * f + 1)..(s - 7 * f) {
        set(i, t, Reserved::Fixed(i % 2 == 0));
        set(t, i, Reserved::Fixed(i % 2 == 0));
    }

    // Alignment marks (5×5), skipped where they would touch any reserved module.
    let centers = alignment_centers(v);
    for &cy in &centers {
        for &cx in &centers {
            let free = (cy - 2..=cy + 2)
                .all(|y| (cx - 2..=cx + 2).all(|x| map[y * s + x] == Reserved::Data));
            if !free {
                continue;
            }
            for dy in 0..5usize {
                for dx in 0..5usize {
                    let ring = dx.abs_diff(2).max(dy.abs_diff(2));
                    map[(cy + dy - 2) * s + cx + dx - 2] = Reserved::Fixed(ring != 1);
                }
            }
        }
    }
    map
}

/// All data modules in placement order.
///
/// Complete 4×4 blocks of free modules come first, block by block along a
/// Hilbert walk of the block grid (each block row-major inside), so every 16-bit
/// symbol sits in one compact block. The remaining free modules follow in raster
/// order.
pub(crate) fn data_positions(v: Version) -> Vec<(usize, usize)> {
    let s = v.size();
    let map = reserved_map(v);
    let free = |x: usize, y: usize| map[y * s + x] == Reserved::Data;
    let blocks = s / 4;
    let k = blocks.next_power_of_two().trailing_zeros();
    let mut used = vec![false; s * s];
    let mut out = Vec::new();
    for d in 0..1u64 << (2 * k) {
        let (bx, by) = hilbert_point(k, d);
        let (bx, by) = (bx as usize, by as usize);
        if bx >= blocks || by >= blocks {
            continue;
        }
        let cells: Vec<(usize, usize)> =
            (0..16).map(|i| (bx * 4 + i % 4, by * 4 + i / 4)).collect();
        if cells.iter().all(|&(x, y)| free(x, y)) {
            for &(x, y) in &cells {
                used[y * s + x] = true;
            }
            out.extend(cells);
        }
    }
    // Leftovers follow a Hilbert walk of the module grid, so each leftover
    // symbol is spatially compact too.
    let km = s.next_power_of_two().trailing_zeros();
    for d in 0..1u64 << (2 * km) {
        let (x, y) = hilbert_point(km, d);
        let (x, y) = (x as usize, y as usize);
        if x < s && y < s && free(x, y) && !used[y * s + x] {
            out.push((x, y));
        }
    }
    out
}

/// Number of data modules (bits) in a version.
pub(crate) fn data_capacity_bits(v: Version) -> usize {
    reserved_map(v)
        .iter()
        .filter(|&&r| r == Reserved::Data)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_versions() -> impl Iterator<Item = Version> {
        (1..=80).map(|v| Version::new(v).unwrap())
    }

    #[test]
    fn fiducials_scale_above_40() {
        assert_eq!(fiducial_scale(Version::new(40).unwrap()), 1);
        assert_eq!(fiducial_scale(Version::new(41).unwrap()), 2);
    }

    #[test]
    fn data_positions_cover_all_free_modules_once() {
        for v in all_versions() {
            let s = v.size();
            let map = reserved_map(v);
            let positions = data_positions(v);
            let mut seen = vec![false; s * s];
            for &(x, y) in &positions {
                assert_eq!(map[y * s + x], Reserved::Data, "v{} ({x},{y})", v.number());
                assert!(!seen[y * s + x], "v{} duplicate ({x},{y})", v.number());
                seen[y * s + x] = true;
            }
            assert_eq!(positions.len(), data_capacity_bits(v));
            let reserved = map.iter().filter(|&&r| r != Reserved::Data).count();
            assert_eq!(positions.len() + reserved, s * s);
        }
    }

    #[test]
    fn format_bits_are_all_placed() {
        for v in all_versions() {
            let map = reserved_map(v);
            let count = map
                .iter()
                .filter(|r| matches!(r, Reserved::Format { .. }))
                .count();
            assert_eq!(count, 30, "v{}", v.number());
        }
    }

    #[test]
    fn capacity_grows_with_version() {
        let caps: Vec<usize> = all_versions().map(data_capacity_bits).collect();
        assert!(caps.windows(2).all(|w| w[0] < w[1]), "{caps:?}");
    }

    #[test]
    fn alignment_spacing_is_at_most_28() {
        for v in all_versions() {
            let c = alignment_centers(v);
            assert!(
                c.windows(2).all(|w| w[1] - w[0] <= 28),
                "v{} {c:?}",
                v.number()
            );
        }
    }
}
