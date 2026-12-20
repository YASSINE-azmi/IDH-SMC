//! The reversible CDF 5/3 integer lifting wavelet (the paper's section 3.2).
//!
//! Every step uses integer arithmetic with floor division (arithmetic shifts),
//! so the inverse reproduces the input bit for bit on every platform. Any length
//! ≥ 1 is supported, with whole-sample symmetric extension at both ends, as in
//! JPEG 2000. Additions wrap on overflow, so corrupt input can't panic; valid
//! 8-bit data never comes close to wrapping.
// Consumed by the image codec (G02).
#![cfg_attr(not(test), allow(dead_code))]

/// Forward 1D transform in place: the output is `[low…, high…]` with
/// `ceil(n / 2)` low-pass coefficients first. `tmp` is scratch space.
pub(crate) fn forward_1d(x: &mut [i32], tmp: &mut Vec<i32>) {
    let n = x.len();
    if n < 2 {
        return;
    }
    let (nl, nh) = (n.div_ceil(2), n / 2);
    tmp.clear();
    tmp.resize(n, 0);
    let (s, d) = tmp.split_at_mut(nl);
    // Predict (equation 6): odd samples minus the floor-average of their even neighbors.
    for i in 0..nh {
        let right = if 2 * i + 2 < n {
            x[2 * i + 2]
        } else {
            x[2 * i]
        };
        d[i] = x[2 * i + 1].wrapping_sub(x[2 * i].wrapping_add(right) >> 1);
    }
    // Update (equation 7): even samples plus a quarter of the neighboring details.
    for i in 0..nl {
        let (dl, dr) = neighbors(d, i);
        s[i] = x[2 * i].wrapping_add(dl.wrapping_add(dr).wrapping_add(2) >> 2);
    }
    x.copy_from_slice(tmp);
}

/// The detail coefficients left and right of even sample `i`, with symmetric extension.
fn neighbors(d: &[i32], i: usize) -> (i32, i32) {
    let last = d.len() - 1;
    let left = d[i.saturating_sub(1).min(last)];
    let right = d[i.min(last)];
    (left, right)
}

/// Inverse of [`forward_1d`].
pub(crate) fn inverse_1d(x: &mut [i32], tmp: &mut Vec<i32>) {
    let n = x.len();
    if n < 2 {
        return;
    }
    let (nl, nh) = (n.div_ceil(2), n / 2);
    tmp.clear();
    tmp.resize(n, 0);
    let (s, d) = x.split_at(nl);
    // Undo the update (equation 8), then the predict (equation 9).
    for i in 0..nl {
        let (dl, dr) = neighbors(d, i);
        tmp[2 * i] = s[i].wrapping_sub(dl.wrapping_add(dr).wrapping_add(2) >> 2);
    }
    for i in 0..nh {
        let right = if 2 * i + 2 < n {
            tmp[2 * i + 2]
        } else {
            tmp[2 * i]
        };
        tmp[2 * i + 1] = d[i].wrapping_add(tmp[2 * i].wrapping_add(right) >> 1);
    }
    x.copy_from_slice(tmp);
}

/// Forward 2D transform in place on a row-major `width × height` plane:
/// `levels` rounds of rows-then-columns on the shrinking low-low band.
pub(crate) fn forward_2d(plane: &mut [i32], width: usize, height: usize, levels: u8) {
    let mut line = Vec::new();
    let mut tmp = Vec::new();
    for (w, h) in band_sizes(width, height, levels) {
        transform_rows(plane, width, w, h, &mut tmp, forward_1d);
        transform_columns(plane, width, w, h, &mut line, &mut tmp, forward_1d);
    }
}

/// The low-low band size at the start of each level.
pub(crate) fn band_sizes(width: usize, height: usize, levels: u8) -> Vec<(usize, usize)> {
    let mut sizes = Vec::with_capacity(levels.into());
    let (mut w, mut h) = (width, height);
    for _ in 0..levels {
        sizes.push((w, h));
        w = w.div_ceil(2);
        h = h.div_ceil(2);
    }
    sizes
}

type Lift = fn(&mut [i32], &mut Vec<i32>);

fn transform_rows(
    plane: &mut [i32],
    stride: usize,
    w: usize,
    h: usize,
    tmp: &mut Vec<i32>,
    f: Lift,
) {
    for row in plane.chunks_mut(stride).take(h) {
        f(&mut row[..w], tmp);
    }
}

fn transform_columns(
    plane: &mut [i32],
    stride: usize,
    w: usize,
    h: usize,
    line: &mut Vec<i32>,
    tmp: &mut Vec<i32>,
    f: Lift,
) {
    for col in 0..w {
        line.clear();
        line.extend((0..h).map(|r| plane[r * stride + col]));
        f(line, tmp);
        for (r, v) in line.iter().enumerate() {
            plane[r * stride + col] = *v;
        }
    }
}

/// Inverse of [`forward_2d`].
pub(crate) fn inverse_2d(plane: &mut [i32], width: usize, height: usize, levels: u8) {
    let mut line = Vec::new();
    let mut tmp = Vec::new();
    for (w, h) in band_sizes(width, height, levels).into_iter().rev() {
        transform_columns(plane, width, w, h, &mut line, &mut tmp, inverse_1d);
        transform_rows(plane, width, w, h, &mut tmp, inverse_1d);
    }
}

/// Number of decomposition levels: halvings until both sides of the low-low band
/// are at most 8, capped at 6.
pub(crate) fn max_levels(width: usize, height: usize) -> u8 {
    let (mut w, mut h, mut levels) = (width, height, 0);
    while (w > 8 || h > 8) && levels < 6 {
        w = w.div_ceil(2);
        h = h.div_ceil(2);
        levels += 1;
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn random_plane(w: usize, h: usize, seed: u64) -> Vec<i32> {
        let mut s = seed | 1;
        (0..w * h)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (s % 512) as i32 - 256
            })
            .collect()
    }

    #[test]
    fn linear_ramp_has_near_zero_highpass() {
        let mut x: Vec<i32> = (0..64).map(|i| i * 3).collect();
        let mut t = Vec::new();
        forward_1d(&mut x, &mut t);
        assert!(x[32..63].iter().all(|d| d.abs() <= 1), "{:?}", &x[32..]);
    }

    #[test]
    fn single_sample_is_unchanged() {
        let mut x = vec![42];
        let mut t = Vec::new();
        forward_1d(&mut x, &mut t);
        assert_eq!(x, vec![42]);
    }

    #[test]
    fn six_levels_over_the_full_chroma_range() {
        // Extremes of the color transform's chroma range at the maximum level count.
        for (w, h) in [(300, 300), (520, 9)] {
            let v: Vec<i32> = (0..w * h)
                .map(|i| match i % 5 {
                    0 => -255,
                    1 => 255,
                    2 => 0,
                    3 => (i % 511) as i32 - 255,
                    _ => 255 - (i % 256) as i32,
                })
                .collect();
            let levels = max_levels(w, h);
            assert_eq!(levels, 6);
            let mut p = v.clone();
            forward_2d(&mut p, w, h, levels);
            inverse_2d(&mut p, w, h, levels);
            assert_eq!(p, v, "{w}x{h}");
        }
    }

    #[test]
    fn level_counts() {
        assert_eq!(max_levels(1, 1), 0);
        assert_eq!(max_levels(8, 8), 0);
        assert_eq!(max_levels(9, 3), 1);
        assert_eq!(max_levels(64, 64), 3);
        assert_eq!(max_levels(4096, 4096), 6);
    }

    proptest! {
        #[test]
        fn one_d_round_trip(v in prop::collection::vec(-512i32..512, 1..300)) {
            let mut x = v.clone();
            let mut t = Vec::new();
            forward_1d(&mut x, &mut t);
            inverse_1d(&mut x, &mut t);
            prop_assert_eq!(x, v);
        }

        #[test]
        fn two_d_round_trip(w in 1usize..80, h in 1usize..80, seed: u64) {
            let v = random_plane(w, h, seed);
            let mut p = v.clone();
            let l = max_levels(w, h);
            forward_2d(&mut p, w, h, l);
            inverse_2d(&mut p, w, h, l);
            prop_assert_eq!(p, v);
        }
    }
}
