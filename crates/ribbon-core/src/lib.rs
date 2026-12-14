//! Core cryptography, compression, framing, and steganography engine for Flower Ribbon.
//!
//! This crate intentionally maintains zero UI dependencies so it can be embedded in
//! CLI tools, desktop GUIs, and automated test harnesses uniformly.

pub mod carrier;
pub mod codec;
pub mod crypto;
pub mod error;
pub mod format;
pub mod pipeline;

/// Binary manifest schema version (`1` for v1.0).
pub const FORMAT_VERSION: u16 = 1;

#[cfg(test)]
mod tests {
    use super::FORMAT_VERSION;

    #[test]
    fn core_exports_format_version() {
        assert_eq!(FORMAT_VERSION, 1);
    }
}
