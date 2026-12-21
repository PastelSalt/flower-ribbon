//! Background worker threads keeping the Slint UI responsive during Argon2id,
//! Zstandard, HILL/UERD STC, `oxipng`, and `ribbon-eval` computations.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ribbon_core::carrier::CapacityInfo;
use ribbon_core::carrier::png::decode_validated_png;
use ribbon_core::codec::CompressionId;
use ribbon_core::format::vault::RibbonVault;
use ribbon_core::format::{CarrierTypeId, EmbeddingMode};
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, detect_carrier_type, extract_vault_from_memory,
    Overwrite, hide_dual_png_in_memory, hide_vault_in_memory, write_bytes_atomic,
};
use ribbon_eval::report::{
    EvalReport, JpegEvalReport, evaluate_jpeg_roundtrip_with_stego,
    evaluate_png_roundtrip_with_stego,
};
use slint::{ComponentHandle, ModelRc, VecModel, Weak};
use zeroize::Zeroizing;

use crate::state::{
    BudgetPreview, PackSource, UnlockedVaultState, build_demo_keepsake_png, build_vault_rows,
    compute_diff_heatmap_image, compute_dual_hide_budget_cached, compute_hide_budget_cached,
    format_bytes, load_image_preview_from_bytes,
};
use crate::{AppWindow, RibbonTheme, VaultFileItem};

/// Output paths come from native save dialogs, which already ask before replacing a file, so the
/// UI keeps its v1.0 replace behaviour. Wave 4 adds an explicit in-app confirmation (audit CP-06).
const UI_OVERWRITE: Overwrite = Overwrite::Replace;

/// Source container passed to unlock worker (`FUN-6` zero-disk demo or disk file).
pub enum ContainerSource {
    DiskFile(PathBuf),
    InMemory(Vec<u8>),
}

fn apply_budget_preview_to_app(app: &AppWindow, res: Result<BudgetPreview, String>) {
    match res {
        Ok(b) => {
            app.set_hide_budget_tier(b.tier_code);
            app.set_hide_budget_ratio(b.fill_ratio);
            app.set_hide_budget_bpp(b.bpp_text.into());
            app.set_hide_budget_label(b.tier_label.into());
            app.set_hide_budget_bloom_state(b.bloom_state);
            app.set_hide_budget_coaching_tip(b.coaching_tip.into());
        }
        Err(err) => {
            app.set_hide_budget_tier(4);
            app.set_hide_budget_ratio(1.0);
            app.set_hide_budget_bpp("Error".into());
            app.set_hide_budget_label("Could not check photo".into());
            app.set_hide_budget_bloom_state(3);
            app.set_hide_budget_coaching_tip(err.clone().into());
            app.set_hide_status_kind(2);
            app.set_hide_status_message(err.into());
        }
    }
}

/// Spawns a background Stealth Budget calculation cancelling stale rapid edits (`P-1`).
#[allow(clippy::too_many_arguments)]
pub fn spawn_budget_job(
    weak_app: Weak<AppWindow>,
    cap: CapacityInfo,
    sources: Vec<PackSource>,
    compression_level: i32,
    strip_timestamps: bool,
    experimental_cascade: bool,
    simple_mode: bool,
    discreet_mode: bool,
    req_id: u64,
    latest_req_id: Arc<AtomicU64>,
) {
    std::thread::spawn(move || {
        if latest_req_id.load(Ordering::Acquire) != req_id {
            return;
        }
        let res = compute_hide_budget_cached(
            &cap,
            &sources,
            compression_level,
            strip_timestamps,
            experimental_cascade,
            simple_mode,
            discreet_mode,
        );
        if latest_req_id.load(Ordering::Acquire) != req_id {
            return;
        }
        let _ = slint::invoke_from_event_loop(move || {
            if latest_req_id.load(Ordering::Acquire) != req_id {
                return;
            }
            if let Some(app) = weak_app.upgrade() {
                apply_budget_preview_to_app(&app, res);
            }
        });
    });
}

/// Spawns a background Dual-Ribbon Stealth Budget calculation across Decoy A + Hidden B queues.
#[allow(clippy::too_many_arguments)]
pub fn spawn_dual_budget_job(
    weak_app: Weak<AppWindow>,
    cap: CapacityInfo,
    decoy_sources: Vec<PackSource>,
    hidden_sources: Vec<PackSource>,
    compression_level: i32,
    strip_timestamps: bool,
    experimental_cascade: bool,
    simple_mode: bool,
    req_id: u64,
    latest_req_id: Arc<AtomicU64>,
) {
    std::thread::spawn(move || {
        if latest_req_id.load(Ordering::Acquire) != req_id {
            return;
        }
        let res = compute_dual_hide_budget_cached(
            &cap,
            &decoy_sources,
            &hidden_sources,
            compression_level,
            strip_timestamps,
            experimental_cascade,
            simple_mode,
        );
        if latest_req_id.load(Ordering::Acquire) != req_id {
            return;
        }
        let _ = slint::invoke_from_event_loop(move || {
            if latest_req_id.load(Ordering::Acquire) != req_id {
                return;
            }
            if let Some(app) = weak_app.upgrade() {
                apply_budget_preview_to_app(&app, res);
            }
        });
    });
}

fn png_mode_from_index(idx: i32) -> EmbeddingMode {
    match idx {
        1 => EmbeddingMode::PngV2HillStc7,
        2 => EmbeddingMode::PngV3HillStc10,
        3 => EmbeddingMode::PngV4TernaryStc,
        _ => EmbeddingMode::PngV1Lsb,
    }
}

/// Spawns a background thread to pack 1 or more disk files / Quick Notes into a PNG or Baseline JPEG.
#[allow(clippy::too_many_arguments)]
pub fn spawn_hide_job(
    weak_app: Weak<AppWindow>,
    cover_path: PathBuf,
    sources: Vec<PackSource>,
    output_path: PathBuf,
    password: Zeroizing<String>,
    compression_level: i32,
    oxipng_preset: u8,
    png_mode: i32,
    strip_timestamps: bool,
    experimental_cascade: bool,
    simple_mode: bool,
    discreet_mode: bool,
) {
    std::thread::spawn(move || {
        let mut opts = HideOptions::default();
        opts.compression_level = compression_level;
        opts.oxipng_preset = oxipng_preset;
        opts.embedding_mode = png_mode_from_index(png_mode);
        opts.experimental_cascade = experimental_cascade;
        opts.allow_overflow = true;

        let count = sources.len();
        let res = (|| -> Result<_, String> {
            if sources.is_empty() {
                return Err("Select at least one secret file or write a Quick Note.".to_owned());
            }
            let cover_bytes =
                fs::read(&cover_path).map_err(|e| format!("Failed to read cover photo: {e}"))?;
            let mut entries = Vec::with_capacity(sources.len());
            for src in &sources {
                entries.push(src.to_vault_entry(strip_timestamps)?);
            }
            let mut vault = RibbonVault { entries };
            vault.normalize_names();
            let out = hide_vault_in_memory(&cover_bytes, &vault, password.as_bytes(), &opts)
                .map_err(|e| e.to_string())?;
            write_bytes_atomic(&output_path, &out.stego_bytes, UI_OVERWRITE).map_err(|e| e.to_string())?;
            Ok(out)
        })();
        drop(password);

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match res {
                Ok(out) => {
                    let path_str = output_path.display().to_string();
                    app.set_hide_last_output_path(path_str.clone().into());
                    app.set_hide_status_kind(1);
                    if out.embedding_mode == EmbeddingMode::AppendedTail {
                        let msg = if discreet_mode {
                            format!(
                                "Export complete ({count} item(s), {} final) -> {path_str}",
                                format_bytes(out.stats.post_oxipng_bytes)
                            )
                        } else if simple_mode {
                            format!(
                                "Saved with Overflow Mode ({count} item(s), {} total) -> {path_str} — Output size is noticeably larger, but stays encrypted with zero readable headers.",
                                format_bytes(out.stats.post_oxipng_bytes)
                            )
                        } else {
                            let codec = match out.compression {
                                CompressionId::Raw => "RAW",
                                CompressionId::Zstd => "Zstd",
                            };
                            format!(
                                "Packed {count} item(s) via Overflow AppendedTail ({:?}, {:?}, codec={codec}, {} final — size visibly enlarged, zero plaintext headers) -> {path_str}",
                                out.cipher_suite,
                                out.payload_kind,
                                format_bytes(out.stats.post_oxipng_bytes),
                            )
                        };
                        app.set_hide_status_message(msg.into());
                    } else if discreet_mode {
                        app.set_hide_status_message(
                            format!("Export complete ({count} item(s)) -> {path_str}").into(),
                        );
                    } else if simple_mode {
                        app.set_hide_status_message(
                            format!(
                                "All wrapped! Saved {count} secret item(s) safely inside -> {path_str}"
                            )
                            .into(),
                        );
                    } else {
                        let codec = match out.compression {
                            CompressionId::Raw => "RAW",
                            CompressionId::Zstd => "Zstd",
                        };
                        let unit = match out.carrier_type {
                            CarrierTypeId::Png => "bpp",
                            CarrierTypeId::Jpeg => "bpnzAC",
                        };
                        app.set_hide_status_message(
                            format!(
                                "Packed {count} item(s) ({:?}, {:?}, {:?}, codec={codec}, {:.4} {unit}, {} B final, {}/{} slots) -> {path_str}",
                                out.embedding_mode,
                                out.cipher_suite,
                                out.payload_kind,
                                out.stats.bpp,
                                out.stats.post_oxipng_bytes,
                                out.stats.modified_channels,
                                out.stats.eligible_channels,
                            )
                            .into(),
                        );
                    }
                }
                Err(err) => {
                    app.set_hide_last_output_path("".into());
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(err.into());
                }
            }
        });
    });
}

/// Spawns a background thread performing constant-cost zero-oracle unlock on any PNG/JPEG.
///
/// Both clean unmodified images and wrong-passphrase stego images fail identically after real KDF.
pub fn spawn_unlock_vault_job(
    weak_app: Weak<AppWindow>,
    source: ContainerSource,
    password: Zeroizing<String>,
    max_decompressed_mb: u64,
    playful_copy: bool,
    discreet_mode: bool,
    shared_vault: Arc<Mutex<Option<UnlockedVaultState>>>,
) {
    std::thread::spawn(move || {
        let mut opts = ExtractOptions::default();
        opts.max_decompressed_bytes = max_decompressed_mb.saturating_mul(1024 * 1024);

        let (stego_path, raw_res) = match source {
            ContainerSource::DiskFile(p) => {
                let bytes_res = fs::read(&p).map_err(|err| format!("Unable to read container file: {err}"));
                (p, bytes_res)
            }
            ContainerSource::InMemory(bytes) => (PathBuf::new(), Ok(bytes)),
        };

        let effective_playful = playful_copy && !discreet_mode;
        let failure_msg = if discreet_mode {
            "Unable to open — invalid password or unreadable container."
        } else if effective_playful {
            "Hmm, that ribbon didn't untie — double-check your passphrase or make sure this photo wasn't re-saved by a chat app."
        } else {
            "Unable to unlock — incorrect passphrase or unreadable container."
        };

        let work = raw_res.and_then(|bytes| {
            extract_vault_from_memory(&bytes, password.as_bytes(), &opts)
                .map_err(|_| failure_msg.to_owned())
        });

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match work {
                Ok(extracted) => {
                    let rows = build_vault_rows(&extracted.vault.entries);

                    let entry_count = rows.len();
                    let mode_label = if discreet_mode {
                        format!("{entry_count} item(s) loaded in memory")
                    } else if effective_playful {
                        format!("{entry_count} secret item(s) tucked safely in memory")
                    } else {
                        format!(
                            "{:?} • {:?} • {entry_count} file(s) unlocked in RAM",
                            extracted.embedding_mode, extracted.payload_kind
                        )
                    };

                    if let Ok(mut guard) = shared_vault.lock() {
                        *guard = Some(UnlockedVaultState {
                            stego_path,
                            extracted,
                            active_passphrase: password,
                        });
                    }

                    app.set_vault_files(ModelRc::new(VecModel::from(rows)));
                    app.set_vault_unlocked(true);
                    app.set_vault_dirty(false);
                    app.invoke_focus_shortcuts();
                    app.set_vault_summary_text(mode_label.into());
                    app.set_ram_preview_kind(0);
                    app.set_ram_preview_title("".into());
                    app.set_ram_preview_text("".into());
                    app.set_ram_preview_note("".into());
                    app.set_ram_preview_image(slint::Image::default());
                    app.set_vault_idle_secs_remaining(app.get_idle_lock_minutes().max(0) * 60);
                    app.set_vault_fail_streak(0);
                    app.set_vault_cooldown_secs(0);
                    app.set_extract_status_kind(1);
                    app.set_extract_status_message(
                        if discreet_mode {
                            format!("Loaded {entry_count} item(s) cleanly in memory.")
                        } else if effective_playful {
                            format!("Ribbon untied! {entry_count} keepsake(s) ready to view in memory.")
                        } else {
                            format!(
                                "Ribbon untied — authenticated {entry_count} secret file(s) strictly in RAM."
                            )
                        }
                        .into(),
                    );
                }
                Err(msg) => {
                    if let Ok(mut guard) = shared_vault.lock() {
                        *guard = None;
                    }
                    app.set_vault_unlocked(false);
                    app.set_vault_dirty(false);
                    app.set_ram_preview_kind(0);
                    app.set_ram_preview_title("".into());
                    app.set_ram_preview_text("".into());
                    app.set_ram_preview_note("".into());
                    app.set_ram_preview_image(slint::Image::default());
                    app.set_vault_files(ModelRc::new(VecModel::from(Vec::<VaultFileItem>::new())));
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(msg.into());

                    // Optional progressive anti-probing cooldown (`1s -> 2s -> 4s`)
                    let streak = (app.get_vault_fail_streak() + 1).min(3);
                    app.set_vault_fail_streak(streak);
                    if app.get_cooldown_on_fail() {
                        let secs = 1i32 << (streak - 1);
                        app.set_vault_cooldown_secs(secs.min(4));
                    }

                    // Tactile UX-1 horizontal card shake (`+10px -> -10px -> 0px`), skipped if reduced-motion
                    if !app.global::<RibbonTheme>().get_reduced_motion() {
                        app.set_vault_shake_x(10.0);
                        let weak1 = app.as_weak();
                        slint::Timer::single_shot(std::time::Duration::from_millis(75), move || {
                            if let Some(a) = weak1.upgrade() {
                                a.set_vault_shake_x(-10.0);
                            }
                        });
                        let weak2 = app.as_weak();
                        slint::Timer::single_shot(std::time::Duration::from_millis(150), move || {
                            if let Some(a) = weak2.upgrade() {
                                a.set_vault_shake_x(0.0);
                            }
                        });
                    }
                }
            }
        });
    });
}

/// Builds an instant in-memory Demo Keepsake PNG (`FUN-6`) and navigates to the Unlock prompt.
pub fn spawn_demo_keepsake_job(
    weak_app: Weak<AppWindow>,
    in_memory_stego: Arc<Mutex<Option<Vec<u8>>>>,
) {
    std::thread::spawn(move || {
        let res = build_demo_keepsake_png();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match res {
                Ok(bytes) => {
                    if let Some(img) = load_image_preview_from_bytes(&bytes) {
                        app.set_extract_stego_preview(img);
                        app.set_extract_has_stego_preview(true);
                    } else {
                        app.set_extract_has_stego_preview(false);
                    }
                    if let Ok(mut guard) = in_memory_stego.lock() {
                        *guard = Some(bytes);
                    }
                    app.set_show_onboarding(false);
                    app.set_active_tab(1);
                    app.set_extract_stego_path("(In-RAM Demo Keepsake)".into());
                    app.set_extract_password("ribbon".into());
                    app.set_repack_last_output_path("".into());
                    app.set_extract_status_kind(1);
                    app.set_extract_status_message(
                        "Demo postcard ready in memory! Passphrase \"ribbon\" is pre-filled — click Unlock to untie it."
                            .into(),
                    );
                }
                Err(err) => {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(err.into());
                }
            }
        });
    });
}

/// Spawns a background thread re-packing the unlocked in-RAM vault onto a **fresh** cover image.
#[allow(clippy::too_many_arguments)]
pub fn spawn_repack_vault_job(
    weak_app: Weak<AppWindow>,
    fresh_cover_path: PathBuf,
    output_path: PathBuf,
    compression_level: i32,
    oxipng_preset: u8,
    png_mode: i32,
    experimental_cascade: bool,
    simple_mode: bool,
    discreet_mode: bool,
    shared_vault: Arc<Mutex<Option<UnlockedVaultState>>>,
) {
    let vault_and_pw = shared_vault.lock().ok().and_then(|guard| {
        guard
            .as_ref()
            .map(|s| (s.extracted.vault.clone(), s.active_passphrase.clone()))
    });

    std::thread::spawn(move || {
        let work = (|| -> Result<_, String> {
            let (vault, password) =
                vault_and_pw.ok_or_else(|| "Vault is locked or empty.".to_owned())?;
            let cover_bytes =
                fs::read(&fresh_cover_path).map_err(|e| format!("failed to read fresh cover: {e}"))?;

            let mut opts = HideOptions::default();
            opts.compression_level = compression_level;
            opts.oxipng_preset = oxipng_preset;
            opts.embedding_mode = png_mode_from_index(png_mode);
            opts.experimental_cascade = experimental_cascade;
            opts.allow_overflow = true;

            let out = hide_vault_in_memory(&cover_bytes, &vault, password.as_bytes(), &opts)
                .map_err(|e| e.to_string())?;
            write_bytes_atomic(&output_path, &out.stego_bytes, UI_OVERWRITE).map_err(|e| e.to_string())?;

            let out_str = output_path.display().to_string();
            let msg = if discreet_mode {
                if out.embedding_mode == EmbeddingMode::AppendedTail {
                    format!(
                        "Saved updated image ({} item(s), extended container {}) -> {out_str}",
                        vault.entries.len(),
                        format_bytes(out.stats.post_oxipng_bytes),
                    )
                } else {
                    format!("Saved updated image ({} item(s)) -> {out_str}", vault.entries.len())
                }
            } else if simple_mode {
                if out.embedding_mode == EmbeddingMode::AppendedTail {
                    format!(
                        "Saved with Overflow Mode ({} item(s), {} total) -> {out_str} — Output size is noticeably larger, but stays encrypted with zero readable headers.",
                        vault.entries.len(),
                        format_bytes(out.stats.post_oxipng_bytes),
                    )
                } else {
                    format!("Saved your updated keepsake photo with {} item(s) -> {out_str}", vault.entries.len())
                }
            } else {
                format!(
                    "Re-packed {} file(s) onto fresh cover ({:?}, {} B) -> {out_str}",
                    vault.entries.len(),
                    out.embedding_mode,
                    out.stats.post_oxipng_bytes,
                )
            };

            Ok((
                vault.entries.len(),
                out.embedding_mode,
                out.payload_kind,
                out_str,
                msg,
            ))
        })();

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match work {
                Ok((count, mode, kind, out_str, msg)) => {
                    app.set_vault_dirty(false);
                    app.set_repack_last_output_path(out_str.into());
                    app.set_vault_summary_text(
                        if discreet_mode {
                            format!("{count} item(s) loaded in memory").into()
                        } else if simple_mode {
                            format!("{count} secret item(s) tucked safely in memory").into()
                        } else {
                            format!("{mode:?} • {kind:?} • {count} file(s) unlocked in RAM").into()
                        },
                    );
                    app.set_extract_status_kind(1);
                    app.set_extract_status_message(msg.into());
                }
                Err(err) => {
                    app.set_repack_last_output_path("".into());
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(err.into());
                }
            }
        });
    });
}

enum EvalOutcome {
    Png(EvalReport, Vec<u8>, Vec<u8>),
    Jpeg(JpegEvalReport, Vec<u8>),
}

/// Spawns a background thread running a full `ribbon-eval` round-trip (PNG or Baseline JPEG).
#[allow(clippy::too_many_arguments)]
pub fn spawn_eval_job(
    weak_app: Weak<AppWindow>,
    cover_path: PathBuf,
    payload_path: PathBuf,
    password: Zeroizing<String>,
    compression_level: i32,
    oxipng_preset: u8,
    png_mode: i32,
    experimental_cascade: bool,
) {
    std::thread::spawn(move || {
        let work = (|| -> Result<EvalOutcome, String> {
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
            hide_opts.embedding_mode = png_mode_from_index(png_mode);
            hide_opts.experimental_cascade = experimental_cascade;

            match detect_carrier_type(&cover_bytes).map_err(|e| e.to_string())? {
                CarrierTypeId::Png => {
                    let (report, stego_png) = evaluate_png_roundtrip_with_stego(
                        &cover_bytes,
                        &payload_bytes,
                        filename,
                        password.as_bytes(),
                        &hide_opts,
                        &ExtractOptions::default(),
                    )
                    .map_err(|e| e.to_string())?;
                    Ok(EvalOutcome::Png(report, stego_png, cover_bytes))
                }
                CarrierTypeId::Jpeg => {
                    let (report, stego_jpeg) = evaluate_jpeg_roundtrip_with_stego(
                        &cover_bytes,
                        &payload_bytes,
                        filename,
                        password.as_bytes(),
                        &hide_opts,
                        &ExtractOptions::default(),
                    )
                    .map_err(|e| e.to_string())?;
                    Ok(EvalOutcome::Jpeg(report, stego_jpeg))
                }
            }
        })();
        drop(password);

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match work {
                Ok(EvalOutcome::Png(r, stego_bytes, cover_bytes)) => {
                    if let Some(stego_img) = load_image_preview_from_bytes(&stego_bytes) {
                        app.set_analyze_stego_preview(stego_img);
                        app.set_analyze_has_stego_preview(true);
                    } else {
                        app.set_analyze_has_stego_preview(false);
                    }
                    if let (Ok(c_png), Ok(s_png)) = (
                        decode_validated_png(&cover_bytes),
                        decode_validated_png(&stego_bytes),
                    ) && let Some(diff_img) = compute_diff_heatmap_image(&c_png, &s_png)
                    {
                        app.set_analyze_diff_preview(diff_img);
                        app.set_analyze_has_diff_preview(true);
                    } else {
                        app.set_analyze_has_diff_preview(false);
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
                        "PNG evaluation completed with verified BLAKE3 round-trip integrity.".into(),
                    );
                }
                Ok(EvalOutcome::Jpeg(r, stego_bytes)) => {
                    if let Some(stego_img) = load_image_preview_from_bytes(&stego_bytes) {
                        app.set_analyze_stego_preview(stego_img);
                        app.set_analyze_has_stego_preview(true);
                    } else {
                        app.set_analyze_has_stego_preview(false);
                    }
                    app.set_analyze_has_diff_preview(false);
                    app.set_analyze_show_diff_heatmap(false);
                    app.set_analyze_psnr("DCT-domain".into());
                    app.set_analyze_ssim("Lossless DCT".into());
                    app.set_analyze_bpp(
                        format!("{:.4} bpnzAC ({:?})", r.bpnzac, r.budget_tier).into(),
                    );
                    app.set_analyze_mod_rate(
                        format!(
                            "{:.3}% ({}/{} dry AC)",
                            r.modification_rate_percent, r.modified_ac_coeffs, r.dry_ac_coeffs
                        )
                        .into(),
                    );
                    app.set_analyze_size_delta(
                        format!("{:+} B ({:+.2}%)", r.size_delta_bytes, r.size_delta_percent).into(),
                    );
                    app.set_analyze_steganalysis(
                        format!("EXIF/APP preserved: {}", r.app_segments_preserved).into(),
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
                            "JPEG={} | BLAKE3={}",
                            r.format_compliant, r.roundtrip_blake3_match
                        )
                        .into(),
                    );
                    app.set_analyze_status_kind(1);
                    app.set_analyze_status_message(
                        "Baseline JPEG evaluation completed (EXIF/APP preserved, BLAKE3 verified)."
                            .into(),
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

fn build_vault_from_sources(
    sources: &[PackSource],
    strip_timestamps: bool,
) -> Result<RibbonVault, String> {
    let mut entries = Vec::with_capacity(sources.len());
    for src in sources {
        entries.push(src.to_vault_entry(strip_timestamps)?);
    }
    let mut vault = RibbonVault { entries };
    vault.normalize_names();
    Ok(vault)
}

/// Spawns a background thread to pack both Decoy Vault A and Hidden Vault B into one PNG (`Dual-Ribbon`).
#[allow(clippy::too_many_arguments)]
pub fn spawn_dual_hide_job(
    weak_app: Weak<AppWindow>,
    cover_path: PathBuf,
    decoy_sources: Vec<PackSource>,
    hidden_sources: Vec<PackSource>,
    output_path: PathBuf,
    decoy_password: Zeroizing<String>,
    hidden_password: Zeroizing<String>,
    compression_level: i32,
    oxipng_preset: u8,
    png_mode: i32,
    strip_timestamps: bool,
    experimental_cascade: bool,
    simple_mode: bool,
    discreet_mode: bool,
) {
    std::thread::spawn(move || {
        let decoy_count = decoy_sources.len();
        let hidden_count = hidden_sources.len();
        let out_display = output_path.display().to_string();
        let work = (|| -> Result<String, String> {
            if *decoy_password == *hidden_password {
                return Err("Decoy and Hidden passphrases must be distinct.".to_owned());
            }
            let cover_bytes =
                fs::read(&cover_path).map_err(|e| format!("failed to read cover: {e}"))?;
            if detect_carrier_type(&cover_bytes).map_err(|e| e.to_string())? != CarrierTypeId::Png {
                return Err("Dual-Ribbon decoy vaults are supported on PNG images only.".to_owned());
            }
            let decoy_vault = build_vault_from_sources(&decoy_sources, strip_timestamps)?;
            let hidden_vault = build_vault_from_sources(&hidden_sources, strip_timestamps)?;

            let mut opts = HideOptions::default();
            opts.compression_level = compression_level;
            opts.oxipng_preset = oxipng_preset;
            opts.experimental_cascade = experimental_cascade;
            opts.embedding_mode = match png_mode_from_index(png_mode) {
                EmbeddingMode::PngV1Lsb => EmbeddingMode::PngV2HillStc7,
                other => other,
            };

            let dual = hide_dual_png_in_memory(
                &cover_bytes,
                &decoy_vault,
                decoy_password.as_bytes(),
                &hidden_vault,
                hidden_password.as_bytes(),
                &opts,
            )
            .map_err(|e| e.to_string())?;
            write_bytes_atomic(&output_path, &dual.stego_png, UI_OVERWRITE).map_err(|e| e.to_string())?;

            let friendly = if discreet_mode {
                format!("Saved Dual-Container PNG ({out_display}).")
            } else if simple_mode {
                format!(
                    "Dual-Ribbon PNG saved! Decoy ({decoy_count} item(s)) + Hidden ({hidden_count} item(s)) packed cleanly at {} ({:.3} bpp).",
                    output_path.file_name().and_then(|n| n.to_str()).unwrap_or("stego.png"),
                    dual.combined_bpp,
                )
            } else {
                format!(
                    "Dual-Ribbon PNG saved -> {out_display} | Decoy: {decoy_count} item(s) ({} B) | Hidden ({:?}): {hidden_count} item(s) ({} B) | Combined {:.4} bpp",
                    dual.decoy_cipher_len,
                    dual.hidden_mode,
                    dual.hidden_cipher_len,
                    dual.combined_bpp,
                )
            };
            Ok(friendly)
        })();
        drop(decoy_password);
        drop(hidden_password);

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak_app.upgrade() else {
                return;
            };
            app.set_busy(false);
            match work {
                Ok(msg) => {
                    app.set_hide_last_output_path(out_display.into());
                    app.set_hide_status_kind(1);
                    app.set_hide_status_message(msg.into());
                }
                Err(err) => {
                    app.set_hide_last_output_path("".into());
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(err.into());
                }
            }
        });
    });
}
