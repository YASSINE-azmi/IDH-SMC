//! The crate's error type.

use core::fmt;

/// Everything that can go wrong when encoding or decoding a matrix code.
///
/// When a payload can't be recovered and verified (Reed–Solomon decoding plus a
/// CRC-32 check), decoders return an `Error` rather than unverified data.
///
/// # Example
///
/// ```
/// use idh_smc::{Encoder, EccLevel, Error, Version};
///
/// let too_big = Encoder::new().ecc(EccLevel::High).version(Version::new(1)?).encode_bytes(&[0; 50]);
/// assert!(matches!(too_big, Err(Error::PayloadTooLarge { .. })));
/// # Ok::<(), Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The payload doesn't fit in the largest allowed version at the chosen
    /// error-correction level.
    PayloadTooLarge {
        /// Bytes the payload needs, including the header.
        needed: usize,
        /// Bytes the largest allowed version can hold.
        available: usize,
    },
    /// No matrix code was found where one was expected.
    NotFound,
    /// The code is damaged beyond what its error correction can repair.
    TooDamaged {
        /// The decoder's estimate of corrupted symbols (errors plus erasures).
        errors: usize,
        /// Parity symbols in the codeword: correction needs 2·errors + erasures ≤ parity.
        capacity: usize,
    },
    /// The payload's CRC-32 doesn't match after decoding.
    ChecksumMismatch,
    /// A version number outside `1..=80`.
    UnsupportedVersion(u8),
    /// An argument was invalid, for example a pixel buffer of the wrong length.
    InvalidInput(&'static str),
    /// The data is malformed, for example an unknown header field.
    Corrupt(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PayloadTooLarge { needed, available } => {
                write!(
                    f,
                    "payload needs {needed} bytes but at most {available} fit"
                )
            }
            Self::NotFound => f.write_str("no matrix code found"),
            Self::TooDamaged { errors, capacity } => write!(
                f,
                "code too damaged: {errors} symbol errors, correction capacity {capacity}"
            ),
            Self::ChecksumMismatch => f.write_str("payload checksum mismatch"),
            Self::UnsupportedVersion(v) => {
                write!(f, "unsupported version {v} (expected 1 to 80)")
            }
            Self::InvalidInput(what) => write!(f, "invalid input: {what}"),
            Self::Corrupt(what) => write!(f, "corrupt data: {what}"),
        }
    }
}

impl std::error::Error for Error {}

/// Shorthand for results whose error type is [`Error`].
pub type Result<T> = core::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn display_is_human_readable() {
        assert_eq!(
            Error::PayloadTooLarge {
                needed: 20,
                available: 10
            }
            .to_string(),
            "payload needs 20 bytes but at most 10 fit"
        );
        assert_eq!(
            Error::UnsupportedVersion(81).to_string(),
            "unsupported version 81 (expected 1 to 80)"
        );
    }

    #[test]
    fn is_a_std_error() {
        fn takes(_: &dyn std::error::Error) {}
        takes(&Error::NotFound);
    }
}
