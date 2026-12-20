//! Arithmetic in the finite field GF(2<sup>16</sup>).
//!
//! Elements are 16-bit integers; addition is XOR. Multiplication reduces modulo
//! the primitive polynomial of the paper's equation (16),
//! x<sup>16</sup> + x<sup>12</sup> + x<sup>3</sup> + x + 1, through log/antilog
//! tables built once on first use.
// The field is consumed by Reed–Solomon (G03); until then only tests use it.
#![cfg_attr(not(test), allow(dead_code))]

use std::sync::OnceLock;

/// The primitive polynomial x^16 + x^12 + x^3 + x + 1 (reduction constant `0x100B`).
pub(crate) const POLY: u32 = 0x1100B;

/// Order of the multiplicative group: 2^16 − 1.
pub(crate) const ORDER: usize = 65_535;

/// Log and antilog tables, about 390 KB together, kept on the heap.
pub(crate) struct Tables {
    /// `exp[i]` = α^i, stored twice over (length 2·65,535) so products of two
    /// logs never need a modulo.
    pub(crate) exp: Box<[u16]>,
    /// `log[a]` = i such that α^i = a, for a ≠ 0 (`log[0]` is unused).
    pub(crate) log: Box<[u16]>,
}

/// Builds the tables on the heap.
///
/// `vec![…].into_boxed_slice()` allocates directly on the heap; `Box::new([0; N])`
/// would build the array on the stack first, which overflows the small default
/// stacks of `wasm32` and Windows.
pub(crate) fn build_tables() -> Box<Tables> {
    let mut exp = vec![0u16; 2 * ORDER].into_boxed_slice();
    let mut log = vec![0u16; ORDER + 1].into_boxed_slice();
    let mut x: u32 = 1;
    for i in 0..ORDER {
        exp[i] = x as u16;
        log[x as usize] = i as u16;
        x <<= 1;
        if x & 0x1_0000 != 0 {
            x ^= POLY;
        }
    }
    exp.copy_within(0..ORDER, ORDER);
    Box::new(Tables { exp, log })
}

/// The shared tables (built on first use).
pub(crate) fn tables() -> &'static Tables {
    static TABLES: OnceLock<Box<Tables>> = OnceLock::new();
    TABLES.get_or_init(build_tables)
}

/// Multiplies with tables already in hand (hot loops look them up once).
#[inline]
pub(crate) fn mul_with(t: &Tables, a: u16, b: u16) -> u16 {
    if a == 0 || b == 0 {
        return 0;
    }
    t.exp[usize::from(t.log[usize::from(a)]) + usize::from(t.log[usize::from(b)])]
}

/// Multiplies two field elements.
pub(crate) fn mul(a: u16, b: u16) -> u16 {
    if a == 0 || b == 0 {
        return 0;
    }
    let t = tables();
    t.exp[usize::from(t.log[usize::from(a)]) + usize::from(t.log[usize::from(b)])]
}

/// Divides `a` by `b`.
///
/// # Panics
///
/// Panics if `b` is zero.
pub(crate) fn div(a: u16, b: u16) -> u16 {
    assert!(b != 0, "division by zero in GF(2^16)");
    if a == 0 {
        return 0;
    }
    let t = tables();
    t.exp[usize::from(t.log[usize::from(a)]) + ORDER - usize::from(t.log[usize::from(b)])]
}

/// The multiplicative inverse of `a`.
///
/// # Panics
///
/// Panics if `a` is zero.
pub(crate) fn inv(a: u16) -> u16 {
    div(1, a)
}

/// `a` raised to the power `e` (with 0^0 = 1).
pub(crate) fn pow(a: u16, e: u32) -> u16 {
    if a == 0 {
        return u16::from(e == 0);
    }
    let i = u64::from(tables().log[usize::from(a)]) * u64::from(e) % ORDER as u64;
    tables().exp[i as usize]
}

/// α^i for the generator α = 2.
pub(crate) fn exp(i: u32) -> u16 {
    tables().exp[i as usize % ORDER]
}

/// The discrete logarithm of `a` to base α.
///
/// # Panics
///
/// Panics if `a` is zero.
pub(crate) fn log(a: u16) -> u16 {
    assert!(a != 0, "logarithm of zero in GF(2^16)");
    tables().log[usize::from(a)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Shift-and-XOR multiplication, independent of the tables.
    fn mul_slow(a: u16, mut b: u16) -> u16 {
        let mut p: u32 = 0;
        let mut a32 = u32::from(a);
        while b != 0 {
            if b & 1 != 0 {
                p ^= a32;
            }
            b >>= 1;
            a32 <<= 1;
            if a32 & 0x1_0000 != 0 {
                a32 ^= POLY;
            }
        }
        p as u16
    }

    #[test]
    fn alpha_is_primitive() {
        let mut seen = vec![false; 65_536];
        let mut x: u16 = 1;
        for _ in 0..ORDER {
            assert!(!seen[x as usize], "α repeats before 65,535 steps");
            seen[x as usize] = true;
            x = mul_slow(x, 2);
        }
        assert_eq!(x, 1);
    }

    #[test]
    fn reduction_constant_follows_equation_16() {
        assert_eq!(POLY & 0xFFFF, 0x100B);
    }

    #[test]
    fn tables_build_on_a_small_stack() {
        // wasm32 and Windows have small stacks: the tables must live on the heap.
        std::thread::Builder::new()
            .stack_size(64 * 1024)
            .spawn(|| {
                let t = build_tables();
                assert_eq!(t.exp[0], 1);
                assert_eq!(t.exp.len(), 2 * ORDER);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn exp_log_and_pow_agree() {
        assert_eq!(exp(0), 1);
        assert_eq!(exp(1), 2);
        assert_eq!(exp(65_535), 1);
        assert_eq!(log(2), 1);
        assert_eq!(pow(2, 16), mul_slow(mul_slow(256, 16), 16));
        assert_eq!(pow(0, 0), 1);
        assert_eq!(pow(0, 5), 0);
    }

    #[test]
    #[should_panic(expected = "division by zero")]
    fn dividing_by_zero_panics() {
        div(7, 0);
    }

    proptest! {
        #[test]
        fn mul_matches_slow(a: u16, b: u16) { prop_assert_eq!(mul(a, b), mul_slow(a, b)); }
        #[test]
        fn mul_div_inverse(a in 1u16.., b in 1u16..) { prop_assert_eq!(div(mul(a, b), b), a); }
        #[test]
        fn inverse_times_self_is_one(a in 1u16..) { prop_assert_eq!(mul(a, inv(a)), 1); }
        #[test]
        fn distributive(a: u16, b: u16, c: u16) { prop_assert_eq!(mul(a, b ^ c), mul(a, b) ^ mul(a, c)); }
        #[test]
        fn log_inverts_exp(i in 0u32..65_535) { prop_assert_eq!(u32::from(log(exp(i))), i); }
    }
}
