//! End-to-end quantitative evaluation report aggregating fidelity, steganalysis,
//! file-size deltas, throughput timings, peak RSS, and BLAKE3 round-trip verification.

use std::time::Instant;

use ribbon_core::carrier::StealthBudgetTier;
use ribbon_core::carrier::jpeg::decode_validated_jpeg;
use ribbon_core::carrier::png::decode_validated_png;
use ribbon_core::codec::CompressionId;
use ribbon_core::error::{Result, RibbonError};
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, extract_jpeg_from_memory, extract_png_from_memory,
    hide_jpeg_in_memory, hide_png_in_memory,
};

use crate::psnr::compute_psnr_rgb;
use crate::ssim::compute_ssim;
use crate::steganalysis::{
    ChiSquareResult, RsResult, compute_chi_square_pov, compute_rs_analysis,
};

/// Complete quantitative evaluation report for a cover/stego PNG pair.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalReport {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Original cover PNG file size in bytes.
    pub cover_file_bytes: usize,
    /// Intermediate stego PNG size before `oxipng`.
    pub pre_oxipng_bytes: usize,
    /// Final stego PNG file size after `oxipng`.
    pub stego_file_bytes: usize,
    /// Signed file-size difference (`stego_file_bytes - cover_file_bytes`).
    pub size_delta_bytes: i64,
    /// Percentage file-size difference relative to `cover_file_bytes`.
    pub size_delta_percent: f64,
    /// Original uncompressed payload size in bytes.
    pub payload_raw_bytes: usize,
    /// Encrypted Region 3 ciphertext size in bytes.
    pub payload_cipher_bytes: u64,
    /// Compression algorithm used.
    pub compression: CompressionId,
    /// Embedding density in bits per eligible pixel (`bpp`).
    pub bpp: f64,
    /// Stealth budget tier.
    pub budget_tier: StealthBudgetTier,
    /// Number of RGB sub-channels modified by `±1`.
    pub modified_channels: u64,
    /// Total eligible RGB sub-channels.
    pub eligible_channels: u64,
    /// Percentage of eligible channels altered (`modified_channels / eligible_channels * 100`).
    pub modification_rate_percent: f64,
    /// RGB PSNR in decibels (`f64::INFINITY` if identical).
    pub psnr_db: f64,
    /// Luminance SSIM (`0.0..=1.0`).
    pub ssim: f64,
    /// Chi-Square PoV metrics on the cover image.
    pub cover_chi_square: ChiSquareResult,
    /// Chi-Square PoV metrics on the stego image.
    pub stego_chi_square: ChiSquareResult,
    /// RS Steganalysis metrics on the cover image.
    pub cover_rs: RsResult,
    /// RS Steganalysis metrics on the stego image.
    pub stego_rs: RsResult,
    /// End-to-end encode latency in milliseconds.
    pub encode_ms: f64,
    /// End-to-end decode latency in milliseconds.
    pub decode_ms: f64,
    /// Current process peak working-set RSS in bytes (when supported by OS).
    pub peak_rss_bytes: Option<u64>,
    /// Confirms the finalized stego file re-parses as a valid PNG.
    pub format_compliant: bool,
    /// Confirms byte-for-byte BLAKE3 equality between input and extracted payload.
    pub roundtrip_blake3_match: bool,
}

/// Runs a full encode → re-parse → decode → distortion/steganalysis evaluation on a PNG cover.
pub fn evaluate_png_roundtrip(
    cover_png: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    hide_opts: &HideOptions,
    extract_opts: &ExtractOptions,
) -> Result<EvalReport> {
    Ok(evaluate_png_roundtrip_with_stego(
        cover_png,
        payload,
        filename,
        password,
        hide_opts,
        extract_opts,
    )?
    .0)
}

/// Single-pass PNG evaluation returning both [`EvalReport`] and the exact evaluated stego PNG bytes.
pub fn evaluate_png_roundtrip_with_stego(
    cover_png: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    hide_opts: &HideOptions,
    extract_opts: &ExtractOptions,
) -> Result<(EvalReport, Vec<u8>)> {
    let cover_img = decode_validated_png(cover_png)?;
    let expected_hash = blake3::hash(payload);

    let enc_start = Instant::now();
    let hidden = hide_png_in_memory(cover_png, payload, filename, password, hide_opts)?;
    let encode_ms = enc_start.elapsed().as_secs_f64() * 1000.0;

    let stego_img = decode_validated_png(&hidden.stego_png)?;

    let dec_start = Instant::now();
    let extracted = extract_png_from_memory(&hidden.stego_png, password, extract_opts)?;
    let decode_ms = dec_start.elapsed().as_secs_f64() * 1000.0;

    let actual_hash = blake3::hash(&extracted.data);
    let roundtrip_blake3_match = actual_hash == expected_hash;
    if !roundtrip_blake3_match {
        return Err(RibbonError::Crypto(
            "round-trip BLAKE3 mismatch during evaluation".into(),
        ));
    }

    let (psnr_res, ssim_res, cover_chi_square, stego_chi_square, cover_rs, stego_rs) =
        std::thread::scope(|s| {
            let h_psnr = s.spawn(|| compute_psnr_rgb(&cover_img, &stego_img));
            let h_ssim = s.spawn(|| compute_ssim(&cover_img, &stego_img));
            let h_c_chi = s.spawn(|| compute_chi_square_pov(&cover_img));
            let h_s_chi = s.spawn(|| compute_chi_square_pov(&stego_img));
            let h_c_rs = s.spawn(|| compute_rs_analysis(&cover_img));
            let h_s_rs = s.spawn(|| compute_rs_analysis(&stego_img));

            (
                h_psnr.join().expect("psnr thread panicked"),
                h_ssim.join().expect("ssim thread panicked"),
                h_c_chi.join().expect("cover chi thread panicked"),
                h_s_chi.join().expect("stego chi thread panicked"),
                h_c_rs.join().expect("cover rs thread panicked"),
                h_s_rs.join().expect("stego rs thread panicked"),
            )
        });
    let psnr_db = psnr_res?;
    let ssim = ssim_res?;

    let cover_file_bytes = cover_png.len();
    let stego_file_bytes = hidden.stego_png.len();
    let size_delta_bytes = stego_file_bytes as i64 - cover_file_bytes as i64;
    let size_delta_percent = if cover_file_bytes == 0 {
        0.0
    } else {
        (size_delta_bytes as f64 / cover_file_bytes as f64) * 100.0
    };
    let modification_rate_percent = if hidden.stats.eligible_channels == 0 {
        0.0
    } else {
        (hidden.stats.modified_channels as f64 / hidden.stats.eligible_channels as f64) * 100.0
    };

    let report = EvalReport {
        width: hidden.stats.width,
        height: hidden.stats.height,
        cover_file_bytes,
        pre_oxipng_bytes: hidden.stats.pre_oxipng_bytes,
        stego_file_bytes,
        size_delta_bytes,
        size_delta_percent,
        payload_raw_bytes: payload.len(),
        payload_cipher_bytes: hidden.payload_cipher_len,
        compression: hidden.compression,
        bpp: hidden.stats.bpp,
        budget_tier: hidden.stats.budget_tier,
        modified_channels: hidden.stats.modified_channels,
        eligible_channels: hidden.stats.eligible_channels,
        modification_rate_percent,
        psnr_db,
        ssim,
        cover_chi_square,
        stego_chi_square,
        cover_rs,
        stego_rs,
        encode_ms,
        decode_ms,
        peak_rss_bytes: current_peak_rss_bytes(),
        format_compliant: true,
        roundtrip_blake3_match,
    };

    Ok((report, hidden.stego_png))
}

/// Quantitative evaluation report for a Baseline JPEG round-trip.
#[derive(Debug, Clone, PartialEq)]
pub struct JpegEvalReport {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Cover JPEG file size in bytes.
    pub cover_file_bytes: usize,
    /// Stego JPEG file size in bytes.
    pub stego_file_bytes: usize,
    /// Signed file-size delta (`stego - cover`).
    pub size_delta_bytes: i64,
    /// Percentage file-size delta.
    pub size_delta_percent: f64,
    /// Original uncompressed payload size in bytes.
    pub payload_raw_bytes: usize,
    /// Encrypted Region 3 ciphertext size in bytes.
    pub payload_cipher_bytes: u64,
    /// Compression algorithm used.
    pub compression: CompressionId,
    /// Embedding rate in bits per non-zero luminance AC coefficient (`bpnzAC`).
    pub bpnzac: f64,
    /// Stealth budget tier.
    pub budget_tier: StealthBudgetTier,
    /// Count of modified luminance AC coefficients.
    pub modified_ac_coeffs: u64,
    /// Count of dry (`|AC| >= 2`) luminance AC coefficients.
    pub dry_ac_coeffs: u64,
    /// Percentage of dry AC coefficients altered.
    pub modification_rate_percent: f64,
    /// Confirms all `APP0`–`APP15` (JFIF/EXIF/ICC) segments were preserved verbatim.
    pub app_segments_preserved: bool,
    /// End-to-end encode latency in milliseconds.
    pub encode_ms: f64,
    /// End-to-end decode latency in milliseconds.
    pub decode_ms: f64,
    /// Peak working-set RSS in bytes (when supported by OS).
    pub peak_rss_bytes: Option<u64>,
    /// Confirms the stego JPEG re-parses as a valid Baseline JPEG.
    pub format_compliant: bool,
    /// Confirms byte-for-byte BLAKE3 equality between input and extracted payload.
    pub roundtrip_blake3_match: bool,
}

/// Runs a full encode → re-parse → decode evaluation on a Baseline JPEG cover.
pub fn evaluate_jpeg_roundtrip(
    cover_jpeg: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    hide_opts: &HideOptions,
    extract_opts: &ExtractOptions,
) -> Result<JpegEvalReport> {
    Ok(evaluate_jpeg_roundtrip_with_stego(
        cover_jpeg,
        payload,
        filename,
        password,
        hide_opts,
        extract_opts,
    )?
    .0)
}

/// Single-pass Baseline JPEG evaluation returning both [`JpegEvalReport`] and stego JPEG bytes.
pub fn evaluate_jpeg_roundtrip_with_stego(
    cover_jpeg: &[u8],
    payload: &[u8],
    filename: &str,
    password: &[u8],
    hide_opts: &HideOptions,
    extract_opts: &ExtractOptions,
) -> Result<(JpegEvalReport, Vec<u8>)> {
    let expected_hash = blake3::hash(payload);

    let enc_start = Instant::now();
    let hidden = hide_jpeg_in_memory(cover_jpeg, payload, filename, password, hide_opts)?;
    let encode_ms = enc_start.elapsed().as_secs_f64() * 1000.0;

    let _ = decode_validated_jpeg(&hidden.stego_bytes)?;

    let dec_start = Instant::now();
    let extracted = extract_jpeg_from_memory(&hidden.stego_bytes, password, extract_opts)?;
    let decode_ms = dec_start.elapsed().as_secs_f64() * 1000.0;

    let roundtrip_blake3_match = blake3::hash(&extracted.data) == expected_hash;
    if !roundtrip_blake3_match {
        return Err(RibbonError::Crypto(
            "JPEG round-trip BLAKE3 mismatch during evaluation".into(),
        ));
    }

    let cover_file_bytes = cover_jpeg.len();
    let stego_file_bytes = hidden.stego_bytes.len();
    let size_delta_bytes = stego_file_bytes as i64 - cover_file_bytes as i64;
    let size_delta_percent = if cover_file_bytes == 0 {
        0.0
    } else {
        (size_delta_bytes as f64 / cover_file_bytes as f64) * 100.0
    };
    let modification_rate_percent = if hidden.stats.eligible_channels == 0 {
        0.0
    } else {
        (hidden.stats.modified_channels as f64 / hidden.stats.eligible_channels as f64) * 100.0
    };
    let app_segments_preserved =
        extract_app_segments(cover_jpeg) == extract_app_segments(&hidden.stego_bytes);

    let report = JpegEvalReport {
        width: hidden.stats.width,
        height: hidden.stats.height,
        cover_file_bytes,
        stego_file_bytes,
        size_delta_bytes,
        size_delta_percent,
        payload_raw_bytes: payload.len(),
        payload_cipher_bytes: hidden.payload_cipher_len,
        compression: hidden.compression,
        bpnzac: hidden.stats.bpp,
        budget_tier: hidden.stats.budget_tier,
        modified_ac_coeffs: hidden.stats.modified_channels,
        dry_ac_coeffs: hidden.stats.eligible_channels,
        modification_rate_percent,
        app_segments_preserved,
        encode_ms,
        decode_ms,
        peak_rss_bytes: current_peak_rss_bytes(),
        format_compliant: true,
        roundtrip_blake3_match,
    };

    Ok((report, hidden.stego_bytes))
}

/// Extracts all JPEG `APP0`–`APP15` (`0xFFE0`–`0xFFEF`) marker payloads for verbatim comparison.
#[must_use]
pub fn extract_app_segments(bytes: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut segments = Vec::new();
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return segments;
    }
    let mut pos = 2usize;
    while pos + 1 < bytes.len() {
        if bytes[pos] != 0xFF {
            pos += 1;
            continue;
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let marker = bytes[pos];
        pos += 1;
        if marker == 0x00 || marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            if marker == 0xD9 {
                break;
            }
            continue;
        }
        if marker == 0xDA || pos + 2 > bytes.len() {
            break;
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[pos], bytes[pos + 1]]));
        if seg_len < 2 || pos + seg_len > bytes.len() {
            break;
        }
        if (0xE0..=0xEF).contains(&marker) {
            segments.push((marker, bytes[pos + 2..pos + seg_len].to_vec()));
        }
        pos += seg_len;
    }
    segments
}

#[cfg(windows)]
fn current_peak_rss_bytes() -> Option<u64> {
    use core::mem::size_of;
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        PageFaultCount: 0,
        PeakWorkingSetSize: 0,
        WorkingSetSize: 0,
        QuotaPeakPagedPoolUsage: 0,
        QuotaPagedPoolUsage: 0,
        QuotaPeakNonPagedPoolUsage: 0,
        QuotaNonPagedPoolUsage: 0,
        PagefileUsage: 0,
        PeakPagefileUsage: 0,
    };
    // SAFETY: `counters` is initialized with exact `cb` size for the current process handle.
    let ok = unsafe {
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) != 0
    };
    if ok {
        Some(counters.PeakWorkingSetSize as u64)
    } else {
        None
    }
}

#[cfg(not(windows))]
fn current_peak_rss_bytes() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use png::{BitDepth, ColorType, Encoder};
    use ribbon_core::carrier::StealthBudgetTier;
    use ribbon_core::pipeline::{ExtractOptions, HideOptions};

    use super::{
        evaluate_jpeg_roundtrip_with_stego, evaluate_png_roundtrip,
        evaluate_png_roundtrip_with_stego,
    };

    fn make_textured_rgb_png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = Encoder::new(&mut out, w, h);
        enc.set_color(ColorType::Rgb);
        enc.set_depth(BitDepth::Eight);
        let mut data = vec![0u8; (w as usize) * (h as usize) * 3];
        for (i, b) in data.iter_mut().enumerate() {
            *b = ((i.wrapping_mul(41)).wrapping_add(19)) as u8;
        }
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(&data).unwrap();
        drop(writer);
        out
    }

    #[test]
    fn synthetic_roundtrip_eval_reports_high_fidelity_and_rss() {
        let cover = make_textured_rgb_png(128, 128);
        let payload = b"Quantitative evaluation benchmark test payload. ".repeat(16);
        let report = evaluate_png_roundtrip(
            &cover,
            &payload,
            "bench.txt",
            b"eval-pass",
            &HideOptions::default(),
            &ExtractOptions::default(),
        )
        .unwrap();

        assert!(report.format_compliant);
        assert!(report.roundtrip_blake3_match);
        assert!(report.psnr_db > 55.0, "psnr was {}", report.psnr_db);
        assert!(report.ssim > 0.999, "ssim was {}", report.ssim);
        assert_eq!(report.budget_tier, StealthBudgetTier::Yellow);
        // Peak RSS is only measured on Windows (`GetProcessMemoryInfo`); elsewhere it is `None`.
        assert_eq!(report.peak_rss_bytes.is_some(), cfg!(windows));
    }

    #[test]
    fn real_sample_images_benchmark_when_present() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let payload_path = root.join("samples/payload/艦上LOYALTY.txt");
        if !payload_path.exists() {
            eprintln!("SKIPPED: samples/ not present, this test checked nothing");
            return;
        }
        let payload = std::fs::read(&payload_path).unwrap();

        for name in ["sample-1.png", "sample-2.png", "sample-3.png"] {
            let cover_path = root.join("samples").join(name);
            let cover = std::fs::read(&cover_path).unwrap();
            let r = evaluate_png_roundtrip(
                &cover,
                &payload,
                "艦上LOYALTY.txt",
                b"sample-benchmark-key",
                &HideOptions::default(),
                &ExtractOptions::default(),
            )
            .unwrap();
            assert!(r.roundtrip_blake3_match);
            assert!(r.format_compliant);
            assert_eq!(r.budget_tier, StealthBudgetTier::Green);
            println!(
                "{name} ({}x{}): cover={}B stego={}B (pre_oxi={}B, delta={:+}B / {:+.2}%), bpp={:.4} ({:?}), mod={:.3}%, PSNR={:.2} dB, SSIM={:.6}, PoV_p={:.4}->{:.4}, RS_p={:.4}->{:.4}, enc={:.1}ms dec={:.1}ms",
                r.width,
                r.height,
                r.cover_file_bytes,
                r.stego_file_bytes,
                r.pre_oxipng_bytes,
                r.size_delta_bytes,
                r.size_delta_percent,
                r.bpp,
                r.budget_tier,
                r.modification_rate_percent,
                r.psnr_db,
                r.ssim,
                r.cover_chi_square.p_value,
                r.stego_chi_square.p_value,
                r.cover_rs.estimated_rate,
                r.stego_rs.estimated_rate,
                r.encode_ms,
                r.decode_ms,
            );
        }
    }

    #[test]
    fn single_pass_eval_with_stego_returns_matching_bytes() {
        let cover = make_textured_rgb_png(128, 128);
        let payload = b"Single-pass eval stego consistency payload.".repeat(6);
        let (report, stego_png) = evaluate_png_roundtrip_with_stego(
            &cover,
            &payload,
            "single_pass.txt",
            b"eval-pass",
            &HideOptions::default(),
            &ExtractOptions::default(),
        )
        .unwrap();
        assert_eq!(stego_png.len(), report.stego_file_bytes);
        assert!(report.roundtrip_blake3_match);

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sample_jpg = root.join("samples/sample-3.jpg");
        if sample_jpg.exists() {
            let jpg_bytes = std::fs::read(&sample_jpg).unwrap();
            let (jreport, stego_jpg) = evaluate_jpeg_roundtrip_with_stego(
                &jpg_bytes,
                &payload,
                "single_pass.txt",
                b"eval-pass",
                &HideOptions::default(),
                &ExtractOptions::default(),
            )
            .unwrap();
            assert_eq!(stego_jpg.len(), jreport.stego_file_bytes);
            assert!(jreport.app_segments_preserved);
            assert!(jreport.roundtrip_blake3_match);
        }
    }
}
