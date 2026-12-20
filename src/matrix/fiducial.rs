//! Corner fiducial markers (see `docs/FORMAT.md` §2).
//!
//! A marker is a black border around a 4×4 grid of cells. Bit `r * 4 + c` of an
//! identifier is the cell in row `r`, column `c` (1 = dark). Versions 1–40 draw
//! each cell as one module (a 6×6 marker); versions 41–80 draw each as 2×2
//! modules (12×12), so the marker stays visible on coarse pyramid levels.

/// Marker identifiers per tier (index 0: scale 1, index 1: scale 2), in the
/// order top-left, top-right, bottom-left.
///
/// Every identifier differs from every other, and from every rotated or
/// mirrored copy of any of them (itself included, except the identity), in at
/// least 3 of 16 cells,
/// so a decoder can tell the corner, the orientation and the tier apart.
pub(crate) const FID_IDS: [[u16; 3]; 2] = [[0x003F, 0x00F3, 0x015B], [0x0167, 0x017D, 0x019D]];

/// The eight rotations and reflections of a 4×4 identifier (index 0 = itself).
#[cfg_attr(not(test), allow(dead_code))] // used by photo decoding
pub(crate) fn symmetries(id: u16) -> [u16; 8] {
    let cell = |v: u16, r: usize, c: usize| (v >> (r * 4 + c)) & 1;
    let build = |f: &dyn Fn(usize, usize) -> u16| {
        let mut out = 0u16;
        for r in 0..4 {
            for c in 0..4 {
                out |= f(r, c) << (r * 4 + c);
            }
        }
        out
    };
    let rotate = |v: u16| build(&|r, c| cell(v, 3 - c, r));
    let mirror = |v: u16| build(&|r, c| cell(v, r, 3 - c));
    let mut out = [0u16; 8];
    let mut a = id;
    let mut b = mirror(id);
    for i in 0..4 {
        out[i] = a;
        out[4 + i] = b;
        a = rotate(a);
        b = rotate(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_marker_ids_distinct_under_rotation_and_mirror() {
        let ids: Vec<u16> = FID_IDS.concat();
        for (i, &a) in ids.iter().enumerate() {
            for (j, &b) in ids.iter().enumerate() {
                for (k, s) in symmetries(b).into_iter().enumerate() {
                    if i == j && k == 0 {
                        continue;
                    }
                    let d = (a ^ s).count_ones();
                    assert!(
                        d >= 3,
                        "ids {a:#x} and {b:#x} (symmetry {k}) differ in {d} cells"
                    );
                }
            }
        }
    }

    #[test]
    fn symmetries_include_identity_and_cycle() {
        let s = symmetries(0x00F3);
        assert_eq!(s[0], 0x00F3);
        assert_eq!(
            symmetries(s[3])[1],
            0x00F3,
            "four rotations return to the start"
        );
    }
}
