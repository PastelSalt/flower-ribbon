//! OS CSPRNG entropy, Argon2id password hardening, and domain-separated BLAKE3 key tree.

use argon2::{Algorithm, Argon2, Block, Params, Version};

use zeroize::Zeroize;

use crate::crypto::mem::LockedKey;
use crate::error::{Result, RibbonError};

/// Production Argon2id memory parameter in KiB (`128 MiB`).
pub const ARGON2_MEMORY_KIB: u32 = 131_072;
/// Production Argon2id time cost (iterations).
pub const ARGON2_ITERATIONS: u32 = 3;
/// Production Argon2id parallelism (lanes).
pub const ARGON2_PARALLELISM: u32 = 4;

/// BLAKE3 `derive_key` context for Region 1 modification-invariant bootstrap order.
pub const CTX_BOOTSTRAP_ORDER: &str = "flower-ribbon v1 bootstrap-order";
/// BLAKE3 `derive_key` context for `K_scatter` (`ChaCha20` coordinate PRNG).
pub const CTX_SCATTER_KEY: &str = "flower-ribbon v1 scatter-key";
/// BLAKE3 `derive_key` context for `K_manifest` (Manifest XChaCha20-Poly1305 key).
pub const CTX_MANIFEST_KEY: &str = "flower-ribbon v1 manifest-key";
/// BLAKE3 `derive_key` context for `K_payload_outer`.
pub const CTX_PAYLOAD_OUTER_KEY: &str = "flower-ribbon v1 payload-outer-key";
/// BLAKE3 `derive_key` context for `K_payload_inner`.
pub const CTX_PAYLOAD_INNER_KEY: &str = "flower-ribbon v1 payload-inner-key";
/// BLAKE3 `derive_key` context for Alpha 3 Dual-Ribbon hidden coordinate scattering.
pub const CTX_HIDDEN_SCATTER_KEY: &str = "flower-ribbon v3 hidden-scatter-key";
/// BLAKE3 `derive_key` context for Alpha 3 Dual-Ribbon hidden Manifest sealing.
pub const CTX_HIDDEN_MANIFEST_KEY: &str = "flower-ribbon v3 hidden-manifest-key";
/// BLAKE3 `derive_key` context for Alpha 3 Dual-Ribbon deterministic hidden Manifest nonce.
pub const CTX_HIDDEN_MANIFEST_NONCE: &str = "flower-ribbon v3 hidden-manifest-nonce";

/// Argon2id tuning parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory size in KiB.
    pub m_cost_kib: u32,
    /// Number of iterations.
    pub t_cost: u32,
    /// Parallelism factor (lanes).
    pub p_cost: u32,
}

impl KdfParams {
    /// Production Argon2id parameters (`128 MiB`, `t = 3`, `p = 4`).
    #[must_use]
    pub const fn production() -> Self {
        Self {
            m_cost_kib: ARGON2_MEMORY_KIB,
            t_cost: ARGON2_ITERATIONS,
            p_cost: ARGON2_PARALLELISM,
        }
    }

    /// Argon2id parameters used by `HideOptions::default()`, `ExtractOptions::default()` and
    /// [`derive_root_key`].
    ///
    /// This is [`KdfParams::production`] in every normal build. It is the weak
    /// [`KdfParams::fast_test`] set only for this crate's own unit tests (`cfg(test)`) and for
    /// builds that enable the `test-fast-kdf` Cargo feature, which exists solely so that
    /// integration tests do not pay for a 128 MiB Argon2id run per operation. The feature is a
    /// `dev-dependencies` feature of the app crates and must never appear in a release build
    /// (`scripts/check.ps1` verifies this).
    #[must_use]
    pub const fn active() -> Self {
        if cfg!(any(test, feature = "test-fast-kdf")) {
            Self::fast_test()
        } else {
            Self::production()
        }
    }

    /// Lightweight parameters restricted strictly to tests.
    #[must_use]
    pub(crate) const fn fast_test() -> Self {
        Self {
            m_cost_kib: 1024,
            t_cost: 1,
            p_cost: 1,
        }
    }
}

/// Fills `buf` with bytes from the OS CSPRNG (`getrandom`).
pub fn fill_random(buf: &mut [u8]) -> Result<()> {
    getrandom::fill(buf).map_err(|err| RibbonError::Crypto(format!("CSPRNG failure: {err}")))
}

/// Generates a random fixed-size byte array from the OS CSPRNG.
pub fn random_array<const N: usize>() -> Result<[u8; N]> {
    let mut buf = [0u8; N];
    fill_random(&mut buf)?;
    Ok(buf)
}

/// Generates a random fixed-size `LockedKey<N>` from the OS CSPRNG.
pub fn random_locked_key<const N: usize>() -> Result<LockedKey<N>> {
    let mut key = LockedKey::<N>::new_zeroed();
    fill_random(key.as_mut_bytes())?;
    Ok(key)
}

/// Derives the 256-bit `RootKey` from a password and 16-byte salt using [`KdfParams::active`]
/// (production Argon2id outside of tests).
pub fn derive_root_key(password: &[u8], salt: &[u8; 16]) -> Result<LockedKey<32>> {
    derive_root_key_with_params(password, salt, KdfParams::active())
}

/// Derives the 256-bit `RootKey` using explicit `KdfParams`.
pub(crate) fn derive_root_key_with_params(
    password: &[u8],
    salt: &[u8; 16],
    kdf: KdfParams,
) -> Result<LockedKey<32>> {
    let params = Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(32))
        .map_err(|err| RibbonError::Crypto(format!("invalid Argon2id params: {err}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    // `Argon2::hash_password_into` allocates its 128 MiB working memory internally and frees it
    // without wiping, leaving password-derived blocks in freed heap pages (audit CF-02). Supplying
    // our own buffer lets us zeroize it, and `try_reserve_exact` keeps allocation failure an error.
    let block_count = argon2.params().block_count();
    let mut blocks: Vec<Block> = Vec::new();
    blocks
        .try_reserve_exact(block_count)
        .map_err(|_| RibbonError::Crypto("Argon2id working memory allocation failed".into()))?;
    blocks.resize_with(block_count, Block::default);

    let mut root_key = LockedKey::<32>::new_zeroed();
    let result = argon2.hash_password_into_with_memory(
        password,
        salt,
        root_key.as_mut_bytes(),
        blocks.as_mut_slice(),
    );
    blocks.zeroize();
    result.map_err(|err| RibbonError::Crypto(format!("Argon2id key derivation failed: {err}")))?;
    Ok(root_key)
}

/// Expands public carrier metadata into the 256-bit `K_boot` key for Region 1 ordering.
#[must_use]
pub fn derive_bootstrap_key(carrier_metadata: &[u8]) -> [u8; 32] {
    blake3::derive_key(CTX_BOOTSTRAP_ORDER, carrier_metadata)
}

/// Expands `RootKey` into `K_scatter` for Regions 2 and 3 coordinate shuffling.
#[must_use]
pub fn derive_scatter_key(root_key: &LockedKey<32>) -> LockedKey<32> {
    LockedKey::from_bytes(blake3::derive_key(CTX_SCATTER_KEY, root_key.as_bytes()))
}

/// Expands `RootKey` into `K_manifest` for Manifest XChaCha20-Poly1305 sealing/opening.
#[must_use]
pub fn derive_manifest_key(root_key: &LockedKey<32>) -> LockedKey<32> {
    LockedKey::from_bytes(blake3::derive_key(CTX_MANIFEST_KEY, root_key.as_bytes()))
}

/// Expands per-file `MasterKey` into `K_payload_outer`.
#[must_use]
pub fn derive_payload_outer_key(master_key: &LockedKey<32>) -> LockedKey<32> {
    LockedKey::from_bytes(blake3::derive_key(
        CTX_PAYLOAD_OUTER_KEY,
        master_key.as_bytes(),
    ))
}

/// Expands per-file `MasterKey` into `K_payload_inner`.
#[must_use]
pub fn derive_payload_inner_key(master_key: &LockedKey<32>) -> LockedKey<32> {
    LockedKey::from_bytes(blake3::derive_key(
        CTX_PAYLOAD_INNER_KEY,
        master_key.as_bytes(),
    ))
}

/// Domain-separated subkeys and nonce derived for an opt-in Alpha 3 Dual-Ribbon hidden vault.
pub struct HiddenKeys {
    pub scatter_key: LockedKey<32>,
    pub manifest_key: LockedKey<32>,
    pub manifest_nonce: [u8; 24],
}

/// Derives `K_scatter_hidden`, `K_manifest_hidden`, and `manifest_nonce_B` from a single
/// `RootKey` and shared Region 1 metadata without running a second Argon2id pass.
#[must_use]
pub fn derive_hidden_keys(
    root_key: &LockedKey<32>,
    salt: &[u8; 16],
    manifest_nonce_a: &[u8; 24],
) -> HiddenKeys {
    let scatter_key = LockedKey::from_bytes(blake3::derive_key(
        CTX_HIDDEN_SCATTER_KEY,
        root_key.as_bytes(),
    ));
    let manifest_key = LockedKey::from_bytes(blake3::derive_key(
        CTX_HIDDEN_MANIFEST_KEY,
        root_key.as_bytes(),
    ));
    let mut seed = [0u8; 40];
    seed[..16].copy_from_slice(salt);
    seed[16..].copy_from_slice(manifest_nonce_a);
    let nonce_digest = blake3::derive_key(CTX_HIDDEN_MANIFEST_NONCE, &seed);
    seed.zeroize();
    let mut manifest_nonce = [0u8; 24];
    manifest_nonce.copy_from_slice(&nonce_digest[..24]);
    HiddenKeys {
        scatter_key,
        manifest_key,
        manifest_nonce,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        KdfParams, derive_bootstrap_key, derive_manifest_key, derive_payload_inner_key,
        derive_payload_outer_key, derive_root_key, derive_root_key_with_params, derive_scatter_key,
        random_array,
    };
    use crate::crypto::mem::LockedKey;

    #[test]
    fn domain_separated_blake3_subkeys_are_distinct_and_deterministic() {
        let salt = [0x24u8; 16];
        let root_a =
            derive_root_key_with_params(b"correct-horse-battery", &salt, KdfParams::fast_test())
                .unwrap();
        let root_b =
            derive_root_key_with_params(b"correct-horse-battery", &salt, KdfParams::fast_test())
                .unwrap();
        assert_eq!(root_a.as_bytes(), root_b.as_bytes());

        let k_scatter = derive_scatter_key(&root_a);
        let k_manifest = derive_manifest_key(&root_a);
        assert_ne!(k_scatter.as_bytes(), k_manifest.as_bytes());
        assert_ne!(k_scatter.as_bytes(), root_a.as_bytes());

        let master = LockedKey::from_bytes([0x99u8; 32]);
        let k_outer = derive_payload_outer_key(&master);
        let k_inner = derive_payload_inner_key(&master);
        assert_ne!(k_outer.as_bytes(), k_inner.as_bytes());

        let k_boot_png = derive_bootstrap_key(&[0x01, 100, 0, 0, 0, 100, 0, 0, 0, 2]);
        let k_boot_jpg = derive_bootstrap_key(&[0x02, 100, 0, 0, 0, 100, 0, 0, 0, 2]);
        assert_ne!(k_boot_png, k_boot_jpg);
    }

    #[test]
    fn production_argon2id_smoke_and_csprng_non_zero() {
        let salt: [u8; 16] = random_array().unwrap();
        assert_ne!(salt, [0u8; 16]);
        let root = derive_root_key(b"flower-ribbon-test", &salt).unwrap();
        assert_ne!(root.as_bytes(), &[0u8; 32]);
    }
}
