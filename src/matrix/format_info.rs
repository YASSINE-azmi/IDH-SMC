//! Format information: the mask and error-correction level, protected by a
//! BCH(15,5) code (see `docs/FORMAT.md` §7).

/// Error-correction level: the share of the codeword spent on parity.
///
/// # Example
///
/// ```
/// use idh_smc::{EccLevel, Encoder, Version};
///
/// let v = Version::new(10)?;
/// assert_eq!(EccLevel::High.parity_percent(), 60);
/// assert!(Encoder::capacity(EccLevel::High, v) < Encoder::capacity(EccLevel::Low, v));
/// # Ok::<(), idh_smc::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EccLevel {
    /// 10 % parity.
    Low,
    /// 25 % parity.
    Medium,
    /// 40 % parity.
    Quartile,
    /// 60 % parity.
    High,
}

impl EccLevel {
    /// Parity symbols as a percentage of all codeword symbols.
    ///
    /// Reed–Solomon corrects `e` errors and `f` erasures when
    /// `2e + f ≤ parity`, so High tolerates up to 30 % of symbols in error, or
    /// 60 % erased.
    #[must_use]
    pub fn parity_percent(self) -> u8 {
        match self {
            Self::Low => 10,
            Self::Medium => 25,
            Self::Quartile => 40,
            Self::High => 60,
        }
    }

    /// The 2-bit code stored in the format information.
    pub(crate) fn bits(self) -> u16 {
        match self {
            Self::Low => 0,
            Self::Medium => 1,
            Self::Quartile => 2,
            Self::High => 3,
        }
    }

    pub(crate) fn from_bits(bits: u16) -> Self {
        match bits & 3 {
            0 => Self::Low,
            1 => Self::Medium,
            2 => Self::Quartile,
            _ => Self::High,
        }
    }
}

/// Generator polynomial of the BCH(15,5) code, x^10 + x^8 + x^5 + x^4 + x^2 + x + 1.
const GENERATOR: u16 = 0x537;
/// XOR mask so that no valid format word is all zeros.
const XOR_MASK: u16 = 0x5412;
/// Words within this many bit errors of a codeword are corrected.
const MAX_BIT_ERRORS: u32 = 3;

/// The decoded format information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FormatInfo {
    pub(crate) mask: u8,
    pub(crate) ecc: EccLevel,
}

impl FormatInfo {
    fn data_bits(self) -> u16 {
        (self.ecc.bits() << 3) | u16::from(self.mask & 7)
    }
}

/// The 15-bit format word: 5 data bits (ECC level, mask) and 10 BCH check bits,
/// combined by exclusive or with `0x5412`.
pub(crate) fn encode_format(info: FormatInfo) -> u16 {
    let data = info.data_bits();
    let mut rem = data << 10;
    for bit in (10..15).rev() {
        if rem & (1 << bit) != 0 {
            rem ^= GENERATOR << (bit - 10);
        }
    }
    ((data << 10) | rem) ^ XOR_MASK
}

/// Decodes a 15-bit word, correcting up to 3 bit errors; returns the
/// information and the number of corrected bits.
pub(crate) fn decode_format(word: u16) -> Option<(FormatInfo, u32)> {
    let mut best: Option<(FormatInfo, u32)> = None;
    for data in 0u16..32 {
        let info = FormatInfo {
            mask: (data & 7) as u8,
            ecc: EccLevel::from_bits(data >> 3),
        };
        let d = (encode_format(info) ^ (word & 0x7FFF)).count_ones();
        if d <= MAX_BIT_ERRORS && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((info, d));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_infos() -> impl Iterator<Item = FormatInfo> {
        (0u16..32).map(|d| FormatInfo {
            mask: (d & 7) as u8,
            ecc: EccLevel::from_bits(d >> 3),
        })
    }

    #[test]
    fn codewords_are_at_least_7_apart() {
        let words: Vec<u16> = all_infos().map(encode_format).collect();
        for (i, a) in words.iter().enumerate() {
            for b in &words[i + 1..] {
                assert!((a ^ b).count_ones() >= 7);
            }
        }
        assert!(words.iter().all(|&w| w != 0 && w < 0x8000));
    }

    #[test]
    fn format_round_trip_with_3_bit_errors() {
        for info in all_infos() {
            let w = encode_format(info);
            assert_eq!(decode_format(w), Some((info, 0)));
            for a in 0..15 {
                for b in a + 1..15 {
                    for c in b + 1..15 {
                        let damaged = w ^ (1 << a) ^ (1 << b) ^ (1 << c);
                        assert_eq!(decode_format(damaged), Some((info, 3)));
                    }
                }
            }
        }
    }

    #[test]
    fn ecc_bits_round_trip() {
        for e in [
            EccLevel::Low,
            EccLevel::Medium,
            EccLevel::Quartile,
            EccLevel::High,
        ] {
            assert_eq!(EccLevel::from_bits(e.bits()), e);
        }
    }
}
