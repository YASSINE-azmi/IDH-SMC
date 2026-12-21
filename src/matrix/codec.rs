//! Encoding payloads into matrices and decoding them back (see
//! `docs/FORMAT.md` §8).

use super::format_info::{FormatInfo, decode_format, encode_format};
use super::layout::{Reserved, data_positions, fiducial_scale, format_positions, reserved_map};
use super::mask::{apply_mask, mask_bit, penalty};
use super::{EccLevel, Matrix, Version};
use crate::crc::crc32;
use crate::image::{ImageView, compress};
use crate::rs::{rs_decode, rs_encode};
use crate::{Error, Result, VERSION_MAX};

/// Header bytes before the payload: format version, kind, flags, length, CRC-32.
const HEADER_LEN: usize = 11;
const FORMAT_VERSION: u8 = 1;

/// What a code's payload is.
///
/// Returned in [`Decoded::kind`]; see [`decode_matrix`] for an example.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PayloadKind {
    /// Arbitrary bytes.
    Bytes,
    /// A compressed image (see [`crate::image::decompress`]).
    Image,
}

impl PayloadKind {
    fn id(self) -> u8 {
        match self {
            Self::Bytes => 0,
            Self::Image => 1,
        }
    }
}

/// The result of decoding a matrix.
///
/// See [`decode_matrix`] and [`crate::decode_photo`] for examples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// What the payload is.
    pub kind: PayloadKind,
    /// The payload, verified by Reed–Solomon decoding and its CRC-32.
    pub payload: Vec<u8>,
    /// The code's version.
    pub version: Version,
    /// The code's error-correction level.
    pub ecc: EccLevel,
    /// Symbols the error correction changed.
    pub corrected_symbols: usize,
    /// Symbols treated as erasures (unreadable modules).
    pub erasures: usize,
}

/// Symbol counts of a version at an error-correction level.
struct Budget {
    total: usize,
    parity: usize,
}

impl Budget {
    fn new(v: Version, ecc: EccLevel) -> Self {
        let total = super::layout::data_capacity_bits(v) / 16;
        let parity = (total * usize::from(ecc.parity_percent()) + 50) / 100;
        Self { total, parity }
    }

    fn data_bytes(&self) -> usize {
        (self.total - self.parity) * 2
    }
}

/// Builds matrix codes.
///
/// # Examples
///
/// ```
/// use idh_smc::{EccLevel, Encoder, PayloadKind, decode_matrix};
///
/// let code = Encoder::new().ecc(EccLevel::High).encode_bytes(b"hello")?;
/// let decoded = decode_matrix(&code)?;
/// assert_eq!(decoded.payload, b"hello");
/// assert_eq!(decoded.kind, PayloadKind::Bytes);
/// # Ok::<(), idh_smc::Error>(())
/// ```
///
/// # Example
///
/// ```
/// use idh_smc::{EccLevel, Encoder, Version};
///
/// let fixed = Encoder::new().ecc(EccLevel::Quartile).version(Version::new(5)?);
/// assert_eq!(fixed.encode_bytes(b"x")?.version().number(), 5);
///
/// // Too large for the allowed versions: an error, never a truncated code.
/// let small = Encoder::new().max_version(Version::new(2)?);
/// assert!(small.encode_bytes(&[0; 100]).is_err());
/// # Ok::<(), idh_smc::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encoder {
    ecc: EccLevel,
    fixed: Option<Version>,
    max: Option<Version>,
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Encoder {
    /// An encoder with ECC Medium and automatic version choice.
    #[must_use]
    pub fn new() -> Self {
        Self {
            ecc: EccLevel::Medium,
            fixed: None,
            max: None,
        }
    }

    /// Sets the error-correction level.
    #[must_use]
    pub fn ecc(mut self, ecc: EccLevel) -> Self {
        self.ecc = ecc;
        self
    }

    /// Uses exactly this version.
    #[must_use]
    pub fn version(mut self, v: Version) -> Self {
        self.fixed = Some(v);
        self
    }

    /// Chooses the smallest version that fits, but never one above `v`.
    #[must_use]
    pub fn max_version(mut self, v: Version) -> Self {
        self.max = Some(v);
        self
    }

    /// The largest payload, in bytes, that version `v` holds at level `ecc`.
    #[must_use]
    pub fn capacity(ecc: EccLevel, v: Version) -> usize {
        Budget::new(v, ecc).data_bytes().saturating_sub(HEADER_LEN)
    }

    /// Encodes bytes.
    ///
    /// # Errors
    ///
    /// [`Error::PayloadTooLarge`] if no allowed version can hold `data`.
    pub fn encode_bytes(&self, data: &[u8]) -> Result<Matrix> {
        self.encode(PayloadKind::Bytes, data)
    }

    /// Compresses an image losslessly and encodes it.
    ///
    /// # Errors
    ///
    /// [`Error::PayloadTooLarge`] if the compressed image doesn't fit any
    /// allowed version.
    pub fn encode_image(&self, img: &ImageView<'_>) -> Result<Matrix> {
        self.encode(PayloadKind::Image, &compress(img)?)
    }

    fn encode(&self, kind: PayloadKind, payload: &[u8]) -> Result<Matrix> {
        let v = self.choose_version(payload.len())?;
        let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
        bytes.push(FORMAT_VERSION);
        bytes.push(kind.id());
        bytes.push(0); // flags: reserved, must be zero in format version 1
        bytes.extend((payload.len() as u32).to_le_bytes());
        bytes.extend(crc32(payload).to_le_bytes());
        bytes.extend(payload);
        Ok(build_matrix(v, self.ecc, &bytes))
    }

    fn choose_version(&self, payload_len: usize) -> Result<Version> {
        let needed = payload_len + HEADER_LEN;
        if let Some(v) = self.fixed {
            let available = Budget::new(v, self.ecc).data_bytes();
            return if needed <= available {
                Ok(v)
            } else {
                Err(Error::PayloadTooLarge { needed, available })
            };
        }
        let max = self.max.map_or(VERSION_MAX, Version::number);
        for n in 1..=max {
            let v = Version(n);
            if needed <= Budget::new(v, self.ecc).data_bytes() {
                return Ok(v);
            }
        }
        Err(Error::PayloadTooLarge {
            needed,
            available: Budget::new(Version(max), self.ecc).data_bytes(),
        })
    }
}

/// Lays out `bytes` (header + payload) as a complete, masked matrix.
fn build_matrix(v: Version, ecc: EccLevel, bytes: &[u8]) -> Matrix {
    let budget = Budget::new(v, ecc);
    let mut data = bytes.to_vec();
    data.resize(budget.data_bytes(), 0);
    let symbols: Vec<u16> = data
        .chunks_exact(2)
        .map(|p| u16::from_be_bytes([p[0], p[1]]))
        .collect();
    let mut codeword = symbols.clone();
    codeword.extend(rs_encode(&symbols, budget.parity));

    let s = v.size();
    let positions = data_positions(v);
    let mut modules = vec![false; s * s];
    for (i, &(x, y)) in positions.iter().enumerate() {
        let symbol = codeword.get(i / 16).copied().unwrap_or(0);
        modules[y * s + x] = symbol >> (15 - i % 16) & 1 == 1;
    }
    for (i, r) in reserved_map(v).into_iter().enumerate() {
        if let Reserved::Fixed(dark) = r {
            modules[i] = dark;
        }
    }

    let marker_side = 6 * fiducial_scale(v);
    let mut best: Option<(u32, Vec<bool>)> = None;
    for mask in 0..8 {
        let mut m = modules.clone();
        apply_mask(&mut m, &positions, s, mask);
        write_format(&mut m, v, FormatInfo { mask, ecc });
        let p = penalty(&m, s, marker_side);
        if best.as_ref().is_none_or(|(bp, _)| p < *bp) {
            best = Some((p, m));
        }
    }
    let modules = best.map(|(_, m)| m).unwrap_or(modules);
    Matrix {
        version: v,
        modules,
    }
}

fn write_format(modules: &mut [bool], v: Version, info: FormatInfo) {
    let s = v.size();
    let word = encode_format(info);
    for copy in format_positions(v) {
        for (bit, &(x, y)) in copy.iter().enumerate() {
            modules[y * s + x] = word >> bit & 1 == 1;
        }
    }
}

/// Decodes a matrix: format word, unmasking, error correction, header checks.
///
/// # Errors
///
/// [`Error::Corrupt`] if the format information is unreadable or the copies
/// disagree, or the header is invalid; [`Error::TooDamaged`] if error
/// correction fails; [`Error::ChecksumMismatch`] if the payload's CRC-32 doesn't
/// match. Never returns unverified data.
pub fn decode_matrix(m: &Matrix) -> Result<Decoded> {
    decode_matrix_with_erasures(m, &[])
}

/// [`decode_matrix`] with per-module reliability: `unreliable[y * size + x]`
/// marks modules the reader couldn't see (empty = all reliable).
#[cfg_attr(not(test), allow(dead_code))] // used by photo decoding
pub(crate) fn decode_matrix_with_erasures(m: &Matrix, unreliable: &[bool]) -> Result<Decoded> {
    let v = m.version;
    let s = v.size();
    debug_assert!(
        unreliable.is_empty() || unreliable.len() == s * s,
        "one flag per module"
    );
    let info = read_format(m)?;
    let budget = Budget::new(v, info.ecc);
    let positions = data_positions(v);

    let mut codeword = vec![0u16; budget.total];
    let mut erased = vec![false; budget.total];
    for (i, &(x, y)) in positions.iter().take(budget.total * 16).enumerate() {
        let bit = m.modules[y * s + x] ^ mask_bit(info.mask, y, x);
        codeword[i / 16] |= u16::from(bit) << (15 - i % 16);
        if unreliable.get(y * s + x).copied().unwrap_or(false) {
            erased[i / 16] = true;
        }
    }
    let erasures: Vec<usize> = (0..budget.total).filter(|&i| erased[i]).collect();
    let corrected = rs_decode(&mut codeword, budget.parity, &erasures)?;

    let bytes: Vec<u8> = codeword[..budget.total - budget.parity]
        .iter()
        .flat_map(|w| w.to_be_bytes())
        .collect();
    if bytes[0] != FORMAT_VERSION {
        return Err(Error::Corrupt("unknown format version"));
    }
    let kind = match bytes[1] {
        0 => PayloadKind::Bytes,
        1 => PayloadKind::Image,
        _ => return Err(Error::Corrupt("unknown payload kind")),
    };
    if bytes[2] != 0 {
        return Err(Error::Corrupt("unknown flags"));
    }
    let len = u32::from_le_bytes([bytes[3], bytes[4], bytes[5], bytes[6]]) as usize;
    let crc = u32::from_le_bytes([bytes[7], bytes[8], bytes[9], bytes[10]]);
    // `len` comes from the code: check it against the room left instead of
    // computing `HEADER_LEN + len`, which can overflow a 32-bit usize.
    if len > bytes.len() - HEADER_LEN {
        return Err(Error::Corrupt("payload length out of range"));
    }
    let payload = bytes[HEADER_LEN..HEADER_LEN + len].to_vec();
    if crc32(&payload) != crc {
        return Err(Error::ChecksumMismatch);
    }
    Ok(Decoded {
        kind,
        payload,
        version: v,
        ecc: info.ecc,
        corrected_symbols: corrected,
        erasures: erasures.len(),
    })
}

/// Reads both format copies; they must not decode to different values.
fn read_format(m: &Matrix) -> Result<FormatInfo> {
    let s = m.size();
    let copies = format_positions(m.version).map(|copy| {
        let word = copy.iter().enumerate().fold(0u16, |w, (bit, &(x, y))| {
            w | u16::from(m.modules[y * s + x]) << bit
        });
        decode_format(word).map(|(info, _)| info)
    });
    match copies {
        [Some(a), Some(b)] if a != b => Err(Error::Corrupt("format info")),
        [Some(a), _] | [None, Some(a)] => Ok(a),
        [None, None] => Err(Error::Corrupt("format info")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_matrix(header: [u8; 3], payload: &[u8], crc: u32, ecc: EccLevel) -> Matrix {
        let mut bytes = header.to_vec();
        bytes.extend((payload.len() as u32).to_le_bytes());
        bytes.extend(crc.to_le_bytes());
        bytes.extend(payload);
        build_matrix(Version(5), ecc, &bytes)
    }

    #[test]
    fn payload_length_out_of_range_is_rejected() {
        for len in [u32::MAX, 0x0001_0000, 4000] {
            let mut bytes = vec![1, 0, 0];
            bytes.extend(len.to_le_bytes());
            bytes.extend(0u32.to_le_bytes());
            let m = build_matrix(Version(5), EccLevel::Medium, &bytes);
            assert_eq!(
                decode_matrix(&m),
                Err(Error::Corrupt("payload length out of range")),
                "len {len}"
            );
        }
    }

    #[test]
    fn checksum_mismatch_is_reported() {
        let m = raw_matrix(
            [1, 0, 0],
            b"payload",
            crc32(b"payload") ^ 1,
            EccLevel::Medium,
        );
        assert_eq!(decode_matrix(&m), Err(Error::ChecksumMismatch));
    }

    #[test]
    fn nonzero_flags_are_rejected() {
        let m = raw_matrix([1, 0, 1], b"x", crc32(b"x"), EccLevel::Medium);
        assert_eq!(decode_matrix(&m), Err(Error::Corrupt("unknown flags")));
    }

    #[test]
    fn unknown_kind_and_version_are_rejected() {
        let m = raw_matrix([1, 7, 0], b"x", crc32(b"x"), EccLevel::Low);
        assert_eq!(
            decode_matrix(&m),
            Err(Error::Corrupt("unknown payload kind"))
        );
        let m = raw_matrix([2, 0, 0], b"x", crc32(b"x"), EccLevel::Low);
        assert_eq!(
            decode_matrix(&m),
            Err(Error::Corrupt("unknown format version"))
        );
    }

    #[test]
    fn two_copies_disagreeing_are_rejected() {
        let mut m = Encoder::new().encode_bytes(b"format").unwrap();
        let info = read_format(&m).unwrap();
        let other = FormatInfo {
            mask: (info.mask + 1) % 8,
            ecc: info.ecc,
        };
        let s = m.size();
        let word = encode_format(other);
        for (bit, &(x, y)) in format_positions(m.version)[1].iter().enumerate() {
            m.modules[y * s + x] = word >> bit & 1 == 1;
        }
        assert_eq!(decode_matrix(&m), Err(Error::Corrupt("format info")));
    }

    #[test]
    fn one_unreadable_format_copy_is_tolerated() {
        let mut m = Encoder::new().encode_bytes(b"copy").unwrap();
        let s = m.size();
        for &(x, y) in &format_positions(m.version)[0][..8] {
            m.modules[y * s + x] ^= true;
        }
        assert_eq!(decode_matrix(&m).unwrap().payload, b"copy");
    }

    #[test]
    fn erasures_are_counted_and_corrected() {
        let m = Encoder::new()
            .ecc(EccLevel::High)
            .version(Version(10))
            .encode_bytes(&[42; 100])
            .unwrap();
        let s = m.size();
        let mut damaged = m.clone();
        let mut unreliable = vec![false; s * s];
        for &(x, y) in data_positions(m.version).iter().take(16 * 40) {
            damaged.modules[y * s + x] ^= true;
            unreliable[y * s + x] = true;
        }
        let d = decode_matrix_with_erasures(&damaged, &unreliable).unwrap();
        assert_eq!(d.payload, vec![42; 100]);
        assert_eq!(d.erasures, 40);
    }
}
