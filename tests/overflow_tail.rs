//! Integration tests for Alpha 3.2 Unlimited-Size Encrypted Tail (`EmbeddingMode::AppendedTail`).

use std::path::Path;

use ribbon_core::carrier::StealthBudgetTier;
use ribbon_core::carrier::jpeg::{decode_validated_jpeg, jpeg_eoi_end_offset};
use ribbon_core::carrier::png::{decode_validated_png, png_iend_end_offset};
use ribbon_core::codec::CompressionId;
use ribbon_core::error::RibbonError;
use ribbon_core::format::vault::{RibbonVault, VaultEntry};
use ribbon_core::format::{EmbeddingMode, PayloadKind};
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, extract_auto_from_memory, extract_jpeg_from_memory,
    extract_png_from_memory, extract_vault_from_memory, hide_dual_png_in_memory,
    hide_jpeg_in_memory, hide_png_in_memory, hide_vault_in_memory,
};

fn build_png(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (width * height * 3) as usize];
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 3) as usize;
            pixels[idx] = ((x * 13 + y * 7) & 0xFF) as u8;
            pixels[idx + 1] = ((x * 5 + y * 19) & 0xFF) as u8;
            pixels[idx + 2] = ((x * 29 + y * 3) & 0xFF) as u8;
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    drop(writer);
    out
}

fn incompressible_blob(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.push((state >> 24) as u8);
    }
    out
}

#[test]
fn default_hide_still_enforces_capacity_when_allow_overflow_is_false() {
    let png = build_png(64, 64);
    let payload = incompressible_blob(32 * 1024, 0x1111);
    let err = hide_png_in_memory(&png, &payload, "big.bin", b"secret", &HideOptions::default())
        .unwrap_err();
    assert!(matches!(err, RibbonError::InsufficientCapacity { .. }));
}

#[test]
fn tiny_png_rejects_overflow_if_header_cannot_fit() {
    let png = build_png(16, 16); // 16*16*3 = 768 bits < 2,496 header bits
    let mut opts = HideOptions::default();
    opts.allow_overflow = true;
    let err = hide_png_in_memory(&png, b"hi", "a.txt", b"pw", &opts).unwrap_err();
    assert!(matches!(err, RibbonError::InsufficientCapacity { .. }));
}

#[test]
fn png_overflow_tail_roundtrip_tamper_and_bomb_cap() {
    let cover = build_png(64, 64); // max in-pixel ~ 1.2 KiB
    let payload = incompressible_blob(5 * 1024 * 1024, 0xCAFE_BABE); // 5 MiB incompressible video stub
    let expected_hash = blake3::hash(&payload);

    let mut opts = HideOptions::default();
    opts.allow_overflow = true;
    opts.oxipng_preset = 0;

    let hidden = hide_png_in_memory(&cover, &payload, "clip.mp4", b"correct-horse", &opts).unwrap();
    assert_eq!(hidden.embedding_mode, EmbeddingMode::AppendedTail);
    assert_eq!(hidden.compression, CompressionId::Raw);
    assert_eq!(hidden.stats.budget_tier, StealthBudgetTier::OverCapacity);

    // Stripping after IEND leaves an intact valid 64x64 PNG image.
    let iend_end = png_iend_end_offset(&hidden.stego_png).unwrap();
    let decoded = decode_validated_png(&hidden.stego_png).unwrap();
    assert_eq!((decoded.width, decoded.height), (64, 64));
    let tail = &hidden.stego_png[iend_end..];
    assert_eq!(tail.len() as u64, hidden.payload_cipher_len);
    assert!(!tail.windows(4).any(|w| w == b"RVLT"));
    assert!(!tail.windows(4).any(|w| w == b"clip"));

    // Exact round-trip extract.
    let extracted =
        extract_png_from_memory(&hidden.stego_png, b"correct-horse", &ExtractOptions::default())
            .unwrap();
    assert_eq!(extracted.sanitized_filename, "clip.mp4");
    assert_eq!(extracted.embedding_mode, EmbeddingMode::AppendedTail);
    assert_eq!(blake3::hash(&extracted.data), expected_hash);

    // Zero max_decompressed_bytes still blocks extraction even for AppendedTail.
    let mut zero_cap = ExtractOptions::default();
    zero_cap.max_decompressed_bytes = 0;
    assert!(matches!(
        extract_png_from_memory(&hidden.stego_png, b"correct-horse", &zero_cap),
        Err(RibbonError::DecompressionLimitExceeded { .. })
    ));

    // Wrong password returns uniform AuthenticationFailed.
    assert!(matches!(
        extract_png_from_memory(&hidden.stego_png, b"wrong-pass", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));

    // Flipping 1 bit in the tail fails authentication.
    let mut flipped = hidden.stego_png.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 0x01;
    assert!(matches!(
        extract_png_from_memory(&flipped, b"correct-horse", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));

    // Truncating or appending 1 byte to the tail fails authentication.
    let mut truncated = hidden.stego_png.clone();
    truncated.pop();
    assert!(matches!(
        extract_png_from_memory(&truncated, b"correct-horse", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
    let mut extended = hidden.stego_png.clone();
    extended.push(0xAA);
    assert!(matches!(
        extract_png_from_memory(&extended, b"correct-horse", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
}

#[test]
fn jpeg_overflow_tail_roundtrip_and_tamper() {
    let jpeg_path = Path::new("../../samples/sample-1.jpg");
    if !jpeg_path.exists() {
        eprintln!("SKIPPED: samples/ not present, this test checked nothing");
        return;
    }
    let cover = std::fs::read(jpeg_path).unwrap();
    let payload = incompressible_blob(4 * 1024 * 1024, 0xDEAD_BEEF);
    let expected_hash = blake3::hash(&payload);

    let mut opts = HideOptions::default();
    opts.allow_overflow = true;

    let hidden = hide_jpeg_in_memory(&cover, &payload, "video.mkv", b"jpeg-tail-pw", &opts).unwrap();
    assert_eq!(hidden.embedding_mode, EmbeddingMode::AppendedTail);
    assert_eq!(hidden.stats.budget_tier, StealthBudgetTier::OverCapacity);

    let eoi_end = jpeg_eoi_end_offset(&hidden.stego_bytes).unwrap();
    assert_eq!(
        (hidden.stego_bytes.len() - eoi_end) as u64,
        hidden.payload_cipher_len
    );
    decode_validated_jpeg(&hidden.stego_bytes).unwrap();

    let extracted = extract_jpeg_from_memory(
        &hidden.stego_bytes,
        b"jpeg-tail-pw",
        &ExtractOptions::default(),
    )
    .unwrap();
    assert_eq!(extracted.sanitized_filename, "video.mkv");
    assert_eq!(blake3::hash(&extracted.data), expected_hash);

    // Wrong password & tail tamper rejection.
    assert!(matches!(
        extract_jpeg_from_memory(&hidden.stego_bytes, b"bad", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
    let mut tampered = hidden.stego_bytes.clone();
    tampered[eoi_end + 8] ^= 0x80;
    assert!(matches!(
        extract_jpeg_from_memory(&tampered, b"jpeg-tail-pw", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
}

#[test]
fn multi_file_vault_overflow_and_dual_ribbon_rejection() {
    let cover = build_png(64, 64);
    let vid = incompressible_blob(3 * 1024 * 1024, 0x7777);
    let vid_hash = blake3::hash(&vid);
    let vault = RibbonVault {
        entries: vec![
            VaultEntry::from_bytes("clip.mov", vid, 1_700_000_000).unwrap(),
            VaultEntry::from_bytes("notes.txt", b"hello overflow vault".to_vec(), 1_700_000_000)
                .unwrap(),
        ],
    };

    let mut opts = HideOptions::default();
    opts.allow_overflow = true;
    opts.oxipng_preset = 0;

    let packed = hide_vault_in_memory(&cover, &vault, b"vault-pw", &opts).unwrap();
    assert_eq!(packed.embedding_mode, EmbeddingMode::AppendedTail);
    assert_eq!(packed.payload_kind, PayloadKind::VaultBundle);

    let unlocked =
        extract_vault_from_memory(&packed.stego_bytes, b"vault-pw", &ExtractOptions::default())
            .unwrap();
    assert_eq!(unlocked.vault.entries.len(), 2);
    assert_eq!(blake3::hash(&unlocked.vault.entries[0].data), vid_hash);
    assert_eq!(&*unlocked.vault.entries[1].data, b"hello overflow vault");

    // Extract single auto works cleanly too.
    let auto =
        extract_auto_from_memory(&packed.stego_bytes, b"vault-pw", &ExtractOptions::default())
            .unwrap();
    assert_eq!(auto.embedding_mode, EmbeddingMode::AppendedTail);

    // Dual-Ribbon must remain pixel-bounded even if allow_overflow is true.
    let decoy = RibbonVault {
        entries: vec![VaultEntry::from_bytes("d.txt", b"decoy".to_vec(), 0).unwrap()],
    };
    let hidden = RibbonVault {
        entries: vec![VaultEntry::from_bytes("h.bin", incompressible_blob(8192, 9), 0).unwrap()],
    };
    let dual_err = hide_dual_png_in_memory(&cover, &decoy, b"decoy-pw", &hidden, b"real-pw", &opts)
        .unwrap_err();
    assert!(matches!(dual_err, RibbonError::InsufficientCapacity { .. }));
}
