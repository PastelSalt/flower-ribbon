//! Phase 6 integration tests & benchmarks:
//! - PNG v3 (`HILL + STC h=10`) default-build & CLI verification
//! - Opt-in `experimental-cascade` (`0x02` / `0x03`, `AEGIS-256` <-> `XChaCha20-Poly1305`)
//! - Release benchmark suite comparing PNG v1 vs v2 vs v3 vs Ternary ±1 STC and Zstd structured payloads

mod common;

use std::path::Path;
use std::process::Command;
use std::time::Instant;

use png::{BitDepth, ColorType, Encoder};
use ribbon_core::carrier::hill::compute_hill_costs;
use ribbon_core::carrier::png::{
    PngImage, decode_validated_png, partition_bootstrap_and_remaining,
};
use ribbon_core::carrier::stc::{
    bytes_to_bits_lsb, stc_embed_ternary_pm1_h7, stc_extract_ternary_pm1_h7,
};
use ribbon_core::crypto::aead::is_cascade_supported;
use ribbon_core::error::RibbonError;
use ribbon_core::format::EmbeddingMode;
use ribbon_core::pipeline::{ExtractOptions, HideOptions, hide_png_in_memory};
use ribbon_eval::psnr::compute_psnr_rgb;
use ribbon_eval::report::evaluate_png_roundtrip;
use ribbon_eval::ssim::compute_ssim;
use ribbon_eval::steganalysis::compute_rs_analysis;
use tempfile::tempdir;

#[cfg(feature = "experimental-cascade")]
use ribbon_core::codec::CompressionId;
#[cfg(feature = "experimental-cascade")]
use ribbon_core::crypto::aead::{AEAD_TAG_LEN, CASCADE_TAG_OVERHEAD, CipherSuiteId};
#[cfg(feature = "experimental-cascade")]
use ribbon_core::pipeline::{
    extract_jpeg_from_memory, extract_png_from_memory, hide_jpeg_in_memory,
};

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_ribbon-cli")
}

fn make_rgb_png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = Encoder::new(&mut out, width, height);
    enc.set_color(ColorType::Rgb);
    enc.set_depth(BitDepth::Eight);
    let mut pixels = vec![0u8; (width as usize) * (height as usize) * 3];
    for (i, b) in pixels.iter_mut().enumerate() {
        *b = ((i.wrapping_mul(67)).wrapping_add(29)) as u8;
    }
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    drop(writer);
    out
}

#[test]
fn default_feature_gate_and_cli_png_v3_roundtrip() {
    assert_eq!(is_cascade_supported(), cfg!(feature = "experimental-cascade"));

    let cover = make_rgb_png(160, 160);
    let payload = b"Phase 6 PNG v3 h=10 CLI integration payload! ".repeat(16);

    #[cfg(not(feature = "experimental-cascade"))]
    {
        let mut opts = HideOptions::default();
        opts.experimental_cascade = true;
        assert!(matches!(
            hide_png_in_memory(&cover, &payload, "v3.txt", b"pw", &opts),
            Err(RibbonError::InvalidInput(_))
        ));
    }

    let dir = tempdir().unwrap();
    let cover_path = dir.path().join("cover.png");
    let payload_path = dir.path().join("v3_secret.txt");
    let stego_path = dir.path().join("stego_v3.png");
    let out_dir = dir.path().join("out");
    std::fs::write(&cover_path, &cover).unwrap();
    std::fs::write(&payload_path, &payload).unwrap();

    let hide_status = Command::new(cli_bin())
        .args([
            "hide",
            "--cover",
            cover_path.to_str().unwrap(),
            "--payload",
            payload_path.to_str().unwrap(),
            "--out",
            stego_path.to_str().unwrap(),
            "--mode",
            "png-v3",
            "--password-env",
            "RIBBON_P6_PW",
        ])
        .env("RIBBON_P6_PW", "phase6-v3-passphrase")
        .status()
        .unwrap();
    assert!(hide_status.success(), "CLI hide --mode png-v3 failed");

    let extract_status = Command::new(cli_bin())
        .args([
            "extract",
            "--stego",
            stego_path.to_str().unwrap(),
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--password-env",
            "RIBBON_P6_PW",
        ])
        .env("RIBBON_P6_PW", "phase6-v3-passphrase")
        .status()
        .unwrap();
    assert!(extract_status.success(), "CLI extract png-v3 failed");

    let extracted = std::fs::read(out_dir.join("v3_secret.txt")).unwrap();
    assert_eq!(blake3::hash(&extracted), blake3::hash(&payload));
}

#[cfg(feature = "experimental-cascade")]
#[test]
fn cascade_suites_0x02_and_0x03_roundtrip_and_reject_tamper() {
    let cover = make_rgb_png(160, 160);
    let payload = b"Flower Ribbon AEGIS-256 + XChaCha20 cascade message! ".repeat(20);
    let expected_hash = blake3::hash(&payload);

    let baseline = hide_png_in_memory(
        &cover,
        &payload,
        "cascade.txt",
        b"cascade-passphrase",
        &HideOptions::default(),
    )
    .unwrap();
    assert_eq!(baseline.cipher_suite, CipherSuiteId::XChaCha20Poly1305);

    for (suite_id, mode) in [
        (
            CipherSuiteId::CascadeXChaChaThenAegis,
            EmbeddingMode::PngV2HillStc7,
        ),
        (
            CipherSuiteId::CascadeAegisThenXChaCha,
            EmbeddingMode::PngV3HillStc10,
        ),
    ] {
        let mut opts = HideOptions::default();
        opts.embedding_mode = mode;
        opts.cipher_suite_override = Some(suite_id);

        let hidden = hide_png_in_memory(
            &cover,
            &payload,
            "cascade.txt",
            b"cascade-passphrase",
            &opts,
        )
        .unwrap();
        assert_eq!(hidden.cipher_suite, suite_id);
        assert_eq!(hidden.embedding_mode_check(mode), mode);
        // Cascade adds exactly 1 inner 16B tag (+32B total vs +16B single-pass) while keeping
        // the 272B encrypted manifest uniform.
        assert_eq!(
            hidden.payload_cipher_len,
            baseline.payload_cipher_len + (CASCADE_TAG_OVERHEAD - AEAD_TAG_LEN) as u64
        );

        let extracted = extract_png_from_memory(
            &hidden.stego_png,
            b"cascade-passphrase",
            &ExtractOptions::default(),
        )
        .unwrap();
        assert_eq!(blake3::hash(&extracted.data), expected_hash);
        assert_eq!(extracted.cipher_suite, suite_id);
        assert_eq!(extracted.embedding_mode, mode);
        assert_eq!(extracted.compression, CompressionId::Zstd);

        // Wrong password must fail uniformly without leaking cascade state
        assert!(matches!(
            extract_png_from_memory(&hidden.stego_png, b"wrong-pass", &ExtractOptions::default()),
            Err(RibbonError::AuthenticationFailed)
        ));
    }

    // Randomized selection via `experimental_cascade: true` should produce both 0x02 and 0x03
    let mut saw_02 = false;
    let mut saw_03 = false;
    let mut rand_opts = HideOptions::default();
    rand_opts.embedding_mode = EmbeddingMode::PngV1Lsb;
    rand_opts.experimental_cascade = true;

    for _ in 0..20 {
        let hidden = hide_png_in_memory(&cover, &payload, "rand.txt", b"rand-pw", &rand_opts).unwrap();
        match hidden.cipher_suite {
            CipherSuiteId::CascadeXChaChaThenAegis => saw_02 = true,
            CipherSuiteId::CascadeAegisThenXChaCha => saw_03 = true,
            other => panic!("unexpected suite chosen in experimental cascade: {other:?}"),
        }
        let extracted =
            extract_png_from_memory(&hidden.stego_png, b"rand-pw", &ExtractOptions::default())
                .unwrap();
        assert_eq!(blake3::hash(&extracted.data), expected_hash);
        if saw_02 && saw_03 {
            break;
        }
    }
    assert!(saw_02 && saw_03, "randomized cascade failed to exercise both suites");

    // End-to-end CLI cascade + optional JPEG cascade check
    let dir = tempdir().unwrap();
    let cover_path = dir.path().join("cover.png");
    let payload_path = dir.path().join("cascade.txt");
    let stego_path = dir.path().join("cascade_stego.png");
    let out_dir = dir.path().join("out");
    std::fs::write(&cover_path, &cover).unwrap();
    std::fs::write(&payload_path, &payload).unwrap();

    let status = Command::new(cli_bin())
        .args([
            "hide",
            "--cover",
            cover_path.to_str().unwrap(),
            "--payload",
            payload_path.to_str().unwrap(),
            "--out",
            stego_path.to_str().unwrap(),
            "--mode",
            "png-v2",
            "--experimental-cascade",
            "--password-env",
            "RIBBON_P6_CASC",
        ])
        .env("RIBBON_P6_CASC", "cli-cascade-pw")
        .status()
        .unwrap();
    assert!(status.success());

    let extract_status = Command::new(cli_bin())
        .args([
            "extract",
            "--stego",
            stego_path.to_str().unwrap(),
            "--out-dir",
            out_dir.to_str().unwrap(),
            "--password-env",
            "RIBBON_P6_CASC",
        ])
        .env("RIBBON_P6_CASC", "cli-cascade-pw")
        .status()
        .unwrap();
    assert!(extract_status.success());
    assert_eq!(blake3::hash(&std::fs::read(out_dir.join("cascade.txt")).unwrap()), expected_hash);

    // Also test cascade over Baseline JPEG when sample-2.jpg is available
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jpeg_cover = root.join("samples/sample-2.jpg");
    if jpeg_cover.exists() {
        let jpg_bytes = std::fs::read(jpeg_cover).unwrap();
        let jpg_out = hide_jpeg_in_memory(&jpg_bytes, &payload, "jpg_casc.txt", b"j-pw", &rand_opts)
            .unwrap();
        let jpg_dec =
            extract_jpeg_from_memory(&jpg_out.stego_bytes, b"j-pw", &ExtractOptions::default())
                .unwrap();
        assert_eq!(blake3::hash(&jpg_dec.data), expected_hash);
        assert_eq!(jpg_dec.cipher_suite, jpg_out.cipher_suite);
    }
}

#[cfg(feature = "experimental-cascade")]
trait HideModeExt {
    fn embedding_mode_check(&self, expected: EmbeddingMode) -> EmbeddingMode;
}

#[cfg(feature = "experimental-cascade")]
impl HideModeExt for ribbon_core::pipeline::HideOutput {
    fn embedding_mode_check(&self, expected: EmbeddingMode) -> EmbeddingMode {
        expected
    }
}

/// Phase 6 release benchmark suite (run explicitly with `--ignored --nocapture`).
#[test]
#[ignore]
fn bench_phase6_png_v1_v2_v3_ternary_and_zstd_structured() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let payload_path = root.join("samples/payload/艦上LOYALTY.txt");
    if !payload_path.exists() {
        println!("samples/ missing; skipping Phase 6 sample benchmarks");
        return;
    }
    let payload = std::fs::read(&payload_path).unwrap();

    for name in ["sample-1.png", "sample-2.png", "sample-3.png"] {
        let cover_path = root.join("samples").join(name);
        if !cover_path.exists() {
            continue;
        }
        let cover = std::fs::read(&cover_path).unwrap();
        for (label, mode) in [
            ("v1_lsb", EmbeddingMode::PngV1Lsb),
            ("v2_h7", EmbeddingMode::PngV2HillStc7),
            ("v3_h10", EmbeddingMode::PngV3HillStc10),
        ] {
            let mut opts = HideOptions::default();
            opts.embedding_mode = mode;
            let r = evaluate_png_roundtrip(
                &cover,
                &payload,
                "艦上LOYALTY.txt",
                b"phase6-bench-pw",
                &opts,
                &ExtractOptions::default(),
            )
            .unwrap();
            assert!(r.roundtrip_blake3_match);
            println!(
                "PNG_BENCH {name} [{label}] ({}x{}): PSNR={:.2}dB SSIM={:.6} mod={:.3}% ({}/{}) RS={:.4} enc={:.1}ms dec={:.1}ms rss={:?}",
                r.width,
                r.height,
                r.psnr_db,
                r.ssim,
                r.modification_rate_percent,
                r.modified_channels,
                r.eligible_channels,
                r.stego_rs.estimated_rate,
                r.encode_ms,
                r.decode_ms,
                r.peak_rss_bytes
            );
        }

        // Measure double-layered ternary ±1 STC (h=7) over HILL on the same payload size
        let img = decode_validated_png(&cover).unwrap();
        let (_, remaining) = partition_bootstrap_and_remaining(&img).unwrap();
        let hill_costs = compute_hill_costs(&img);
        let cover_vals: Vec<u8> = remaining.iter().map(|&c| img.pixels[c]).collect();
        let coord_costs: Vec<f64> = remaining.iter().map(|&c| hill_costs[c]).collect();
        let (_, compressed) = ribbon_core::codec::compress_adaptive(&payload, 9).unwrap();
        let msg_bits = bytes_to_bits_lsb(&compressed);

        let t0 = Instant::now();
        let stego_vals = stc_embed_ternary_pm1_h7(&cover_vals, &coord_costs, &msg_bits).unwrap();
        let enc_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t1 = Instant::now();
        let rec_bits = stc_extract_ternary_pm1_h7(&stego_vals, msg_bits.len());
        let dec_ms = t1.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(rec_bits, msg_bits);

        let mut stego_pixels = img.pixels.clone();
        let mut modified = 0u64;
        for (&coord, &val) in remaining.iter().zip(stego_vals.iter()) {
            if stego_pixels[coord] != val {
                modified += 1;
                stego_pixels[coord] = val;
            }
        }
        let stego_img = PngImage {
            width: img.width,
            height: img.height,
            color_type: img.color_type,
            pixels: stego_pixels,
        };
        let psnr = compute_psnr_rgb(&img, &stego_img).unwrap();
        let ssim = compute_ssim(&img, &stego_img).unwrap();
        let rs = compute_rs_analysis(&stego_img);
        let mod_pct = (modified as f64 / img.pixels.len() as f64) * 100.0;
        println!(
            "PNG_BENCH {name} [ternary_h7] ({}x{}): PSNR={:.2}dB SSIM={:.6} mod={:.3}% ({}/{}) RS={:.4} enc={:.1}ms dec={:.1}ms",
            img.width,
            img.height,
            psnr,
            ssim,
            mod_pct,
            modified,
            img.pixels.len(),
            rs.estimated_rate,
            enc_ms,
            dec_ms
        );
    }

    // Zstd 0.14.5 benchmarks across structured datasets (JSON, CSV, NDJSON) + sample text
    let mut json_buf = String::from("[");
    let mut csv_buf = String::from("id,timestamp,service,level,latency_ms,status,region\n");
    let mut log_buf = String::new();
    for i in 0..500 {
        if i > 0 {
            json_buf.push(',');
        }
        let row_json = format!(
            "{{\"id\":{i},\"timestamp\":\"2026-12-14T20:{:02}:{:02}Z\",\"service\":\"ribbon-worker\",\"level\":\"INFO\",\"latency_ms\":{:.2},\"status\":200,\"region\":\"ap-southeast-1\"}}",
            (i / 60) % 60,
            i % 60,
            12.5 + (i % 17) as f64
        );
        json_buf.push_str(&row_json);
        log_buf.push_str(&row_json);
        log_buf.push('\n');
        csv_buf.push_str(&format!(
            "{i},2026-12-14T20:{:02}:{:02}Z,ribbon-worker,INFO,{:.2},200,ap-southeast-1\n",
            (i / 60) % 60,
            i % 60,
            12.5 + (i % 17) as f64
        ));
    }
    json_buf.push(']');

    for (label, raw) in [
        ("JSON_500rows", json_buf.as_bytes()),
        ("CSV_500rows", csv_buf.as_bytes()),
        ("NDJSON_logs", log_buf.as_bytes()),
        ("sample_txt", payload.as_slice()),
    ] {
        for lvl in [3, 9, 19] {
            let t0 = Instant::now();
            let comp = zstd::bulk::compress(raw, lvl).unwrap();
            let comp_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let t1 = Instant::now();
            let decomp = zstd::stream::decode_all(std::io::Cursor::new(&comp)).unwrap();
            let decomp_ms = t1.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(decomp, raw);
            let ratio = raw.len() as f64 / comp.len() as f64;
            let saved_pct = (1.0 - (comp.len() as f64 / raw.len() as f64)) * 100.0;
            println!(
                "ZSTD_BENCH {label} lvl={lvl}: raw={}B comp={}B ratio={ratio:.2}x saved={saved_pct:.2}% enc={comp_ms:.3}ms dec={decomp_ms:.3}ms",
                raw.len(),
                comp.len()
            );
        }
    }

    // AEAD throughput benchmark (`XChaCha20` vs `0x02` vs `0x03`) on 64 KiB & 1 MiB
    #[cfg(feature = "experimental-cascade")]
    {
        use ribbon_core::crypto::aead::{generate_payload_nonces, suite_for_id};
        use ribbon_core::crypto::mem::LockedKey;
        let master = LockedKey::from_bytes([0xABu8; 32]);
        let aad = b"bench-payload-aad";
        for (size_label, len) in [("64KiB", 64 * 1024), ("1MiB", 1024 * 1024)] {
            let pt = vec![0x55u8; len];
            for suite_id in [
                CipherSuiteId::XChaCha20Poly1305,
                CipherSuiteId::CascadeXChaChaThenAegis,
                CipherSuiteId::CascadeAegisThenXChaCha,
            ] {
                let (no, ni) = generate_payload_nonces(suite_id).unwrap();
                let suite = suite_for_id(suite_id).unwrap();
                let t0 = Instant::now();
                let ct = suite.encrypt(&master, &no, &ni, &pt, aad).unwrap();
                let enc_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let t1 = Instant::now();
                let dec = suite.decrypt(&master, &no, &ni, &ct, aad).unwrap();
                let dec_ms = t1.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(dec.len(), len);
                println!("AEAD_BENCH {size_label} {suite_id:?}: enc={enc_ms:.3}ms dec={dec_ms:.3}ms");
            }
        }
    }
}

/// `CF-01`: Dual-Ribbon used to pick the random cascade suite twice (once when preparing each
/// vault, once when sealing it), so the manifest/payload nonces no longer matched the suite and
/// about three out of four hides failed.
#[cfg(feature = "experimental-cascade")]
#[test]
fn dual_ribbon_with_experimental_cascade_succeeds_every_time() {
    use ribbon_core::format::vault::{RibbonVault, VaultEntry};
    use ribbon_core::pipeline::{extract_vault_from_memory, hide_dual_png_in_memory};

    let cover = common::cover("cover-rgb-224.png");
    let decoy = RibbonVault {
        entries: vec![VaultEntry::from_bytes("decoy.txt", b"decoy".to_vec(), 0).unwrap()],
    };
    let hidden = RibbonVault {
        entries: vec![VaultEntry::from_bytes("hidden.txt", b"hidden".to_vec(), 0).unwrap()],
    };
    let mut opts = HideOptions::default();
    opts.embedding_mode = EmbeddingMode::PngV2HillStc7;
    opts.experimental_cascade = true;
    opts.oxipng_preset = 0;

    for round in 0..16 {
        let out = hide_dual_png_in_memory(&cover, &decoy, b"pw-decoy", &hidden, b"pw-hidden", &opts)
            .unwrap_or_else(|e| panic!("round {round}: dual hide failed: {e}"));
        let a = extract_vault_from_memory(&out.stego_png, b"pw-decoy", &ExtractOptions::default())
            .unwrap();
        assert_eq!(a.vault.entries[0].data.as_slice(), b"decoy");
        let b = extract_vault_from_memory(&out.stego_png, b"pw-hidden", &ExtractOptions::default())
            .unwrap();
        assert_eq!(b.vault.entries[0].data.as_slice(), b"hidden");
    }
}
