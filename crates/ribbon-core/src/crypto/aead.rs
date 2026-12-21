//! Modular AEAD cipher suite abstraction and XChaCha20-Poly1305 implementation.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

#[cfg(feature = "experimental-cascade")]
use crate::crypto::kdf::derive_payload_inner_key;
use crate::crypto::kdf::{derive_payload_outer_key, random_array};
use crate::crypto::mem::LockedKey;
use crate::error::{Result, RibbonError};

/// Standard Poly1305 / AEAD authentication tag length in bytes.
pub const AEAD_TAG_LEN: usize = 16;
/// Cascade two-pass AEAD authentication tag overhead in bytes (`16`B inner + `16`B outer).
pub const CASCADE_TAG_OVERHEAD: usize = AEAD_TAG_LEN * 2;
/// XChaCha20-Poly1305 nonce length in bytes.
pub const XCHACHA20_NONCE_LEN: usize = 24;
/// Fixed encrypted manifest size in bytes (`256`B plaintext + `16`B tag).
pub const MANIFEST_CIPHERTEXT_LEN: usize = 272;
/// Fixed plaintext manifest size in bytes.
pub const MANIFEST_PLAINTEXT_LEN: usize = 256;

/// Returns `true` when this binary was compiled with `--features experimental-cascade`.
#[must_use]
pub const fn is_cascade_supported() -> bool {
    cfg!(feature = "experimental-cascade")
}

/// Validates suite-specific zero-padding on the two 32-byte manifest nonce slots.
#[must_use]
pub fn has_valid_nonce_padding(
    suite: CipherSuiteId,
    nonce_outer: &[u8; 32],
    nonce_inner: &[u8; 32],
) -> bool {
    match suite {
        CipherSuiteId::XChaCha20Poly1305 => {
            nonce_outer[XCHACHA20_NONCE_LEN..] == [0u8; 8] && *nonce_inner == [0u8; 32]
        }
        CipherSuiteId::CascadeXChaChaThenAegis => nonce_inner[XCHACHA20_NONCE_LEN..] == [0u8; 8],
        CipherSuiteId::CascadeAegisThenXChaCha => nonce_outer[XCHACHA20_NONCE_LEN..] == [0u8; 8],
    }
}

/// Generates fresh CSPRNG `(nonce_outer, nonce_inner)` slots respecting suite padding rules.
pub fn generate_payload_nonces(suite: CipherSuiteId) -> Result<([u8; 32], [u8; 32])> {
    match suite {
        CipherSuiteId::XChaCha20Poly1305 => {
            let outer_24: [u8; XCHACHA20_NONCE_LEN] = random_array()?;
            let mut nonce_outer = [0u8; 32];
            nonce_outer[..XCHACHA20_NONCE_LEN].copy_from_slice(&outer_24);
            Ok((nonce_outer, [0u8; 32]))
        }
        CipherSuiteId::CascadeXChaChaThenAegis => {
            let nonce_outer: [u8; 32] = random_array()?;
            let inner_24: [u8; XCHACHA20_NONCE_LEN] = random_array()?;
            let mut nonce_inner = [0u8; 32];
            nonce_inner[..XCHACHA20_NONCE_LEN].copy_from_slice(&inner_24);
            Ok((nonce_outer, nonce_inner))
        }
        CipherSuiteId::CascadeAegisThenXChaCha => {
            let outer_24: [u8; XCHACHA20_NONCE_LEN] = random_array()?;
            let mut nonce_outer = [0u8; 32];
            nonce_outer[..XCHACHA20_NONCE_LEN].copy_from_slice(&outer_24);
            let nonce_inner: [u8; 32] = random_array()?;
            Ok((nonce_outer, nonce_inner))
        }
    }
}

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

/// Phase 6 opt-in cascade suite (`0x02`): Inner XChaCha20-Poly1305 -> Outer AEGIS-256.
#[cfg(feature = "experimental-cascade")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CascadeXChaChaThenAegisSuite;

#[cfg(feature = "experimental-cascade")]
impl CipherSuite for CascadeXChaChaThenAegisSuite {
    fn id(&self) -> CipherSuiteId {
        CipherSuiteId::CascadeXChaChaThenAegis
    }

    fn tag_overhead(&self) -> usize {
        CASCADE_TAG_OVERHEAD
    }

    fn encrypt(
        &self,
        master_key: &LockedKey<32>,
        nonce_outer: &[u8; 32],
        nonce_inner: &[u8; 32],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>> {
        if !has_valid_nonce_padding(self.id(), nonce_outer, nonce_inner) {
            return Err(RibbonError::InvalidInput(
                "cascade 0x02 requires zeroed trailing bytes on inner XChaCha20 nonce".into(),
            ));
        }

        let k_inner = derive_payload_inner_key(master_key);
        let xchacha = XChaCha20Poly1305::new(k_inner.as_bytes().into());
        let xnonce = XNonce::try_from(&nonce_inner[..XCHACHA20_NONCE_LEN])
            .map_err(|_| RibbonError::Crypto("invalid inner XChaCha20 nonce".into()))?;
        let inner_ct = Zeroizing::new(
            xchacha
                .encrypt(
                    &xnonce,
                    Payload {
                        msg: plaintext,
                        aad,
                    },
                )
                .map_err(|_| RibbonError::Crypto("inner cascade encryption failed".into()))?,
        );

        let k_outer = derive_payload_outer_key(master_key);
        let aegis = aegis::aegis256::Aegis256::<AEAD_TAG_LEN>::new(k_outer.as_bytes(), nonce_outer);
        let (mut outer_ct, tag) = aegis.encrypt(&inner_ct, aad);
        outer_ct.extend_from_slice(&tag);
        Ok(outer_ct)
    }

    fn decrypt(
        &self,
        master_key: &LockedKey<32>,
        nonce_outer: &[u8; 32],
        nonce_inner: &[u8; 32],
        ciphertext: &[u8],
        aad: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>> {
        if !has_valid_nonce_padding(self.id(), nonce_outer, nonce_inner)
            || ciphertext.len() < CASCADE_TAG_OVERHEAD
        {
            return Err(RibbonError::AuthenticationFailed);
        }

        let split_at = ciphertext.len() - AEAD_TAG_LEN;
        let (outer_body, outer_tag_slice) = ciphertext.split_at(split_at);
        let outer_tag: [u8; AEAD_TAG_LEN] = outer_tag_slice
            .try_into()
            .map_err(|_| RibbonError::AuthenticationFailed)?;

        let k_outer = derive_payload_outer_key(master_key);
        let aegis = aegis::aegis256::Aegis256::<AEAD_TAG_LEN>::new(k_outer.as_bytes(), nonce_outer);
        let inner_ct = Zeroizing::new(
            aegis
                .decrypt(outer_body, &outer_tag, aad)
                .map_err(|_| RibbonError::AuthenticationFailed)?,
        );

        let k_inner = derive_payload_inner_key(master_key);
        let xchacha = XChaCha20Poly1305::new(k_inner.as_bytes().into());
        let xnonce = XNonce::try_from(&nonce_inner[..XCHACHA20_NONCE_LEN])
            .map_err(|_| RibbonError::AuthenticationFailed)?;
        let pt = xchacha
            .decrypt(
                &xnonce,
                Payload {
                    msg: &inner_ct,
                    aad,
                },
            )
            .map_err(|_| RibbonError::AuthenticationFailed)?;
        Ok(Zeroizing::new(pt))
    }
}

/// Phase 6 opt-in cascade suite (`0x03`): Inner AEGIS-256 -> Outer XChaCha20-Poly1305.
#[cfg(feature = "experimental-cascade")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CascadeAegisThenXChaChaSuite;

#[cfg(feature = "experimental-cascade")]
impl CipherSuite for CascadeAegisThenXChaChaSuite {
    fn id(&self) -> CipherSuiteId {
        CipherSuiteId::CascadeAegisThenXChaCha
    }

    fn tag_overhead(&self) -> usize {
        CASCADE_TAG_OVERHEAD
    }

    fn encrypt(
        &self,
        master_key: &LockedKey<32>,
        nonce_outer: &[u8; 32],
        nonce_inner: &[u8; 32],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>> {
        if !has_valid_nonce_padding(self.id(), nonce_outer, nonce_inner) {
            return Err(RibbonError::InvalidInput(
                "cascade 0x03 requires zeroed trailing bytes on outer XChaCha20 nonce".into(),
            ));
        }

        let k_inner = derive_payload_inner_key(master_key);
        let aegis = aegis::aegis256::Aegis256::<AEAD_TAG_LEN>::new(k_inner.as_bytes(), nonce_inner);
        let (mut inner_ct, inner_tag) = aegis.encrypt(plaintext, aad);
        inner_ct.extend_from_slice(&inner_tag);
        let inner_ct = Zeroizing::new(inner_ct);

        let k_outer = derive_payload_outer_key(master_key);
        let xchacha = XChaCha20Poly1305::new(k_outer.as_bytes().into());
        let xnonce = XNonce::try_from(&nonce_outer[..XCHACHA20_NONCE_LEN])
            .map_err(|_| RibbonError::Crypto("invalid outer XChaCha20 nonce".into()))?;
        xchacha
            .encrypt(
                &xnonce,
                Payload {
                    msg: &inner_ct,
                    aad,
                },
            )
            .map_err(|_| RibbonError::Crypto("outer cascade encryption failed".into()))
    }

    fn decrypt(
        &self,
        master_key: &LockedKey<32>,
        nonce_outer: &[u8; 32],
        nonce_inner: &[u8; 32],
        ciphertext: &[u8],
        aad: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>> {
        if !has_valid_nonce_padding(self.id(), nonce_outer, nonce_inner)
            || ciphertext.len() < CASCADE_TAG_OVERHEAD
        {
            return Err(RibbonError::AuthenticationFailed);
        }

        let k_outer = derive_payload_outer_key(master_key);
        let xchacha = XChaCha20Poly1305::new(k_outer.as_bytes().into());
        let xnonce = XNonce::try_from(&nonce_outer[..XCHACHA20_NONCE_LEN])
            .map_err(|_| RibbonError::AuthenticationFailed)?;
        let inner_ct = Zeroizing::new(
            xchacha
                .decrypt(
                    &xnonce,
                    Payload {
                        msg: ciphertext,
                        aad,
                    },
                )
                .map_err(|_| RibbonError::AuthenticationFailed)?,
        );

        if inner_ct.len() < AEAD_TAG_LEN {
            return Err(RibbonError::AuthenticationFailed);
        }
        let split_at = inner_ct.len() - AEAD_TAG_LEN;
        let (inner_body, inner_tag_slice) = inner_ct.split_at(split_at);
        let inner_tag: [u8; AEAD_TAG_LEN] = inner_tag_slice
            .try_into()
            .map_err(|_| RibbonError::AuthenticationFailed)?;

        let k_inner = derive_payload_inner_key(master_key);
        let aegis = aegis::aegis256::Aegis256::<AEAD_TAG_LEN>::new(k_inner.as_bytes(), nonce_inner);
        let pt = aegis
            .decrypt(inner_body, &inner_tag, aad)
            .map_err(|_| RibbonError::AuthenticationFailed)?;
        Ok(Zeroizing::new(pt))
    }
}

/// Randomly selects one of the two orthogonal two-pass cascade suites via OS CSPRNG.
#[cfg(feature = "experimental-cascade")]
pub fn select_random_cascade_suite() -> Result<CipherSuiteId> {
    let pick: [u8; 1] = random_array()?;
    if (pick[0] & 1) == 0 {
        Ok(CipherSuiteId::CascadeXChaChaThenAegis)
    } else {
        Ok(CipherSuiteId::CascadeAegisThenXChaCha)
    }
}

/// Resolves a `CipherSuiteId` to an implementation supported in this build.
pub fn suite_for_id(id: CipherSuiteId) -> Result<Box<dyn CipherSuite>> {
    match id {
        CipherSuiteId::XChaCha20Poly1305 => Ok(Box::new(XChaCha20Suite)),
        #[cfg(feature = "experimental-cascade")]
        CipherSuiteId::CascadeXChaChaThenAegis => Ok(Box::new(CascadeXChaChaThenAegisSuite)),
        #[cfg(feature = "experimental-cascade")]
        CipherSuiteId::CascadeAegisThenXChaCha => Ok(Box::new(CascadeAegisThenXChaChaSuite)),
        #[cfg(not(feature = "experimental-cascade"))]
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
    // `pt` holds the plaintext manifest including the payload master key: wipe it on every path
    // (a plain `Vec` -> array conversion would free it unwiped).
    let pt = Zeroizing::new(pt);
    if pt.len() != MANIFEST_PLAINTEXT_LEN {
        return Err(RibbonError::AuthenticationFailed);
    }
    let mut arr = Zeroizing::new([0u8; MANIFEST_PLAINTEXT_LEN]);
    arr.copy_from_slice(&pt);
    Ok(arr)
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

    #[cfg(feature = "experimental-cascade")]
    #[test]
    fn cascade_aegis_and_xchacha_suites_roundtrip_and_reject_tamper() {
        use super::{CASCADE_TAG_OVERHEAD, generate_payload_nonces, select_random_cascade_suite};

        let master = LockedKey::from_bytes([0x5Au8; 32]);
        let aad = b"cascade-aad-v1";
        let msg = b"AEGIS-256 + XChaCha20-Poly1305 cascade payload";

        for suite_id in [
            CipherSuiteId::CascadeXChaChaThenAegis,
            CipherSuiteId::CascadeAegisThenXChaCha,
        ] {
            let (nonce_outer, nonce_inner) = generate_payload_nonces(suite_id).unwrap();
            let suite = suite_for_id(suite_id).unwrap();
            assert_eq!(suite.tag_overhead(), CASCADE_TAG_OVERHEAD);

            let mut ct = suite
                .encrypt(&master, &nonce_outer, &nonce_inner, msg, aad)
                .unwrap();
            assert_eq!(ct.len(), msg.len() + CASCADE_TAG_OVERHEAD);

            let pt = suite
                .decrypt(&master, &nonce_outer, &nonce_inner, &ct, aad)
                .unwrap();
            assert_eq!(&*pt, msg);

            // Wrong AAD fails uniformly
            assert!(matches!(
                suite.decrypt(&master, &nonce_outer, &nonce_inner, &ct, b"wrong-aad"),
                Err(RibbonError::AuthenticationFailed)
            ));

            // Single-bit flip in ciphertext or outer tag fails uniformly
            ct[0] ^= 1;
            assert!(matches!(
                suite.decrypt(&master, &nonce_outer, &nonce_inner, &ct, aad),
                Err(RibbonError::AuthenticationFailed)
            ));
            ct[0] ^= 1;
            let last = ct.len() - 1;
            ct[last] ^= 1;
            assert!(matches!(
                suite.decrypt(&master, &nonce_outer, &nonce_inner, &ct, aad),
                Err(RibbonError::AuthenticationFailed)
            ));
        }

        let random_choice = select_random_cascade_suite().unwrap();
        assert!(matches!(
            random_choice,
            CipherSuiteId::CascadeXChaChaThenAegis | CipherSuiteId::CascadeAegisThenXChaCha
        ));
    }
}
