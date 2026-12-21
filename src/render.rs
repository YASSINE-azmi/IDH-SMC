//! Rendering matrices as grayscale images.

use crate::Matrix;
use crate::image::{Channels, OwnedImage};

/// How to draw a matrix.
///
/// # Example
///
/// ```
/// use idh_smc::{Encoder, RenderOptions};
///
/// let m = Encoder::new().encode_bytes(b"hi")?;
/// let small = m.render(&RenderOptions { module_px: 2, ..RenderOptions::default() });
/// assert_eq!(small.width as usize, (m.size() + 8) * 2);
/// # Ok::<(), idh_smc::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    /// Pixels per module side.
    pub module_px: u32,
    /// Light margin around the code, in modules.
    pub quiet_zone: u32,
    /// Gray level of dark modules.
    pub dark: u8,
    /// Gray level of light modules and the quiet zone.
    pub light: u8,
}

impl Default for RenderOptions {
    /// 8 pixels per module, a 4-module quiet zone, black on white.
    fn default() -> Self {
        Self {
            module_px: 8,
            quiet_zone: 4,
            dark: 0,
            light: 255,
        }
    }
}

impl Matrix {
    /// Draws the matrix as a grayscale image of side
    /// `(size + 2 · quiet_zone) · module_px` pixels.
    ///
    /// # Panics
    ///
    /// Panics if that side, or the image's pixel count, overflows (only with
    /// extreme options: for example more than 65,535 pixels per side on a
    /// 32-bit target).
    ///
    /// # Examples
    ///
    /// ```
    /// use idh_smc::{Encoder, RenderOptions};
    ///
    /// let code = Encoder::new().encode_bytes(b"render me")?;
    /// let img = code.render(&RenderOptions::default());
    /// assert_eq!(img.width as usize, (code.size() + 8) * 8);
    /// # Ok::<(), idh_smc::Error>(())
    /// ```
    #[must_use]
    pub fn render(&self, o: &RenderOptions) -> OwnedImage {
        let side = (self.size() as u32)
            .checked_add(o.quiet_zone.checked_mul(2).expect("quiet zone too large"))
            .and_then(|s| s.checked_mul(o.module_px))
            .expect("rendered side overflows u32");
        let pixels = (side as usize)
            .checked_mul(side as usize)
            .expect("rendered image too large");
        let mut data = vec![o.light; pixels];
        let q = o.quiet_zone as usize;
        let px = o.module_px as usize;
        for y in 0..self.size() {
            for x in 0..self.size() {
                if !self.get(x, y) {
                    continue;
                }
                for dy in 0..px {
                    let row = ((q + y) * px + dy) * side as usize;
                    let start = row + (q + x) * px;
                    data[start..start + px].fill(o.dark);
                }
            }
        }
        OwnedImage {
            width: side,
            height: side,
            channels: Channels::Luma8,
            data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Encoder;

    #[test]
    fn render_dimensions() {
        let m = Encoder::new().encode_bytes(b"x").unwrap();
        let o = RenderOptions {
            module_px: 3,
            quiet_zone: 2,
            ..RenderOptions::default()
        };
        let img = m.render(&o);
        assert_eq!(img.width as usize, (m.size() + 4) * 3);
        assert_eq!(img.data.len(), (img.width * img.height) as usize);
    }

    #[test]
    fn render_pixels_match_modules() {
        let m = Encoder::new().encode_bytes(b"pixels").unwrap();
        let o = RenderOptions {
            module_px: 2,
            quiet_zone: 1,
            dark: 10,
            light: 200,
        };
        let img = m.render(&o);
        let w = img.width as usize;
        for y in 0..m.size() {
            for x in 0..m.size() {
                let want = if m.get(x, y) { 10 } else { 200 };
                for (dx, dy) in [(0, 0), (1, 1)] {
                    assert_eq!(img.data[((1 + y) * 2 + dy) * w + (1 + x) * 2 + dx], want);
                }
            }
        }
        assert_eq!(img.data[0], 200, "quiet zone is light");
    }
}
