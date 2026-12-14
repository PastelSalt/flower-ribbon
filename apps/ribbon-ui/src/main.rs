#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Native Windows desktop GUI entry point for Flower Ribbon (`Slint 1.19`).

mod state;
mod worker;

use std::fs;
use std::path::PathBuf;

use ribbon_core::format::CarrierTypeId;
use ribbon_core::pipeline::inspect_carrier_capacity;
use rfd::FileDialog;
use zeroize::Zeroizing;

use crate::state::{
    compute_hide_budget, estimate_password_strength, load_png_preview_from_bytes,
};

slint::include_modules!();

fn update_hide_budget_ui(app: &AppWindow) {
    let cover = app.get_hide_cover_path().to_string();
    let payload = app.get_hide_payload_path().to_string();
    if cover.is_empty() || payload.is_empty() {
        app.set_hide_budget_tier(0);
        app.set_hide_budget_ratio(0.0);
        app.set_hide_budget_bpp("--".into());
        app.set_hide_budget_label("Select cover & payload".into());
        return;
    }

    match compute_hide_budget(
        &PathBuf::from(cover),
        &PathBuf::from(payload),
        app.get_compression_level(),
        app.get_experimental_cascade(),
    ) {
        Ok(b) => {
            app.set_hide_budget_tier(b.tier_code);
            app.set_hide_budget_ratio(b.fill_ratio);
            app.set_hide_budget_bpp(b.bpp_text.into());
            app.set_hide_budget_label(b.tier_label.into());
        }
        Err(err) => {
            app.set_hide_budget_tier(4);
            app.set_hide_budget_ratio(1.0);
            app.set_hide_budget_bpp("Error".into());
            app.set_hide_budget_label("Invalid cover or payload".into());
            app.set_hide_status_kind(2);
            app.set_hide_status_message(err.into());
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;
    app.set_experimental_cascade_available(ribbon_core::crypto::aead::is_cascade_supported());
    app.set_app_version_text(
        format!(
            "Flower Ribbon v{} (Binary Format v{})",
            env!("CARGO_PKG_VERSION"),
            ribbon_eval::core_format_version()
        )
        .into(),
    );

    // Hide callbacks
    {
        let weak = app.as_weak();
        app.on_pick_hide_cover(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = FileDialog::new()
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            match fs::read(&path) {
                Ok(bytes) => match inspect_carrier_capacity(&bytes) {
                    Ok(cap) => {
                        if let Some(img) = load_png_preview_from_bytes(&bytes) {
                            app.set_hide_cover_preview(img);
                            app.set_hide_has_cover_preview(true);
                        } else {
                            app.set_hide_has_cover_preview(false);
                        }
                        app.set_hide_cover_path(path.display().to_string().into());
                        let desc = match cap.carrier_type {
                            CarrierTypeId::Png => format!(
                                "PNG {}x{} • {} eligible px • max {} cipher B",
                                cap.width,
                                cap.height,
                                cap.eligible_units,
                                cap.max_payload_cipher_bytes
                            ),
                            CarrierTypeId::Jpeg => format!(
                                "JPEG {}x{} • {} nzAC • max {} dry cipher B",
                                cap.width,
                                cap.height,
                                cap.eligible_units,
                                cap.max_payload_cipher_bytes
                            ),
                        };
                        app.set_hide_cover_info(desc.into());
                        app.set_hide_status_kind(0);
                        update_hide_budget_ui(&app);
                    }
                    Err(err) => {
                        app.set_hide_status_kind(2);
                        app.set_hide_status_message(err.to_string().into());
                    }
                },
                Err(err) => {
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(format!("Failed to read cover: {err}").into());
                }
            }
        });
    }

    {
        let weak = app.as_weak();
        app.on_pick_hide_payload(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = FileDialog::new().pick_file() else {
                return;
            };
            match fs::metadata(&path) {
                Ok(meta) => {
                    app.set_hide_payload_path(path.display().to_string().into());
                    app.set_hide_payload_info(format!("Raw size: {} bytes", meta.len()).into());
                    app.set_hide_status_kind(0);
                    update_hide_budget_ui(&app);
                }
                Err(err) => {
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(format!("Failed to inspect payload: {err}").into());
                }
            }
        });
    }

    {
        let weak = app.as_weak();
        app.on_pick_hide_output(move || {
            let Some(app) = weak.upgrade() else { return };
            let cover = app.get_hide_cover_path().to_lowercase();
            let is_jpg = cover.ends_with(".jpg") || cover.ends_with(".jpeg");
            let default_name = if is_jpg { "stego.jpg" } else { "stego.png" };
            let Some(path) = FileDialog::new()
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .set_file_name(default_name)
                .save_file()
            else {
                return;
            };
            app.set_hide_output_path(path.display().to_string().into());
        });
    }

    {
        let weak = app.as_weak();
        app.on_hide_password_edited(move |pw| {
            let Some(app) = weak.upgrade() else { return };
            let (score, label) = estimate_password_strength(pw.as_str());
            app.set_hide_password_strength(score);
            app.set_hide_password_label(label.into());
        });
    }

    {
        let weak = app.as_weak();
        app.on_refresh_hide_budget(move || {
            if let Some(app) = weak.upgrade() {
                update_hide_budget_ui(&app);
            }
        });
    }

    {
        let weak = app.as_weak();
        app.on_run_hide(move || {
            let Some(app) = weak.upgrade() else { return };
            let password = Zeroizing::new(app.get_hide_password().to_string());
            app.set_hide_password("".into());
            app.set_hide_password_strength(0);
            app.set_hide_password_label("Enter passphrase".into());

            if password.is_empty() {
                app.set_hide_status_kind(2);
                app.set_hide_status_message("Passphrase must not be empty.".into());
                return;
            }

            let cover = PathBuf::from(app.get_hide_cover_path().to_string());
            let payload = PathBuf::from(app.get_hide_payload_path().to_string());
            let output = PathBuf::from(app.get_hide_output_path().to_string());
            let compression_level = app.get_compression_level();
            let oxipng_preset = app.get_oxipng_preset().clamp(0, 6) as u8;
            let png_mode = app.get_png_mode();
            let experimental_cascade = app.get_experimental_cascade();

            app.set_busy(true);
            app.set_hide_status_kind(0);
            worker::spawn_hide_job(
                app.as_weak(),
                cover,
                payload,
                output,
                password,
                compression_level,
                oxipng_preset,
                png_mode,
                experimental_cascade,
            );
        });
    }

    // Extract callbacks
    {
        let weak = app.as_weak();
        app.on_pick_extract_stego(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = FileDialog::new()
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            match fs::read(&path) {
                Ok(bytes) => {
                    if let Some(img) = load_png_preview_from_bytes(&bytes) {
                        app.set_extract_stego_preview(img);
                        app.set_extract_has_stego_preview(true);
                    } else {
                        app.set_extract_has_stego_preview(false);
                    }
                    app.set_extract_stego_path(path.display().to_string().into());
                    app.set_extract_status_kind(0);
                }
                Err(err) => {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(format!("Failed to read stego image: {err}").into());
                }
            }
        });
    }

    {
        let weak = app.as_weak();
        app.on_pick_extract_out_dir(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(dir) = FileDialog::new().pick_folder() else {
                return;
            };
            app.set_extract_out_dir(dir.display().to_string().into());
        });
    }

    {
        let weak = app.as_weak();
        app.on_run_extract(move || {
            let Some(app) = weak.upgrade() else { return };
            let password = Zeroizing::new(app.get_extract_password().to_string());
            app.set_extract_password("".into());
            if password.is_empty() {
                app.set_extract_status_kind(2);
                app.set_extract_status_message("Passphrase must not be empty.".into());
                return;
            }

            let stego = PathBuf::from(app.get_extract_stego_path().to_string());
            let out_dir = PathBuf::from(app.get_extract_out_dir().to_string());
            let max_mb = app.get_max_decompressed_mb().max(16) as u64;

            app.set_busy(true);
            app.set_extract_status_kind(0);
            worker::spawn_extract_job(app.as_weak(), stego, out_dir, password, max_mb);
        });
    }

    // Analyze callbacks
    {
        let weak = app.as_weak();
        app.on_pick_analyze_cover(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = FileDialog::new()
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            if let Ok(bytes) = fs::read(&path)
                && let Some(img) = load_png_preview_from_bytes(&bytes)
            {
                app.set_analyze_cover_preview(img);
                app.set_analyze_has_cover_preview(true);
            } else {
                app.set_analyze_has_cover_preview(false);
            }
            app.set_analyze_cover_path(path.display().to_string().into());
            app.set_analyze_has_stego_preview(false);
            app.set_analyze_status_kind(0);
        });
    }

    {
        let weak = app.as_weak();
        app.on_pick_analyze_payload(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = FileDialog::new().pick_file() else {
                return;
            };
            app.set_analyze_payload_path(path.display().to_string().into());
            app.set_analyze_status_kind(0);
        });
    }

    {
        let weak = app.as_weak();
        app.on_run_analyze(move || {
            let Some(app) = weak.upgrade() else { return };
            let password = Zeroizing::new(app.get_analyze_password().to_string());
            app.set_analyze_password("".into());
            if password.is_empty() {
                app.set_analyze_status_kind(2);
                app.set_analyze_status_message("Passphrase must not be empty.".into());
                return;
            }

            let cover = PathBuf::from(app.get_analyze_cover_path().to_string());
            let payload = PathBuf::from(app.get_analyze_payload_path().to_string());
            let compression_level = app.get_compression_level();
            let oxipng_preset = app.get_oxipng_preset().clamp(0, 6) as u8;
            let png_mode = app.get_png_mode();
            let experimental_cascade = app.get_experimental_cascade();

            app.set_busy(true);
            app.set_analyze_status_kind(0);
            worker::spawn_eval_job(
                app.as_weak(),
                cover,
                payload,
                password,
                compression_level,
                oxipng_preset,
                png_mode,
                experimental_cascade,
            );
        });
    }

    app.run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn ui_links_core_and_eval() {
        assert_eq!(ribbon_core::FORMAT_VERSION, ribbon_eval::core_format_version());
    }
}
