//! Windows- and POSIX-safe filename sanitization for extracted payloads.

/// Fallback filename used when an embedded name sanitizes to empty or invalid.
pub const DEFAULT_EXTRACTED_FILENAME: &str = "extracted_payload.bin";

const RESERVED_DOS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    // Superscript digits are also reserved by Win32 (`COM¹`, `LPT²`, ...), plus console handles.
    "COM\u{B9}", "COM\u{B2}", "COM\u{B3}", "LPT\u{B9}", "LPT\u{B2}", "LPT\u{B3}", "CONIN$",
    "CONOUT$",
];

/// Characters that spoof or hide parts of a filename on screen: bidirectional controls, zero-width
/// characters, the BOM and the C1 control block.
fn is_display_spoofing(c: char) -> bool {
    matches!(c,
        '\u{80}'..='\u{9F}'
        | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{206F}'
        | '\u{061C}'
        | '\u{FEFF}')
}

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
                && !is_display_spoofing(c)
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
    // Win32 ignores trailing spaces in the stem (`"NUL .txt"` still opens the NUL device).
    let stem = trimmed.split('.').next().unwrap_or(trimmed).trim_end_matches(' ');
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

    #[test]
    fn sanitizes_extended_device_names_and_display_spoofing() {
        // Superscript-digit and console device names (audit CF-04).
        assert_eq!(sanitize_filename("COM\u{B9}.txt"), "_COM\u{B9}.txt");
        assert_eq!(sanitize_filename("lpt\u{B2}"), "_lpt\u{B2}");
        assert_eq!(sanitize_filename("CONIN$"), "_CONIN$");
        assert_eq!(sanitize_filename("conout$.log"), "_conout$.log");
        // Trailing spaces before the extension dot do not defeat the device-name guard.
        assert_eq!(sanitize_filename("NUL .txt"), "_NUL .txt");
        // Right-to-left override (invoice\u{202E}fdp.exe) and C1/zero-width characters are removed.
        assert_eq!(sanitize_filename("invoice\u{202E}fdp.exe"), "invoicefdp.exe");
        assert_eq!(sanitize_filename("a\u{85}b\u{200B}c.txt"), "abc.txt");
        assert_eq!(sanitize_filename("\u{FEFF}note.txt"), "note.txt");
        // Ordinary Unicode, including accents and CJK, is preserved.
        assert_eq!(sanitize_filename("\u{C9}t\u{E9}.txt"), "\u{C9}t\u{E9}.txt");
    }
}
