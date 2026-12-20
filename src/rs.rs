//! Reed–Solomon error correction over GF(2<sup>16</sup>) (the paper's section 3.4).
//!
//! Codewords are systematic: data symbols followed by `parity` check symbols.
//! The generator polynomial has roots α⁰ … α^(parity−1) (equation 18). The first
//! symbol of a codeword is the highest-degree coefficient.
//!
//! Decoding corrects any combination of `e` errors and `f` erasures (positions
//! known to be unreliable) with `2e + f ≤ parity`: syndromes, Berlekamp–Massey
//! seeded with the erasure locator, Chien search and Forney's formula. A result
//! is only returned after its syndromes are recomputed and found to be zero.
// Consumed by the matrix codec (G04).
#![cfg_attr(not(test), allow(dead_code))]

use crate::gf::{div, exp, inv, mul};
use crate::{Error, Result};

/// Maximum codeword length: the multiplicative group order of GF(2^16).
pub(crate) const MAX_CODEWORD: usize = 65_535;

/// Generator polynomial ∏ (x − α^j) for j < `parity`, highest degree first.
fn generator(parity: usize) -> Vec<u16> {
    let mut g = vec![1u16];
    for j in 0..parity {
        let root = exp(j as u32);
        let mut next = vec![0u16; g.len() + 1];
        for (i, &c) in g.iter().enumerate() {
            next[i] ^= c;
            next[i + 1] ^= mul(c, root);
        }
        g = next;
    }
    g
}

/// The `parity` check symbols for `data` (the remainder of data·x^parity / g).
///
/// # Panics
///
/// Panics if `data.len() + parity` exceeds 65,535 symbols.
pub(crate) fn rs_encode(data: &[u16], parity: usize) -> Vec<u16> {
    assert!(
        data.len() + parity <= MAX_CODEWORD,
        "codeword longer than 65,535 symbols"
    );
    let g = generator(parity);
    let mut rem = vec![0u16; parity];
    for &d in data {
        let feedback = d ^ rem.first().copied().unwrap_or(0);
        rem.rotate_left(1);
        if let Some(last) = rem.last_mut() {
            *last = 0;
        }
        if feedback != 0 {
            for (r, &gc) in rem.iter_mut().zip(&g[1..]) {
                *r ^= mul(feedback, gc);
            }
        }
    }
    rem
}

/// Syndromes `S_j = c(α^j)` for `j < parity`.
fn syndromes(codeword: &[u16], parity: usize) -> Vec<u16> {
    (0..parity)
        .map(|j| {
            let a = exp(j as u32);
            codeword.iter().fold(0u16, |acc, &c| mul(acc, a) ^ c)
        })
        .collect()
}

/// Evaluates a polynomial stored lowest degree first.
fn eval_low_first(poly: &[u16], x: u16) -> u16 {
    poly.iter().rev().fold(0u16, |acc, &c| mul(acc, x) ^ c)
}

/// Corrects `codeword` in place and returns the number of symbols changed.
///
/// `erasures` lists positions known to be unreliable (duplicates are ignored).
///
/// # Errors
///
/// [`Error::TooDamaged`] when the damage exceeds what `parity` can correct
/// (2·errors + erasures > parity) or the decoder can't find a consistent
/// correction; [`Error::InvalidInput`] if an erasure position is out of range or
/// the codeword is longer than 65,535 symbols or shorter than `parity`.
pub(crate) fn rs_decode(codeword: &mut [u16], parity: usize, erasures: &[usize]) -> Result<usize> {
    let n = codeword.len();
    if n > MAX_CODEWORD || n < parity {
        return Err(Error::InvalidInput("codeword length out of range"));
    }
    let mut erased: Vec<usize> = erasures.to_vec();
    erased.sort_unstable();
    erased.dedup();
    if erased.last().is_some_and(|&p| p >= n) {
        return Err(Error::InvalidInput("erasure position out of range"));
    }
    let rho = erased.len();
    if rho > parity {
        return Err(Error::TooDamaged {
            errors: rho,
            capacity: parity,
        });
    }
    let synd = syndromes(codeword, parity);
    if synd.iter().all(|&s| s == 0) {
        return Ok(0);
    }

    // Locator value of position `pos`: α^(n−1−pos).
    let locator = |pos: usize| exp((n - 1 - pos) as u32);

    // Erasure locator Γ(x) = ∏ (1 − X_k x), lowest degree first.
    let mut gamma = vec![1u16];
    for &pos in &erased {
        let x = locator(pos);
        let mut next = vec![0u16; gamma.len() + 1];
        for (i, &c) in gamma.iter().enumerate() {
            next[i] ^= c;
            next[i + 1] ^= mul(c, x);
        }
        gamma = next;
    }

    // Berlekamp–Massey (Blahut's errors-and-erasures form), seeded with Γ.
    let mut lambda = gamma.clone();
    let mut b = gamma;
    let mut l = rho;
    for r in (rho + 1)..=parity {
        let delta = lambda
            .iter()
            .enumerate()
            .filter(|&(i, _)| i < r)
            .fold(0u16, |acc, (i, &c)| acc ^ mul(c, synd[r - 1 - i]));
        // x·B
        b.insert(0, 0);
        if delta != 0 {
            let mut t = lambda.clone();
            if t.len() < b.len() {
                t.resize(b.len(), 0);
            }
            for (ti, &bi) in t.iter_mut().zip(&b) {
                *ti ^= mul(delta, bi);
            }
            if 2 * l < r + rho {
                let d_inv = inv(delta);
                b = lambda.iter().map(|&c| mul(c, d_inv)).collect();
                l = r + rho - l;
            }
            lambda = t;
        }
    }
    while lambda.len() > 1 && lambda.last() == Some(&0) {
        lambda.pop();
    }
    let degree = lambda.len() - 1;
    let errors = l.saturating_sub(rho);
    if degree != l || 2 * errors + rho > parity {
        return Err(Error::TooDamaged {
            errors: l,
            capacity: parity,
        });
    }

    // Chien search: positions whose X^{-1} is a root of Λ.
    let positions: Vec<usize> = (0..n)
        .filter(|&pos| eval_low_first(&lambda, inv(locator(pos))) == 0)
        .collect();
    if positions.len() != degree {
        return Err(Error::TooDamaged {
            errors: degree,
            capacity: parity,
        });
    }

    // Ω(x) = S(x)·Λ(x) mod x^parity, and Λ'(x) (only odd terms survive in GF(2^m)).
    let mut omega = vec![0u16; parity];
    for (i, &li) in lambda.iter().enumerate() {
        for (j, &sj) in synd.iter().enumerate() {
            if i + j < parity {
                omega[i + j] ^= mul(li, sj);
            }
        }
    }
    let derivative: Vec<u16> = lambda
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, &c)| if i % 2 == 1 { c } else { 0 })
        .collect();

    // Forney (first consecutive root α^0): Y = X · Ω(X⁻¹) / Λ'(X⁻¹).
    let mut changed = 0;
    for &pos in &positions {
        let x = locator(pos);
        let x_inv = inv(x);
        let denom = eval_low_first(&derivative, x_inv);
        if denom == 0 {
            return Err(Error::TooDamaged {
                errors: degree,
                capacity: parity,
            });
        }
        let magnitude = mul(x, div(eval_low_first(&omega, x_inv), denom));
        if magnitude != 0 {
            codeword[pos] ^= magnitude;
            changed += 1;
        }
    }
    if syndromes(codeword, parity).iter().any(|&s| s != 0) {
        return Err(Error::TooDamaged {
            errors: degree,
            capacity: parity,
        });
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    fn random_u16s(n: usize, rng: &mut Rng) -> Vec<u16> {
        (0..n).map(|_| rng.next() as u16).collect()
    }

    /// Picks `count` distinct positions and corrupts each with a non-zero error.
    fn damage(cw: &mut [u16], count: usize, rng: &mut Rng) -> Vec<usize> {
        let mut positions: Vec<usize> = (0..cw.len()).collect();
        for i in 0..count {
            let j = i + (rng.next() as usize) % (positions.len() - i);
            positions.swap(i, j);
        }
        positions.truncate(count);
        for &p in &positions {
            cw[p] ^= (rng.next() as u16) | 1;
        }
        positions
    }

    fn codeword(data: &[u16], parity: usize) -> Vec<u16> {
        [data.to_vec(), rs_encode(data, parity)].concat()
    }

    #[test]
    fn clean_codeword_needs_no_correction() {
        let data: Vec<u16> = (0..100).collect();
        let mut cw = codeword(&data, 20);
        assert_eq!(rs_decode(&mut cw, 20, &[]), Ok(0));
        assert_eq!(&cw[..100], &data[..]);
    }

    #[test]
    fn corrects_exactly_capacity_errors_and_erasures() {
        let mut rng = Rng(7);
        let data = random_u16s(200, &mut rng);
        for (errs, eras) in [(10, 0), (0, 20), (5, 10), (9, 2)] {
            let mut cw = codeword(&data, 20);
            let pos = damage(&mut cw, errs + eras, &mut rng);
            let fixed = rs_decode(&mut cw, 20, &pos[..eras]).unwrap();
            assert_eq!(&cw[..200], &data[..], "errs {errs} eras {eras}");
            assert_eq!(fixed, errs + eras);
        }
    }

    #[test]
    fn erasures_that_are_actually_correct_are_fine() {
        let data: Vec<u16> = (1..=50).collect();
        let mut cw = codeword(&data, 10);
        // Flag positions without damaging them: the decoder must leave them alone.
        assert_eq!(rs_decode(&mut cw, 10, &[0, 3, 7]), Ok(0));
        cw[5] ^= 0x1234;
        assert_eq!(rs_decode(&mut cw, 10, &[0, 3, 7]), Ok(1));
        assert_eq!(&cw[..50], &data[..]);
    }

    #[test]
    fn beyond_capacity_is_mostly_detected() {
        let mut rng = Rng(99);
        let (n, parity) = (60, 12);
        let mut detected = 0;
        for _ in 0..1000 {
            let data = random_u16s(n, &mut rng);
            let mut cw = codeword(&data, parity);
            damage(&mut cw, parity / 2 + 1, &mut rng); // 2·errors = parity + 2
            match rs_decode(&mut cw, parity, &[]) {
                Err(Error::TooDamaged { .. }) => detected += 1,
                Ok(_) => assert_ne!(&cw[..n], &data[..], "decoded to the original by luck"),
                Err(e) => panic!("unexpected error {e}"),
            }
        }
        assert!(detected >= 990, "detected {detected} / 1000");
    }

    #[test]
    fn version_80_sized_codeword() {
        let mut rng = Rng(2026);
        let data = random_u16s(5250, &mut rng);
        let mut cw = codeword(&data, 1750);
        damage(&mut cw, 875, &mut rng);
        assert_eq!(rs_decode(&mut cw, 1750, &[]), Ok(875));
        assert_eq!(&cw[..5250], &data[..]);
    }

    #[test]
    fn bad_arguments_are_rejected() {
        let mut cw = vec![0u16; 10];
        assert!(matches!(
            rs_decode(&mut cw, 4, &[10]),
            Err(Error::InvalidInput(_))
        ));
        assert!(matches!(
            rs_decode(&mut cw, 11, &[]),
            Err(Error::InvalidInput(_))
        ));
        assert!(matches!(
            rs_decode(&mut cw, 4, &[0, 1, 2, 3, 4]),
            Err(Error::TooDamaged { .. })
        ));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(200))]

        #[test]
        fn corrects_up_to_capacity(n in 10usize..600, pct in 4usize..60, seed: u64) {
            let mut rng = Rng(seed | 1);
            let parity = (n * pct / 100).max(2);
            let data = random_u16s(n, &mut rng);
            let mut cw = codeword(&data, parity);
            let eras = (rng.next() as usize) % (parity + 1);
            let errs = (parity - eras) / 2;
            let pos = damage(&mut cw, errs + eras, &mut rng);
            let fixed = rs_decode(&mut cw, parity, &pos[..eras]).unwrap();
            prop_assert_eq!(&cw[..n], &data[..]);
            prop_assert!(fixed <= errs + eras);
        }

        #[test]
        fn garbage_never_panics(cw in prop::collection::vec(any::<u16>(), 4..80), parity in 0usize..4, eras in prop::collection::vec(0usize..80, 0..6)) {
            let mut cw = cw;
            let _ = rs_decode(&mut cw, parity, &eras);
        }
    }
}
