//! QUARANTINED RESEARCH HARNESS — UNAUDITED `ascon-aead` (`0.6.1` / NIST SP 800-232 Ascon-AEAD128).
//!
//! Strictly gated behind `--features research-ascon` inside `ribbon-core` for
//! benchmark and evaluation comparisons only. Never enable in release binaries.

use ascon_aead::aead::{Aead, KeyInit, Payload};
use ascon_aead::{AsconAead128, AsconAead128Key, AsconAead128Nonce};
use zeroize::Zeroizing;

use crate::crypto::aead::AEAD_TAG_LEN;
use crate::crypto::kdf::derive_payload_outer_key;
use crate::crypto::mem::LockedKey;
use crate::error::{Result, RibbonError};

/// Explicit compile/runtime notice documenting the quarantine boundary for Ascon-AEAD128.
pub const UNAUDITED_WARNING: &str =
    "QUARANTINED RESEARCH HARNESS (ascon-aead 0.6.1 / Ascon-AEAD128): unaudited; benchmark use only";

/// Benchmark-only Ascon-AEAD128 encryption wrapper using `K_payload_outer[..16]` and `nonce[..16]`.
pub fn encrypt_ascon_research(
    master_key: &LockedKey<32>,
    nonce: &[u8; 16],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>> {
    let k_outer = derive_payload_outer_key(master_key);
    let key = AsconAead128Key::try_from(&k_outer.as_bytes()[..16])
        .map_err(|_| RibbonError::Crypto("invalid Ascon key slice".into()))?;
    let cipher = AsconAead128::new(&key);
    let n = AsconAead128Nonce::from(*nonce);
    cipher
        .encrypt(
            &n,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| RibbonError::Crypto("research Ascon encryption failed".into()))
}

/// Benchmark-only Ascon-AEAD128 decryption wrapper failing uniformly on tamper or AAD mismatch.
pub fn decrypt_ascon_research(
    master_key: &LockedKey<32>,
    nonce: &[u8; 16],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    if ciphertext.len() < AEAD_TAG_LEN {
        return Err(RibbonError::AuthenticationFailed);
    }
    let k_outer = derive_payload_outer_key(master_key);
    let key = AsconAead128Key::try_from(&k_outer.as_bytes()[..16])
        .map_err(|_| RibbonError::AuthenticationFailed)?;
    let cipher = AsconAead128::new(&key);
    let n = AsconAead128Nonce::from(*nonce);
    let pt = cipher
        .decrypt(
            &n,
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| RibbonError::AuthenticationFailed)?;
    Ok(Zeroizing::new(pt))
}

#[cfg(test)]
mod tests {
    use super::{UNAUDITED_WARNING, decrypt_ascon_research, encrypt_ascon_research};
    use crate::crypto::aead::AEAD_TAG_LEN;
    use crate::crypto::mem::LockedKey;
    use crate::error::RibbonError;

    #[test]
    fn quarantined_ascon_roundtrip_and_tamper_rejection() {
        assert!(UNAUDITED_WARNING.contains("QUARANTINED"));
        let master = LockedKey::from_bytes([0x42u8; 32]);
        let nonce = [0x17u8; 16];
        let msg = b"research-only Ascon-AEAD128 benchmark vector";
        let aad = b"ascon-aad";

        let mut ct = encrypt_ascon_research(&master, &nonce, msg, aad).unwrap();
        assert_eq!(ct.len(), msg.len() + AEAD_TAG_LEN);

        let pt = decrypt_ascon_research(&master, &nonce, &ct, aad).unwrap();
        assert_eq!(&*pt, msg);

        assert!(matches!(
            decrypt_ascon_research(&master, &nonce, &ct, b"bad-aad"),
            Err(RibbonError::AuthenticationFailed)
        ));

        ct[3] ^= 0x01;
        assert!(matches!(
            decrypt_ascon_research(&master, &nonce, &ct, aad),
            Err(RibbonError::AuthenticationFailed)
        ));
    }

    #[test]
    #[ignore]
    fn bench_quarantined_ascon_throughput() {
        let master = LockedKey::from_bytes([0x42u8; 32]);
        let nonce = [0x17u8; 16];
        let aad = b"ascon-bench-aad";
        for (label, len) in [("64KiB", 64 * 1024), ("1MiB", 1024 * 1024)] {
            let pt = vec![0x55u8; len];
            let t0 = std::time::Instant::now();
            let ct = encrypt_ascon_research(&master, &nonce, &pt, aad).unwrap();
            let enc_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let t1 = std::time::Instant::now();
            let dec = decrypt_ascon_research(&master, &nonce, &ct, aad).unwrap();
            let dec_ms = t1.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(dec.len(), len);
            println!("ASCON_BENCH {label}: enc={enc_ms:.3}ms dec={dec_ms:.3}ms");
        }
    }
}
