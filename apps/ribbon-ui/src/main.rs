#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Native portable Windows desktop GUI entry point for Flower Ribbon (`Slint 1.19`).

mod portable;
mod state;
mod wordlist;
mod worker;

use std::cell::RefCell;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ribbon_core::carrier::CapacityInfo;
use ribbon_core::format::CarrierTypeId;
use ribbon_core::format::sanitize::sanitize_filename;
use ribbon_core::format::vault::VaultEntry;
use ribbon_core::pipeline::{
    Overwrite, detect_carrier_type, inspect_carrier_capacity, save_vault_entries_to_dir,
};
use rfd::FileDialog;
use slint::{Model, ModelRc, Timer, TimerMode, VecModel};
use zeroize::Zeroizing;

use crate::portable::{
    PortableSettings, delete_portable_settings, load_portable_settings, save_portable_settings,
    settings_file_exists,
};
use crate::state::{
    PackSource, PreviewPixels, RamPreviewContent, UnlockedVaultState, build_ram_preview,
    build_vault_rows, decode_preview_pixels, default_output_name, estimate_password_strength,
    format_bytes, fresh_cover_prompt, generate_word_ribbon_passphrase, same_file,
    generated_passphrase_strength, read_image_prefix_for_preview, vault_modified_summary,
};
use crate::worker::ContainerSource;

slint::include_modules!();

fn sync_discreet_idle_copy(app: &AppWindow, discreet: bool, pack_queue_empty: bool) {
    if discreet {
        if pack_queue_empty {
            app.set_hide_pack_summary("No items queued yet".into());
        }
        let hide_title = app.get_hide_note_title().to_string();
        if hide_title.is_empty() || hide_title == "secret-note.txt" {
            app.set_hide_note_title("note.txt".into());
        }
        let hidden_title = app.get_hide_hidden_note_title().to_string();
        if hidden_title.is_empty() || hidden_title == "vault-secret.txt" {
            app.set_hide_hidden_note_title("note-2.txt".into());
        }
        let vault_title = app.get_vault_note_title().to_string();
        if vault_title.is_empty() || vault_title == "secret-note.txt" {
            app.set_vault_note_title("note.txt".into());
        }
        if pack_queue_empty || app.get_hide_cover_path().is_empty() {
            app.set_hide_budget_label("Select cover & files".into());
            app.set_hide_budget_coaching_tip(
                "Choose a cover image and add files or a note to preview container size.".into(),
            );
        }
    }
}

fn apply_portable_settings(app: &AppWindow, s: &PortableSettings) {
    let theme = app.global::<RibbonTheme>();
    theme.set_theme_id(s.theme_id);
    theme.set_accent_id(s.accent_id);
    theme.set_pattern_id(s.pattern_id);
    theme.set_pattern_subtle(s.pattern_subtle);
    theme.set_card_glassy(s.card_glassy);
    theme.set_discreet_mode(s.discreet_mode);
    theme.set_reduced_motion(s.reduced_motion);
    theme.set_simple_mode(s.simple_mode);

    app.set_show_onboarding_on_startup(s.show_onboarding_on_startup);
    app.set_show_onboarding(s.show_onboarding_on_startup);
    app.set_strip_timestamps(s.strip_timestamps);
    app.set_idle_lock_minutes(s.idle_lock_minutes);
    app.set_minimize_to_lock(s.minimize_to_lock);
    app.set_cooldown_on_fail(s.cooldown_on_fail);
    app.set_playful_copy(s.playful_copy);
    app.set_compression_level(s.compression_level);
    app.set_max_decompressed_mb(s.max_decompressed_mb);
    app.set_oxipng_preset(s.oxipng_preset);
    app.set_png_mode(s.png_mode);
    app.set_experimental_cascade(s.experimental_cascade && app.get_experimental_cascade_available());
    sync_discreet_idle_copy(app, s.discreet_mode, true);
    app.invoke_sync_native_palette();
}

fn collect_portable_settings(app: &AppWindow) -> PortableSettings {
    let theme = app.global::<RibbonTheme>();
    PortableSettings {
        theme_id: theme.get_theme_id(),
        theme_version: crate::portable::CURRENT_THEME_VERSION,
        accent_id: theme.get_accent_id(),
        pattern_id: theme.get_pattern_id(),
        pattern_subtle: theme.get_pattern_subtle(),
        card_glassy: theme.get_card_glassy(),
        show_onboarding_on_startup: app.get_show_onboarding_on_startup(),
        discreet_mode: theme.get_discreet_mode(),
        reduced_motion: theme.get_reduced_motion(),
        strip_timestamps: app.get_strip_timestamps(),
        idle_lock_minutes: app.get_idle_lock_minutes(),
        minimize_to_lock: app.get_minimize_to_lock(),
        cooldown_on_fail: app.get_cooldown_on_fail(),
        compression_level: app.get_compression_level(),
        max_decompressed_mb: app.get_max_decompressed_mb(),
        oxipng_preset: app.get_oxipng_preset(),
        png_mode: app.get_png_mode(),
        experimental_cascade: app.get_experimental_cascade(),
        simple_mode: theme.get_simple_mode(),
        playful_copy: app.get_playful_copy(),
    }
}

fn build_pack_rows_and_summary(
    queue: &[PackSource],
    empty_msg: &str,
) -> (ModelRc<PackFileItem>, String) {
    let mut rows = Vec::with_capacity(queue.len());
    let mut total_bytes: usize = 0;
    for src in queue {
        let len = src.byte_len();
        total_bytes = total_bytes.saturating_add(len);
        rows.push(PackFileItem {
            name: src.display_name().into(),
            path: src.subtitle_or_path().into(),
            size_text: format_bytes(len).into(),
        });
    }
    let summary = if queue.is_empty() {
        empty_msg.to_owned()
    } else {
        format!("{} item(s) • {}", queue.len(), format_bytes(total_bytes))
    };
    (ModelRc::new(VecModel::from(rows)), summary)
}

fn clear_hidden_dual_state(app: &AppWindow, hidden_queue: &Rc<RefCell<Vec<PackSource>>>) {
    hidden_queue.borrow_mut().clear();
    app.set_hide_hidden_pack_files(ModelRc::new(VecModel::from(Vec::<PackFileItem>::new())));
    app.set_hide_hidden_pack_summary("No hidden files queued yet".into());
    app.set_hide_hidden_note_open(false);
    app.set_hide_hidden_note_body("".into());
    app.set_hide_hidden_password("".into());
    app.set_hide_hidden_password_visible(false);
    app.set_hide_hidden_password_strength(0);
    app.set_hide_hidden_password_label("Enter hidden passphrase".into());
}

fn sync_pack_queue_ui(
    app: &AppWindow,
    queue: &[PackSource],
    hidden_queue: &[PackSource],
    cached_cap: &Rc<RefCell<Option<CapacityInfo>>>,
    budget_req_id: &Arc<AtomicU64>,
) {
    let (model, summary) =
        build_pack_rows_and_summary(queue, "Nothing queued yet — add files or write a Quick Note");
    app.set_hide_pack_files(model);
    app.set_hide_pack_summary(summary.into());
    update_hide_budget_ui(app, queue, hidden_queue, cached_cap, budget_req_id);
}

fn sync_hidden_pack_queue_ui(
    app: &AppWindow,
    queue: &[PackSource],
    hidden_queue: &[PackSource],
    cached_cap: &Rc<RefCell<Option<CapacityInfo>>>,
    budget_req_id: &Arc<AtomicU64>,
) {
    let (model, summary) =
        build_pack_rows_and_summary(hidden_queue, "No hidden files queued yet");
    app.set_hide_hidden_pack_files(model);
    app.set_hide_hidden_pack_summary(summary.into());
    update_hide_budget_ui(app, queue, hidden_queue, cached_cap, budget_req_id);
}

/// Lets the user pick files, then adds them to `queue`.
///
/// The queue is borrowed only after the modal dialog has closed: a timer or callback that ran
/// during the dialog would otherwise find it already borrowed and abort (audit UL-14).
fn push_picked_files_to_queue(queue: &RefCell<Vec<PackSource>>) -> bool {
    let Some(paths) = FileDialog::new().pick_files() else {
        return false;
    };
    let mut queue = queue.borrow_mut();
    for p in paths {
        let already = queue
            .iter()
            .any(|item| matches!(item, PackSource::DiskFile(existing) if existing == &p));
        if !already {
            queue.push(PackSource::DiskFile(p));
        }
    }
    true
}

fn append_memory_note_to_queue(
    app: &AppWindow,
    queue: &mut Vec<PackSource>,
    title: &str,
    body: &str,
) -> bool {
    if body.trim().is_empty() {
        app.set_hide_status_kind(2);
        app.set_hide_status_message("Write something inside your Quick Note first.".into());
        return false;
    }
    let fallback_name = if app.global::<RibbonTheme>().get_discreet_mode() {
        "note.txt"
    } else {
        "secret-note.txt"
    };
    let raw_name = title.trim();
    let mut safe_name = if raw_name.is_empty() {
        fallback_name.to_owned()
    } else {
        raw_name.to_owned()
    };
    if Path::new(&safe_name).extension().is_none() {
        safe_name.push_str(".txt");
    }
    let safe_name = sanitize_filename(&safe_name);
    let safe_name = if safe_name.is_empty() {
        fallback_name.to_owned()
    } else {
        safe_name
    };
    queue.push(PackSource::MemoryNote {
        name: safe_name,
        content: Zeroizing::new(body.into()),
    });
    true
}

fn update_hide_budget_ui(
    app: &AppWindow,
    queue: &[PackSource],
    hidden_queue: &[PackSource],
    cached_cap: &Rc<RefCell<Option<CapacityInfo>>>,
    budget_req_id: &Arc<AtomicU64>,
) {
    let cover = app.get_hide_cover_path().to_string();
    let discreet_mode = app.global::<RibbonTheme>().get_discreet_mode();
    let simple_mode = app.global::<RibbonTheme>().get_simple_mode() && !discreet_mode;
    let dual_enabled =
        app.get_hide_dual_enabled() && !app.get_hide_cover_is_jpeg() && !discreet_mode;
    let cap_opt = *cached_cap.borrow();
    if cover.is_empty() || queue.is_empty() || (dual_enabled && hidden_queue.is_empty()) || cap_opt.is_none() {
        budget_req_id.fetch_add(1, Ordering::SeqCst);
        app.set_hide_budget_tier(0);
        app.set_hide_budget_ratio(0.0);
        app.set_hide_budget_bpp("--".into());
        app.set_hide_budget_label(
            if dual_enabled && !queue.is_empty() && hidden_queue.is_empty() {
                "Add files or a note to Hidden Vault B"
            } else if simple_mode {
                "Pick a photo & secret item"
            } else {
                "Select cover & files"
            }
            .into(),
        );
        app.set_hide_budget_bloom_state(0);
        app.set_hide_budget_coaching_tip(
            if discreet_mode {
                "Choose a cover image and add files or a note to preview container size."
            } else if simple_mode {
                "Choose a cover photo and add a file or Quick Note to see how comfortably it fits."
            } else {
                "Pack one or more files into a PNG or Baseline JPEG to gauge embedding density."
            }
            .into(),
        );
        return;
    }

    if let Some(cap) = cap_opt {
        let req_id = budget_req_id.fetch_add(1, Ordering::SeqCst) + 1;
        if dual_enabled {
            worker::spawn_dual_budget_job(
                app.as_weak(),
                cap,
                queue.to_vec(),
                hidden_queue.to_vec(),
                app.get_compression_level(),
                app.get_strip_timestamps(),
                app.get_experimental_cascade(),
                simple_mode,
                req_id,
                Arc::clone(budget_req_id),
            );
        } else {
            worker::spawn_budget_job(
                app.as_weak(),
                cap,
                queue.to_vec(),
                app.get_compression_level(),
                app.get_strip_timestamps(),
                app.get_experimental_cascade(),
                simple_mode,
                discreet_mode,
                req_id,
                Arc::clone(budget_req_id),
            );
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

fn is_jpeg_carrier(path: &Path) -> bool {
    if let Ok(mut f) = File::open(path) {
        let mut head = [0u8; 12];
        if let Ok(n) = f.read(&mut head)
            && let Ok(kind) = detect_carrier_type(&head[..n])
        {
            return kind == CarrierTypeId::Jpeg;
        }
    }
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
}

fn enforce_extension(mut path: PathBuf, is_jpeg: bool) -> PathBuf {
    let ext_ok = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        if is_jpeg {
            e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg")
        } else {
            e.eq_ignore_ascii_case("png")
        }
    });
    if !ext_ok {
        path.set_extension(if is_jpeg { "jpg" } else { "png" });
    }
    path
}

fn lock_and_wipe_vault_state(
    app: &AppWindow,
    shared_vault: &Arc<Mutex<Option<UnlockedVaultState>>>,
    copied_guard: &Rc<RefCell<Option<Zeroizing<String>>>>,
) {
    // A poisoned mutex must still be wiped: take the inner guard instead of skipping (audit UL-15).
    let mut guard = shared_vault.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = None;
    drop(guard);
    clear_clipboard_if_matched(copied_guard);
    app.set_clipboard_clear_secs(0);
    app.set_vault_unlocked(false);
    app.set_vault_dirty(false);
    app.set_vault_files(ModelRc::new(VecModel::from(Vec::<VaultFileItem>::new())));
    app.set_vault_summary_text("".into());
    app.set_vault_idle_secs_remaining(0);
    app.set_ram_preview_kind(0);
    app.set_ram_preview_title("".into());
    app.set_ram_preview_text("".into());
    app.set_ram_preview_note("".into());
    app.set_ram_preview_image(slint::Image::default());
    app.set_extract_password("".into());
    app.set_vault_note_open(false);
    app.set_vault_note_title(
        if app.global::<RibbonTheme>().get_discreet_mode() {
            "note.txt"
        } else {
            "secret-note.txt"
        }
        .into(),
    );
    app.set_vault_note_body("".into());
}

/// `%SystemRoot%\explorer.exe` (falls back to `C:\Windows`).
fn explorer_exe_path() -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("windir"))
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    root.join("explorer.exe")
}

/// The single `/select,"<path>"` argument for Explorer, built from the `OsStr` path so non-UTF-8
/// names are not mangled.
fn explorer_select_arg(path: &Path) -> std::ffi::OsString {
    let mut arg = std::ffi::OsString::from("/select,\"");
    arg.push(path);
    arg.push("\"");
    arg
}

/// Removes in-RAM Quick Notes from both Hide queues and clears the note editor (audit UL-06).
///
/// Returns `true` if a queued note was dropped. Files queued from disk are left alone: they hold
/// no secret that only exists in memory.
fn wipe_hide_notes(
    app: &AppWindow,
    queue: &Rc<RefCell<Vec<PackSource>>>,
    hidden: &Rc<RefCell<Vec<PackSource>>>,
    cap: &Rc<RefCell<Option<CapacityInfo>>>,
    req: &Arc<AtomicU64>,
) -> bool {
    app.set_hide_note_body("".into());
    app.set_hide_note_open(false);
    let mut removed = false;
    for q in [queue, hidden] {
        let mut q = q.borrow_mut();
        let before = q.len();
        q.retain(|s| !matches!(s, PackSource::MemoryNote { .. }));
        removed |= q.len() != before;
    }
    if removed {
        sync_pack_queue_ui(app, &queue.borrow(), &hidden.borrow(), cap, req);
    }
    removed
}

/// Runs `work` on a background thread and calls `done` with its result on the UI thread.
///
/// Used for file reads and image decodes so a big cover never freezes the window (audit UL-01,
/// UL-03). `done` need not be `Send`; it runs from a Slint timer on the thread that called this.
fn run_off_thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T) + 'static,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    poll_job(rx, Box::new(done));
}

fn poll_job<T: 'static>(rx: std::sync::mpsc::Receiver<T>, done: Box<dyn FnOnce(T)>) {
    Timer::single_shot(Duration::from_millis(25), move || match rx.try_recv() {
        Ok(value) => done(value),
        Err(std::sync::mpsc::TryRecvError::Empty) => poll_job(rx, done),
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
    });
}

/// Arms the Extract tab with `path`: the path is shown at once, the file is read and the preview
/// decoded on a worker thread.
fn arm_vault_container_path(app: &AppWindow, path: &Path) {
    app.set_extract_stego_path(path.display().to_string().into());
    app.set_extract_has_stego_preview(false);
    app.set_extract_status_kind(0);
    app.set_extract_status_message("Reading image…".into());
    let weak = app.as_weak();
    let path = path.to_path_buf();
    run_off_thread(
        move || read_image_prefix_for_preview(&path).map(|bytes| decode_preview_pixels(&bytes)),
        move |res| {
            let Some(app) = weak.upgrade() else { return };
            match res {
                Ok(preview) => {
                    if let Some(p) = preview {
                        app.set_extract_stego_preview(p.into_image());
                        app.set_extract_has_stego_preview(true);
                    }
                    app.set_extract_status_message("".into());
                }
                Err(err) => {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(err.into());
                }
            }
        },
    );
}

fn main() -> Result<(), slint::PlatformError> {
    // Developer aid: ibbon-ui --ds-gallery [--dark] shows the v1.2 design components.
    if std::env::args().any(|a| a == "--ds-gallery") {
        let gallery = DsGallery::new()?;
        if std::env::args().any(|a| a == "--dark") {
            gallery.global::<RibbonTheme>().set_theme_id(1);
        }
        return gallery.run();
    }
    let app = AppWindow::new()?;
    app.on_file_label(|path| {
        std::path::Path::new(path.as_str())
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string())
            .into()
    });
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
            arm_vault_container_path(&app, &p);
        }
    }

    let pack_queue: Rc<RefCell<Vec<PackSource>>> = Rc::new(RefCell::new(Vec::new()));
    let hidden_pack_queue: Rc<RefCell<Vec<PackSource>>> = Rc::new(RefCell::new(Vec::new()));
    let cached_hide_capacity: Rc<RefCell<Option<CapacityInfo>>> = Rc::new(RefCell::new(None));
    let budget_req_id: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let shared_vault: Arc<Mutex<Option<UnlockedVaultState>>> = Arc::new(Mutex::new(None));
    let in_memory_stego: Arc<Mutex<Option<Vec<u8>>>> = Arc::new(Mutex::new(None));
    let copied_secret_text: Rc<RefCell<Option<Zeroizing<String>>>> = Rc::new(RefCell::new(None));

    // Onboarding callbacks
    app.invoke_focus_shortcuts();
    {
        let weak = app.as_weak();
        app.on_dismiss_onboarding(move || {
            if let Some(app) = weak.upgrade() {
                app.set_show_onboarding(false);
                app.invoke_focus_shortcuts();
            }
        });
    }
    {
        let weak = app.as_weak();
        app.on_replay_onboarding(move || {
            if let Some(app) = weak.upgrade() {
                app.set_onboarding_step(0);
                app.set_show_onboarding(true);
                app.invoke_focus_shortcuts();
            }
        });
    }

    // Hide & Multi-File Pack Queue callbacks
    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_pick_hide_cover(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = FileDialog::new()
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            let (weak, queue_rc, hidden_rc, cap_rc, req_arc) = (
                weak.clone(),
                queue_rc.clone(),
                hidden_rc.clone(),
                cap_rc.clone(),
                req_arc.clone(),
            );
            app.set_hide_status_kind(0);
            app.set_hide_status_message("Reading cover…".into());
            let path_for_worker = path.clone();
            run_off_thread(
                move || -> Result<(CapacityInfo, Option<PreviewPixels>), String> {
                    let bytes = read_image_prefix_for_preview(&path_for_worker)?;
                    let cap = inspect_carrier_capacity(&bytes).map_err(|e| e.to_string())?;
                    Ok((cap, decode_preview_pixels(&bytes)))
                },
                move |res| {
                    let Some(app) = weak.upgrade() else { return };
                    match res {
                        Ok((cap, preview)) => {
                            if let Some(p) = preview {
                                app.set_hide_cover_preview(p.into_image());
                                app.set_hide_has_cover_preview(true);
                            } else {
                                app.set_hide_has_cover_preview(false);
                            }
                            app.set_hide_cover_path(path.display().to_string().into());
                            let is_jpeg = cap.carrier_type == CarrierTypeId::Jpeg;
                            app.set_hide_cover_is_jpeg(is_jpeg);
                            if is_jpeg && app.get_hide_dual_enabled() {
                                app.set_hide_dual_enabled(false);
                                clear_hidden_dual_state(&app, &hidden_rc);
                            }
                            let discreet_mode = app.global::<RibbonTheme>().get_discreet_mode();
                            let simple_mode =
                                app.global::<RibbonTheme>().get_simple_mode() && !discreet_mode;
                            let desc = if discreet_mode {
                                format!(
                                    "{} {}×{} • Ready",
                                    match cap.carrier_type {
                                        CarrierTypeId::Png => "PNG",
                                        CarrierTypeId::Jpeg => "JPEG",
                                    },
                                    cap.width,
                                    cap.height,
                                )
                            } else if simple_mode {
                                format!(
                                    "{} {}×{} • Ready for keepsakes (~{} limit)",
                                    match cap.carrier_type {
                                        CarrierTypeId::Png => "PNG",
                                        CarrierTypeId::Jpeg => "JPEG",
                                    },
                                    cap.width,
                                    cap.height,
                                    format_bytes(cap.max_payload_cipher_bytes as usize),
                                )
                            } else {
                                match cap.carrier_type {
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
                                }
                            };
                            app.set_hide_cover_info(desc.into());
                            *cap_rc.borrow_mut() = Some(cap);
                            let existing_out = app.get_hide_output_path().to_string();
                            if !existing_out.is_empty() {
                                let synced = enforce_extension(
                                    PathBuf::from(existing_out),
                                    cap.carrier_type == CarrierTypeId::Jpeg,
                                );
                                app.set_hide_output_path(synced.display().to_string().into());
                            }
                            app.set_hide_last_output_path("".into());
                            app.set_hide_status_kind(0);
                            update_hide_budget_ui(
                                &app,
                                &queue_rc.borrow(),
                                &hidden_rc.borrow(),
                                &cap_rc,
                                &req_arc,
                            );
                            app.set_hide_status_message("".into());
                        }
                        Err(err) => {
                            app.set_hide_status_kind(2);
                            app.set_hide_status_message(err.into());
                        }
                    }
                },
            );
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_add_hide_pack_files(move || {
            let Some(app) = weak.upgrade() else { return };
            if !push_picked_files_to_queue(&queue_rc) {
                return;
            }
            app.set_hide_status_kind(0);
            sync_pack_queue_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_add_hide_note(move |title, body| {
            let Some(app) = weak.upgrade() else { return };
            if !append_memory_note_to_queue(&app, &mut queue_rc.borrow_mut(), &title, &body) {
                return;
            }
            app.set_hide_note_body("".into());
            app.set_hide_note_open(false);
            app.set_hide_status_kind(0);
            sync_pack_queue_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_remove_hide_pack_file(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            if idx >= 0 {
                let mut q = queue_rc.borrow_mut();
                if (idx as usize) < q.len() {
                    q.remove(idx as usize);
                }
            }
            sync_pack_queue_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_clear_hide_pack_files(move || {
            let Some(app) = weak.upgrade() else { return };
            queue_rc.borrow_mut().clear();
            sync_pack_queue_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    // Opt-in Dual-Ribbon Hidden Vault B queue callbacks
    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_dual_vault_toggled(move || {
            let Some(app) = weak.upgrade() else { return };
            if app.get_hide_dual_enabled() && app.get_hide_cover_is_jpeg() {
                app.set_hide_dual_enabled(false);
                clear_hidden_dual_state(&app, &hidden_rc);
                app.set_hide_status_kind(2);
                app.set_hide_status_message("Dual-Ribbon decoy vaults are supported on PNG images only.".into());
            } else if !app.get_hide_dual_enabled() {
                clear_hidden_dual_state(&app, &hidden_rc);
                app.set_hide_status_kind(0);
            } else {
                if app.get_png_mode() == 0 {
                    app.set_png_mode(1);
                }
                app.set_hide_status_kind(0);
            }
            update_hide_budget_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_add_hidden_pack_files(move || {
            let Some(app) = weak.upgrade() else { return };
            if !push_picked_files_to_queue(&hidden_rc) {
                return;
            }
            app.set_hide_status_kind(0);
            sync_hidden_pack_queue_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_add_hidden_note(move |title, body| {
            let Some(app) = weak.upgrade() else { return };
            if !append_memory_note_to_queue(&app, &mut hidden_rc.borrow_mut(), &title, &body) {
                return;
            }
            app.set_hide_hidden_note_body("".into());
            app.set_hide_hidden_note_open(false);
            app.set_hide_status_kind(0);
            sync_hidden_pack_queue_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_remove_hidden_pack_file(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            if idx >= 0 {
                let mut q = hidden_rc.borrow_mut();
                if (idx as usize) < q.len() {
                    q.remove(idx as usize);
                }
            }
            sync_hidden_pack_queue_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_clear_hidden_pack_files(move || {
            let Some(app) = weak.upgrade() else { return };
            hidden_rc.borrow_mut().clear();
            sync_hidden_pack_queue_ui(&app, &queue_rc.borrow(), &hidden_rc.borrow(), &cap_rc, &req_arc);
        });
    }

    {
        let weak = app.as_weak();
        app.on_pick_hide_output(move || {
            let Some(app) = weak.upgrade() else { return };
            let cover = PathBuf::from(app.get_hide_cover_path().to_string());
            let is_jpg = is_jpeg_carrier(&cover);
            let default_name = default_output_name(
                is_jpg,
                app.global::<RibbonTheme>().get_discreet_mode(),
            );
            let mut dlg = FileDialog::new().set_file_name(default_name);
            dlg = if is_jpg {
                dlg.add_filter("Baseline JPEG", &["jpg", "jpeg"])
            } else {
                dlg.add_filter("PNG Image", &["png"])
            };
            let Some(path) = dlg.save_file() else {
                return;
            };
            let path = enforce_extension(path, is_jpg);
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
        app.on_generate_hide_password(move || {
            let Some(app) = weak.upgrade() else { return };
            let generated = match generate_word_ribbon_passphrase() {
                Ok(p) => Zeroizing::new(p),
                Err(err) => {
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(err.into());
                    return;
                }
            };
            let (score, label) = generated_passphrase_strength();
            app.set_hide_password(generated.as_str().into());
            app.set_hide_password_visible(true);
            app.set_hide_password_strength(score);
            app.set_hide_password_label(label.into());
        });
    }

    {
        let weak = app.as_weak();
        app.on_hidden_password_edited(move |pw| {
            let Some(app) = weak.upgrade() else { return };
            let (score, label) = estimate_password_strength(pw.as_str());
            app.set_hide_hidden_password_strength(score);
            app.set_hide_hidden_password_label(label.into());
        });
    }

    {
        let weak = app.as_weak();
        app.on_generate_hidden_password(move || {
            let Some(app) = weak.upgrade() else { return };
            let pw_a = Zeroizing::new(app.get_hide_password().to_string());
            let mut generated = match generate_word_ribbon_passphrase() {
                Ok(p) => Zeroizing::new(p),
                Err(err) => {
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(err.into());
                    return;
                }
            };
            if *generated == *pw_a
                && let Ok(p) = generate_word_ribbon_passphrase()
            {
                generated = Zeroizing::new(p);
            }
            let (score, label) = generated_passphrase_strength();
            app.set_hide_hidden_password(generated.as_str().into());
            app.set_hide_hidden_password_visible(true);
            app.set_hide_hidden_password_strength(score);
            app.set_hide_hidden_password_label(label.into());
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        let cap_rc = cached_hide_capacity.clone();
        let req_arc = budget_req_id.clone();
        app.on_refresh_hide_budget(move || {
            if let Some(app) = weak.upgrade() {
                let discreet = app.global::<RibbonTheme>().get_discreet_mode();
                sync_discreet_idle_copy(&app, discreet, queue_rc.borrow().is_empty());
                if discreet && app.get_hide_dual_enabled() {
                    app.set_hide_dual_enabled(false);
                    clear_hidden_dual_state(&app, &hidden_rc);
                } else if app.get_hide_dual_enabled()
                    && !app.get_hide_cover_is_jpeg()
                    && !discreet
                    && app.get_png_mode() == 0
                {
                    app.set_png_mode(1);
                }
                update_hide_budget_ui(
                    &app,
                    &queue_rc.borrow(),
                    &hidden_rc.borrow(),
                    &cap_rc,
                    &req_arc,
                );
            }
        });
    }

    {
        let weak = app.as_weak();
        let queue_rc = pack_queue.clone();
        let hidden_rc = hidden_pack_queue.clone();
        app.on_run_hide(move || {
            let Some(app) = weak.upgrade() else { return };
            let cover_str = app.get_hide_cover_path().to_string();
            let out_str = app.get_hide_output_path().to_string();
            let payloads = queue_rc.borrow().clone();
            let discreet_mode = app.global::<RibbonTheme>().get_discreet_mode();
            let dual_enabled =
                app.get_hide_dual_enabled() && !app.get_hide_cover_is_jpeg() && !discreet_mode;
            let hidden_payloads = if dual_enabled {
                hidden_rc.borrow().clone()
            } else {
                Vec::new()
            };

            if cover_str.is_empty() || payloads.is_empty() || out_str.is_empty() {
                app.set_hide_status_kind(2);
                app.set_hide_status_message(
                    "Select a cover photo, queue secret file(s) or a Quick Note, and pick a save location first.".into(),
                );
                return;
            }
            if same_file(Path::new(&cover_str), Path::new(&out_str)) {
                app.set_hide_status_kind(2);
                app.set_hide_status_message(
                    "The save location is the original image itself. Choose a different file name so the original is kept.".into(),
                );
                return;
            }
            if dual_enabled && hidden_payloads.is_empty() {
                app.set_hide_status_kind(2);
                app.set_hide_status_message(
                    "Dual-Ribbon requires at least one file or Quick Note in BOTH Decoy Vault A and Hidden Vault B.".into(),
                );
                return;
            }

            let password = Zeroizing::new(app.get_hide_password().to_string());
            let hidden_password = Zeroizing::new(app.get_hide_hidden_password().to_string());
            if password.is_empty() {
                app.set_hide_status_kind(2);
                app.set_hide_status_message("Passphrase must not be empty.".into());
                return;
            }
            if dual_enabled {
                if hidden_password.is_empty() {
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message("Hidden Vault B passphrase must not be empty.".into());
                    return;
                }
                if *password == *hidden_password {
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(
                        "Decoy Password A and Hidden Password B must be distinct.".into(),
                    );
                    return;
                }
            }

            app.set_hide_password("".into());
            app.set_hide_password_visible(false);
            app.set_hide_password_strength(0);
            app.set_hide_password_label("Enter passphrase".into());
            app.set_hide_hidden_password("".into());
            app.set_hide_hidden_password_visible(false);
            app.set_hide_hidden_password_strength(0);
            app.set_hide_hidden_password_label("Enter hidden passphrase".into());
            if !app.get_hide_note_open() {
                app.set_hide_note_body("".into());
            }

            let cover = PathBuf::from(cover_str);
            let output = enforce_extension(PathBuf::from(out_str), is_jpeg_carrier(&cover));
            app.set_hide_output_path(output.display().to_string().into());
            app.set_hide_last_output_path("".into());
            let compression_level = app.get_compression_level();
            let oxipng_preset = app.get_oxipng_preset().clamp(0, 6) as u8;
            let png_mode = app.get_png_mode();
            let strip_timestamps = app.get_strip_timestamps();
            let experimental_cascade = app.get_experimental_cascade();
            let simple_mode = app.global::<RibbonTheme>().get_simple_mode() && !discreet_mode;

            app.set_busy(true);
            app.set_hide_status_kind(0);
            if dual_enabled {
                worker::spawn_dual_hide_job(
                    app.as_weak(),
                    cover,
                    payloads,
                    hidden_payloads,
                    output,
                    password,
                    hidden_password,
                    compression_level,
                    oxipng_preset,
                    png_mode,
                    strip_timestamps,
                    experimental_cascade,
                    simple_mode,
                    discreet_mode,
                );
            } else {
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
                    simple_mode,
                    discreet_mode,
                );
            }
        });
    }

    // Unified Vault / Open callbacks
    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        let mem_stego_arc = in_memory_stego.clone();
        let clip_rc = copied_secret_text.clone();
        app.on_pick_extract_stego(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(path) = FileDialog::new()
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            if let Ok(mut mg) = mem_stego_arc.lock() {
                *mg = None;
            }
            app.set_repack_last_output_path("".into());
            lock_and_wipe_vault_state(&app, &vault_arc, &clip_rc);
            arm_vault_container_path(&app, &path);
        });
    }

    {
        let weak = app.as_weak();
        let mem_stego_arc = in_memory_stego.clone();
        let vault_arc = shared_vault.clone();
        let clip_rc = copied_secret_text.clone();
        app.on_load_demo_keepsake(move || {
            let Some(app) = weak.upgrade() else { return };
            lock_and_wipe_vault_state(&app, &vault_arc, &clip_rc);
            app.set_busy(true);
            app.set_extract_status_kind(0);
            worker::spawn_demo_keepsake_job(app.as_weak(), mem_stego_arc.clone());
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        let mem_stego_arc = in_memory_stego.clone();
        app.on_run_unlock_vault(move || {
            let Some(app) = weak.upgrade() else { return };
            let stego_str = app.get_extract_stego_path().to_string();
            if stego_str.is_empty() {
                app.set_extract_status_kind(2);
                app.set_extract_status_message("Select an image container first.".into());
                return;
            }
            let password = Zeroizing::new(app.get_extract_password().to_string());
            app.set_extract_password("".into());
            if password.is_empty() {
                app.set_extract_status_kind(2);
                app.set_extract_status_message("Passphrase must not be empty.".into());
                return;
            }

            let source = if stego_str == "(In-RAM Demo Keepsake)" {
                let Some(bytes) = mem_stego_arc.lock().ok().and_then(|g| g.clone()) else {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(
                        "Demo postcard expired from RAM — click Try Demo Picture again.".into(),
                    );
                    return;
                };
                ContainerSource::InMemory(bytes)
            } else {
                ContainerSource::DiskFile(PathBuf::from(stego_str))
            };
            let max_mb = app.get_max_decompressed_mb().max(16) as u64;
            let discreet_mode = app.global::<RibbonTheme>().get_discreet_mode();
            let playful_copy = app.get_playful_copy() && !discreet_mode;
            reset_idle_timer(&app);
            app.set_busy(true);
            app.set_extract_status_kind(0);
            worker::spawn_unlock_vault_job(
                app.as_weak(),
                source,
                password,
                max_mb,
                playful_copy,
                discreet_mode,
                vault_arc.clone(),
            );
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        let clip_rc = copied_secret_text.clone();
        let (queue_rc, hidden_rc) = (pack_queue.clone(), hidden_pack_queue.clone());
        let (cap_rc, req_arc) = (cached_hide_capacity.clone(), budget_req_id.clone());
        app.on_lock_and_wipe_vault(move || {
            if let Some(app) = weak.upgrade() {
                lock_and_wipe_vault_state(&app, &vault_arc, &clip_rc);
                wipe_hide_notes(&app, &queue_rc, &hidden_rc, &cap_rc, &req_arc);
                app.invoke_focus_shortcuts();
                app.set_extract_status_kind(1);
                app.set_extract_status_message(
                    "Locked — unlocked files, previews, copied text and unsent Quick Notes were cleared from memory (best effort).".into(),
                );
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
        app.on_add_vault_files(move || {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            let Some(paths) = FileDialog::new().pick_files() else {
                return;
            };
            if paths.is_empty() {
                return;
            }
            let strip = app.get_strip_timestamps();
            let mut new_entries = Vec::with_capacity(paths.len());
            for path in paths {
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message("Payload filename must be valid UTF-8.".into());
                    return;
                };
                let bytes = match fs::read(&path) {
                    Ok(b) => b,
                    Err(e) => {
                        app.set_extract_status_kind(2);
                        app.set_extract_status_message(format!("Failed to read {}: {e}", path.display()).into());
                        return;
                    }
                };
                let mtime = if strip {
                    0
                } else {
                    fs::metadata(&path)
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                };
                match VaultEntry::from_bytes(name, bytes, mtime) {
                    Ok(entry) => new_entries.push(entry),
                    Err(e) => {
                        app.set_extract_status_kind(2);
                        app.set_extract_status_message(e.to_string().into());
                        return;
                    }
                }
            }

            let updated = vault_arc.lock().ok().and_then(|mut guard| {
                let state = guard.as_mut()?;
                state.extracted.vault.entries.extend(new_entries);
                state.extracted.vault.normalize_names();
                let count = state.extracted.vault.entries.len();
                let rows = build_vault_rows(&state.extracted.vault.entries);
                Some((state.extracted.embedding_mode, count, rows))
            });
            if let Some((mode, count, rows)) = updated {
                app.set_vault_files(ModelRc::new(VecModel::from(rows)));
                app.set_vault_dirty(true);
                app.set_vault_summary_text(
                    vault_modified_summary(
                        mode,
                        count,
                        app.global::<RibbonTheme>().get_discreet_mode(),
                        false,
                    )
                    .into(),
                );
                app.set_extract_status_kind(1);
                app.set_extract_status_message(
                    format!("Added file(s) in RAM ({count} total). Pick a fresh cover photo to save.").into(),
                );
            }
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        app.on_add_vault_note(move |title, body| {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            if body.trim().is_empty() {
                app.set_extract_status_kind(2);
                app.set_extract_status_message("Write something inside your Quick Note first.".into());
                return;
            }
            let fallback_name = if app.global::<RibbonTheme>().get_discreet_mode() {
                "note.txt"
            } else {
                "secret-note.txt"
            };
            let raw_name = title.trim();
            let mut safe_name = if raw_name.is_empty() {
                fallback_name.to_owned()
            } else {
                raw_name.to_owned()
            };
            if Path::new(&safe_name).extension().is_none() {
                safe_name.push_str(".txt");
            }
            let safe_name = sanitize_filename(&safe_name);
            let safe_name = if safe_name.is_empty() {
                fallback_name.to_owned()
            } else {
                safe_name
            };
            let mtime = if app.get_strip_timestamps() {
                0
            } else {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            };
            let entry = match VaultEntry::from_bytes(&safe_name, body.as_bytes().to_vec(), mtime) {
                Ok(e) => e,
                Err(e) => {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(e.to_string().into());
                    return;
                }
            };
            let updated = vault_arc.lock().ok().and_then(|mut guard| {
                let state = guard.as_mut()?;
                state.extracted.vault.entries.push(entry);
                state.extracted.vault.normalize_names();
                let count = state.extracted.vault.entries.len();
                let rows = build_vault_rows(&state.extracted.vault.entries);
                Some((state.extracted.embedding_mode, count, rows))
            });
            if let Some((mode, count, rows)) = updated {
                app.set_vault_note_body("".into());
                app.set_vault_note_open(false);
                app.set_vault_files(ModelRc::new(VecModel::from(rows)));
                app.set_vault_dirty(true);
                app.set_vault_summary_text(
                    vault_modified_summary(
                        mode,
                        count,
                        app.global::<RibbonTheme>().get_discreet_mode(),
                        false,
                    )
                    .into(),
                );
                app.set_extract_status_kind(1);
                app.set_extract_status_message(
                    format!("Tucked Quick Note '{safe_name}' in RAM ({count} total). Save onto a fresh photo to keep changes.")
                        .into(),
                );
            }
        });
    }

    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        app.on_remove_vault_item(move |idx| {
            let Some(app) = weak.upgrade() else { return };
            reset_idle_timer(&app);
            if idx < 0 {
                return;
            }
            let Ok(mut guard) = vault_arc.lock() else {
                return;
            };
            let Some(state) = guard.as_mut() else {
                return;
            };
            if (idx as usize) >= state.extracted.vault.entries.len() {
                return;
            }
            if state.extracted.vault.entries.len() <= 1 {
                app.set_extract_status_kind(2);
                app.set_extract_status_message("Vault must keep at least 1 file before re-packing.".into());
                return;
            }
            let removed = state.extracted.vault.entries.remove(idx as usize);
            state.extracted.vault.normalize_names();
            let count = state.extracted.vault.entries.len();
            let rows = build_vault_rows(&state.extracted.vault.entries);
            let mode = state.extracted.embedding_mode;
            drop(guard);

            app.set_ram_preview_kind(0);
            app.set_ram_preview_title("".into());
            app.set_ram_preview_text("".into());
            app.set_ram_preview_note("".into());
            app.set_ram_preview_image(slint::Image::default());
            app.set_vault_files(ModelRc::new(VecModel::from(rows)));
            app.set_vault_dirty(true);
            app.set_vault_summary_text(
                vault_modified_summary(
                    mode,
                    count,
                    app.global::<RibbonTheme>().get_discreet_mode(),
                    true,
                )
                .into(),
            );
            app.set_extract_status_kind(1);
            app.set_extract_status_message(
                format!("Removed '{}' from RAM vault ({count} left).", removed.sanitized_name).into(),
            );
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
                app.set_ram_preview_image(slint::Image::default());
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
                Some(save_vault_entries_to_dir(&entries, &out_dir, Overwrite::Replace))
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
                Some(save_vault_entries_to_dir(&entries, &out_dir, Overwrite::Replace))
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
            let (fresh_title, fresh_warning) =
                fresh_cover_prompt(app.global::<RibbonTheme>().get_discreet_mode());
            let Some(fresh_cover) = FileDialog::new()
                .set_title(fresh_title)
                .add_filter("Supported Images (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
            else {
                return;
            };
            if old_stego.as_ref().is_some_and(|p| p == &fresh_cover) {
                app.set_extract_status_kind(2);
                app.set_extract_status_message(fresh_warning.into());
                return;
            }
            let is_jpg = is_jpeg_carrier(&fresh_cover);
            let mut dlg = FileDialog::new()
                .set_file_name(if is_jpg { "repacked.jpg" } else { "repacked.png" });
            dlg = if is_jpg {
                dlg.add_filter("Baseline JPEG", &["jpg", "jpeg"])
            } else {
                dlg.add_filter("PNG Image", &["png"])
            };
            let Some(raw_out_path) = dlg.save_file() else {
                return;
            };
            let out_path = enforce_extension(raw_out_path, is_jpg);
            if out_path == fresh_cover || old_stego.as_ref().is_some_and(|p| p == &out_path) {
                app.set_extract_status_kind(2);
                app.set_extract_status_message(
                    "Choose a separate output path from both the cover and open container.".into(),
                );
                return;
            }
            app.set_repack_last_output_path("".into());
            app.set_busy(true);
            let discreet_mode = app.global::<RibbonTheme>().get_discreet_mode();
            let simple_mode = app.global::<RibbonTheme>().get_simple_mode() && !discreet_mode;
            worker::spawn_repack_vault_job(
                app.as_weak(),
                fresh_cover,
                out_path,
                app.get_compression_level(),
                app.get_oxipng_preset().clamp(0, 6) as u8,
                app.get_png_mode(),
                app.get_experimental_cascade(),
                simple_mode,
                discreet_mode,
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
            app.set_analyze_has_cover_preview(false);
            app.set_analyze_cover_path(path.display().to_string().into());
            app.set_analyze_has_stego_preview(false);
            app.set_analyze_has_diff_preview(false);
            app.set_analyze_status_kind(0);
            let weak = weak.clone();
            run_off_thread(
                move || {
                    read_image_prefix_for_preview(&path)
                        .ok()
                        .and_then(|b| decode_preview_pixels(&b))
                },
                move |preview| {
                    let Some(app) = weak.upgrade() else { return };
                    if let Some(p) = preview {
                        app.set_analyze_cover_preview(p.into_image());
                        app.set_analyze_has_cover_preview(true);
                    }
                },
            );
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
            let cover_str = app.get_analyze_cover_path().to_string();
            let payload_str = app.get_analyze_payload_path().to_string();
            if cover_str.is_empty() || payload_str.is_empty() {
                app.set_analyze_status_kind(2);
                app.set_analyze_status_message("Select cover image and payload file first.".into());
                return;
            }
            let password = Zeroizing::new(app.get_analyze_password().to_string());
            app.set_analyze_password("".into());
            if password.is_empty() {
                app.set_analyze_status_kind(2);
                app.set_analyze_status_message("Passphrase must not be empty.".into());
                return;
            }

            let cover = PathBuf::from(cover_str);
            let payload = PathBuf::from(payload_str);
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

    {
        let weak = app.as_weak();
        app.on_idle_lock_changed(move || {
            if let Some(app) = weak.upgrade()
                && app.get_vault_unlocked()
            {
                reset_idle_timer(&app);
            }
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
        app.on_reveal_in_explorer(move |path_str| {
            let p = PathBuf::from(path_str.as_str());
            if !p.is_file() {
                return;
            }
            // Absolute path under %SystemRoot%: a bare "explorer.exe" would run a copy planted
            // beside the portable exe first (audit UL-10).
            let mut cmd = std::process::Command::new(explorer_exe_path());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.raw_arg(explorer_select_arg(&p));
            }
            #[cfg(not(windows))]
            {
                cmd.arg(explorer_select_arg(&p));
            }
            if let Err(err) = cmd.spawn()
                && let Some(app) = weak.upgrade()
            {
                let msg = format!("Could not open Windows Explorer: {err}");
                if app.get_active_tab() == 1 {
                    app.set_extract_status_kind(2);
                    app.set_extract_status_message(msg.into());
                } else {
                    app.set_hide_status_kind(2);
                    app.set_hide_status_message(msg.into());
                }
            }
        });
    }

    {
        let weak = app.as_weak();
        let surprise_idx = Rc::new(RefCell::new(0usize));
        app.on_surprise_theme(move || {
            const PRESETS: &[(i32, i32, i32, &str)] = &[
                (0, 0, 1, "Tea Party"),
                (1, 0, 4, "Midnight Tea"),
                (2, 0, 1, "Sakura Blossom + Sakura Rose + Soft Polka Dots"),
                (3, 3, 3, "Lavender Mist + Sky Periwinkle + Petal Watermark"),
                (4, 6, 2, "Matcha Cream + Matcha Leaf + Diagonal Ribbon Stripes"),
                (5, 1, 4, "Midnight Petal + Berry Plum + Ambient Glow"),
            ];
            let Some(app) = weak.upgrade() else { return };
            let theme = app.global::<RibbonTheme>();
            let cur = (
                theme.get_theme_id(),
                theme.get_accent_id(),
                theme.get_pattern_id(),
            );
            let mut idx = surprise_idx.borrow_mut();
            let mut chosen = PRESETS[*idx % PRESETS.len()];
            if (chosen.0, chosen.1, chosen.2) == cur {
                *idx += 1;
                chosen = PRESETS[*idx % PRESETS.len()];
            }
            *idx = (*idx + 1) % PRESETS.len();
            theme.set_discreet_mode(false);
            theme.set_theme_id(chosen.0);
            theme.set_accent_id(chosen.1);
            theme.set_pattern_id(chosen.2);
            app.invoke_sync_native_palette();
            app.set_settings_status_kind(1);
            app.set_settings_status_message(format!("Applied \"{}\" preset!", chosen.3).into());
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

    // 500ms timer: FlowerMark busy breathing pulse + 1-second idle/cooldown/clipboard ticks
    let security_timer = Timer::default();
    let half_tick = Rc::new(RefCell::new(false));
    {
        let weak = app.as_weak();
        let vault_arc = shared_vault.clone();
        let clip_rc = copied_secret_text.clone();
        let half_tick_rc = half_tick.clone();
        security_timer.start(TimerMode::Repeated, Duration::from_millis(500), move || {
            let Some(app) = weak.upgrade() else { return };

            if app.get_busy() && !app.global::<RibbonTheme>().get_reduced_motion() {
                app.set_busy_pulse_phase(!app.get_busy_pulse_phase());
            } else if app.get_busy_pulse_phase() {
                app.set_busy_pulse_phase(false);
            }

            let mut second_elapsed = half_tick_rc.borrow_mut();
            *second_elapsed = !*second_elapsed;
            if !*second_elapsed {
                return;
            }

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
                        "Auto-locked on window minimize — unlocked files and previews cleared from memory.".into(),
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
                            "Auto-locked after inactivity — unlocked files and previews cleared from memory.".into(),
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

    #[test]
    fn explorer_is_an_absolute_system_path_and_select_arg_is_one_quoted_string() {
        let exe = super::explorer_exe_path();
        assert!(exe.is_absolute(), "{exe:?}");
        assert!(exe.ends_with("explorer.exe"));
        let arg = super::explorer_select_arg(std::path::Path::new(r"C:\My Files\a b.png"));
        assert_eq!(arg.to_str().unwrap(), r#"/select,"C:\My Files\a b.png""#);
    }
}
