#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Native portable Windows desktop GUI entry point for Flower Ribbon (`Slint 1.19`).

mod portable;
mod state;
mod worker;

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ribbon_core::format::CarrierTypeId;
use ribbon_core::format::vault::VaultEntry;
use ribbon_core::pipeline::{inspect_carrier_capacity, save_vault_entries_to_dir};
use rfd::FileDialog;
use slint::{Model, ModelRc, Timer, TimerMode, VecModel};
use zeroize::Zeroizing;

use crate::portable::{
    PortableSettings, delete_portable_settings, load_portable_settings, save_portable_settings,
    settings_file_exists,
};
use crate::state::{
    RamPreviewContent, UnlockedVaultState, build_ram_preview, compute_hide_budget,
    estimate_password_strength, format_bytes, load_png_preview_from_bytes,
};

slint::include_modules!();

fn apply_portable_settings(app: &AppWindow, s: &PortableSettings) {
    let theme = app.global::<RibbonTheme>();
    theme.set_theme_id(s.theme_id);
    theme.set_accent_id(s.accent_id);
    theme.set_pattern_id(s.pattern_id);
    theme.set_pattern_subtle(s.pattern_subtle);
    theme.set_card_glassy(s.card_glassy);
    theme.set_discreet_mode(s.discreet_mode);

    app.set_show_onboarding_on_startup(s.show_onboarding_on_startup);
    app.set_show_onboarding(s.show_onboarding_on_startup);
    app.set_strip_timestamps(s.strip_timestamps);
    app.set_idle_lock_minutes(s.idle_lock_minutes);
    app.set_minimize_to_lock(s.minimize_to_lock);
    app.set_cooldown_on_fail(s.cooldown_on_fail);
    app.set_compression_level(s.compression_level);
    app.set_max_decompressed_mb(s.max_decompressed_mb);
    app.set_oxipng_preset(s.oxipng_preset);
    app.set_png_mode(s.png_mode);
    app.set_experimental_cascade(s.experimental_cascade && app.get_experimental_cascade_available());
}

fn collect_portable_settings(app: &AppWindow) -> PortableSettings {
    let theme = app.global::<RibbonTheme>();
    PortableSettings {
        theme_id: theme.get_theme_id(),
        accent_id: theme.get_accent_id(),
        pattern_id: theme.get_pattern_id(),
        pattern_subtle: theme.get_pattern_subtle(),
        card_glassy: theme.get_card_glassy(),
        show_onboarding_on_startup: app.get_show_onboarding_on_startup(),
        discreet_mode: theme.get_discreet_mode(),
        strip_timestamps: app.get_strip_timestamps(),
        idle_lock_minutes: app.get_idle_lock_minutes(),
        minimize_to_lock: app.get_minimize_to_lock(),
        cooldown_on_fail: app.get_cooldown_on_fail(),
        compression_level: app.get_compression_level(),
        max_decompressed_mb: app.get_max_decompressed_mb(),
        oxipng_preset: app.get_oxipng_preset(),
        png_mode: app.get_png_mode(),
        experimental_cascade: app.get_experimental_cascade(),
    }
}

fn sync_pack_queue_ui(app: &AppWindow, queue: &[PathBuf]) {
    let mut rows = Vec::with_capacity(queue.len());
    let mut total_bytes: usize = 0;
    for p in queue {
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("(invalid UTF-8)")
            .to_owned();
        let len = fs::metadata(p).map(|m| m.len() as usize).unwrap_or(0);
        total_bytes = total_bytes.saturating_add(len);
        rows.push(PackFileItem {
            name: name.into(),
            path: p.display().to_string().into(),
            size_text: format_bytes(len).into(),
        });
    }
    app.set_hide_pack_files(ModelRc::new(VecModel::from(rows)));
    if queue.is_empty() {
        app.set_hide_pack_summary("No secret files queued yet".into());
    } else {
        app.set_hide_pack_summary(
            format!("{} file(s) • {}", queue.len(), format_bytes(total_bytes)).into(),
        );
    }
    update_hide_budget_ui(app, queue);
}

fn update_hide_budget_ui(app: &AppWindow, queue: &[PathBuf]) {
    let cover = app.get_hide_cover_path().to_string();
    if cover.is_empty() || queue.is_empty() {
        app.set_hide_budget_tier(0);
        app.set_hide_budget_ratio(0.0);
        app.set_hide_budget_bpp("--".into());
        app.set_hide_budget_label("Select cover & secret files".into());
        app.set_hide_budget_bloom_state(0);
        app.set_hide_budget_coaching_tip(
            "Pack one or more files into a PNG or Baseline JPEG to gauge embedding density.".into(),
        );
        return;
    }

    match compute_hide_budget(
        &PathBuf::from(cover),
        queue,
        app.get_compression_level(),
        app.get_strip_timestamps(),
        app.get_experimental_cascade(),
    ) {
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
            app.set_hide_budget_label("Invalid cover or payload".into());
            app.set_hide_budget_bloom_state(3);
            app.set_hide_budget_coaching_tip(err.clone().into());
            app.set_hide_status_kind(2);
            app.set_hide_status_message(err.into());
        }
    }
}

fn reset_idle_timer(app: &AppWindow) {
    let mins = app.get_idle_lock_minutes().max(0);
    app.set_vault_idle_secs_remaining(mins * 60);
}

fn clear_clipboard_if_matched(copied_guard: &Rc<RefCell<Option<Zeroizing<String>>>>) {
    let mut borrowed = copied_guard.borrow_mut();
    if let Some(expected) = borrowed.take()
        && let Ok(mut cb) = arboard::Clipboard::new()
        && let Ok(current) = cb.get_text()
        && current == expected.as_str()
    {
        let _ = cb.clear();
    }
}

fn lock_and_wipe_vault_state(
    app: &AppWindow,
    shared_vault: &Arc<Mutex<Option<UnlockedVaultState>>>,
    copied_guard: &Rc<RefCell<Option<Zeroizing<String>>>>,
) {
    if let Ok(mut guard) = shared_vault.lock() {
        *guard = None;
    }
    clear_clipboard_if_matched(copied_guard);
    app.set_clipboard_clear_secs(0);
    app.set_vault_unlocked(false);
    app.set_vault_files(ModelRc::new(VecModel::from(Vec::<VaultFileItem>::new())));
    app.set_vault_summary_text("".into());
    app.set_vault_idle_secs_remaining(0);
    app.set_ram_preview_kind(0);
    app.set_ram_preview_title("".into());
    app.set_ram_preview_text("".into());
    app.set_ram_preview_note("".into());
    app.set_extract_password("".into());
}

fn arm_vault_container_path(app: &AppWindow, path: &PathBuf) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|err| format!("Failed to read image: {err}"))?;
    if let Some(img) = load_png_preview_from_bytes(&bytes) {
        app.set_extract_stego_preview(img);
        app.set_extract_has_stego_preview(true);
    } else {
        app.set_extract_has_stego_preview(false);
    }
    app.set_extract_stego_path(path.display().to_string().into());
    app.set_extract_status_kind(0);
    app.set_extract_status_message("".into());
    Ok(())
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

    if let Some(loaded) = load_portable_settings() {
        apply_portable_settings(&app, &loaded);
    }
    app.set_portable_saved_on_disk(settings_file_exists());

    // Opt-1: Windows Explorer "Open With" or drop-onto-exe path launch -> go straight to locked prompt
    if let Some(arg_path) = std::env::args_os().nth(1) {
        let p = PathBuf::from(arg_path);
        if p.is_file() {
            app.set_show_onboarding(false);
            app.set_active_tab(1);
            if let Err(err) = arm_vault_container_path(&app, &p) {
                app.set_extract_status_kind(2);
                app.set_extract_status_message(err.into());
            }
        }
    }

    let pack_queue: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));
    let shared_vault: Arc<Mutex<Option<UnlockedVaultState>>> = Arc::new(Mutex::new(None));
    let copied_secret_text: Rc<RefCell<Option<Zeroizing<String>>>> = Rc::new(RefCell::new(None));

    // Onboarding callbacks
    {
        let weak = app.as_weak();
        app.on_dismiss_onboarding(move || {
            if let Some(app) = weak.upgrade() {
                app.set_show_onboarding(false);
            }
        });
    }
    {
        let weak = app.as_weak();
        app.on_replay_onboarding(move || {
            if let Some(app) = weak.upgrade() {
                app.set_onboarding_step(0);
                app.set_show_onboarding(true);
            }
        });
    }

    // Hide & Multi-File Pack Queue callbacks
    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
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
                        update_hide_budget_ui(&app, &queue_rc.borrow());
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
        let queue_rc = pack_queue.clone();
        app.on_add_hide_pack_files(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(paths) = FileDialog::new().pick_files() else {
                return;
            };
            {
                let mut q = queue_rc.borrow_mut();
                for p in paths {
                    if !q.contains(&p) {
                        q.push(p);
                    }
                }
            }
            app.set_hide_status_kind(0);
            sync_pack_queue_ui(&app, &queue_rc.borrow());
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        app.on_remove_hide_pack_file(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            if idx >= 0 {
                let mut q = queue_rc.borrow_mut();
                if (idx as usize) < q.len() {
                    q.remove(idx as usize);
                }
            }
            sync_pack_queue_ui(&app, &queue_rc.borrow());
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        app.on_clear_hide_pack_files(move || {
            let Some(app) = weak.upgrade() else { return };
            queue_rc.borrow_mut().clear();
            sync_pack_queue_ui(&app, &queue_rc.borrow());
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
        let queue_rc = pack_queue.clone();
        app.on_refresh_hide_budget(move || {
            if let Some(app) = weak.upgrade() {
                update_hide_budget_ui(&app, &queue_rc.borrow());
            }
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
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
            let payloads = queue_rc.borrow().clone();
            let output = PathBuf::from(app.get_hide_output_path().to_string());
            let compression_level = app.get_compression_level();
            let oxipng_preset = app.get_oxipng_preset().clamp(0, 6) as u8;
            let png_mode = app.get_png_mode();
            let strip_timestamps = app.get_strip_timestamps();
            let experimental_cascade = app.get_experimental_cascade();

            app.set_busy(true);
            app.set_hide_status_kind(0);
            worker::spawn_hide_job(
                app.as_weak(),
                cover,
                payloads,
                output,
                password,
                compression_level,
                oxipng_preset,
                png_mode,
                strip_timestamps,
                experimental_cascade,
            );
        });
    }

    // Unified Vault / Open callbacks
    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        let clip_rc = copied_secret_text.clone();
        app.on_pick_extract_stego(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = FileDialog::new()
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            lock_and_wipe_vault_state(&app, &vault_arc, &clip_rc);
            if let Err(err) = arm_vault_container_path(&app, &path) {
                app.set_extract_status_kind(2);
                app.set_extract_status_message(err.into());
            }
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        app.on_run_unlock_vault(move || {
            let Some(app) = weak.upgrade() else { return };
            let password = Zeroizing::new(app.get_extract_password().to_string());
            app.set_extract_password("".into());
            if password.is_empty() {
                app.set_extract_status_kind(2);
                app.set_extract_status_message("Passphrase must not be empty.".into());
                return;
            }

            let stego = PathBuf::from(app.get_extract_stego_path().to_string());
            let max_mb = app.get_max_decompressed_mb().max(16) as u64;
            reset_idle_timer(&app);
            app.set_busy(true);
            app.set_extract_status_kind(0);
            worker::spawn_unlock_vault_job(
                app.as_weak(),
                stego,
                password,
                max_mb,
                vault_arc.clone(),
            );
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        let clip_rc = copied_secret_text.clone();
        app.on_lock_and_wipe_vault(move || {
            if let Some(app) = weak.upgrade() {
                lock_and_wipe_vault_state(&app, &vault_arc, &clip_rc);
                app.set_extract_status_kind(1);
                app.set_extract_status_message("Vault locked — unlocked RAM & preview buffers zeroized.".into());
            }
        });
    }

    {
        let weak = app.as_weak();
        app.on_toggle_vault_item(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            let model = app.get_vault_files();
            if idx >= 0
                && (idx as usize) < model.row_count()
                && let Some(mut item) = model.row_data(idx as usize)
            {
                item.checked = !item.checked;
                model.set_row_data(idx as usize, item);
            }
        });
    }

    {
        let weak = app.as_weak();
        app.on_select_all_vault(move |checked| {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            let model = app.get_vault_files();
            for idx in 0..model.row_count() {
                if let Some(mut item) = model.row_data(idx) {
                    item.checked = checked;
                    model.set_row_data(idx, item);
                }
            }
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        app.on_preview_vault_item(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            let preview_opt = vault_arc.lock().ok().and_then(|guard| {
                let state = guard.as_ref()?;
                let entry = state.extracted.vault.entries.get(idx as usize)?;
                Some(build_ram_preview(entry))
            });
            match preview_opt {
                Some(RamPreviewContent::Text {
                    title,
                    body,
                    truncated_note,
                }) => {
                    app.set_ram_preview_kind(1);
                    app.set_ram_preview_title(title.into());
                    app.set_ram_preview_text(body.as_str().into());
                    app.set_ram_preview_note(truncated_note.unwrap_or_default().into());
                }
                Some(RamPreviewContent::ImagePng { title, image, dims }) => {
                    app.set_ram_preview_kind(2);
                    app.set_ram_preview_title(title.into());
                    app.set_ram_preview_note(dims.into());
                    app.set_ram_preview_image(image);
                    app.set_ram_preview_text("".into());
                }
                Some(RamPreviewContent::BinaryInfo { title, summary }) => {
                    app.set_ram_preview_kind(3);
                    app.set_ram_preview_title(title.into());
                    app.set_ram_preview_text(summary.into());
                    app.set_ram_preview_note("Binary entry — inspect via Extract Selected.".into());
                }
                None => {}
            }
        });
    }

    {
        let weak = app.as_weak();
        app.on_close_ram_preview(move || {
            if let Some(app) = weak.upgrade() {
                app.set_ram_preview_kind(0);
                app.set_ram_preview_title("".into());
                app.set_ram_preview_text("".into());
                app.set_ram_preview_note("".into());
            }
        });
    }

    {
        let weak = app.as_weak();
        let clip_rc = copied_secret_text.clone();
        app.on_copy_ram_preview_text(move || {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            let text = Zeroizing::new(app.get_ram_preview_text().to_string());
            if text.is_empty() {
                return;
            }
            match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text.as_str())) {
                Ok(()) => {
                    *clip_rc.borrow_mut() = Some(text);
                    app.set_clipboard_clear_secs(15);
                }
                Err(err) => {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(format!("Clipboard copy failed: {err}").into());
                }
            }
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        app.on_extract_vault_selected(move || {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            let model = app.get_vault_files();
            let selected_indices: Vec<usize> = (0..model.row_count())
                .filter_map(|i| model.row_data(i).filter(|r| r.checked).map(|_| i))
                .collect();
            if selected_indices.is_empty() {
                app.set_extract_status_kind(2);
                app.set_extract_status_message("Check at least one file row to extract.".into());
                return;
            }
            let Some(out_dir) = FileDialog::new().pick_folder() else {
                return;
            };
            let res = vault_arc.lock().ok().and_then(|guard| {
                let state = guard.as_ref()?;
                let entries: Vec<&VaultEntry> = selected_indices
                    .iter()
                    .filter_map(|&idx| state.extracted.vault.entries.get(idx))
                    .collect();
                Some(save_vault_entries_to_dir(&entries, &out_dir))
            });
            match res {
                Some(Ok(paths)) => {
                    app.set_extract_status_kind(1);
                    app.set_extract_status_message(
                        format!("Extracted {} checked file(s) atomically to {}", paths.len(), out_dir.display()).into(),
                    );
                }
                Some(Err(err)) => {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(err.to_string().into());
                }
                None => {}
            }
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        app.on_extract_vault_all(move || {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            let Some(out_dir) = FileDialog::new().pick_folder() else {
                return;
            };
            let res = vault_arc.lock().ok().and_then(|guard| {
                let state = guard.as_ref()?;
                let entries: Vec<&VaultEntry> = state.extracted.vault.entries.iter().collect();
                Some(save_vault_entries_to_dir(&entries, &out_dir))
            });
            match res {
                Some(Ok(paths)) => {
                    app.set_extract_status_kind(1);
                    app.set_extract_status_message(
                        format!("Extracted all {} file(s) atomically to {}", paths.len(), out_dir.display()).into(),
                    );
                }
                Some(Err(err)) => {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(err.to_string().into());
                }
                None => {}
            }
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        app.on_repack_vault_fresh_cover(move || {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            let old_stego = vault_arc
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|s| s.stego_path.clone()));
            let Some(fresh_cover) = FileDialog::new()
                .set_title("Choose a FRESH Clean Cover Image (Never Reuse Stego)")
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            if old_stego.as_ref().is_some_and(|p| p == &fresh_cover) {
                app.set_extract_status_kind(2);
                app.set_extract_status_message(
                    "Select a NEW clean cover image — never overwrite the same stego image.".into(),
                );
                return;
            }
            let is_jpg = fresh_cover
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
            let Some(out_path) = FileDialog::new()
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .set_file_name(if is_jpg { "repacked.jpg" } else { "repacked.png" })
                .save_file()
            else {
                return;
            };
            app.set_busy(true);
            worker::spawn_repack_vault_job(
                app.as_weak(),
                fresh_cover,
                out_path,
                app.get_compression_level(),
                app.get_oxipng_preset().clamp(0, 6) as u8,
                app.get_png_mode(),
                app.get_experimental_cascade(),
                vault_arc.clone(),
            );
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
            app.set_analyze_has_diff_preview(false);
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

    // Portable settings callbacks (zero Registry / AppData)
    {
        let weak = app.as_weak();
        app.on_save_portable_settings(move || {
            let Some(app) = weak.upgrade() else { return };
            let settings = collect_portable_settings(&app);
            match save_portable_settings(&settings) {
                Ok(path) => {
                    app.set_portable_saved_on_disk(true);
                    app.set_settings_status_kind(1);
                    app.set_settings_status_message(
                        format!("Saved portable configuration to {}", path.display()).into(),
                    );
                }
                Err(err) => {
                    app.set_settings_status_kind(2);
                    app.set_settings_status_message(err.into());
                }
            }
        });
    }

    {
        let weak = app.as_weak();
        app.on_reset_portable_settings(move || {
            let Some(app) = weak.upgrade() else { return };
            match delete_portable_settings() {
                Ok(()) => {
                    app.set_portable_saved_on_disk(false);
                    app.set_settings_status_kind(1);
                    app.set_settings_status_message(
                        "Deleted ribbon-settings.json — running strictly in RAM-only mode.".into(),
                    );
                }
                Err(err) => {
                    app.set_settings_status_kind(2);
                    app.set_settings_status_message(err.into());
                }
            }
        });
    }

    // 1-second persistent security timer: idle auto-lock, minimize guard (UX-6),
    // clipboard 15s wipe (UX-4), and progressive failed-unlock cooldown (Workstream C)
    let security_timer = Timer::default();
    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        let clip_rc = copied_secret_text.clone();
        security_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            let Some(app) = weak.upgrade() else { return };

            let cooldown = app.get_vault_cooldown_secs();
            if cooldown > 0 {
                app.set_vault_cooldown_secs(cooldown - 1);
            }

            let clip_secs = app.get_clipboard_clear_secs();
            if clip_secs > 1 {
                app.set_clipboard_clear_secs(clip_secs - 1);
            } else if clip_secs == 1 {
                app.set_clipboard_clear_secs(0);
                clear_clipboard_if_matched(&clip_rc);
            }

            if app.get_vault_unlocked() {
                if app.get_minimize_to_lock() && app.window().is_minimized() {
                    lock_and_wipe_vault_state(&app, &vault_arc, &clip_rc);
                    app.set_extract_status_kind(1);
                    app.set_extract_status_message(
                        "Auto-locked on window minimize — unlocked RAM zeroized.".into(),
                    );
                    return;
                }

                let idle_mins = app.get_idle_lock_minutes();
                if idle_mins > 0 {
                    let rem = app.get_vault_idle_secs_remaining();
                    if rem > 1 {
                        app.set_vault_idle_secs_remaining(rem - 1);
                    } else if rem == 1 {
                        lock_and_wipe_vault_state(&app, &vault_arc, &clip_rc);
                        app.set_extract_status_kind(1);
                        app.set_extract_status_message(
                            "Auto-locked after inactivity — unlocked RAM zeroized.".into(),
                        );
                    }
                }
            }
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
