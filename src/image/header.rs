//! The image payload header (see `docs/FORMAT.md`, section 9).

use super::{Channels, MAX_SIDE};
use crate::scan::ScanOrder;
use crate::wavelet::max_levels;
use crate::{Error, Result};

const MAGIC: &[u8; 4] = b"IDHI";
const CODER_VERSION: u8 = 1;
const FLAG_RCT: u8 = 1;

/// Header length in bytes.
pub(crate) const HEADER_LEN: usize = 17;

/// Everything the decoder needs before the arithmetic-coded coefficients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Header {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) channels: Channels,
    pub(crate) rct: bool,
    pub(crate) levels: u8,
    pub(crate) scan: ScanOrder,
    /// CRC-32 of the original pixel bytes, checked after decoding.
    pub(crate) pixel_crc: u32,
}

impl Header {
    /// Serializes the header: magic, coder version, width and height (u16 LE),
    /// channel count, flags, levels, scan id, pixel CRC-32 (u32 LE).
    pub(crate) fn to_bytes(self) -> [u8; HEADER_LEN] {
        let mut b = [0u8; HEADER_LEN];
        b[..4].copy_from_slice(MAGIC);
        b[4] = CODER_VERSION;
        b[5..7].copy_from_slice(&(self.width as u16).to_le_bytes());
        b[7..9].copy_from_slice(&(self.height as u16).to_le_bytes());
        b[9] = self.channels.count() as u8;
        b[10] = if self.rct { FLAG_RCT } else { 0 };
        b[11] = self.levels;
        b[12] = self.scan.id();
        b[13..17].copy_from_slice(&self.pixel_crc.to_le_bytes());
        b
    }

    /// Parses and validates a header, returning it and the coefficient stream.
    ///
    /// Every field is checked before any allocation or transform, so corrupt
    /// input yields an error rather than a panic.
    pub(crate) fn parse(data: &[u8]) -> Result<(Self, &[u8])> {
        let (b, rest) = data
            .split_first_chunk::<HEADER_LEN>()
            .ok_or(Error::Corrupt("image payload shorter than its header"))?;
        if &b[..4] != MAGIC {
            return Err(Error::Corrupt("not an image payload"));
        }
        if b[4] != CODER_VERSION {
            return Err(Error::Corrupt("unknown image coder version"));
        }
        let width = u32::from(u16::from_le_bytes([b[5], b[6]]));
        let height = u32::from(u16::from_le_bytes([b[7], b[8]]));
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(Error::Corrupt("image size out of range"));
        }
        let channels = match b[9] {
            1 => Channels::Luma8,
            3 => Channels::Rgb8,
            _ => return Err(Error::Corrupt("unsupported channel count")),
        };
        let flags = b[10];
        if flags & !FLAG_RCT != 0 || (flags & FLAG_RCT != 0 && channels != Channels::Rgb8) {
            return Err(Error::Corrupt("unknown image flags"));
        }
        let levels = b[11];
        if levels > max_levels(width as usize, height as usize) {
            return Err(Error::Corrupt("too many wavelet levels"));
        }
        let scan = ScanOrder::from_id(b[12]).ok_or(Error::Corrupt("unknown scan order"))?;
        let pixel_crc = u32::from_le_bytes([b[13], b[14], b[15], b[16]]);
        let header = Self {
            width,
            height,
            channels,
            rct: flags & FLAG_RCT != 0,
            levels,
            scan,
            pixel_crc,
        };
        Ok((header, rest))
    }
}
