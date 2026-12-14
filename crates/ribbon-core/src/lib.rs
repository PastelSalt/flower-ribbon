//! Core cryptography, compression, framing, and steganography engine for Flower Ribbon.
//!
//! This crate intentionally maintains zero UI dependencies so it can be embedded in
//! CLI tools, desktop GUIs, and automated test harnesses uniformly.

/// Binary manifest schema version (`1` for v1.0).
pub const FORMAT_VERSION: u16 = 1;

/// Compile-time and link-time smoke check confirming all pinned core dependencies resolve.
///
/// Replaced by the Phase 1–2 module tree (`crypto`, `codec`, `format`, `carrier`).
#[doc(hidden)]
pub fn phase0_verify_linked_crates() -> usize {
    #[cfg(windows)]
    let _win_mem_fn: unsafe extern "system" fn(*const core::ffi::c_void, usize) -> i32 =
        windows_sys::Win32::System::Memory::VirtualLock;

    let _argon2_sz = core::mem::size_of::<argon2::Argon2<'static>>();
    let _blake3_sz = core::mem::size_of::<blake3::Hasher>();
    let _aead_sz = core::mem::size_of::<chacha20poly1305::XChaCha20Poly1305>();
    let _stream_sz = core::mem::size_of::<chacha20::ChaCha20>();
    let _rng_fn: fn(&mut [u8]) -> Result<(), getrandom::Error> = getrandom::fill;
    let _zero_sz = core::mem::size_of::<zeroize::Zeroizing<[u8; 32]>>();
    let _sec_sz = core::mem::size_of::<secrecy::SecretBox<[u8; 32]>>();
    let _zstd_sz = core::mem::size_of::<zstd::stream::read::Decoder<'static, &'static [u8]>>();
    let _tmp_sz = core::mem::size_of::<tempfile::NamedTempFile>();
    let _png_sz = core::mem::size_of::<png::Info<'static>>();
    let _oxi_sz = core::mem::size_of::<oxipng::Options>();

    _argon2_sz
        + _blake3_sz
        + _aead_sz
        + _stream_sz
        + _zero_sz
        + _sec_sz
        + _zstd_sz
        + _tmp_sz
        + _png_sz
        + _oxi_sz
}

#[cfg(test)]
mod tests {
    use super::{FORMAT_VERSION, phase0_verify_linked_crates};
    use zeroize::Zeroizing;

    #[test]
    fn phase0_smoke_core_dependencies() {
        assert_eq!(FORMAT_VERSION, 1);
        assert!(phase0_verify_linked_crates() > 0);

        let digest = blake3::hash(b"flower-ribbon-phase-0");
        assert_eq!(digest.as_bytes().len(), 32);

        let secret = Zeroizing::new([0x42u8; 32]);
        assert_eq!(secret[0], 0x42);
    }
}
