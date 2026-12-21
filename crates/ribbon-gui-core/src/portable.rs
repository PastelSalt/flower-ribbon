//! Strictly portable local-folder settings storage (`ribbon-settings.json`).
//!
//! The app itself never writes to the Windows Registry or `%AppData%` / `%LocalAppData%`.
//! (Windows file dialogs may record recent files; that is operating-system behaviour.)
//! Settings live in RAM by default and only persist beside the executable
//! when the user explicitly clicks **Save Portable Settings**.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Current numbering of `theme_id` (v1.1 Mami themes).
pub const CURRENT_THEME_VERSION: u8 = 1;

/// Maps a pre-Mami theme id (0 to 3) to the current numbering. An untouched default (0) lands on
/// the new default theme; the other legacy themes shift up by two.
#[must_use]
pub fn migrate_legacy_theme_id(old: i64) -> i32 {
    match old.clamp(0, 3) {
        0 => 0,
        n => (n + 2) as i32,
    }
}

/// Portable UI, theme, and security preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortableSettings {
    /// 0 Tea Party (Mami light), 1 Midnight Tea (Mami dark), 2 to 5 the four legacy themes.
    pub theme_id: i32,
    /// Schema of `theme_id`: missing or 0 means the pre-Mami numbering (migrated on load).
    pub theme_version: u8,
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
    /// Last window size (logical pixels); only stored when the settings file already exists.
    pub window_width: i32,
    pub window_height: i32,
    /// Interface size in percent (80 to 150).
    pub ui_scale: i32,
    /// 0 cozy, 1 compact.
    pub density: i32,
    /// 0 round, 1 soft, 2 square.
    pub corners: i32,
    /// 0 Fraunces and Plus Jakarta Sans, 1 Plus Jakarta Sans only, 2 system font.
    pub font_id: i32,
    pub high_contrast: bool,
    /// Falling petals when a hide finishes.
    pub celebrate: bool,
}

impl Default for PortableSettings {
    fn default() -> Self {
        Self {
            theme_id: 0,
            theme_version: CURRENT_THEME_VERSION,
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
            window_width: 1100,
            window_height: 740,
            ui_scale: 100,
            density: 0,
            corners: 0,
            font_id: 0,
            high_contrast: false,
            celebrate: true,
        }
    }
}

impl PortableSettings {
    /// Clamps deserialized integer preferences to valid UI/engine bounds.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.theme_id = self.theme_id.clamp(0, 5);
        self.theme_version = CURRENT_THEME_VERSION;
        self.accent_id = self.accent_id.clamp(0, 6);
        self.pattern_id = self.pattern_id.clamp(0, 7);
        self.idle_lock_minutes = self.idle_lock_minutes.clamp(0, 60);
        self.compression_level = self.compression_level.clamp(0, 19);
        self.max_decompressed_mb = self.max_decompressed_mb.clamp(16, 4096);
        self.oxipng_preset = self.oxipng_preset.clamp(0, 6);
        self.png_mode = self.png_mode.clamp(0, 3);
        self.window_width = self.window_width.clamp(880, 3840);
        self.window_height = self.window_height.clamp(620, 2160);
        self.ui_scale = self.ui_scale.clamp(80, 150);
        self.density = self.density.clamp(0, 1);
        self.corners = self.corners.clamp(0, 2);
        self.font_id = self.font_id.clamp(0, 2);
        self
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

/// Largest settings file that is read; real files are well under 1 KiB (audit UL-17).
const MAX_SETTINGS_BYTES: u64 = 64 * 1024;

/// Parses and clamps portable settings JSON, tolerating a leading UTF-8 BOM from Windows editors.
///
/// Parsing is field by field: a field with a wrong type or a value that does not fit is ignored
/// and keeps its default, so one bad or newer field no longer resets every other setting.
/// Returns `None` only when the text is not a JSON object at all.
#[must_use]
pub fn parse_portable_settings(raw: &str) -> Option<PortableSettings> {
    let trimmed = raw.trim_start_matches('\u{feff}');
    let serde_json::Value::Object(input) = serde_json::from_str(trimmed).ok()? else {
        return None;
    };
    let mut merged = serde_json::to_value(PortableSettings::default()).ok()?;
    // Files written before the Mami themes have no `theme_version`; their ids meant the four
    // legacy themes, which now sit at 2 to 5. An untouched default (id 0) becomes Mami.
    let legacy_theme = if input.contains_key("theme_version") {
        None
    } else {
        Some(input.get("theme_id").and_then(serde_json::Value::as_i64).unwrap_or(0))
    };
    for (key, value) in input {
        let Some(slot) = merged.get_mut(&key) else {
            continue; // unknown field (for example from a newer version): ignore
        };
        let previous = std::mem::replace(slot, value);
        if serde_json::from_value::<PortableSettings>(merged.clone()).is_err() {
            merged[&key] = previous;
        }
    }
    let mut settings = serde_json::from_value::<PortableSettings>(merged).ok()?;
    if let Some(old) = legacy_theme {
        settings.theme_id = migrate_legacy_theme_id(old);
    }
    Some(settings.clamped())
}

/// Loads portable settings from beside the executable if present.
#[must_use]
pub fn load_portable_settings() -> Option<PortableSettings> {
    let path = portable_settings_path()?;
    if fs::metadata(&path).ok()?.len() > MAX_SETTINGS_BYTES {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    parse_portable_settings(&raw)
}

/// Saves portable settings strictly beside the running executable (zero Registry/AppData).
pub fn save_portable_settings(settings: &PortableSettings) -> Result<PathBuf, String> {
    let path = portable_settings_path()
        .ok_or_else(|| "cannot resolve executable directory".to_owned())?;
    let sanitized = settings.clone().clamped();
    let json = serde_json::to_string_pretty(&sanitized)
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

#[cfg(test)]
mod tests {
    use super::PortableSettings;

    #[test]
    fn clamped_bounds_out_of_range_values() {
        let dirty = PortableSettings {
            theme_id: 99,
            accent_id: -5,
            pattern_id: 100,
            idle_lock_minutes: -2,
            compression_level: 50,
            max_decompressed_mb: 1,
            oxipng_preset: 42,
            png_mode: 9,
            ..PortableSettings::default()
        };
        let clean = dirty.clamped();
        assert_eq!(clean.theme_id, 5);
        assert_eq!(clean.accent_id, 0);
        assert_eq!(clean.pattern_id, 7);
        assert_eq!(clean.idle_lock_minutes, 0);
        assert_eq!(clean.compression_level, 19);
        assert_eq!(clean.max_decompressed_mb, 16);
        assert_eq!(clean.oxipng_preset, 6);
        assert_eq!(clean.png_mode, 3);
    }

    #[test]
    fn parses_utf8_bom_prefixed_settings_json() {
        let bom_json = "\u{feff}{\"theme_version\":1,\"theme_id\":2,\"discreet_mode\":true,\"show_onboarding_on_startup\":false,\"max_decompressed_mb\":4096}";
        let parsed = super::parse_portable_settings(bom_json).expect("BOM JSON should parse");
        assert_eq!(parsed.theme_id, 2);
        assert!(parsed.discreet_mode);
        assert!(!parsed.show_onboarding_on_startup);
        assert_eq!(parsed.max_decompressed_mb, 4096);
    }

    #[test]
    fn one_bad_field_does_not_reset_the_others() {
        use super::parse_portable_settings;
        let raw = r#"{ "theme_version": 1, "theme_id": 2, "idle_lock_minutes": "soon", "discreet_mode": true,
                      "compression_level": 5000, "future_option": [1,2,3] }"#;
        let s = parse_portable_settings(raw).unwrap();
        assert_eq!(s.theme_id, 2);
        assert!(s.discreet_mode);
        // Wrong type: keeps the default. Out of range: clamped. Unknown field: ignored.
        assert_eq!(s.idle_lock_minutes, PortableSettings::default().idle_lock_minutes);
        assert_eq!(s.compression_level, 19);
    }

    #[test]
    fn non_object_or_garbage_settings_are_rejected_and_bom_is_tolerated() {
        use super::parse_portable_settings;
        assert!(parse_portable_settings("[1,2]").is_none());
        assert!(parse_portable_settings("not json").is_none());
        assert_eq!(parse_portable_settings("\u{feff}{\"theme_version\":1,\"theme_id\":1}").unwrap().theme_id, 1);
        assert_eq!(parse_portable_settings("{}").unwrap(), PortableSettings::default());
    }

    #[test]
    fn legacy_theme_ids_migrate_and_untouched_default_becomes_mami() {
        use super::parse_portable_settings;
        // No `theme_version`: old numbering. 0 (default Sakura) becomes Mami; 1..3 shift by two.
        for (old, new) in [(0, 0), (1, 3), (2, 4), (3, 5)] {
            let s = parse_portable_settings(&format!("{{\"theme_id\":{old}}}")).unwrap();
            assert_eq!(s.theme_id, new, "old id {old}");
            assert_eq!(s.theme_version, super::CURRENT_THEME_VERSION);
        }
        // An empty file is a fresh default: Mami light.
        assert_eq!(parse_portable_settings("{}").unwrap().theme_id, 0);
        // A versioned file is taken as is (and clamped).
        assert_eq!(parse_portable_settings("{\"theme_version\":1,\"theme_id\":1}").unwrap().theme_id, 1);
        assert_eq!(parse_portable_settings("{\"theme_version\":1,\"theme_id\":42}").unwrap().theme_id, 5);
    }
}