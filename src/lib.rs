//! # idh-smc
//!
//! Deterministic high-density spatial matrix codes, implementing the IDH-SMC
//! architecture described by M. Idoufkir in *Deterministic High-Density Spatial
//! Matrix Coding: A Paradigm Shift in Offline Visual Data Storage and
//! Physical-to-Digital Asset Preservation* (2026).
//!
//! The crate stores bytes, or a small full-color image losslessly, in a printed
//! matrix code and reads it back from a camera photo, entirely offline:
//!
//! - **image codec**: reversible color transform, integer CDF 5/3 wavelet,
//!   Hilbert-ordered coefficients and context-adaptive binary arithmetic coding;
//! - **matrix codec**: Reed–Solomon error correction over GF(2<sup>16</sup>),
//!   deterministic module placement and masking;
//! - **vision** (feature `vision`, on by default): multi-scale detection,
//!   perspective rectification and adaptive binarization of photos;
//! - **simulate** (feature `simulate`): a deterministic distortion simulator for
//!   tests and demos.
//!
//! Every stage of the coding pipeline uses integer arithmetic only, so encoder
//! output is bit-identical on every platform. Decoded payloads are verified by
//! Reed–Solomon decoding and a CRC-32 check: when a payload can't be recovered
//! and verified, the decoder returns an error.
//!
//! The crate is under active development: the layers above land release by
//! release.
//!
//! # Example
//!
//! Encode bytes, render the code, and read it back from the picture:
//!
//! ```
//! # #[cfg(feature = "vision")] {
//! use idh_smc::{EccLevel, Encoder, LumaView, RenderOptions, decode_photo};
//!
//! let code = Encoder::new().ecc(EccLevel::Quartile).encode_bytes(b"Water point B-12")?;
//! let picture = code.render(&RenderOptions::default());
//!
//! let photo = LumaView::new(picture.width, picture.height, &picture.data)?;
//! let found = decode_photo(&photo)?;
//! assert_eq!(found[0].decoded.payload, b"Water point B-12");
//! # }
//! # Ok::<(), idh_smc::Error>(())
//! ```
//!
//! Codes range from version 1 (21 × 21 modules) to version 80 (337 × 337
//! modules); the encoder picks the smallest version that fits unless one is set.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::doc_markdown
)]

mod arith;
mod color;
mod crc;
mod error;
#[cfg(any(feature = "vision", feature = "simulate"))]
mod geom;
mod gf;
pub mod image;
mod matrix;
mod render;
mod rs;
pub mod scan;
#[cfg(feature = "simulate")]
pub mod simulate;
#[cfg(feature = "vision")]
mod vision;
mod wavelet;

pub use error::{Error, Result};
pub use matrix::{Decoded, EccLevel, Encoder, Matrix, PayloadKind, Version, decode_matrix};
pub use render::RenderOptions;
#[cfg(feature = "vision")]
pub use vision::{Detection, LumaView, decode_photo, rgb_to_luma};

/// Hooks for this crate's own tests, benchmarks and examples. Not part of the
/// public API: anything here can change in any release.
#[doc(hidden)]
pub mod __private {
    use crate::image::ImageView;
    use crate::scan::ScanOrder;

    /// [`crate::image::compress`] with an explicit scan order (`0` raster,
    /// `1` Morton, `2` Hilbert) and color-transform choice.
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for an unknown scan order.
    pub fn compress_with_scan(img: &ImageView<'_>, scan: u8, rct: bool) -> crate::Result<Vec<u8>> {
        let scan =
            ScanOrder::from_id(scan).ok_or(crate::Error::InvalidInput("unknown scan order"))?;
        crate::image::compress_with(img, scan, rct)
    }

    /// CRC-32 of a matrix's modules packed row-major, 8 per byte, most
    /// significant bit first (used by the golden vectors).
    #[must_use]
    pub fn module_crc(m: &crate::Matrix) -> u32 {
        let packed: Vec<u8> = m
            .modules()
            .chunks(8)
            .map(|c| {
                c.iter()
                    .enumerate()
                    .fold(0u8, |b, (i, &d)| b | u8::from(d) << (7 - i))
            })
            .collect();
        crate::crc::crc32(&packed)
    }

    /// Reed–Solomon parity for `data` (see the crate's `rs` module).
    ///
    /// # Panics
    ///
    /// Panics if `data.len() + parity` exceeds 65,535 symbols.
    #[must_use]
    pub fn rs_encode(data: &[u16], parity: usize) -> Vec<u16> {
        crate::rs::rs_encode(data, parity)
    }

    /// Reed–Solomon errors-and-erasures decoding in place.
    ///
    /// # Errors
    ///
    /// As the crate's `rs::rs_decode`.
    pub fn rs_decode(
        codeword: &mut [u16],
        parity: usize,
        erasures: &[usize],
    ) -> crate::Result<usize> {
        crate::rs::rs_decode(codeword, parity, erasures)
    }
}

// Compiles and runs the README's examples as doctests, so they stay correct.
#[cfg(all(doctest, feature = "vision"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// The highest matrix version.
///
/// Version `v` is `21 + 4 * (v - 1)` modules on a side, so version 80 is
/// 337 × 337 modules.
///
/// See [`Version`] for an example.
pub const VERSION_MAX: u8 = 80;

/// A point in image coordinates, in pixels.
///
/// Used for the corners of codes found in photos and by the distortion
/// simulator.
///
/// # Examples
///
/// ```
/// let p = idh_smc::Point { x: 1.5, y: 2.0 };
/// assert_eq!(p, idh_smc::Point { x: 1.5, y: 2.0 });
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    /// Horizontal position, growing to the right.
    pub x: f32,
    /// Vertical position, growing downward.
    pub y: f32,
}
