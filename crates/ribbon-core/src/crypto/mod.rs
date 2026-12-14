//! Cryptographic primitives, domain-separated KDF, deterministic scattering, and memory hygiene.

pub mod aead;
pub mod kdf;
pub mod mem;
#[cfg(feature = "research-ascon")]
pub mod research_ascon;
pub mod scatter;
