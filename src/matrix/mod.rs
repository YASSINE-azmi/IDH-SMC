//! Matrix codes: versions, module grids and the fixed layout of each version.
//!
//! A version `v` (1–80) is `21 + 4·(v − 1)` modules on a side. The layout of
//! every version — fiducials, timing tracks, format information, alignment
//! marks and the order of data modules — is specified in `docs/FORMAT.md`.

mod codec;
pub(crate) mod fiducial;
pub(crate) mod format_info;
pub(crate) mod layout;
pub(crate) mod mask;

#[cfg(feature = "vision")]
pub(crate) use codec::decode_matrix_with_erasures;
pub use codec::{Decoded, Encoder, PayloadKind, decode_matrix};
pub use format_info::EccLevel;

use crate::{Error, Result, VERSION_MAX};

/// A matrix version: 1 (21 × 21 modules) to 80 (337 × 337 modules).
///
/// # Example
///
/// ```
/// use idh_smc::Version;
///
/// let v = Version::new(10)?;
/// assert_eq!((v.number(), v.size()), (10, 57));
/// assert!(Version::new(81).is_err());
/// # Ok::<(), idh_smc::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub(crate) u8);

impl Version {
    /// The version with number `v`.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedVersion`] unless `1 <= v <= 80`.
    ///
    /// # Examples
    ///
    /// ```
    /// use idh_smc::Version;
    /// assert_eq!(Version::new(80)?.size(), 337);
    /// assert!(Version::new(81).is_err());
    /// # Ok::<(), idh_smc::Error>(())
    /// ```
    pub fn new(v: u8) -> Result<Self> {
        if (1..=VERSION_MAX).contains(&v) {
            Ok(Self(v))
        } else {
            Err(Error::UnsupportedVersion(v))
        }
    }

    /// Modules on a side: `21 + 4·(v − 1)`.
    #[must_use]
    pub fn size(self) -> usize {
        21 + 4 * (usize::from(self.0) - 1)
    }

    /// The version number.
    #[must_use]
    pub fn number(self) -> u8 {
        self.0
    }

    /// The version whose side is `size` modules, if any.
    fn from_size(size: usize) -> Option<Self> {
        if size < 21 || (size - 21) % 4 != 0 {
            return None;
        }
        u8::try_from((size - 21) / 4 + 1)
            .ok()
            .and_then(|v| Self::new(v).ok())
    }
}

/// A square grid of modules; `true` is dark.
///
/// # Example
///
/// ```
/// use idh_smc::{Encoder, Matrix, decode_matrix};
///
/// let m = Encoder::new().encode_bytes(b"hi")?;
/// assert_eq!((m.size(), m.version().number()), (21, 1));
/// // A module grid read some other way decodes the same.
/// let copy = Matrix::from_modules(m.size(), m.modules().to_vec())?;
/// assert_eq!(copy.get(0, 0), m.get(0, 0));
/// assert_eq!(decode_matrix(&copy)?.payload, b"hi");
/// # Ok::<(), idh_smc::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matrix {
    pub(crate) version: Version,
    pub(crate) modules: Vec<bool>,
}

impl Matrix {
    /// Builds a matrix from row-major modules.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] if `size` isn't the side of a version or
    /// `modules` doesn't hold `size × size` entries.
    pub fn from_modules(size: usize, modules: Vec<bool>) -> Result<Self> {
        let version =
            Version::from_size(size).ok_or(Error::InvalidInput("size is not a version size"))?;
        if modules.len() != size * size {
            return Err(Error::InvalidInput("module count doesn't match the size"));
        }
        Ok(Self { version, modules })
    }

    /// Modules on a side.
    #[must_use]
    pub fn size(&self) -> usize {
        self.version.size()
    }

    /// The version of this matrix.
    #[must_use]
    pub fn version(&self) -> Version {
        self.version
    }

    /// Whether the module at column `x`, row `y` is dark.
    ///
    /// # Panics
    ///
    /// Panics if `x` or `y` is not below [`Matrix::size`].
    #[must_use]
    pub fn get(&self, x: usize, y: usize) -> bool {
        let s = self.size();
        assert!(
            x < s && y < s,
            "module ({x}, {y}) outside a {s} x {s} matrix"
        );
        self.modules[y * s + x]
    }

    /// The modules, row-major.
    #[must_use]
    pub fn modules(&self) -> &[bool] {
        &self.modules
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(Version::new(1).unwrap().size(), 21);
        assert_eq!(Version::new(80).unwrap().size(), 337);
        assert!(Version::new(0).is_err());
        assert!(Version::new(81).is_err());
    }

    #[test]
    fn version_from_size_round_trips() {
        for v in 1..=80u8 {
            let ver = Version::new(v).unwrap();
            assert_eq!(Version::from_size(ver.size()), Some(ver));
        }
        assert_eq!(Version::from_size(22), None);
        assert_eq!(Version::from_size(341), None);
    }

    #[test]
    fn from_modules_validates() {
        assert!(Matrix::from_modules(21, vec![false; 441]).is_ok());
        assert!(Matrix::from_modules(22, vec![false; 484]).is_err());
        assert!(Matrix::from_modules(21, vec![false; 440]).is_err());
    }
}
