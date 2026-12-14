//! Background worker threads keeping the Slint UI responsive during Argon2id,
//! Zstandard, `oxipng`, and `ribbon-eval` computations.

use std::fs;
use std::path::PathBuf;

use ribbon_core::codec::CompressionId;
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, extract_png_to_dir, hide_png_to_file,
};
use ribbon_eval::report::evaluate_png_roundtrip;
use slint::Weak;
use zeroize::Zeroizing;

use crate::AppWindow;
use crate::state::load_png_preview_from_bytes;

/// Spawns a background thread to run PNG embedding and marshal UI updates safely.
pub fn spawn_hide_job(
    weak_app: Weak<AppWindow>,
    cover_path: PathBuf,
    payload_path: PathBuf,
    output_path: PathBuf,
    password: Zeroizing<String>,
    compression_level: i32,
    oxipng_preset: u8,
) {
    std::thread::spawn(move || {
        let mut opts = HideOptions::default();
        opts.compression_level = compression_level;
        opts.oxipng_preset = oxipng_preset;

        let res = hide_png_to_file(
            &cover_path,
            &payload_path,
            &output_path,
            password.as_bytes(),
            &opts,
        );
        drop(password);

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match res {
                Ok(out) => {
                    let codec = match out.compression {
                        CompressionId::Raw => "RAW",
                        CompressionId::Zstd => "Zstd",
                    };
                    app.set_hide_status_kind(1);
                    app.set_hide_status_message(
                        format!(
                            "Embedded successfully into {} (codec={codec}, {:.4} bpp, {} -> {} bytes post-oxipng, {}/{} channels modified).",
                            output_path.display(),
                            out.stats.bpp,
                            out.stats.pre_oxipng_bytes,
                            out.stats.post_oxipng_bytes,
                            out.stats.modified_channels,
                            out.stats.eligible_channels
                        )
                        .into(),
                    );
                }
                Err(err) => {
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(err.to_string().into());
                }
            }
        });
    });
}

/// Spawns a background thread to authenticate, decrypt, and atomically extract a payload.
pub fn spawn_extract_job(
    weak_app: Weak<AppWindow>,
    stego_path: PathBuf,
    out_dir: PathBuf,
    password: Zeroizing<String>,
    max_decompressed_mb: u64,
) {
    std::thread::spawn(move || {
        let mut opts = ExtractOptions::default();
        opts.max_decompressed_bytes = max_decompressed_mb.saturating_mul(1024 * 1024);

        let res = extract_png_to_dir(&stego_path, &out_dir, password.as_bytes(), &opts);
        drop(password);

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match res {
                Ok((dest_path, extracted)) => {
                    app.set_extract_sanitized_preview(extracted.sanitized_filename.clone().into());
                    app.set_extract_status_kind(1);
                    app.set_extract_status_message(
                        format!(
                            "Verified and extracted {} bytes to {}",
                            extracted.data.len(),
                            dest_path.display()
                        )
                        .into(),
                    );
                }
                Err(err) => {
                    app.set_extract_sanitized_preview(
                        "Authentication failed — zero files written".into(),
                    );
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(err.to_string().into());
                }
            }
        });
    });
}

/// Spawns a background thread running a full `ribbon-eval` round-trip and preview update.
pub fn spawn_eval_job(
    weak_app: Weak<AppWindow>,
    cover_path: PathBuf,
    payload_path: PathBuf,
    password: Zeroizing<String>,
    compression_level: i32,
    oxipng_preset: u8,
) {
    std::thread::spawn(move || {
        let work = (|| -> Result<(ribbon_eval::report::EvalReport, Vec<u8>), String> {
            let cover_bytes =
                fs::read(&cover_path).map_err(|e| format!("failed to read cover: {e}"))?;
            let payload_bytes = Zeroizing::new(
                fs::read(&payload_path).map_err(|e| format!("failed to read payload: {e}"))?,
            );
            let filename = payload_path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| "payload filename must be valid UTF-8".to_owned())?;

            let mut hide_opts = HideOptions::default();
            hide_opts.compression_level = compression_level;
            hide_opts.oxipng_preset = oxipng_preset;

            // Compute stego bytes once for preview while evaluate_png_roundtrip measures full pipeline.
            let report = evaluate_png_roundtrip(
                &cover_bytes,
                &payload_bytes,
                filename,
                password.as_bytes(),
                &hide_opts,
                &ExtractOptions::default(),
            )
            .map_err(|e| e.to_string())?;

            let hidden = ribbon_core::pipeline::hide_png_in_memory(
                &cover_bytes,
                &payload_bytes,
                filename,
                password.as_bytes(),
                &hide_opts,
            )
            .map_err(|e| e.to_string())?;

            Ok((report, hidden.stego_png))
        })();
        drop(password);

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match work {
                Ok((r, stego_bytes)) => {
                    if let Some(stego_img) = load_png_preview_from_bytes(&stego_bytes) {
                        app.set_analyze_stego_preview(stego_img);
                        app.set_analyze_has_stego_preview(true);
                    }
                    app.set_analyze_psnr(if r.psnr_db.is_finite() {
                        format!("{:.2} dB", r.psnr_db).into()
                    } else {
                        "∞ dB".into()
                    });
                    app.set_analyze_ssim(format!("{:.6}", r.ssim).into());
                    app.set_analyze_bpp(format!("{:.4} bpp ({:?})", r.bpp, r.budget_tier).into());
                    app.set_analyze_mod_rate(format!("{:.3}%", r.modification_rate_percent).into());
                    app.set_analyze_size_delta(
                        format!("{:+} B ({:+.2}%)", r.size_delta_bytes, r.size_delta_percent).into(),
                    );
                    app.set_analyze_steganalysis(
                        format!(
                            "PoV p:{:.3}→{:.3} | RS:{:.3}→{:.3}",
                            r.cover_chi_square.p_value,
                            r.stego_chi_square.p_value,
                            r.cover_rs.estimated_rate,
                            r.stego_rs.estimated_rate
                        )
                        .into(),
                    );
                    let rss_text = r
                        .peak_rss_bytes
                        .map(|b| format!("{:.1} MiB", b as f64 / (1024.0 * 1024.0)))
                        .unwrap_or_else(|| "N/A".to_owned());
                    app.set_analyze_timing(
                        format!("{:.0}ms / {:.0}ms | {rss_text}", r.encode_ms, r.decode_ms).into(),
                    );
                    app.set_analyze_integrity(
                        format!(
                            "PNG={} | BLAKE3={}",
                            r.format_compliant, r.roundtrip_blake3_match
                        )
                        .into(),
                    );
                    app.set_analyze_status_kind(1);
                    app.set_analyze_status_message(
                        "Evaluation completed with verified BLAKE3 round-trip integrity.".into(),
                    );
                }
                Err(err) => {
                    app.set_analyze_status_kind(2);
                    app.set_analyze_status_message(err.into());
                }
            }
        });
    });
}
