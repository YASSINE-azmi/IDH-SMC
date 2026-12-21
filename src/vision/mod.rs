//! Photo decoding: find matrix codes in camera images and read them (feature
//! `vision`).

mod components;
mod decode;
mod fiducials;
mod threshold;

use crate::{Error, Result};

pub use decode::{Detection, decode_photo};

/// A borrowed, validated grayscale image (one byte per pixel, row-major).
///
/// # Example
///
/// ```
/// use idh_smc::{LumaView, rgb_to_luma};
///
/// let rgb = [255u8, 255, 255, 0, 0, 0];
/// let gray = rgb_to_luma(&rgb);
/// let photo = LumaView::new(2, 1, &gray)?;
/// assert_eq!((photo.width(), photo.height()), (2, 1));
/// assert!(LumaView::new(3, 1, &gray).is_err());
/// # Ok::<(), idh_smc::Error>(())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct LumaView<'a> {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) data: &'a [u8],
}

impl<'a> LumaView<'a> {
    /// A view of `width × height` gray pixels.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] if a side is 0 or larger than 65,535, or if
    /// `data` isn't exactly `width * height` bytes.
    pub fn new(width: u32, height: u32, data: &'a [u8]) -> Result<Self> {
        if !(1..=65_535).contains(&width) || !(1..=65_535).contains(&height) {
            return Err(Error::InvalidInput(
                "photo side must be between 1 and 65535",
            ));
        }
        if data.len() as u64 != u64::from(width) * u64::from(height) {
            return Err(Error::InvalidInput(
                "pixel buffer length doesn't match the size",
            ));
        }
        Ok(Self {
            width,
            height,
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
}

/// Converts RGB bytes to gray with integer BT.601 weights,
/// `(77·R + 150·G + 29·B) / 256`. A trailing partial pixel is ignored.
///
/// # Examples
///
/// ```
/// assert_eq!(idh_smc::rgb_to_luma(&[255, 255, 255, 0, 0, 0]), vec![255, 0]);
/// ```
#[must_use]
pub fn rgb_to_luma(rgb: &[u8]) -> Vec<u8> {
    rgb.chunks_exact(3)
        .map(|p| ((77 * u32::from(p[0]) + 150 * u32::from(p[1]) + 29 * u32::from(p[2])) >> 8) as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_view_validates() {
        assert!(LumaView::new(2, 2, &[0; 4]).is_ok());
        assert!(LumaView::new(2, 2, &[0; 3]).is_err());
        assert!(LumaView::new(0, 2, &[]).is_err());
    }

    #[test]
    fn luma_weights() {
        assert_eq!(
            rgb_to_luma(&[255, 0, 0, 0, 255, 0, 0, 0, 255]),
            vec![76, 149, 28]
        );
    }
}
