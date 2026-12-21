//! Typed CLI failures with stable process exit codes (documented in the README).

use std::fmt;
use std::process::ExitCode;

use ribbon_core::error::RibbonError;
use ribbon_core::format::EmbeddingMode;

/// Version of the JSON output schema printed by `--json`. Bumped on any breaking change.
pub const JSON_SCHEMA_VERSION: u32 = 1;

/// Stable process exit codes. `0` is success; clap itself exits `2` for usage errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// Unclassified failure.
    General = 1,
    /// Invalid arguments, missing or empty passphrase, or other caller mistakes.
    Usage = 2,
    /// Wrong passphrase, no hidden data, or corrupted/tampered stego data (deliberately one code).
    Authentication = 3,
    /// The cover or stego file is not a supported PNG or Baseline JPEG.
    UnsupportedCarrier = 4,
    /// The payload does not fit in the cover.
    Capacity = 5,
    /// Reading or writing a file failed.
    Io = 6,
    /// An output file already exists (or is the cover) and `--force` was not given.
    Refused = 7,
}

/// A CLI failure: message for stderr plus the exit code to return.
#[derive(Debug)]
pub struct CliError {
    pub exit: Exit,
    pub msg: String,
}

impl CliError {
    pub fn new(exit: Exit, msg: impl Into<String>) -> Self {
        Self { exit, msg: msg.into() }
    }

    pub fn code(&self) -> ExitCode {
        ExitCode::from(self.exit as u8)
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl From<RibbonError> for CliError {
    fn from(err: RibbonError) -> Self {
        let exit = match &err {
            RibbonError::AuthenticationFailed
            | RibbonError::DecompressionLimitExceeded { .. }
            | RibbonError::DecompressionSizeMismatch { .. }
            | RibbonError::Codec(_) => Exit::Authentication,
            RibbonError::UnsupportedCarrier(_) => Exit::UnsupportedCarrier,
            RibbonError::InsufficientCapacity { .. } => Exit::Capacity,
            RibbonError::Io(_) => Exit::Io,
            RibbonError::OutputExists(_) => Exit::Refused,
            RibbonError::InvalidInput(_) => Exit::Usage,
            RibbonError::Crypto(_) => Exit::General,
        };
        Self::new(exit, err.to_string())
    }
}

impl From<std::io::Error> for CliError {
    fn from(err: std::io::Error) -> Self {
        Self::new(Exit::Io, format!("I/O error: {err}"))
    }
}

impl From<serde_json::Error> for CliError {
    fn from(err: serde_json::Error) -> Self {
        Self::new(Exit::General, format!("failed to encode JSON: {err}"))
    }
}

/// Plain messages come from argument and password validation (usage), except file-access
/// failures, which are worded `failed to read/write ...`.
impl From<String> for CliError {
    fn from(msg: String) -> Self {
        let exit = if msg.starts_with("failed to read") || msg.starts_with("failed to write") {
            Exit::Io
        } else {
            Exit::Usage
        };
        Self::new(exit, msg)
    }
}

impl From<&str> for CliError {
    fn from(msg: &str) -> Self {
        Self::from(msg.to_owned())
    }
}

/// Stable machine-readable name of an embedding mode (never `Debug` output).
pub const fn mode_name(mode: EmbeddingMode) -> &'static str {
    match mode {
        EmbeddingMode::PngV1Lsb => "png-v1",
        EmbeddingMode::PngV2HillStc7 => "png-v2",
        EmbeddingMode::PngV3HillStc10 => "png-v3",
        EmbeddingMode::PngV4TernaryStc => "png-v4",
        EmbeddingMode::JpegUerdStc7 => "jpeg-uerd",
        EmbeddingMode::AppendedTail => "appended-tail",
    }
}
