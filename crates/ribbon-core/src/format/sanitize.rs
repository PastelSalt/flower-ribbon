//! Windows- and POSIX-safe filename sanitization for extracted payloads.

/// Fallback filename used when an embedded name sanitizes to empty or invalid.
pub const DEFAULT_EXTRACTED_FILENAME: &str = "extracted_payload.bin";

const RESERVED_DOS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Sanitizes an untrusted embedded filename into a safe single-segment Windows/POSIX basename.
///
/// Defeats directory traversal (`../`, `..\`), absolute/drive paths (`C:\...`, `C:...`),
/// NTFS Alternate Data Streams (`file.txt:stream`), control characters, NTFS forbidden
/// characters, trailing dots/spaces, and reserved Windows DOS device names (`NUL`, `CON`, etc.).
#[must_use]
pub fn sanitize_filename(raw: &str) -> String {
    // 1. Extract final non-empty segment across both POSIX '/' and Windows '\'.
    let mut candidate = raw
        .split(['/', '\\'])
        .rfind(|seg| !seg.is_empty() && *seg != "." && *seg != "..")
        .unwrap_or("");

    // 2. Strip Windows drive-relative prefix like "C:foo.exe" when present.
    let bytes = candidate.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        candidate = &candidate[2..];
    }

    // 3. Neutralize NTFS Alternate Data Streams ("name:stream" -> "name").
    if let Some((before_colon, _)) = candidate.split_once(':') {
        candidate = before_colon;
    }

    // 4. Filter control chars and NTFS forbidden characters.
    let cleaned: String = candidate
        .chars()
        .filter(|&c| {
            let code = c as u32;
            code > 0x1F
                && code != 0x7F
                && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .collect();

    // 5. Trim leading spaces and Windows-disallowed trailing dots/spaces.
    let trimmed = cleaned
        .trim_start_matches(' ')
        .trim_end_matches([' ', '.']);

    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return DEFAULT_EXTRACTED_FILENAME.to_owned();
    }

    // 6. Guard reserved Windows DOS device names (including with extensions like "NUL.txt").
    let stem = trimmed.split('.').next().unwrap_or(trimmed);
    let upper_stem = stem.to_ascii_uppercase();
    if RESERVED_DOS_NAMES.contains(&upper_stem.as_str()) {
        return format!("_{trimmed}");
    }

    trimmed.to_owned()
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_EXTRACTED_FILENAME, sanitize_filename};

    #[test]
    fn sanitizes_traversal_ntfs_ads_device_names_and_preserves_unicode() {
        assert_eq!(sanitize_filename("../../evil.exe"), "evil.exe");
        assert_eq!(sanitize_filename(r"C:\Windows\System32\cmd.exe"), "cmd.exe");
        assert_eq!(sanitize_filename("C:drive_rel.exe"), "drive_rel.exe");
        assert_eq!(sanitize_filename("secret.txt:hidden_ads"), "secret.txt");
        assert_eq!(sanitize_filename("NUL"), "_NUL");
        assert_eq!(sanitize_filename("con.txt"), "_con.txt");
        assert_eq!(sanitize_filename("LPT9.log"), "_LPT9.log");
        assert_eq!(sanitize_filename("trail. . "), "trail");
        assert_eq!(sanitize_filename("\x00bad\x1Fname\x7F.bin"), "badname.bin");
        assert_eq!(sanitize_filename(".."), DEFAULT_EXTRACTED_FILENAME);
        assert_eq!(sanitize_filename(""), DEFAULT_EXTRACTED_FILENAME);
        assert_eq!(sanitize_filename("   ...  "), DEFAULT_EXTRACTED_FILENAME);
        assert_eq!(sanitize_filename("艦上LOYALTY.txt"), "艦上LOYALTY.txt");
    }
}
