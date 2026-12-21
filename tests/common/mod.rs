//! Shared helpers for integration tests: committed synthetic covers and golden fixtures.
//!
//! Tests must not depend on the gitignored `samples/` directory for the properties they claim to
//! check; use these committed fixtures instead (regenerate with `tests/fixtures/make_fixtures.py`).
#![allow(dead_code)]

use std::path::{Path, PathBuf};

pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

/// Reads a committed synthetic cover (`cover-rgb-224.png`, `cover-tiny-48.png`, `cover-420.jpg`,
/// `cover-444.jpg`). Panics (never skips) if it is missing.
pub fn cover(name: &str) -> Vec<u8> {
    let path = fixtures_dir().join("covers").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("missing fixture cover {}: {e}", path.display()))
}

/// Reads a golden stego file produced by the real `v1.0.0` release binary.
pub fn golden(name: &str) -> Vec<u8> {
    let path = fixtures_dir().join("v1.0.0").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("missing golden fixture {}: {e}", path.display()))
}

/// Deterministic incompressible-looking bytes (same LCG as `make_fixtures.py`).
pub fn lcg_bytes(n: usize, seed: u32) -> Vec<u8> {
    let mut x = seed;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7FFF_FFFF;
        out.push(((x >> 16) & 0xFF) as u8);
    }
    out
}
