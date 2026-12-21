//! Flower Ribbon desktop app: a web UI (`ui/`) on top of the same Rust engine as the CLI.
//!
//! The page never sees more than it needs: files are chosen through native dialogs in Rust, only
//! paths and small summaries cross into the page, heavy work runs on blocking worker threads, and
//! the unlocked vault lives only in this process's memory. Passwords come from the page as strings
//! and are wiped after use.
//!
//! The app itself writes no Registry or `%AppData%` entries. WebView2 normally keeps its profile in
//! `%LOCALAPPDATA%`, so the window is created with a profile folder in the temp directory that is
//! wiped at start and exit.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use ribbon_core::carrier::CapacityInfo;
use ribbon_core::format::vault::{RibbonVault, VaultEntry};
use ribbon_core::format::{CarrierTypeId, EmbeddingMode};
use ribbon_core::pipeline::{
    ExtractOptions, ExtractedVault, HideOptions, Overwrite, detect_carrier_type, extract_vault_from_memory,
    hide_vault_in_memory, inspect_carrier_capacity, write_bytes_atomic,
};
use ribbon_eval::report::{evaluate_jpeg_roundtrip_with_stego, evaluate_png_roundtrip_with_stego};
use ribbon_gui_core::portable::{
    PortableSettings, delete_portable_settings, load_portable_settings, save_portable_settings,
    settings_file_exists,
};
use ribbon_gui_core::{
    PackSource, build_demo_keepsake_png, compute_hide_budget_cached, estimate_password_strength,
    file_kind_tag, format_bytes, generate_word_ribbon_passphrase, generated_passphrase_strength,
    read_image_prefix_for_preview, same_file,
};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use zeroize::Zeroizing;

/// Largest image the page is given as an inline preview.
const MAX_INLINE_IMAGE: usize = 12 * 1024 * 1024;
/// Longest text shown in the in-memory preview.
const MAX_TEXT_PREVIEW: usize = 512 * 1024;

struct AppState {
    settings: Mutex<PortableSettings>,
    vault: Mutex<Option<ExtractedVault>>,
    sample: Mutex<Option<Vec<u8>>>,
    /// Number of locks started, and the newest one the person cancelled. A lock whose number is at or
    /// below `cancelled` never writes its file, so a cancelled run cannot finish later by surprise.
    started: Arc<AtomicU64>,
    cancelled: Arc<AtomicU64>,
    /// Folder of the last file the person picked or saved, so dialogs open where they left off.
    last_dir: Mutex<Option<PathBuf>>,
    /// Latest window size, written back to the settings file on exit when that file exists.
    window: Mutex<Option<(i32, i32)>>,
}

// ---- Shapes sent to the page ------------------------------------------------------------------

#[derive(Serialize)]
struct CoverInfo {
    path: String,
    name: String,
    kind: &'static str,
    width: u32,
    height: u32,
    capacity_text: String,
    preview: Option<String>,
}

#[derive(Serialize)]
struct FileInfo {
    path: String,
    name: String,
    size_text: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Item {
    File {
        path: String,
        /// New name inside the photo (the file on disk keeps its name).
        #[serde(default)]
        name: Option<String>,
    },
    Note { name: String, text: String },
}

#[derive(Serialize)]
struct Fit {
    tier: i32,
    ratio: f32,
    label: String,
    tip: String,
}

#[derive(Serialize)]
struct Strength {
    score: i32,
    label: String,
}

#[derive(Serialize)]
struct Generated {
    password: String,
    score: i32,
    label: String,
}

#[derive(Serialize)]
struct HideResult {
    output_path: String,
    output_name: String,
    items: usize,
    final_size: String,
    overflow: bool,
}

#[derive(Serialize)]
struct ContainerInfo {
    /// `"file"` or `"sample"`.
    source: &'static str,
    path: String,
    name: String,
    size_text: String,
    preview: Option<String>,
}

#[derive(Serialize)]
struct VaultRow {
    index: usize,
    name: String,
    size_text: String,
    kind: &'static str,
}

#[derive(Serialize)]
struct Unlocked {
    rows: Vec<VaultRow>,
    mode: String,
}

#[derive(Serialize)]
struct Preview {
    /// `"text"`, `"image"` or `"binary"`.
    kind: &'static str,
    title: String,
    text: String,
    note: String,
    data_url: Option<String>,
}

#[derive(Serialize)]
struct SaveResult {
    dir: String,
    saved: usize,
}

#[derive(Serialize)]
struct Metric {
    label: String,
    value: String,
    hint: String,
}

#[derive(Serialize)]
struct Analysis {
    headline: String,
    verdict: &'static str,
    metrics: Vec<Metric>,
    before: Option<String>,
    after: Option<String>,
}

// ---- Helpers ----------------------------------------------------------------------------------

fn to_sources(items: &[Item]) -> Vec<PackSource> {
    items
        .iter()
        .map(|it| match it {
            Item::File { path, .. } => PackSource::DiskFile(PathBuf::from(path)),
            Item::Note { name, text } => PackSource::MemoryNote {
                name: name.clone(),
                content: Zeroizing::new(text.clone()),
            },
        })
        .collect()
}

fn file_name(path: &Path) -> String {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_owned()
}

fn capacity_of(path: &Path) -> Result<CapacityInfo, String> {
    let bytes = read_image_prefix_for_preview(path)?;
    inspect_carrier_capacity(&bytes).map_err(|e| e.to_string())
}

fn mime_of(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        Some("image/jpeg")
    } else {
        None
    }
}

fn data_url(bytes: &[u8]) -> Option<String> {
    let mime = mime_of(bytes)?;
    (bytes.len() <= MAX_INLINE_IMAGE)
        .then(|| format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn mode_from_quality(q: u32) -> EmbeddingMode {
    match q {
        1 => EmbeddingMode::PngV2HillStc7,
        2 => EmbeddingMode::PngV3HillStc10,
        3 => EmbeddingMode::PngV4TernaryStc,
        _ => EmbeddingMode::PngV1Lsb,
    }
}

fn settings_of(state: &State<'_, AppState>) -> PortableSettings {
    state.settings.lock().map(|g| g.clone()).unwrap_or_default()
}

fn describe_cover(path: &Path) -> Result<CoverInfo, String> {
    let cap = capacity_of(path)?;
    let kind = match cap.carrier_type {
        CarrierTypeId::Png => "png",
        CarrierTypeId::Jpeg => "jpeg",
    };
    // Only read the whole file for a preview when it is small enough to show.
    let small = fs::metadata(path).map(|m| m.len() as usize <= MAX_INLINE_IMAGE).unwrap_or(false);
    let preview = if small { fs::read(path).ok().and_then(|b| data_url(&b)) } else { None };
    Ok(CoverInfo {
        path: path.display().to_string(),
        name: file_name(path),
        kind,
        width: cap.width,
        height: cap.height,
        capacity_text: format_bytes(cap.max_payload_cipher_bytes as usize),
        preview,
    })
}

fn describe_files(picked: Vec<PathBuf>) -> Vec<FileInfo> {
    picked
        .iter()
        .map(|p| FileInfo {
            path: p.display().to_string(),
            name: file_name(p),
            size_text: format_bytes(fs::metadata(p).map(|m| m.len() as usize).unwrap_or(0)),
        })
        .collect()
}

fn describe_container(path: &Path) -> Result<ContainerInfo, String> {
    let prefix = read_image_prefix_for_preview(path)?;
    if mime_of(&prefix).is_none() {
        return Err("That is not a PNG or JPEG photo.".to_owned());
    }
    let size = fs::metadata(path).map(|m| m.len() as usize).unwrap_or(0);
    Ok(ContainerInfo {
        source: "file",
        path: path.display().to_string(),
        name: file_name(path),
        size_text: format_bytes(size),
        preview: data_url(&prefix),
    })
}

/// Free path next to `dir/name`: `name`, then `name (1)`, `name (2)`, and so on.
fn free_destination(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
        _ => (name.to_owned(), String::new()),
    };
    (1..10_000)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// A file dialog that opens in the folder used last (if it still exists).
fn dialog(state: &State<'_, AppState>) -> rfd::FileDialog {
    let dlg = rfd::FileDialog::new();
    match state.last_dir.lock().ok().and_then(|g| g.clone()) {
        Some(dir) if dir.is_dir() => dlg.set_directory(dir),
        _ => dlg,
    }
}

fn remember_dir(state: &State<'_, AppState>, dir: Option<&Path>) {
    if let (Some(dir), Ok(mut g)) = (dir, state.last_dir.lock()) {
        *g = Some(dir.to_path_buf());
    }
}

// ---- Settings ---------------------------------------------------------------------------------

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> PortableSettings {
    settings_of(&state)
}

#[tauri::command]
fn set_settings(settings: PortableSettings, state: State<'_, AppState>) -> PortableSettings {
    let clean = settings.clamped();
    if let Ok(mut g) = state.settings.lock() {
        *g = clean.clone();
    }
    clean
}

#[tauri::command]
fn settings_saved() -> bool {
    settings_file_exists()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>) -> Result<String, String> {
    let s = settings_of(&state);
    save_portable_settings(&s).map(|p| p.display().to_string())
}

#[tauri::command]
fn delete_settings() -> Result<(), String> {
    delete_portable_settings()
}

// ---- Hide -------------------------------------------------------------------------------------

#[tauri::command]
async fn pick_cover(state: State<'_, AppState>) -> Result<Option<CoverInfo>, String> {
    let Some(path) = dialog(&state)
        .set_title("Choose your photo")
        .add_filter("Photos (PNG, JPEG)", &["png", "jpg", "jpeg"])
        .pick_file()
    else {
        return Ok(None);
    };
    remember_dir(&state, path.parent());
    describe_cover(&path).map(Some)
}

#[tauri::command]
async fn cover_from_path(path: String) -> Result<CoverInfo, String> {
    describe_cover(Path::new(&path))
}

#[tauri::command]
async fn files_from_paths(paths: Vec<String>) -> Vec<FileInfo> {
    describe_files(paths.iter().map(PathBuf::from).filter(|p| p.is_file()).collect())
}

#[tauri::command]
async fn pick_files(state: State<'_, AppState>) -> Result<Vec<FileInfo>, String> {
    let picked = dialog(&state).set_title("Choose files to hide").pick_files().unwrap_or_default();
    remember_dir(&state, picked.first().and_then(|p| p.parent()));
    Ok(describe_files(picked))
}

#[tauri::command]
async fn pick_one_file(title: String, state: State<'_, AppState>) -> Result<Vec<FileInfo>, String> {
    let picked: Vec<PathBuf> = dialog(&state).set_title(title).pick_file().into_iter().collect();
    remember_dir(&state, picked.first().and_then(|p| p.parent()));
    Ok(describe_files(picked))
}

#[tauri::command]
async fn check_fit(cover: String, items: Vec<Item>, state: State<'_, AppState>) -> Result<Fit, String> {
    let s = settings_of(&state);
    tauri::async_runtime::spawn_blocking(move || {
        if items.is_empty() {
            return Ok(Fit { tier: 0, ratio: 0.0, label: "Add a file to see if it fits".into(), tip: String::new() });
        }
        let cap = capacity_of(Path::new(&cover))?;
        let sources = to_sources(&items);
        let b = compute_hide_budget_cached(&cap, &sources, s.compression_level, s.strip_timestamps, false, true, s.discreet_mode)?;
        Ok(Fit { tier: b.tier_code, ratio: b.fill_ratio, label: b.tier_label.to_owned(), tip: b.coaching_tip })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn password_strength(password: String) -> Strength {
    let (score, label) = estimate_password_strength(&password);
    Strength { score, label: label.to_owned() }
}

#[tauri::command]
fn generate_password() -> Result<Generated, String> {
    let password = generate_word_ribbon_passphrase()?;
    let (score, label) = generated_passphrase_strength();
    Ok(Generated { password, score, label: label.to_owned() })
}

#[tauri::command]
async fn pick_output(cover: String, discreet: bool, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let lower = Path::new(&cover).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    let is_jpeg = matches!(lower.as_deref(), Some("jpg" | "jpeg"));
    let ext = if is_jpeg { "jpg" } else { "png" };
    // "photo (copy).png" next to where the person last worked; a neutral name in Discreet mode.
    let stem = Path::new(&cover).file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let default_name = if discreet { format!("export.{ext}") } else { format!("{stem} (copy).{ext}") };
    let start = state
        .last_dir
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .filter(|d| d.is_dir())
        .or_else(|| Path::new(&cover).parent().map(Path::to_path_buf));
    let mut dlg = rfd::FileDialog::new()
        .set_title("Save the new photo")
        .set_file_name(default_name)
        .add_filter(if is_jpeg { "JPEG photo" } else { "PNG photo" }, &[ext]);
    if let Some(dir) = start {
        dlg = dlg.set_directory(dir);
    }
    let Some(mut path) = dlg.save_file() else {
        return Ok(None);
    };
    let chosen = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    let ok = chosen.as_deref() == Some(ext) || (is_jpeg && chosen.as_deref() == Some("jpeg"));
    if !ok {
        path.set_extension(ext);
    }
    remember_dir(&state, path.parent());
    Ok(Some(path.display().to_string()))
}

#[derive(Deserialize)]
struct HideRequest {
    cover: String,
    items: Vec<Item>,
    password: String,
    output: String,
    quality: u32,
}

#[tauri::command]
async fn hide(req: HideRequest, state: State<'_, AppState>) -> Result<HideResult, String> {
    let s = settings_of(&state);
    let cancelled = Arc::clone(&state.cancelled);
    let mine = state.started.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn_blocking(move || {
        let password = Zeroizing::new(req.password);
        let cover = PathBuf::from(&req.cover);
        let output = PathBuf::from(&req.output);
        if req.items.is_empty() {
            return Err("Add at least one file or note first.".to_owned());
        }
        if same_file(&cover, &output) {
            return Err("The new photo must be saved under a different name than the original.".to_owned());
        }
        let mut opts = HideOptions::default();
        opts.compression_level = s.compression_level;
        opts.oxipng_preset = s.oxipng_preset.clamp(0, 6) as u8;
        opts.embedding_mode = mode_from_quality(req.quality);
        opts.allow_overflow = true;

        let sources = to_sources(&req.items);
        let cover_bytes = fs::read(&cover).map_err(|e| format!("Could not read the photo: {e}"))?;
        let mut entries = Vec::with_capacity(sources.len());
        for (item, src) in req.items.iter().zip(&sources) {
            let mut entry = src.to_vault_entry(s.strip_timestamps)?;
            if let Item::File { name: Some(new_name), .. } = item
                && !new_name.trim().is_empty()
            {
                entry = VaultEntry::from_bytes(new_name.trim(), entry.data.to_vec(), entry.mtime_unix)
                    .map_err(|e| e.to_string())?;
            }
            entries.push(entry);
        }
        let mut vault = RibbonVault { entries };
        vault.normalize_names();
        let out = hide_vault_in_memory(&cover_bytes, &vault, password.as_bytes(), &opts).map_err(|e| e.to_string())?;
        if mine <= cancelled.load(Ordering::SeqCst) {
            return Err("Cancelled. Nothing was saved.".to_owned());
        }
        write_bytes_atomic(&output, &out.stego_bytes, Overwrite::Replace).map_err(|e| e.to_string())?;
        Ok(HideResult {
            output_path: output.display().to_string(),
            output_name: file_name(&output),
            items: sources.len(),
            final_size: format_bytes(out.stats.post_oxipng_bytes),
            overflow: out.embedding_mode == EmbeddingMode::AppendedTail,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_hide(state: State<'_, AppState>) {
    state.cancelled.store(state.started.load(Ordering::SeqCst), Ordering::SeqCst);
}

/// Re-opens a saved photo with a password, to prove the password works. Returns the file count.
#[tauri::command]
async fn verify_output(path: String, password: String, state: State<'_, AppState>) -> Result<usize, String> {
    let s = settings_of(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let password = Zeroizing::new(password);
        let bytes = fs::read(&path).map_err(|e| format!("Could not read the photo: {e}"))?;
        let mut opts = ExtractOptions::default();
        opts.max_decompressed_bytes = (s.max_decompressed_mb.max(16) as u64).saturating_mul(1024 * 1024);
        extract_vault_from_memory(&bytes, password.as_bytes(), &opts)
            .map(|v| v.vault.entries.len())
            .map_err(|_| "That password did not open the photo.".to_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- Open -------------------------------------------------------------------------------------

#[tauri::command]
async fn pick_container(state: State<'_, AppState>) -> Result<Option<ContainerInfo>, String> {
    let Some(path) = dialog(&state)
        .set_title("Choose the photo to open")
        .add_filter("Photos (PNG, JPEG)", &["png", "jpg", "jpeg"])
        .pick_file()
    else {
        return Ok(None);
    };
    remember_dir(&state, path.parent());
    describe_container(&path).map(Some)
}

#[tauri::command]
async fn container_from_path(path: String) -> Result<ContainerInfo, String> {
    describe_container(Path::new(&path))
}

/// A photo passed on the command line (for example dropped onto the exe in Explorer).
#[tauri::command]
fn launch_path() -> Option<ContainerInfo> {
    let arg = std::env::args_os().nth(1)?;
    let path = PathBuf::from(arg);
    path.is_file().then(|| describe_container(&path).ok()).flatten()
}

/// Builds the sample photo in memory (password `ribbon`) so a newcomer can try opening one.
#[tauri::command]
async fn open_sample(state: State<'_, AppState>) -> Result<ContainerInfo, String> {
    let bytes = tauri::async_runtime::spawn_blocking(build_demo_keepsake_png)
        .await
        .map_err(|e| e.to_string())??;
    let info = ContainerInfo {
        source: "sample",
        path: String::new(),
        name: "Sample keepsake".to_owned(),
        size_text: format_bytes(bytes.len()),
        preview: data_url(&bytes),
    };
    if let Ok(mut g) = state.sample.lock() {
        *g = Some(bytes);
    }
    Ok(info)
}

#[tauri::command]
async fn unlock(source: String, path: String, password: String, state: State<'_, AppState>) -> Result<Unlocked, String> {
    let s = settings_of(&state);
    let sample = if source == "sample" { state.sample.lock().ok().and_then(|g| g.clone()) } else { None };
    let result = tauri::async_runtime::spawn_blocking(move || {
        let password = Zeroizing::new(password);
        let failure = if s.discreet_mode {
            "Unable to open: wrong password or unreadable file."
        } else if s.playful_copy {
            "Hmm, that ribbon did not untie. Check your password, and make sure this photo was not re-saved by a chat app."
        } else {
            "Unable to unlock: wrong password or unreadable file."
        };
        let bytes = if source == "sample" {
            sample.ok_or_else(|| "The sample photo is no longer loaded.".to_owned())?
        } else {
            fs::read(&path).map_err(|e| format!("Could not read the photo: {e}"))?
        };
        let mut opts = ExtractOptions::default();
        opts.max_decompressed_bytes = (s.max_decompressed_mb.max(16) as u64).saturating_mul(1024 * 1024);
        extract_vault_from_memory(&bytes, password.as_bytes(), &opts).map_err(|_| failure.to_owned())
    })
    .await
    .map_err(|e| e.to_string())??;

    let rows = result
        .vault
        .entries
        .iter()
        .enumerate()
        .map(|(index, e)| VaultRow {
            index,
            name: e.sanitized_name.clone(),
            size_text: format_bytes(e.data.len()),
            kind: file_kind_tag(&e.sanitized_name),
        })
        .collect::<Vec<_>>();
    let mode = format!("{:?}", result.embedding_mode);
    if let Ok(mut g) = state.vault.lock() {
        *g = Some(result);
    }
    Ok(Unlocked { rows, mode })
}

#[tauri::command]
fn lock(state: State<'_, AppState>) {
    if let Ok(mut g) = state.vault.lock() {
        *g = None;
    }
    if let Ok(mut g) = state.sample.lock() {
        *g = None;
    }
}

#[tauri::command]
fn preview_entry(index: usize, state: State<'_, AppState>) -> Result<Preview, String> {
    let guard = state.vault.lock().map_err(|_| "The vault is busy.".to_owned())?;
    let vault = guard.as_ref().ok_or_else(|| "Nothing is open.".to_owned())?;
    let entry = vault.vault.entries.get(index).ok_or_else(|| "That file is not in the photo.".to_owned())?;
    let title = entry.sanitized_name.clone();
    if let Some(url) = data_url(&entry.data) {
        return Ok(Preview { kind: "image", title, text: String::new(), note: format_bytes(entry.data.len()), data_url: Some(url) });
    }
    let shown = entry.data.len().min(MAX_TEXT_PREVIEW);
    if let Ok(text) = std::str::from_utf8(&entry.data[..shown])
        && !text.bytes().any(|b| b < 0x09 || (b > 0x0D && b < 0x20))
    {
        let note = if entry.data.len() > shown {
            format!("Showing the first {} of {}. Save the file to see all of it.", format_bytes(shown), format_bytes(entry.data.len()))
        } else {
            String::new()
        };
        return Ok(Preview { kind: "text", title, text: text.to_owned(), note, data_url: None });
    }
    Ok(Preview {
        kind: "binary",
        title,
        text: String::new(),
        note: format!("{} · no preview for this kind of file. Save it to open it.", format_bytes(entry.data.len())),
        data_url: None,
    })
}

#[tauri::command]
async fn save_entries(indexes: Vec<usize>, state: State<'_, AppState>) -> Result<Option<SaveResult>, String> {
    let Some(dir) = dialog(&state).set_title("Choose where to save the files").pick_folder() else {
        return Ok(None);
    };
    remember_dir(&state, Some(&dir));
    let guard = state.vault.lock().map_err(|_| "The vault is busy.".to_owned())?;
    let vault = guard.as_ref().ok_or_else(|| "Nothing is open.".to_owned())?;
    let mut saved = 0usize;
    for i in indexes {
        let Some(entry) = vault.vault.entries.get(i) else { continue };
        let dest = free_destination(&dir, &entry.sanitized_name);
        write_bytes_atomic(&dest, &entry.data, Overwrite::Refuse).map_err(|e| e.to_string())?;
        saved += 1;
    }
    Ok(Some(SaveResult { dir: dir.display().to_string(), saved }))
}

// ---- Photo lab --------------------------------------------------------------------------------

fn verdict_for(psnr_db: f64) -> (&'static str, &'static str) {
    if !psnr_db.is_finite() || psnr_db >= 50.0 {
        ("good", "The change is invisible to the eye.")
    } else if psnr_db >= 40.0 {
        ("ok", "The change is very hard to see.")
    } else {
        ("warn", "The change could be visible. Try a bigger photo or a smaller file.")
    }
}

#[tauri::command]
async fn analyze(cover: String, payload: String, quality: u32, state: State<'_, AppState>) -> Result<Analysis, String> {
    let s = settings_of(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let cover_bytes = fs::read(&cover).map_err(|e| format!("Could not read the photo: {e}"))?;
        let payload_path = PathBuf::from(&payload);
        let payload_bytes = Zeroizing::new(fs::read(&payload_path).map_err(|e| format!("Could not read the file: {e}"))?);
        let filename = payload_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| "The file name must be valid text.".to_owned())?
            .to_owned();
        let mut hide_opts = HideOptions::default();
        hide_opts.compression_level = s.compression_level;
        hide_opts.oxipng_preset = s.oxipng_preset.clamp(0, 6) as u8;
        hide_opts.embedding_mode = mode_from_quality(quality);
        let pw = b"photo-lab";
        let rss = |b: Option<u64>| b.map_or_else(|| "n/a".to_owned(), |b| format!("{:.1} MiB", b as f64 / 1_048_576.0));

        match detect_carrier_type(&cover_bytes).map_err(|e| e.to_string())? {
            CarrierTypeId::Png => {
                let (r, stego) = evaluate_png_roundtrip_with_stego(&cover_bytes, &payload_bytes, &filename, pw, &hide_opts, &ExtractOptions::default())
                    .map_err(|e| e.to_string())?;
                let (verdict, headline) = verdict_for(r.psnr_db);
                let psnr = if r.psnr_db.is_finite() { format!("{:.1} dB", r.psnr_db) } else { "perfect".to_owned() };
                Ok(Analysis {
                    headline: headline.to_owned(),
                    verdict,
                    metrics: vec![
                        Metric { label: "Looks the same".into(), value: psnr, hint: "Higher is better. Above 40 dB is very hard to notice.".into() },
                        Metric { label: "Structure kept".into(), value: format!("{:.4}", r.ssim), hint: "1.0000 means identical structure.".into() },
                        Metric { label: "Pixels touched".into(), value: format!("{:.2}%", r.modification_rate_percent), hint: "Share of the picture that was changed.".into() },
                        Metric { label: "File size change".into(), value: format!("{:+.2}%", r.size_delta_percent), hint: format!("{:+} bytes", r.size_delta_bytes) },
                        Metric { label: "Density".into(), value: format!("{:.4} bpp", r.bpp), hint: format!("{:?}", r.budget_tier) },
                        Metric { label: "Statistical tests".into(), value: format!("p {:.2} to {:.2}", r.cover_chi_square.p_value, r.stego_chi_square.p_value), hint: format!("RS estimate {:.3} to {:.3}. Passing these is not proof of safety.", r.cover_rs.estimated_rate, r.stego_rs.estimated_rate) },
                        Metric { label: "Round trip".into(), value: if r.roundtrip_blake3_match && r.format_compliant { "Verified".into() } else { "Failed".into() }, hint: format!("{:.0} ms to hide, {:.0} ms to open, {}", r.encode_ms, r.decode_ms, rss(r.peak_rss_bytes)) },
                    ],
                    before: data_url(&cover_bytes),
                    after: data_url(&stego),
                })
            }
            CarrierTypeId::Jpeg => {
                let (r, stego) = evaluate_jpeg_roundtrip_with_stego(&cover_bytes, &payload_bytes, &filename, pw, &hide_opts, &ExtractOptions::default())
                    .map_err(|e| e.to_string())?;
                Ok(Analysis {
                    headline: "JPEG changes are made inside the compressed data, so the picture stays visually identical.".to_owned(),
                    verdict: "good",
                    metrics: vec![
                        Metric { label: "Coefficients changed".into(), value: format!("{:.2}%", r.modification_rate_percent), hint: format!("{} of {} usable", r.modified_ac_coeffs, r.dry_ac_coeffs) },
                        Metric { label: "File size change".into(), value: format!("{:+.2}%", r.size_delta_percent), hint: format!("{:+} bytes", r.size_delta_bytes) },
                        Metric { label: "Density".into(), value: format!("{:.4} bpnzAC", r.bpnzac), hint: format!("{:?}", r.budget_tier) },
                        Metric { label: "Camera data kept".into(), value: if r.app_segments_preserved { "Yes".into() } else { "No".into() }, hint: "EXIF and other metadata blocks.".into() },
                        Metric { label: "Round trip".into(), value: if r.roundtrip_blake3_match && r.format_compliant { "Verified".into() } else { "Failed".into() }, hint: format!("{:.0} ms to hide, {:.0} ms to open, {}", r.encode_ms, r.decode_ms, rss(r.peak_rss_bytes)) },
                    ],
                    before: data_url(&cover_bytes),
                    after: data_url(&stego),
                })
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- Misc -------------------------------------------------------------------------------------

#[tauri::command]
fn reveal(path: String) {
    if !Path::new(&path).exists() {
        return;
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
    let _ = std::process::Command::new(format!("{root}\\explorer.exe")).arg(format!("/select,{path}")).spawn();
}

#[tauri::command]
fn open_folder(path: String) {
    // Folders only: handing explorer a file path would run that file.
    if !Path::new(&path).is_dir() {
        return;
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
    let _ = std::process::Command::new(format!("{root}\\explorer.exe")).arg(path).spawn();
}

/// The only web addresses the app will open. Anything else is ignored, so a page can never
/// make the app launch an arbitrary link.
const ALLOWED_URLS: [&str; 2] = ["https://moekoworks.vercel.app/", "https://flower-ribbon.vercel.app/"];

#[tauri::command]
fn open_url(url: String) {
    if !ALLOWED_URLS.contains(&url.as_str()) {
        return;
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
    let _ = std::process::Command::new(format!("{root}\\explorer.exe")).arg(url).spawn();
}

#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

const PROFILE_PREFIX: &str = "flower-ribbon-webview";

/// Each running copy gets its own web-view profile folder, so a second copy can never wipe the
/// profile of the first one.
fn webview_profile_dir() -> PathBuf {
    std::env::temp_dir().join(format!("{PROFILE_PREFIX}-{}", std::process::id()))
}

fn lock_options() -> fs::OpenOptions {
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(0); // nobody else may open this file while we hold it
    }
    o
}

/// Creates the profile folder and keeps an exclusive lock file open in it while the app runs.
fn claim_profile(dir: &Path) -> Option<fs::File> {
    fs::create_dir_all(dir).ok()?;
    lock_options().open(dir.join("in-use.lock")).ok()
}

/// Removes profile folders left behind by copies that were closed or killed. A folder whose lock
/// file cannot be opened belongs to a copy that is still running and is left alone.
fn sweep_stale_profiles() {
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || !entry.file_name().to_string_lossy().starts_with(PROFILE_PREFIX) {
            continue;
        }
        let lock = path.join("in-use.lock");
        // No lock file means a folder from an older version (or a crash before the lock was made):
        // only sweep it once it is a day old, in case that copy is still running.
        let free = if lock.exists() {
            lock_options().open(&lock).is_ok()
        } else {
            entry
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > std::time::Duration::from_secs(86_400)))
        };
        if free {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

fn main() {
    sweep_stale_profiles();
    let profile = webview_profile_dir();
    let mut profile_lock = claim_profile(&profile);
    let settings = load_portable_settings().unwrap_or_default();
    let (win_w, win_h) = (f64::from(settings.window_width), f64::from(settings.window_height));
    let cleanup = profile.clone();

    tauri::Builder::default()
        .manage(AppState {
            settings: Mutex::new(settings),
            vault: Mutex::new(None),
            sample: Mutex::new(None),
            started: Arc::new(AtomicU64::new(0)),
            cancelled: Arc::new(AtomicU64::new(0)),
            last_dir: Mutex::new(None),
            window: Mutex::new(None),
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(size) = event
                && !window.is_maximized().unwrap_or(false)
                && !window.is_minimized().unwrap_or(false)
                && let Ok(scale) = window.scale_factor()
                && let Some(state) = window.app_handle().try_state::<AppState>()
                && let Ok(mut g) = state.window.lock()
            {
                let logical = size.to_logical::<f64>(scale);
                *g = Some((logical.width.round() as i32, logical.height.round() as i32));
            }
        })
        .setup(move |app| {
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
                .title("Flower Ribbon")
                .inner_size(win_w, win_h)
                .min_inner_size(880.0, 620.0)
                .center()
                .data_directory(profile.clone())
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            set_settings,
            settings_saved,
            save_settings,
            delete_settings,
            pick_cover,
            cover_from_path,
            files_from_paths,
            pick_files,
            pick_one_file,
            check_fit,
            password_strength,
            generate_password,
            pick_output,
            hide,
            pick_container,
            container_from_path,
            launch_path,
            cancel_hide,
            verify_output,
            open_sample,
            unlock,
            lock,
            preview_entry,
            save_entries,
            analyze,
            reveal,
            open_folder,
            open_url,
            app_version
        ])
        .build(tauri::generate_context!())
        .expect("could not start Flower Ribbon")
        .run(move |app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>()
                    && let Ok(mut g) = state.vault.lock()
                {
                    *g = None;
                }
                // Remember the window size, but only when the person already keeps a settings file.
                if let Some(state) = app.try_state::<AppState>()
                    && let Ok(win) = state.window.lock()
                    && let Some((w, h)) = *win
                    && let Some(mut saved) = load_portable_settings()
                {
                    saved.window_width = w;
                    saved.window_height = h;
                    let _ = save_portable_settings(&saved);
                }
                drop(profile_lock.take()); // release the lock file so the folder can go
                let _ = fs::remove_dir_all(&cleanup);
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_two_known_websites_may_be_opened() {
        assert!(super::ALLOWED_URLS.contains(&"https://moekoworks.vercel.app/"));
        assert!(super::ALLOWED_URLS.contains(&"https://flower-ribbon.vercel.app/"));
        for bad in ["https://evil.example/", "file:///C:/Windows/System32/calc.exe", "https://moekoworks.vercel.app.evil.example/", "calc.exe", ""] {
            assert!(!super::ALLOWED_URLS.contains(&bad), "{bad}");
        }
    }

    use super::*;

    #[test]
    fn free_destination_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let first = free_destination(dir.path(), "a.txt");
        assert_eq!(first, dir.path().join("a.txt"));
        fs::write(&first, b"1").unwrap();
        let second = free_destination(dir.path(), "a.txt");
        assert_eq!(second, dir.path().join("a (1).txt"));
        fs::write(&second, b"2").unwrap();
        assert_eq!(free_destination(dir.path(), "a.txt"), dir.path().join("a (2).txt"));
        // names without an extension, and dotfiles, still get a free numbered name
        fs::write(dir.path().join("notes"), b"x").unwrap();
        assert_eq!(free_destination(dir.path(), "notes"), dir.path().join("notes (1)"));
    }

    #[test]
    fn mime_detection_only_trusts_magic_bytes() {
        assert_eq!(mime_of(&[0x89, b'P', b'N', b'G', 0, 0]), Some("image/png"));
        assert_eq!(mime_of(&[0xFF, 0xD8, 0xFF]), Some("image/jpeg"));
        assert_eq!(mime_of(b"<svg onload=alert(1)>"), None);
        assert!(data_url(b"not an image").is_none());
    }

    #[test]
    fn data_url_skips_oversized_images() {
        let mut big = vec![0x89, b'P', b'N', b'G'];
        big.resize(MAX_INLINE_IMAGE + 1, 0);
        assert!(data_url(&big).is_none());
    }

    #[test]
    fn verdict_thresholds() {
        assert_eq!(verdict_for(f64::INFINITY).0, "good");
        assert_eq!(verdict_for(55.0).0, "good");
        assert_eq!(verdict_for(44.0).0, "ok");
        assert_eq!(verdict_for(30.0).0, "warn");
    }

    #[test]
    fn quality_maps_to_distinct_modes() {
        assert_eq!(mode_from_quality(0), EmbeddingMode::PngV1Lsb);
        assert_eq!(mode_from_quality(3), EmbeddingMode::PngV4TernaryStc);
        assert_eq!(mode_from_quality(99), EmbeddingMode::PngV1Lsb);
    }
}