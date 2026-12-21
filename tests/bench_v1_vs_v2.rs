//! Side-by-side `ribbon-eval` comparison: PNG v1 (±1 LSB) vs. PNG v2 (HILL + STC h=7)
//! and Baseline JPEG (UERD + Wet-Paper STC h=7).

use std::path::Path;

use ribbon_core::format::EmbeddingMode;
use ribbon_core::pipeline::{ExtractOptions, HideOptions};
use ribbon_eval::report::{evaluate_jpeg_roundtrip, evaluate_png_roundtrip};

#[test]
fn side_by_side_png_v1_vs_v2_and_jpeg_benchmarks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let payload_path = root.join("samples/payload/艦上LOYALTY.txt");
    if !payload_path.exists() {
        eprintln!("SKIPPED: samples/ not present, this test checked nothing");
        return;
    }
    let payload = std::fs::read(&payload_path).unwrap();

    for name in ["sample-1.png", "sample-2.png", "sample-3.png"] {
        let cover_path = root.join("samples").join(name);
        if !cover_path.exists() {
            continue;
        }
        let cover = std::fs::read(&cover_path).unwrap();

        let opts_v1 = HideOptions::default();
        let mut opts_v2 = HideOptions::default();
        opts_v2.embedding_mode = EmbeddingMode::PngV2HillStc7;

        let r1 = evaluate_png_roundtrip(
            &cover,
            &payload,
            "艦上LOYALTY.txt",
            b"bench-key",
            &opts_v1,
            &ExtractOptions::default(),
        )
        .unwrap();
        let r2 = evaluate_png_roundtrip(
            &cover,
            &payload,
            "艦上LOYALTY.txt",
            b"bench-key",
            &opts_v2,
            &ExtractOptions::default(),
        )
        .unwrap();

        assert!(r1.roundtrip_blake3_match && r2.roundtrip_blake3_match);
        println!(
            "BENCH {name} ({}x{}): v1 [PSNR={:.2}dB SSIM={:.6} mod={:.3}% RS={:.4} enc={:.0}ms] vs v2 [PSNR={:.2}dB SSIM={:.6} mod={:.3}% RS={:.4} enc={:.0}ms]",
            r1.width,
            r1.height,
            r1.psnr_db,
            r1.ssim,
            r1.modification_rate_percent,
            r1.stego_rs.estimated_rate,
            r1.encode_ms,
            r2.psnr_db,
            r2.ssim,
            r2.modification_rate_percent,
            r2.stego_rs.estimated_rate,
            r2.encode_ms,
        );
    }

    for name in ["sample-1.jpg", "sample-2.jpg", "sample-3.jpg"] {
        let cover_path = root.join("samples").join(name);
        if !cover_path.exists() {
            continue;
        }
        let cover = std::fs::read(&cover_path).unwrap();
        let r = evaluate_jpeg_roundtrip(
            &cover,
            &payload,
            "艦上LOYALTY.txt",
            b"bench-key",
            &HideOptions::default(),
            &ExtractOptions::default(),
        )
        .unwrap();

        assert!(r.roundtrip_blake3_match);
        assert!(r.app_segments_preserved);
        println!(
            "BENCH {name} ({}x{}): cover={}B stego={}B ({:+.2}%), bpnzAC={:.4} ({:?}), mod={:.3}% ({}/{} dry ACs), APP_ok={}, enc={:.0}ms dec={:.0}ms",
            r.width,
            r.height,
            r.cover_file_bytes,
            r.stego_file_bytes,
            r.size_delta_percent,
            r.bpnzac,
            r.budget_tier,
            r.modification_rate_percent,
            r.modified_ac_coeffs,
            r.dry_ac_coeffs,
            r.app_segments_preserved,
            r.encode_ms,
            r.decode_ms,
        );
    }
}
