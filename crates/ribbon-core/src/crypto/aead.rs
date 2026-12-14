//! Modular AEAD cipher suite abstraction and XChaCha20-Poly1305 implementation.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use crate::crypto::kdf::derive_payload_outer_key;
use crate::crypto::mem::LockedKey;
use crate::error::{Result, RibbonError};

/// Standard Poly1305 / AEAD authentication tag length in bytes.
pub const AEAD_TAG_LEN: usize = 16;
/// XChaCha20-Poly1305 nonce length in bytes.
pub const XCHACHA20_NONCE_LEN: usize = 24;
/// Fixed encrypted manifest size in bytes (`256`B plaintext + `16`B tag).
pub const MANIFEST_CIPHERTEXT_LEN: usize = 272;
/// Fixed plaintext manifest size in bytes.
pub const MANIFEST_PLAINTEXT_LEN: usize = 256;

/// Supported AEAD cipher suite identifiers stored inside the encrypted Manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CipherSuiteId {
    /// Standard v1.0 single-pass audited XChaCha20-Poly1305.
    XChaCha20Poly1305 = 0x01,
    /// Phase 6 opt-in cascade: Inner XChaCha20-Poly1305 -> Outer AEGIS-256.
    CascadeXChaChaThenAegis = 0x02,
    /// Phase 6 opt-in cascade: Inner AEGIS-256 -> Outer XChaCha20-Poly1305.
    CascadeAegisThenXChaCha = 0x03,
}

impl TryFrom<u8> for CipherSuiteId {
    type Error = RibbonError;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x01 => Ok(Self::XChaCha20Poly1305),
            0x02 => Ok(Self::CascadeXChaChaThenAegis),
            0x03 => Ok(Self::CascadeAegisThenXChaCha),
            _ => Err(RibbonError::AuthenticationFailed),
        }
    }
}

/// Abstraction over payload encryption/decryption suites.
pub trait CipherSuite {
    /// Identifier encoded in the binary manifest.
    fn id(&self) -> CipherSuiteId;

    /// Total authentication tag overhead in bytes added to plaintext length.
    fn tag_overhead(&self) -> usize;

    /// Encrypts `plaintext` using `master_key`, `nonce_outer`, `nonce_inner`, and `aad`.
    fn encrypt(
        &self,
        master_key: &LockedKey<32>,
        nonce_outer: &[u8; 32],
        nonce_inner: &[u8; 32],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>>;

    /// Decrypts and authenticates `ciphertext`, failing uniformly on tamper or mismatch.
    fn decrypt(
        &self,
        master_key: &LockedKey<32>,
        nonce_outer: &[u8; 32],
        nonce_inner: &[u8; 32],
        ciphertext: &[u8],
        aad: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>>;
}

/// Default v1.0 standard suite: XChaCha20-Poly1305.
#[derive(Debug, Default, Clone, Copy)]
pub struct XChaCha20Suite;

impl CipherSuite for XChaCha20Suite {
    fn id(&self) -> CipherSuiteId {
        CipherSuiteId::XChaCha20Poly1305
    }

    fn tag_overhead(&self) -> usize {
        AEAD_TAG_LEN
    }

    fn encrypt(
        &self,
        master_key: &LockedKey<32>,
        nonce_outer: &[u8; 32],
        nonce_inner: &[u8; 32],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>> {
        if nonce_outer[XCHACHA20_NONCE_LEN..] != [0u8; 8] || *nonce_inner != [0u8; 32] {
            return Err(RibbonError::InvalidInput(
                "single-AEAD mode requires zeroed unused nonce bytes".into(),
            ));
        }
        let k_outer = derive_payload_outer_key(master_key);
        let cipher = XChaCha20Poly1305::new(k_outer.as_bytes().into());
        let nonce = XNonce::try_from(&nonce_outer[..XCHACHA20_NONCE_LEN])
            .map_err(|_| RibbonError::Crypto("invalid XChaCha20 nonce length".into()))?;
        cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| RibbonError::Crypto("payload encryption failed".into()))
    }

    fn decrypt(
        &self,
        master_key: &LockedKey<32>,
        nonce_outer: &[u8; 32],
        nonce_inner: &[u8; 32],
        ciphertext: &[u8],
        aad: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>> {
        if nonce_outer[XCHACHA20_NONCE_LEN..] != [0u8; 8] || *nonce_inner != [0u8; 32] {
            return Err(RibbonError::AuthenticationFailed);
        }
        let k_outer = derive_payload_outer_key(master_key);
        let cipher = XChaCha20Poly1305::new(k_outer.as_bytes().into());
        let nonce = XNonce::try_from(&nonce_outer[..XCHACHA20_NONCE_LEN])
            .map_err(|_| RibbonError::AuthenticationFailed)?;
        let pt = cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| RibbonError::AuthenticationFailed)?;
        Ok(Zeroizing::new(pt))
    }
}

/// Resolves a `CipherSuiteId` to an implementation supported in this build.
pub fn suite_for_id(id: CipherSuiteId) -> Result<Box<dyn CipherSuite>> {
    match id {
        CipherSuiteId::XChaCha20Poly1305 => Ok(Box::new(XChaCha20Suite)),
        CipherSuiteId::CascadeXChaChaThenAegis | CipherSuiteId::CascadeAegisThenXChaCha => {
            Err(RibbonError::AuthenticationFailed)
        }
    }
}

/// Encrypts the 256-byte plaintext manifest into a fixed 272-byte ciphertext + tag buffer.
pub fn encrypt_manifest(
    k_manifest: &LockedKey<32>,
    nonce: &[u8; XCHACHA20_NONCE_LEN],
    plaintext: &[u8; MANIFEST_PLAINTEXT_LEN],
    aad: &[u8],
) -> Result<[u8; MANIFEST_CIPHERTEXT_LEN]> {
    let cipher = XChaCha20Poly1305::new(k_manifest.as_bytes().into());
    let sealed = cipher
        .encrypt(
            nonce.into(),
            Payload {
                msg: plaintext.as_slice(),
                aad,
            },
        )
        .map_err(|_| RibbonError::Crypto("manifest encryption failed".into()))?;
    let arr: [u8; MANIFEST_CIPHERTEXT_LEN] = sealed
        .try_into()
        .map_err(|_| RibbonError::Crypto("unexpected manifest ciphertext length".into()))?;
    Ok(arr)
}

/// Decrypts and authenticates a 272-byte encrypted manifest into a zeroizing 256-byte buffer.
pub fn decrypt_manifest(
    k_manifest: &LockedKey<32>,
    nonce: &[u8; XCHACHA20_NONCE_LEN],
    ciphertext: &[u8; MANIFEST_CIPHERTEXT_LEN],
    aad: &[u8],
) -> Result<Zeroizing<[u8; MANIFEST_PLAINTEXT_LEN]>> {
    let cipher = XChaCha20Poly1305::new(k_manifest.as_bytes().into());
    let pt = cipher
        .decrypt(
            nonce.into(),
            Payload {
                msg: ciphertext.as_slice(),
                aad,
            },
        )
        .map_err(|_| RibbonError::AuthenticationFailed)?;
    let arr: [u8; MANIFEST_PLAINTEXT_LEN] = pt
        .try_into()
        .map_err(|_| RibbonError::AuthenticationFailed)?;
    Ok(Zeroizing::new(arr))
}

#[cfg(test)]
mod tests {
    use super::{
        CipherSuite, CipherSuiteId, MANIFEST_CIPHERTEXT_LEN, MANIFEST_PLAINTEXT_LEN,
        XChaCha20Suite, decrypt_manifest, encrypt_manifest, suite_for_id,
    };
    use crate::crypto::mem::LockedKey;
    use crate::error::RibbonError;

    #[test]
    fn manifest_aead_roundtrip_and_tamper_rejection() {
        let key = LockedKey::from_bytes([0x33u8; 32]);
        let nonce = [0x44u8; 24];
        let pt = [0x77u8; MANIFEST_PLAINTEXT_LEN];
        let aad = [0x01u8; 17];

        let mut ct = encrypt_manifest(&key, &nonce, &pt, &aad).unwrap();
        assert_eq!(ct.len(), MANIFEST_CIPHERTEXT_LEN);
        let dec = decrypt_manifest(&key, &nonce, &ct, &aad).unwrap();
        assert_eq!(&*dec, &pt);

        // Wrong AAD fails uniformly
        let mut bad_aad = aad;
        bad_aad[16] = 0x02;
        assert!(matches!(
            decrypt_manifest(&key, &nonce, &ct, &bad_aad),
            Err(RibbonError::AuthenticationFailed)
        ));

        // Wrong key fails uniformly
        let wrong_key = LockedKey::from_bytes([0x34u8; 32]);
        assert!(matches!(
            decrypt_manifest(&wrong_key, &nonce, &ct, &aad),
            Err(RibbonError::AuthenticationFailed)
        ));

        // Single-bit flip fails uniformly
        ct[100] ^= 0x01;
        assert!(matches!(
            decrypt_manifest(&key, &nonce, &ct, &aad),
            Err(RibbonError::AuthenticationFailed)
        ));
    }

    #[test]
    fn payload_suite_roundtrip_and_nonce_padding_check() {
        let master = LockedKey::from_bytes([0x88u8; 32]);
        let mut nonce_outer = [0u8; 32];
        nonce_outer[..24].fill(0xAB);
        let nonce_inner = [0u8; 32];
        let aad = b"manifest-tag-and-ver";

        let suite = suite_for_id(CipherSuiteId::XChaCha20Poly1305).unwrap();
        let ct = suite
            .encrypt(&master, &nonce_outer, &nonce_inner, b"secret payload", aad)
            .unwrap();
        let pt = suite
            .decrypt(&master, &nonce_outer, &nonce_inner, &ct, aad)
            .unwrap();
        assert_eq!(&*pt, b"secret payload");

        // Non-zero trailing byte in outer nonce fails authentication on decrypt
        let mut bad_outer = nonce_outer;
        bad_outer[31] = 1;
        assert!(matches!(
            XChaCha20Suite.decrypt(&master, &bad_outer, &nonce_inner, &ct, aad),
            Err(RibbonError::AuthenticationFailed)
        ));
    }
}
