//! Core cryptography, compression, framing, and steganography engine for Flower Ribbon.
//!
//! This crate intentionally maintains zero UI dependencies so it can be embedded in
//! CLI tools, desktop GUIs, and automated test harnesses uniformly.

pub mod codec;
pub mod crypto;
pub mod error;
pub mod format;

/// Binary manifest schema version (`1` for v1.0).
pub const FORMAT_VERSION: u16 = 1;

/// Compile-time link check for carrier/I/O crates scheduled for Phase 2 (`carrier/png`).
#[doc(hidden)]
pub fn phase2_reserved_deps_check() -> usize {
    core::mem::size_of::<tempfile::NamedTempFile>()
        + core::mem::size_of::<png::Info<'static>>()
        + core::mem::size_of::<oxipng::Options>()
}

#[cfg(test)]
mod tests {
    use super::{FORMAT_VERSION, phase2_reserved_deps_check};

    #[test]
    fn phase1_core_exports_format_version() {
        assert_eq!(FORMAT_VERSION, 1);
        assert!(phase2_reserved_deps_check() > 0);
    }
}
