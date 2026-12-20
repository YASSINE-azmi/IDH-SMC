//! Binarization and context modeling of wavelet coefficients.
//!
//! Each subband is walked in the chosen scan order. A coefficient is coded as a
//! *zero* flag, a sign (bypass), a unary magnitude prefix and an Exp-Golomb
//! escape (bypass). Contexts depend on the subband kind and on the magnitudes of
//! already-coded neighbors, which encoder and decoder see identically. The
//! coarsest band (low-low) is coded as residuals against the mean of its coded
//! neighbors.

use crate::arith::{ArithDecoder, ArithEncoder, Context};
use crate::scan::{ScanOrder, scan_positions};
use crate::wavelet::band_sizes;
use crate::{Error, Result};

/// Unary magnitude bins before the Exp-Golomb escape.
const UNARY_BINS: usize = 14;
/// Detail kinds: (HL, LH, HH) × (finest level, coarser levels); kind 6 is low-low.
const KINDS: usize = 7;
const LL_KIND: usize = 6;
/// Longest Exp-Golomb prefix accepted; bounds decoded magnitudes below 2^25.
const MAX_EG_PREFIX: u32 = 24;

/// One subband of a transformed plane.
struct Band {
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    kind: usize,
}

/// The subbands of a `width × height` plane after `levels` decompositions,
/// coarsest first.
fn bands(width: usize, height: usize, levels: u8) -> Vec<Band> {
    // The final low-low band is what remains after the last halving.
    let sizes = band_sizes(width, height, levels);
    let (w, h) = sizes
        .last()
        .map_or((width, height), |&(w, h)| (w.div_ceil(2), h.div_ceil(2)));
    let mut out = vec![Band {
        x0: 0,
        y0: 0,
        w,
        h,
        kind: LL_KIND,
    }];
    for (level, &(w, h)) in sizes.iter().enumerate().rev() {
        let (nl, nlh) = (w.div_ceil(2), h.div_ceil(2));
        let coarser = usize::from(level > 0);
        let candidates = [
            (nl, 0, w - nl, nlh, coarser),
            (0, nlh, nl, h - nlh, 2 + coarser),
            (nl, nlh, w - nl, h - nlh, 4 + coarser),
        ];
        for (x0, y0, bw, bh, kind) in candidates {
            if bw > 0 && bh > 0 {
                out.push(Band {
                    x0,
                    y0,
                    w: bw,
                    h: bh,
                    kind,
                });
            }
        }
    }
    out
}

/// The adaptive contexts of one plane.
pub(crate) struct Contexts {
    zero: [[Context; 4]; KINDS],
    magnitude: [[Context; UNARY_BINS]; KINDS],
}

impl Contexts {
    pub(crate) fn new() -> Self {
        Self {
            zero: [[Context::new(); 4]; KINDS],
            magnitude: [[Context::new(); UNARY_BINS]; KINDS],
        }
    }
}

/// Per-band memory of what has been coded so far (zero = not coded yet).
struct Seen {
    w: usize,
    h: usize,
    magnitude: Vec<u32>,
    value: Vec<i32>,
    coded: Vec<bool>,
}

impl Seen {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            magnitude: vec![0; w * h],
            value: vec![0; w * h],
            coded: vec![false; w * h],
        }
    }

    /// Context bucket from the magnitudes of the 8 coded neighbors.
    fn bucket(&self, x: usize, y: usize) -> usize {
        let mut sum = 0u32;
        for (nx, ny) in self.neighbors8(x, y) {
            sum = sum.saturating_add(self.magnitude[ny * self.w + nx]);
        }
        match sum {
            0 => 0,
            1..=2 => 1,
            3..=8 => 2,
            _ => 3,
        }
    }

    /// Low-low prediction: floor mean of the coded 4-neighbors, or 0 if none.
    fn predict(&self, x: usize, y: usize) -> i32 {
        let (mut sum, mut n) = (0i64, 0i64);
        for (nx, ny) in self.neighbors4(x, y) {
            let i = ny * self.w + nx;
            if self.coded[i] {
                sum += i64::from(self.value[i]);
                n += 1;
            }
        }
        if n == 0 { 0 } else { sum.div_euclid(n) as i32 }
    }

    fn record(&mut self, x: usize, y: usize, value: i32, coded_magnitude: i32) {
        let i = y * self.w + x;
        self.value[i] = value;
        self.magnitude[i] = coded_magnitude.unsigned_abs();
        self.coded[i] = true;
    }

    fn neighbors8(&self, x: usize, y: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        (-1i64..=1)
            .flat_map(|dy| (-1i64..=1).map(move |dx| (dx, dy)))
            .filter(|&d| d != (0, 0))
            .filter_map(move |(dx, dy)| self.offset(x, y, dx, dy))
    }

    fn neighbors4(&self, x: usize, y: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .filter_map(move |(dx, dy)| self.offset(x, y, dx, dy))
    }

    fn offset(&self, x: usize, y: usize, dx: i64, dy: i64) -> Option<(usize, usize)> {
        let nx = usize::try_from(x as i64 + dx).ok()?;
        let ny = usize::try_from(y as i64 + dy).ok()?;
        (nx < self.w && ny < self.h).then_some((nx, ny))
    }
}

/// Encodes every coefficient of a transformed plane.
pub(crate) fn encode_plane(
    enc: &mut ArithEncoder,
    ctx: &mut Contexts,
    plane: &[i32],
    width: usize,
    height: usize,
    levels: u8,
    scan: ScanOrder,
) {
    for band in bands(width, height, levels) {
        let mut seen = Seen::new(band.w, band.h);
        for (x, y) in scan_positions(scan, band.w as u32, band.h as u32) {
            let (x, y) = (x as usize, y as usize);
            let v = plane[(band.y0 + y) * width + band.x0 + x];
            let coded = if band.kind == LL_KIND {
                v.wrapping_sub(seen.predict(x, y))
            } else {
                v
            };
            encode_value(enc, ctx, band.kind, seen.bucket(x, y), coded);
            seen.record(x, y, v, coded);
        }
    }
}

/// Decodes every coefficient of a plane into `plane` (row-major, zeroed).
pub(crate) fn decode_plane(
    dec: &mut ArithDecoder<'_>,
    ctx: &mut Contexts,
    plane: &mut [i32],
    width: usize,
    height: usize,
    levels: u8,
    scan: ScanOrder,
) -> Result<()> {
    for band in bands(width, height, levels) {
        let mut seen = Seen::new(band.w, band.h);
        for (x, y) in scan_positions(scan, band.w as u32, band.h as u32) {
            let (x, y) = (x as usize, y as usize);
            let coded = decode_value(dec, ctx, band.kind, seen.bucket(x, y))?;
            let v = if band.kind == LL_KIND {
                coded.wrapping_add(seen.predict(x, y))
            } else {
                coded
            };
            plane[(band.y0 + y) * width + band.x0 + x] = v;
            seen.record(x, y, v, coded);
        }
    }
    Ok(())
}

fn encode_value(enc: &mut ArithEncoder, ctx: &mut Contexts, kind: usize, bucket: usize, v: i32) {
    enc.encode(&mut ctx.zero[kind][bucket], v != 0);
    if v == 0 {
        return;
    }
    enc.encode_bypass(v < 0);
    let m = v.unsigned_abs() - 1;
    for (i, c) in ctx.magnitude[kind].iter_mut().enumerate() {
        let more = m > i as u32;
        enc.encode(c, more);
        if !more {
            return;
        }
    }
    // Exp-Golomb order 0 for the remainder: n zeros, then the n + 1 bits of value + 1.
    let rest = u64::from(m - UNARY_BINS as u32) + 1;
    let n = 63 - rest.leading_zeros();
    for _ in 0..n {
        enc.encode_bypass(false);
    }
    for bit in (0..=n).rev() {
        enc.encode_bypass(rest >> bit & 1 == 1);
    }
}

fn decode_value(
    dec: &mut ArithDecoder<'_>,
    ctx: &mut Contexts,
    kind: usize,
    bucket: usize,
) -> Result<i32> {
    if !dec.decode(&mut ctx.zero[kind][bucket]) {
        return Ok(0);
    }
    let negative = dec.decode_bypass();
    let mut m: u32 = 0;
    let mut escaped = true;
    for c in ctx.magnitude[kind].iter_mut() {
        if !dec.decode(c) {
            escaped = false;
            break;
        }
        m += 1;
    }
    if escaped {
        let mut n = 0;
        while !dec.decode_bypass() {
            n += 1;
            if n > MAX_EG_PREFIX {
                return Err(Error::Corrupt("coefficient too large"));
            }
        }
        let mut rest: u32 = 1;
        for _ in 0..n {
            rest = rest << 1 | u32::from(dec.decode_bypass());
        }
        m += rest - 1;
    }
    let magnitude = (m + 1) as i32;
    Ok(if negative { -magnitude } else { magnitude })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_tile_the_plane_exactly() {
        for (w, h, levels) in [(1, 1, 0), (9, 3, 1), (64, 64, 3), (300, 7, 6), (17, 33, 2)] {
            let mut hit = vec![0u8; w * h];
            for b in bands(w, h, levels) {
                for y in b.y0..b.y0 + b.h {
                    for x in b.x0..b.x0 + b.w {
                        hit[y * w + x] += 1;
                    }
                }
            }
            assert!(hit.iter().all(|&c| c == 1), "{w}x{h} levels {levels}");
        }
    }

    #[test]
    fn values_round_trip_including_escapes() {
        let values = [0, 1, -1, 14, 15, -15, 16, 100, -1000, 70_000, -(1 << 24)];
        let mut enc = ArithEncoder::new();
        let mut ctx = Contexts::new();
        for (i, &v) in values.iter().enumerate() {
            encode_value(&mut enc, &mut ctx, i % KINDS, i % 4, v);
        }
        let data = enc.finish();
        let mut dec = ArithDecoder::new(&data);
        let mut ctx = Contexts::new();
        for (i, &v) in values.iter().enumerate() {
            assert_eq!(
                decode_value(&mut dec, &mut ctx, i % KINDS, i % 4).unwrap(),
                v
            );
        }
    }
}
