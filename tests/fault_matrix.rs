//! Automated Security & Robustness Fault Matrix (`PROJECT-SPECS.md` Section 9).

use std::process::Command;

use oxipng::{Options as OxiOptions, optimize_from_memory};
use png::{BitDepth, ColorType, Encoder};
use ribbon_core::carrier::png::{
    decode_validated_png, encode_and_optimize_png, extract_bytes_lsb,
    partition_bootstrap_and_remaining,
};
use ribbon_core::crypto::kdf::{derive_root_key, derive_scatter_key};
use ribbon_core::crypto::scatter::CoordinateShuffler;
use ribbon_core::error::RibbonError;
use ribbon_core::format::{BOOTSTRAP_LEN, BootstrapBlock};
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, extract_png_from_memory, extract_png_to_dir, hide_png_in_memory,
};
use tempfile::tempdir;

const MANIFEST_BITS: usize = 272 * 8;

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_ribbon-cli")
}

fn make_png(width: u32, height: u32, color_type: ColorType, bit_depth: BitDepth, interlaced: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = Encoder::new(&mut out, width, height);
    enc.set_color(color_type);
    enc.set_depth(bit_depth);
    if color_type == ColorType::Indexed {
        enc.set_palette(vec![0, 0, 0, 255, 255, 255]);
    }
    let bpp = match (color_type, bit_depth) {
        (ColorType::Rgb, BitDepth::Eight) => 3,
        (ColorType::Rgba, BitDepth::Eight) => 4,
        (ColorType::Rgb, BitDepth::Sixteen) => 6,
        (ColorType::Grayscale | ColorType::Indexed, BitDepth::Eight) => 1,
        _ => 1,
    };
    let mut data = vec![0u8; (width as usize) * (height as usize) * bpp];
    for (i, b) in data.iter_mut().enumerate() {
        *b = if color_type == ColorType::Indexed {
            (i % 2) as u8
        } else {
            ((i.wrapping_mul(31)).wrapping_add(9)) as u8
        };
    }
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&data).unwrap();
    drop(writer);

    if interlaced {
        let mut opts = OxiOptions::from_preset(1);
        opts.interlace = Some(true);
        return optimize_from_memory(&out, &opts).unwrap();
    }
    out
}

fn ieee_crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn make_apng_with_actl(width: u32, height: u32) -> Vec<u8> {
    let base = make_png(width, height, ColorType::Rgb, BitDepth::Eight, false);
    // Insert valid `acTL` chunk immediately after 8-byte PNG signature + 25-byte IHDR.
    let mut actl_body = Vec::with_capacity(12);
    actl_body.extend_from_slice(b"acTL");
    actl_body.extend_from_slice(&2u32.to_be_bytes()); // num_frames = 2
    actl_body.extend_from_slice(&0u32.to_be_bytes()); // num_plays = infinite
    let crc = ieee_crc32(&actl_body);

    let mut out = Vec::with_capacity(base.len() + 20);
    out.extend_from_slice(&base[..33]);
    out.extend_from_slice(&8u32.to_be_bytes());
    out.extend_from_slice(&actl_body);
    out.extend_from_slice(&crc.to_be_bytes());
    out.extend_from_slice(&base[33..]);
    out
}

#[test]
fn fault_wrong_password_fails_cleanly_and_writes_zero_files() {
    let dir = tempdir().unwrap();
    let stego_path = dir.path().join("stego.png");
    let out_dir = dir.path().join("extract_out");

    let cover = make_png(128, 128, ColorType::Rgb, BitDepth::Eight, false);
    let hidden = hide_png_in_memory(
        &cover,
        b"classified",
        "secret.txt",
        b"right-password",
        &HideOptions::default(),
    )
    .unwrap();
    std::fs::write(&stego_path, &hidden.stego_png).unwrap();

    assert!(matches!(
        extract_png_to_dir(&stego_path, &out_dir, b"wrong-password", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
    assert!(!out_dir.exists());

    let status = Command::new(cli_bin())
        .args([
            "extract",
            "--stego",
            stego_path.to_str().unwrap(),
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--password-env",
            "RIBBON_BAD_PW",
        ])
        .env("RIBBON_BAD_PW", "wrong-password")
        .status()
        .unwrap();
    assert!(!status.success());
    assert!(!out_dir.exists());
}

#[test]
fn fault_single_bit_flips_in_all_three_regions_and_truncation_fail_aead() {
    let cover = make_png(128, 128, ColorType::Rgb, BitDepth::Eight, false);
    let password = b"bit-flip-password";
    let hidden = hide_png_in_memory(
        &cover,
        b"Tamper integrity payload",
        "tamper.txt",
        password,
        &HideOptions::default(),
    )
    .unwrap();

    let orig_img = decode_validated_png(&hidden.stego_png).unwrap();
    let (boot_coords, mut remaining) = partition_bootstrap_and_remaining(&orig_img).unwrap();
    let boot_raw = extract_bytes_lsb(&orig_img.pixels, &boot_coords, BOOTSTRAP_LEN).unwrap();
    let boot = BootstrapBlock::from_bytes(&boot_raw.try_into().unwrap());
    let root = derive_root_key(password, &boot.salt).unwrap();
    let k_scatter = derive_scatter_key(&root);

    let mut shuffler = CoordinateShuffler::new(k_scatter.as_bytes());
    let manifest_coords = shuffler.take_n(&mut remaining, MANIFEST_BITS);
    let payload_coords = shuffler.take_n(&mut remaining, 64);

    // Flip 1 LSB in Region 1 (bootstrap), Region 2 (manifest), and Region 3 (payload)
    for target_coord in [boot_coords[0], manifest_coords[0], payload_coords[0]] {
        let mut tampered = orig_img.clone();
        tampered.pixels[target_coord] ^= 1;
        let (repacked, _) = encode_and_optimize_png(&tampered, 1).unwrap();
        assert!(matches!(
            extract_png_from_memory(&repacked, password, &ExtractOptions::default()),
            Err(RibbonError::AuthenticationFailed)
        ));
    }

    // Truncated PNG fails cleanly
    let truncated = &hidden.stego_png[..hidden.stego_png.len() / 2];
    assert!(matches!(
        extract_png_from_memory(truncated, password, &ExtractOptions::default()),
        Err(RibbonError::UnsupportedCarrier(_))
    ));
}

#[test]
fn fault_path_traversal_and_windows_reserved_names_are_sanitized() {
    let dir = tempdir().unwrap();
    let cover = make_png(128, 128, ColorType::Rgb, BitDepth::Eight, false);
    let payload = b"safe bytes";

    let cases = [
        ("../../evil.exe", "evil.exe"),
        (r"C:\Windows\System32\cmd.exe", "cmd.exe"),
        ("NUL.txt", "_NUL.txt"),
        ("CON", "_CON"),
        ("LPT9.log", "_LPT9.log"),
        ("secret.txt:hidden_ads", "secret.txt"),
        ("trail. . ", "trail"),
        ("\x00bad\x1Fname.bin", "badname.bin"),
        ("..", "extracted_payload.bin"),
    ];

    for (idx, (malicious_name, expected_safe_name)) in cases.iter().enumerate() {
        let stego_path = dir.path().join(format!("mal_{idx}.png"));
        let out_dir = dir.path().join(format!("out_{idx}"));
        let hidden = hide_png_in_memory(
            &cover,
            payload,
            malicious_name,
            b"san-pw",
            &HideOptions::default(),
        )
        .unwrap();
        std::fs::write(&stego_path, &hidden.stego_png).unwrap();

        let (written, extracted) =
            extract_png_to_dir(&stego_path, &out_dir, b"san-pw", &ExtractOptions::default())
                .unwrap();
        assert_eq!(extracted.sanitized_filename, *expected_safe_name);
        assert_eq!(written, out_dir.join(expected_safe_name));
        assert!(written.starts_with(&out_dir));
        assert_eq!(std::fs::read(&written).unwrap(), payload);
    }
}

#[test]
fn fault_decompression_bomb_and_cap_abort_cleanly() {
    let dir = tempdir().unwrap();
    let cover = make_png(128, 128, ColorType::Rgb, BitDepth::Eight, false);
    // 1 MiB of zeros compresses via Zstd well below PNG capacity
    let huge_zeros = vec![0u8; 1024 * 1024];
    let hidden = hide_png_in_memory(
        &cover,
        &huge_zeros,
        "bomb.bin",
        b"bomb-pw",
        &HideOptions::default(),
    )
    .unwrap();

    let mut tight_opts = ExtractOptions::default();
    tight_opts.max_decompressed_bytes = 4096;
    assert!(matches!(
        extract_png_from_memory(&hidden.stego_png, b"bomb-pw", &tight_opts),
        Err(RibbonError::DecompressionLimitExceeded {
            declared: 1_048_576,
            max: 4096
        })
    ));

    let stego_path = dir.path().join("bomb_stego.png");
    let out_dir = dir.path().join("bomb_out");
    std::fs::write(&stego_path, &hidden.stego_png).unwrap();

    let status = Command::new(cli_bin())
        .args([
            "extract",
            "--stego",
            stego_path.to_str().unwrap(),
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--max-decompressed-mb",
            "0",
            "--password-env",
            "RIBBON_BOMB_PW",
        ])
        .env("RIBBON_BOMB_PW", "bomb-pw")
        .status()
        .unwrap();
    assert!(!status.success());
    assert!(!out_dir.exists());
}

#[test]
fn fault_unsupported_carriers_and_tiny_cover_rejected() {
    let dir = tempdir().unwrap();
    let variants: [(&str, Vec<u8>); 6] = [
        ("indexed.png", make_png(64, 64, ColorType::Indexed, BitDepth::Eight, false)),
        ("gray.png", make_png(64, 64, ColorType::Grayscale, BitDepth::Eight, false)),
        ("rgb16.png", make_png(64, 64, ColorType::Rgb, BitDepth::Sixteen, false)),
        ("interlaced.png", make_png(64, 64, ColorType::Rgb, BitDepth::Eight, true)),
        ("apng.png", make_apng_with_actl(64, 64)),
        ("truncated.png", vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
    ];

    for (name, bytes) in variants {
        assert!(
            matches!(
                hide_png_in_memory(&bytes, b"abc", "a.txt", b"pw", &HideOptions::default()),
                Err(RibbonError::UnsupportedCarrier(_))
            ),
            "expected UnsupportedCarrier for {name}"
        );

        let path = dir.path().join(name);
        std::fs::write(&path, &bytes).unwrap();
        let status = Command::new(cli_bin())
            .args(["inspect", "--cover", path.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(!status.success(), "CLI inspect should reject {name}");
    }

    // Tiny cover (16*16*3 = 768 bits < 2496 overhead bits)
    let tiny = make_png(16, 16, ColorType::Rgb, BitDepth::Eight, false);
    assert!(matches!(
        hide_png_in_memory(&tiny, b"a", "a.txt", b"pw", &HideOptions::default()),
        Err(RibbonError::InsufficientCapacity { .. })
    ));
    assert!(matches!(
        extract_png_from_memory(&tiny, b"pw", &ExtractOptions::default()),
        Err(RibbonError::AuthenticationFailed)
    ));
}
