//! Versioned binary framing (`BootstrapBlock`, `Manifest`) and AAD builders.

pub mod dual;
pub mod sanitize;
pub mod vault;

use zeroize::{Zeroize, Zeroizing};

use crate::FORMAT_VERSION;
use crate::codec::CompressionId;
use crate::crypto::aead::{
    AEAD_TAG_LEN, CipherSuiteId, MANIFEST_PLAINTEXT_LEN, has_valid_nonce_padding,
};
use crate::error::{Result, RibbonError};

/// Fixed byte length of Region 1 (`16`-byte salt + `24`-byte manifest nonce).
pub const BOOTSTRAP_LEN: usize = 40;
/// Maximum UTF-8 byte length of the preserved filename in the Manifest.
pub const MAX_FILENAME_LEN: usize = 128;

const RESERVED_LEN: usize = 9;

/// Payload framing kind stored at Manifest offset `246`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum PayloadKind {
    /// Legacy/compact single-file raw or Zstd payload stream (`Alpha 1` compatible).
    #[default]
    SingleFile = 0x00,
    /// Multi-file `RibbonVault` (`RVLT`) bundle packed inside Region 3.
    VaultBundle = 0x01,
}

impl TryFrom<u8> for PayloadKind {
    type Error = RibbonError;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x00 => Ok(Self::SingleFile),
            0x01 => Ok(Self::VaultBundle),
            _ => Err(RibbonError::AuthenticationFailed),
        }
    }
}

/// Pinned carrier format identifier bound into Manifest AAD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CarrierTypeId {
    /// 8-bit RGB/RGBA non-interlaced PNG.
    Png = 0x01,
    /// Baseline (`SOF0`) JPEG.
    Jpeg = 0x02,
}

impl TryFrom<u8> for CarrierTypeId {
    type Error = RibbonError;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x01 => Ok(Self::Png),
            0x02 => Ok(Self::Jpeg),
            _ => Err(RibbonError::AuthenticationFailed),
        }
    }
}

/// Region 3 steganographic embedding mode stored inside the encrypted Manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EmbeddingMode {
    /// PNG v1: Keyed `ChaCha20` scattered ±1 LSB matching.
    PngV1Lsb = 0x01,
    /// PNG v2: HILL cost map + Binary STC (`h = 7`).
    PngV2HillStc7 = 0x02,
    /// PNG v3: HILL cost map + High-Efficiency STC (`h = 10` / ternary).
    PngV3HillStc10 = 0x03,
    /// PNG v4: HILL cost map + double-layered ternary `±1` STC (`h = 7`).
    PngV4TernaryStc = 0x04,
    /// Baseline JPEG: UERD cost map + Wet-Paper STC (`h = 7`).
    JpegUerdStc7 = 0x11,
    /// Opt-in overflow mode: Region 1+2 in pixels/DCT, Region 3 AEAD ciphertext appended after `IEND`/`EOI`.
    AppendedTail = 0x20,
}

impl TryFrom<u8> for EmbeddingMode {
    type Error = RibbonError;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x01 => Ok(Self::PngV1Lsb),
            0x02 => Ok(Self::PngV2HillStc7),
            0x03 => Ok(Self::PngV3HillStc10),
            0x04 => Ok(Self::PngV4TernaryStc),
            0x11 => Ok(Self::JpegUerdStc7),
            0x20 => Ok(Self::AppendedTail),
            _ => Err(RibbonError::AuthenticationFailed),
        }
    }
}

/// Region 1: 40-byte unencrypted CSPRNG bootstrap header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootstrapBlock {
    /// 16-byte CSPRNG Argon2id salt.
    pub salt: [u8; 16],
    /// 24-byte CSPRNG XChaCha20-Poly1305 nonce for Region 2 Manifest.
    pub manifest_nonce: [u8; 24],
}

impl BootstrapBlock {
    /// Serializes the bootstrap block into 40 raw bytes (`salt || manifest_nonce`).
    #[must_use]
    pub fn to_bytes(&self) -> [u8; BOOTSTRAP_LEN] {
        let mut out = [0u8; BOOTSTRAP_LEN];
        out[..16].copy_from_slice(&self.salt);
        out[16..].copy_from_slice(&self.manifest_nonce);
        out
    }

    /// Parses a 40-byte bootstrap block.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; BOOTSTRAP_LEN]) -> Self {
        let mut salt = [0u8; 16];
        let mut manifest_nonce = [0u8; 24];
        salt.copy_from_slice(&bytes[..16]);
        manifest_nonce.copy_from_slice(&bytes[16..]);
        Self {
            salt,
            manifest_nonce,
        }
    }
}

/// Region 2 plaintext Manifest (fixed `256`-byte little-endian binary contract).
#[derive(Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Binary schema version (`1` for v1.0).
    pub format_version: u16,
    /// AEAD suite used to encrypt Region 3.
    pub cipher_suite: CipherSuiteId,
    /// Compression algorithm applied to the payload.
    pub compression: CompressionId,
    /// Exact byte length of Region 3 ciphertext (including AEAD tags).
    pub payload_cipher_len: u64,
    /// Original uncompressed payload byte length.
    pub payload_raw_len: u64,
    /// Fresh CSPRNG nonce for outer AEAD pass (`[0..24]` used for XChaCha20, `[24..32]` zeroed).
    pub payload_nonce_outer: [u8; 32],
    /// Fresh CSPRNG nonce for inner cascade AEAD pass (all zero in single-AEAD mode).
    pub payload_nonce_inner: [u8; 32],
    /// Random per-file 256-bit `MasterKey` wrapped inside the manifest.
    pub payload_master_key: [u8; 32],
    /// Original UTF-8 basename (unsanitized metadata; sanitized strictly on extract).
    pub filename: String,
    /// Region 3 steganographic embedding mode.
    pub embedding_mode: EmbeddingMode,
    /// Region 3 payload framing kind (`SingleFile` = `0x00`, `VaultBundle` = `0x01`).
    pub payload_kind: PayloadKind,
}

impl Drop for Manifest {
    fn drop(&mut self) {
        self.payload_nonce_outer.zeroize();
        self.payload_nonce_inner.zeroize();
        self.payload_master_key.zeroize();
        self.filename.zeroize();
    }
}

impl Manifest {
    /// Serializes the Manifest into a fixed `256`-byte little-endian buffer.
    pub fn to_bytes(&self) -> Result<Zeroizing<[u8; MANIFEST_PLAINTEXT_LEN]>> {
        let fname_bytes = self.filename.as_bytes();
        if fname_bytes.len() > MAX_FILENAME_LEN {
            return Err(RibbonError::InvalidInput(format!(
                "filename UTF-8 length ({}) exceeds {MAX_FILENAME_LEN} bytes",
                fname_bytes.len()
            )));
        }

        if !has_valid_nonce_padding(
            self.cipher_suite,
            &self.payload_nonce_outer,
            &self.payload_nonce_inner,
        ) {
            return Err(RibbonError::InvalidInput(
                "unused nonce bytes must be zero for selected cipher suite".into(),
            ));
        }

        let mut buf = Zeroizing::new([0u8; MANIFEST_PLAINTEXT_LEN]);
        buf[0..2].copy_from_slice(&self.format_version.to_le_bytes());
        buf[2] = self.cipher_suite as u8;
        buf[3] = self.compression as u8;
        buf[4..12].copy_from_slice(&self.payload_cipher_len.to_le_bytes());
        buf[12..20].copy_from_slice(&self.payload_raw_len.to_le_bytes());
        buf[20..52].copy_from_slice(&self.payload_nonce_outer);
        buf[52..84].copy_from_slice(&self.payload_nonce_inner);
        buf[84..116].copy_from_slice(&self.payload_master_key);
        buf[116] = fname_bytes.len() as u8;
        buf[117..117 + fname_bytes.len()].copy_from_slice(fname_bytes);
        buf[245] = self.embedding_mode as u8;
        buf[246] = self.payload_kind as u8;
        // Bytes 247..256 (`reserved`) remain zeroed.

        Ok(buf)
    }

    /// Parses and validates a `256`-byte decrypted Manifest buffer.
    pub fn from_bytes(bytes: &[u8; MANIFEST_PLAINTEXT_LEN]) -> Result<Self> {
        let format_version = u16::from_le_bytes([bytes[0], bytes[1]]);
        if format_version != FORMAT_VERSION {
            return Err(RibbonError::AuthenticationFailed);
        }

        let cipher_suite = CipherSuiteId::try_from(bytes[2])?;
        let compression = CompressionId::try_from(bytes[3])?;
        let payload_cipher_len = u64::from_le_bytes(
            bytes[4..12]
                .try_into()
                .map_err(|_| RibbonError::AuthenticationFailed)?,
        );
        let payload_raw_len = u64::from_le_bytes(
            bytes[12..20]
                .try_into()
                .map_err(|_| RibbonError::AuthenticationFailed)?,
        );

        let mut payload_nonce_outer = [0u8; 32];
        payload_nonce_outer.copy_from_slice(&bytes[20..52]);
        let mut payload_nonce_inner = [0u8; 32];
        payload_nonce_inner.copy_from_slice(&bytes[52..84]);

        if !has_valid_nonce_padding(cipher_suite, &payload_nonce_outer, &payload_nonce_inner) {
            return Err(RibbonError::AuthenticationFailed);
        }

        let mut payload_master_key = [0u8; 32];
        payload_master_key.copy_from_slice(&bytes[84..116]);

        let filename_len = usize::from(bytes[116]);
        if filename_len > MAX_FILENAME_LEN {
            return Err(RibbonError::AuthenticationFailed);
        }
        if bytes[117 + filename_len..245].iter().any(|&b| b != 0) {
            return Err(RibbonError::AuthenticationFailed);
        }

        let filename = std::str::from_utf8(&bytes[117..117 + filename_len])
            .map_err(|_| RibbonError::AuthenticationFailed)?
            .to_owned();

        let embedding_mode = EmbeddingMode::try_from(bytes[245])?;
        let payload_kind = PayloadKind::try_from(bytes[246])?;
        if bytes[247..247 + RESERVED_LEN] != [0u8; RESERVED_LEN] {
            return Err(RibbonError::AuthenticationFailed);
        }

        Ok(Self {
            format_version,
            cipher_suite,
            compression,
            payload_cipher_len,
            payload_raw_len,
            payload_nonce_outer,
            payload_nonce_inner,
            payload_master_key,
            filename,
            embedding_mode,
            payload_kind,
        })
    }
}

/// Builds the 17-byte Manifest AAD (`salt[0..16] || carrier_type_id`).
#[must_use]
pub fn manifest_aad(salt: &[u8; 16], carrier_type: CarrierTypeId) -> [u8; 17] {
    let mut aad = [0u8; 17];
    aad[..16].copy_from_slice(salt);
    aad[16] = carrier_type as u8;
    aad
}

/// Builds the 18-byte Payload AAD (`manifest_aead_tag[0..16] || format_version_le[0..2]`).
#[must_use]
pub fn payload_aad(manifest_aead_tag: &[u8; AEAD_TAG_LEN], format_version: u16) -> [u8; 18] {
    let mut aad = [0u8; 18];
    aad[..AEAD_TAG_LEN].copy_from_slice(manifest_aead_tag);
    aad[AEAD_TAG_LEN..].copy_from_slice(&format_version.to_le_bytes());
    aad
}

#[cfg(test)]
mod tests {
    use super::{
        BOOTSTRAP_LEN, BootstrapBlock, CarrierTypeId, EmbeddingMode, Manifest, PayloadKind,
        manifest_aad, payload_aad,
    };
    use crate::FORMAT_VERSION;
    use crate::codec::CompressionId;
    use crate::crypto::aead::{
        CipherSuiteId, MANIFEST_CIPHERTEXT_LEN, MANIFEST_PLAINTEXT_LEN, decrypt_manifest,
        encrypt_manifest,
    };
    use crate::crypto::mem::LockedKey;
    use crate::error::RibbonError;

    fn sample_manifest() -> Manifest {
        let mut nonce_outer = [0u8; 32];
        nonce_outer[..24].fill(0x55);
        Manifest {
            format_version: FORMAT_VERSION,
            cipher_suite: CipherSuiteId::XChaCha20Poly1305,
            compression: CompressionId::Zstd,
            payload_cipher_len: 4096,
            payload_raw_len: 12345,
            payload_nonce_outer: nonce_outer,
            payload_nonce_inner: [0u8; 32],
            payload_master_key: [0x9Au8; 32],
            filename: "艦上LOYALTY.txt".to_owned(),
            embedding_mode: EmbeddingMode::PngV1Lsb,
            payload_kind: PayloadKind::SingleFile,
        }
    }

    #[test]
    fn manifest_binary_offsets_and_encrypted_roundtrip() {
        let m = sample_manifest();
        let raw = m.to_bytes().unwrap();
        assert_eq!(raw.len(), MANIFEST_PLAINTEXT_LEN);
        assert_eq!(&raw[0..2], &1u16.to_le_bytes());
        assert_eq!(raw[2], 0x01);
        assert_eq!(raw[3], 0x01);
        assert_eq!(&raw[4..12], &4096u64.to_le_bytes());
        assert_eq!(&raw[12..20], &12345u64.to_le_bytes());
        assert_eq!(raw[116], 17); // UTF-8 length of "艦上LOYALTY.txt"
        assert_eq!(&raw[117..134], "艦上LOYALTY.txt".as_bytes());
        assert_eq!(raw[245], 0x01);
        assert_eq!(raw[246], 0x00);
        assert_eq!(&raw[247..256], &[0u8; 9]);

        let parsed = Manifest::from_bytes(&raw).unwrap();
        assert_eq!(parsed.filename, "艦上LOYALTY.txt");
        assert_eq!(parsed.payload_cipher_len, 4096);
        assert_eq!(parsed.embedding_mode, EmbeddingMode::PngV1Lsb);
        assert_eq!(parsed.payload_kind, PayloadKind::SingleFile);

        // Full 272-byte AEAD round-trip
        let boot = BootstrapBlock {
            salt: [0x12u8; 16],
            manifest_nonce: [0x34u8; 24],
        };
        let boot_bytes = boot.to_bytes();
        assert_eq!(boot_bytes.len(), BOOTSTRAP_LEN);
        assert_eq!(BootstrapBlock::from_bytes(&boot_bytes), boot);

        let k_manifest = LockedKey::from_bytes([0x66u8; 32]);
        let m_aad = manifest_aad(&boot.salt, CarrierTypeId::Png);
        let sealed = encrypt_manifest(&k_manifest, &boot.manifest_nonce, &raw, &m_aad).unwrap();
        assert_eq!(sealed.len(), MANIFEST_CIPHERTEXT_LEN);

        let tag: [u8; 16] = sealed[MANIFEST_PLAINTEXT_LEN..].try_into().unwrap();
        let p_aad = payload_aad(&tag, FORMAT_VERSION);
        assert_eq!(p_aad.len(), 18);

        let opened = decrypt_manifest(&k_manifest, &boot.manifest_nonce, &sealed, &m_aad).unwrap();
        assert_eq!(&*opened, &*raw);
    }

    #[test]
    fn manifest_rejects_non_zero_padding_reserved_and_bad_filename_len() {
        let m = sample_manifest();
        let base = m.to_bytes().unwrap();

        let mut bad_reserved = *base;
        bad_reserved[255] = 0x01;
        assert!(matches!(
            Manifest::from_bytes(&bad_reserved),
            Err(RibbonError::AuthenticationFailed)
        ));

        let mut bad_fname_pad = *base;
        bad_fname_pad[200] = 0xFF;
        assert!(matches!(
            Manifest::from_bytes(&bad_fname_pad),
            Err(RibbonError::AuthenticationFailed)
        ));

        let mut bad_fname_len = *base;
        bad_fname_len[116] = 129;
        assert!(matches!(
            Manifest::from_bytes(&bad_fname_len),
            Err(RibbonError::AuthenticationFailed)
        ));

        let mut bad_version = *base;
        bad_version[0] = 2;
        assert!(matches!(
            Manifest::from_bytes(&bad_version),
            Err(RibbonError::AuthenticationFailed)
        ));
    }
}
