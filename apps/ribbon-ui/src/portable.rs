//! Strictly portable local-folder settings storage (`ribbon-settings.json`).
//!
//! Never writes to the Windows Registry or `%AppData%` / `%LocalAppData%`.
//! Settings live in RAM by default and only persist beside the executable
//! when the user explicitly clicks **Save Portable Settings**.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Portable UI, theme, and security preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortableSettings {
    pub theme_id: i32,
    pub accent_id: i32,
    pub pattern_id: i32,
    pub pattern_subtle: bool,
    pub card_glassy: bool,
    pub show_onboarding_on_startup: bool,
    pub discreet_mode: bool,
    pub reduced_motion: bool,
    pub strip_timestamps: bool,
    pub idle_lock_minutes: i32,
    pub minimize_to_lock: bool,
    pub cooldown_on_fail: bool,
    pub compression_level: i32,
    pub max_decompressed_mb: i32,
    pub oxipng_preset: i32,
    pub png_mode: i32,
    pub experimental_cascade: bool,
    pub simple_mode: bool,
    pub playful_copy: bool,
}

impl Default for PortableSettings {
    fn default() -> Self {
        Self {
            theme_id: 0,
            accent_id: 0,
            pattern_id: 1,
            pattern_subtle: true,
            card_glassy: true,
            show_onboarding_on_startup: true,
            discreet_mode: false,
            reduced_motion: false,
            strip_timestamps: true,
            idle_lock_minutes: 3,
            minimize_to_lock: true,
            cooldown_on_fail: true,
            compression_level: 9,
            max_decompressed_mb: 256,
            oxipng_preset: 2,
            png_mode: 0,
            experimental_cascade: false,
            simple_mode: true,
            playful_copy: true,
        }
    }
}

/// Returns `ribbon-settings.json` strictly in the directory of the running executable.
#[must_use]
pub fn portable_settings_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    Some(dir.join("ribbon-settings.json"))
}

/// Returns `true` when an adjacent portable `ribbon-settings.json` sentinel exists.
#[must_use]
pub fn settings_file_exists() -> bool {
    portable_settings_path().is_some_and(|p| p.is_file())
}

/// Loads portable settings from beside the executable if present.
#[must_use]
pub fn load_portable_settings() -> Option<PortableSettings> {
    let path = portable_settings_path()?;
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Saves portable settings strictly beside the running executable (zero Registry/AppData).
pub fn save_portable_settings(settings: &PortableSettings) -> Result<PathBuf, String> {
    let path = portable_settings_path()
        .ok_or_else(|| "cannot resolve executable directory".to_owned())?;
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("failed to serialize settings: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    Ok(path)
}

/// Deletes adjacent `ribbon-settings.json` to return purely to in-RAM defaults.
pub fn delete_portable_settings() -> Result<(), String> {
    if let Some(path) = portable_settings_path()
        && path.exists()
    {
        fs::remove_file(&path)
            .map_err(|e| format!("failed to remove {}: {e}", path.display()))?;
    }
    Ok(())
}
