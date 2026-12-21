//! Typed, non-leaking error hierarchy for `ribbon-core`.

use core::fmt;

/// Unified error type returned by `ribbon-core` operations.
#[derive(Debug)]
pub enum RibbonError {
    /// Password, AEAD tag, format version, or manifest padding validation failed.
    ///
    /// Intentionally uniform so observers cannot distinguish wrong passwords from
    /// ciphertext tampering or padding errors.
    AuthenticationFailed,
    /// Carrier image format or encoding variant is unsupported.
    UnsupportedCarrier(String),
    /// Carrier lacks enough eligible capacity for the requested payload and overhead.
    InsufficientCapacity {
        /// Total bits required (bootstrap + encrypted manifest + encrypted payload).
        required_bits: u64,
        /// Total eligible bits available in the carrier.
        available_bits: u64,
    },
    /// Declared uncompressed size or streamed output exceeds allowed limits.
    DecompressionLimitExceeded {
        /// Declared or observed decompressed byte count.
        declared: u64,
        /// Configured hard maximum byte count.
        max: u64,
    },
    /// Decompressed byte length does not match the authenticated manifest length.
    DecompressionSizeMismatch {
        /// Expected byte length from the authenticated manifest.
        expected: u64,
        /// Actual byte length produced by decoding.
        actual: u64,
    },
    /// Compression or decompression stream failure.
    Codec(String),
    /// Internal cryptographic primitive failure (e.g., CSPRNG or KDF failure).
    Crypto(String),
    /// Caller-supplied parameter or configuration is invalid.
    InvalidInput(String),
    /// An output file already exists and overwriting was not requested, or the output path is
    /// the cover image itself.
    OutputExists(String),
    /// Underlying I/O error.
    Io(std::io::Error),
}

/// Convenience result alias for `ribbon-core`.
pub type Result<T> = std::result::Result<T, RibbonError>;

impl fmt::Display for RibbonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AuthenticationFailed => {
                f.write_str("authentication failed: invalid password or corrupted stego data")
            }
            Self::UnsupportedCarrier(msg) => write!(f, "unsupported carrier: {msg}"),
            Self::InsufficientCapacity {
                required_bits,
                available_bits,
            } => write!(
                f,
                "insufficient carrier capacity: need {required_bits} bits, have {available_bits} bits"
            ),
            Self::DecompressionLimitExceeded { declared, max } => write!(
                f,
                "decompression limit exceeded: {declared} bytes exceeds limit of {max} bytes"
            ),
            Self::DecompressionSizeMismatch { expected, actual } => write!(
                f,
                "decompression size mismatch: expected {expected} bytes, got {actual} bytes"
            ),
            Self::Codec(msg) => write!(f, "codec error: {msg}"),
            Self::Crypto(msg) => write!(f, "cryptographic error: {msg}"),
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::OutputExists(msg) => write!(f, "refusing to overwrite: {msg}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for RibbonError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for RibbonError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}
