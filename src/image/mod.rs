//! Lossless image codec: 8-bit grayscale or RGB images to compact bytes and back.
//!
//! The pipeline follows the paper: an optional reversible color transform, the
//! integer CDF 5/3 wavelet, Hilbert-ordered coefficients and context-adaptive
//! binary arithmetic coding. Decompression reproduces the input bit for bit and
//! checks it against a CRC-32 stored in the header.
//!
//! # Examples
//!
//! ```
//! use idh_smc::image::{compress, decompress, ImageView};
//!
//! let pixels: Vec<u8> = (0..16 * 16 * 3).map(|i| (i % 251) as u8).collect();
//! let packed = compress(&ImageView::rgb8(16, 16, &pixels)?)?;
//! let image = decompress(&packed)?;
//! assert_eq!(image.data, pixels);
//! # Ok::<(), idh_smc::Error>(())
//! ```

mod coeff;
mod header;

use crate::arith::{ArithDecoder, ArithEncoder};
use crate::color::{rct_forward, rct_inverse};
use crate::crc::crc32;
use crate::scan::ScanOrder;
use crate::wavelet::{forward_2d, inverse_2d, max_levels};
use crate::{Error, Result};
use coeff::Contexts;
use header::Header;

/// Largest supported width or height, in pixels.
///
/// See [`ImageView::rgb8`], which rejects larger images.
pub const MAX_SIDE: u32 = 4096;

/// A coded coefficient costs at least about 0.011 bit (the cheapest zero flag),
/// so a valid stream of `n` bytes holds at most ~730·n coefficients. Rejecting
/// larger claims up front stops a tiny header from forcing a huge decode.
const MAX_COEFFICIENTS_PER_BYTE: usize = 1024;

/// Whether RGB images use the reversible color transform by default.
const RCT_DEFAULT: bool = true;

/// Pixel layout of an image.
///
/// See [`ImageView`] for an example.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channels {
    /// One 8-bit gray channel per pixel.
    Luma8,
    /// Three 8-bit channels per pixel: red, green, blue.
    Rgb8,
}

impl Channels {
    /// Bytes per pixel.
    #[must_use]
    pub fn count(self) -> usize {
        match self {
            Self::Luma8 => 1,
            Self::Rgb8 => 3,
        }
    }
}

/// A borrowed, validated view of an image's pixels (row-major, no padding).
///
/// # Example
///
/// ```
/// use idh_smc::image::{Channels, ImageView, compress, decompress};
///
/// let pixels = vec![200u8; 8 * 4 * 3];
/// let view = ImageView::rgb8(8, 4, &pixels)?;
/// assert_eq!((view.width(), view.height(), view.channels()), (8, 4, Channels::Rgb8));
/// assert_eq!(view.data().len(), 8 * 4 * Channels::Rgb8.count());
///
/// let back = decompress(&compress(&view)?)?;
/// assert_eq!(back.view().data(), &pixels[..]);
/// # Ok::<(), idh_smc::Error>(())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ImageView<'a> {
    width: u32,
    height: u32,
    channels: Channels,
    data: &'a [u8],
}

impl<'a> ImageView<'a> {
    /// A grayscale view: one byte per pixel.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] if a side is 0 or larger than [`MAX_SIDE`], or if
    /// `data` isn't exactly `width * height` bytes.
    pub fn luma8(width: u32, height: u32, data: &'a [u8]) -> Result<Self> {
        Self::new(width, height, Channels::Luma8, data)
    }

    /// An RGB view: three bytes per pixel.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] if a side is 0 or larger than [`MAX_SIDE`], or if
    /// `data` isn't exactly `width * height * 3` bytes.
    pub fn rgb8(width: u32, height: u32, data: &'a [u8]) -> Result<Self> {
        Self::new(width, height, Channels::Rgb8, data)
    }

    fn new(width: u32, height: u32, channels: Channels, data: &'a [u8]) -> Result<Self> {
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(Error::InvalidInput("image side must be between 1 and 4096"));
        }
        if data.len() != width as usize * height as usize * channels.count() {
            return Err(Error::InvalidInput(
                "pixel buffer length doesn't match the size",
            ));
        }
        Ok(Self {
            width,
            height,
            channels,
            data,
        })
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Pixel layout.
    #[must_use]
    pub fn channels(&self) -> Channels {
        self.channels
    }

    /// The pixel bytes.
    #[must_use]
    pub fn data(&self) -> &'a [u8] {
        self.data
    }
}

/// An owned image, as returned by [`decompress`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Pixel layout.
    pub channels: Channels,
    /// Pixel bytes, row-major, no padding.
    pub data: Vec<u8>,
}

impl OwnedImage {
    /// A borrowed view of this image.
    #[must_use]
    pub fn view(&self) -> ImageView<'_> {
        ImageView {
            width: self.width,
            height: self.height,
            channels: self.channels,
            data: &self.data,
        }
    }
}

/// Compresses an image losslessly.
///
/// # Errors
///
/// None today: every valid [`ImageView`] compresses. The `Result` leaves room
/// for future limits without breaking callers.
pub fn compress(img: &ImageView<'_>) -> Result<Vec<u8>> {
    compress_with(img, ScanOrder::Hilbert, RCT_DEFAULT)
}

/// Compresses with an explicit scan order and color transform (for benchmarks).
pub(crate) fn compress_with(
    img: &ImageView<'_>,
    scan: ScanOrder,
    use_rct: bool,
) -> Result<Vec<u8>> {
    let (w, h) = (img.width as usize, img.height as usize);
    let rct = use_rct && img.channels == Channels::Rgb8;
    let levels = max_levels(w, h);
    let header = Header {
        width: img.width,
        height: img.height,
        channels: img.channels,
        rct,
        levels,
        scan,
        pixel_crc: crc32(img.data),
    };
    let mut enc = ArithEncoder::new();
    for mut plane in to_planes(img, rct) {
        forward_2d(&mut plane, w, h, levels);
        coeff::encode_plane(&mut enc, &mut Contexts::new(), &plane, w, h, levels, scan);
    }
    let mut out = header.to_bytes().to_vec();
    out.extend(enc.finish());
    Ok(out)
}

/// Decompresses bytes made by [`compress`], bit-exact.
///
/// # Errors
///
/// [`Error::Corrupt`] if the header is invalid or the decoded values are out of
/// range, and [`Error::ChecksumMismatch`] if the pixels don't match the stored
/// CRC-32. Corrupt input never panics.
pub fn decompress(data: &[u8]) -> Result<OwnedImage> {
    let (hd, stream) = Header::parse(data)?;
    let (w, h) = (hd.width as usize, hd.height as usize);
    // Divide rather than multiply: `1024 * stream.len()` would overflow a 32-bit
    // usize (wasm32) once the stream reaches 4 MiB. `w * h * 3` fits (≤ 50.3 M).
    if stream.len() < (w * h * hd.channels.count()).div_ceil(MAX_COEFFICIENTS_PER_BYTE) {
        return Err(Error::Corrupt("image size too large for its data"));
    }
    let mut dec = ArithDecoder::new(stream);
    let mut planes = Vec::with_capacity(hd.channels.count());
    for _ in 0..hd.channels.count() {
        let mut plane = vec![0i32; w * h];
        coeff::decode_plane(
            &mut dec,
            &mut Contexts::new(),
            &mut plane,
            w,
            h,
            hd.levels,
            hd.scan,
        )?;
        inverse_2d(&mut plane, w, h, hd.levels);
        planes.push(plane);
    }
    let data = from_planes(&planes, hd.rct)?;
    if crc32(&data) != hd.pixel_crc {
        return Err(Error::ChecksumMismatch);
    }
    Ok(OwnedImage {
        width: hd.width,
        height: hd.height,
        channels: hd.channels,
        data,
    })
}

/// Splits pixels into integer planes (Y, Cb, Cr with the color transform).
fn to_planes(img: &ImageView<'_>, rct: bool) -> Vec<Vec<i32>> {
    let n = img.channels.count();
    let mut planes = vec![Vec::with_capacity(img.data.len() / n); n];
    for px in img.data.chunks_exact(n) {
        if rct {
            let (y, cb, cr) = rct_forward(px[0].into(), px[1].into(), px[2].into());
            planes[0].push(y);
            planes[1].push(cb);
            planes[2].push(cr);
        } else {
            for (plane, &v) in planes.iter_mut().zip(px) {
                plane.push(v.into());
            }
        }
    }
    planes
}

/// Joins planes back into pixel bytes, rejecting values outside 0..=255.
fn from_planes(planes: &[Vec<i32>], rct: bool) -> Result<Vec<u8>> {
    let pixels = planes[0].len();
    let mut out = Vec::with_capacity(pixels * planes.len());
    for i in 0..pixels {
        if rct {
            let (r, g, b) = rct_inverse(planes[0][i], planes[1][i], planes[2][i]);
            for v in [r, g, b] {
                out.push(byte(v)?);
            }
        } else {
            for plane in planes {
                out.push(byte(plane[i])?);
            }
        }
    }
    Ok(out)
}

fn byte(v: i32) -> Result<u8> {
    u8::try_from(v).map_err(|_| Error::Corrupt("decoded pixel out of range"))
}
