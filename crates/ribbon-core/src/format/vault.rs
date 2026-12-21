//! Multi-file `RibbonVault` (`RVLT`) container serialized inside Region 3
//! prior to Zstd compression and AEAD encryption.

use std::collections::HashSet;

use zeroize::{Zeroize, Zeroizing};

use crate::error::{Result, RibbonError};
use crate::format::sanitize::sanitize_filename;

/// 4-byte container header magic (`RVLT`).
pub const VAULT_MAGIC: [u8; 4] = *b"RVLT";
/// Current vault serialization version.
pub const VAULT_VERSION: u16 = 1;
/// Hard ceiling on entries inside one image vault.
pub const MAX_VAULT_ENTRIES: u32 = 4096;
/// Hard ceiling on raw filename UTF-8 byte length per entry.
pub const MAX_VAULT_PATH_LEN: usize = 256;

const HEADER_LEN: usize = 4 + 2 + 4; // magic(4) + version(2) + entry_count(4)
const ENTRY_FIXED_LEN: usize = 2 + 8 + 8 + 32; // path_len(2) + raw_len(8) + mtime(8) + blake3(32)

/// Single authenticated file entry stored inside a [`RibbonVault`].
#[derive(Clone, PartialEq, Eq)]
pub struct VaultEntry {
    /// Original UTF-8 basename/relative label stored inside the vault.
    pub raw_name: String,
    /// Windows/POSIX-safe deduplicated basename used for display and extraction.
    pub sanitized_name: String,
    /// Optional UNIX timestamp in seconds (`0` when stripped for privacy).
    pub mtime_unix: u64,
    /// 32-byte BLAKE3 digest of `data`.
    pub blake3_digest: [u8; 32],
    /// Raw plaintext file bytes wrapped in [`Zeroizing`].
    pub data: Zeroizing<Vec<u8>>,
}

impl Drop for VaultEntry {
    fn drop(&mut self) {
        self.raw_name.zeroize();
        self.sanitized_name.zeroize();
        self.blake3_digest.zeroize();
    }
}

impl VaultEntry {
    /// Constructs a [`VaultEntry`] from raw file bytes and computes its BLAKE3 digest.
    pub fn from_bytes(raw_name: &str, data: Vec<u8>, mtime_unix: u64) -> Result<Self> {
        let name_bytes = raw_name.as_bytes();
        if name_bytes.is_empty() || name_bytes.len() > MAX_VAULT_PATH_LEN {
            return Err(RibbonError::InvalidInput(format!(
                "vault entry name byte length must be 1..={MAX_VAULT_PATH_LEN}"
            )));
        }
        let digest = *blake3::hash(&data).as_bytes();
        Ok(Self {
            raw_name: raw_name.to_owned(),
            sanitized_name: sanitize_filename(raw_name),
            mtime_unix,
            blake3_digest: digest,
            data: Zeroizing::new(data),
        })
    }

    /// Formats `blake3_digest` as a lowercase 64-character hex string.
    #[must_use]
    pub fn blake3_hex(&self) -> String {
        blake3::Hash::from(self.blake3_digest).to_hex().to_string()
    }
}

/// Collection of secret files packed inside a single Flower Ribbon cover image.
#[derive(Clone, Default)]
pub struct RibbonVault {
    /// Ordered list of contained entries (sanitized basenames guaranteed unique after decode).
    pub entries: Vec<VaultEntry>,
}

impl RibbonVault {
    /// Wraps a legacy single-file payload (`PayloadKind::SingleFile`) into a 1-entry vault view.
    #[must_use]
    pub fn from_single(raw_name: &str, sanitized_name: &str, data: Zeroizing<Vec<u8>>) -> Self {
        let blake3_digest = *blake3::hash(&data).as_bytes();
        Self {
            entries: vec![VaultEntry {
                raw_name: raw_name.to_owned(),
                sanitized_name: sanitized_name.to_owned(),
                mtime_unix: 0,
                blake3_digest,
                data,
            }],
        }
    }

    /// Sums raw plaintext payload byte lengths across all entries.
    #[must_use]
    pub fn total_raw_bytes(&self) -> u64 {
        self.entries.iter().map(|e| e.data.len() as u64).sum()
    }

    /// Recomputes unique Windows/POSIX-safe `sanitized_name` values across all entries.
    pub fn normalize_names(&mut self) {
        let mut used_names = HashSet::with_capacity(self.entries.len());
        for entry in &mut self.entries {
            let base_sanitized = sanitize_filename(&entry.raw_name);
            entry.sanitized_name = deduplicate_sanitized_name(&base_sanitized, &mut used_names);
        }
    }

    /// Serializes the vault into the contiguous binary `RVLT` format prior to compression.
    pub fn to_bytes(&self) -> Result<Zeroizing<Vec<u8>>> {
        if self.entries.is_empty() {
            return Err(RibbonError::InvalidInput(
                "vault must contain at least one file".into(),
            ));
        }
        if self.entries.len() > MAX_VAULT_ENTRIES as usize {
            return Err(RibbonError::InvalidInput(format!(
                "vault entry count {} exceeds {MAX_VAULT_ENTRIES}",
                self.entries.len()
            )));
        }

        let mut total_size = HEADER_LEN;
        for entry in &self.entries {
            let name_len = entry.raw_name.len();
            if name_len == 0 || name_len > MAX_VAULT_PATH_LEN {
                return Err(RibbonError::InvalidInput(format!(
                    "entry name '{}' length must be 1..={MAX_VAULT_PATH_LEN}",
                    entry.raw_name
                )));
            }
            total_size = total_size
                .checked_add(ENTRY_FIXED_LEN)
                .and_then(|s| s.checked_add(name_len))
                .and_then(|s| s.checked_add(entry.data.len()))
                .ok_or_else(|| RibbonError::InvalidInput("vault byte length overflow".into()))?;
        }

        let mut buf = Zeroizing::new(Vec::with_capacity(total_size));
        buf.extend_from_slice(&VAULT_MAGIC);
        buf.extend_from_slice(&VAULT_VERSION.to_le_bytes());
        buf.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());

        for entry in &self.entries {
            let name_bytes = entry.raw_name.as_bytes();
            let digest = *blake3::hash(&entry.data).as_bytes();
            buf.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            buf.extend_from_slice(&(entry.data.len() as u64).to_le_bytes());
            buf.extend_from_slice(&entry.mtime_unix.to_le_bytes());
            buf.extend_from_slice(&digest);
            buf.extend_from_slice(name_bytes);
            buf.extend_from_slice(&entry.data);
        }

        Ok(buf)
    }

    /// Parses and authenticates a decrypted `RVLT` buffer while enforcing `max_total_bytes`.
    pub fn from_bytes(bytes: &[u8], max_total_bytes: u64) -> Result<Self> {
        if bytes.len() < HEADER_LEN {
            return Err(RibbonError::AuthenticationFailed);
        }
        if bytes[0..4] != VAULT_MAGIC {
            return Err(RibbonError::AuthenticationFailed);
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != VAULT_VERSION {
            return Err(RibbonError::AuthenticationFailed);
        }
        let entry_count = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]);
        if entry_count == 0 || entry_count > MAX_VAULT_ENTRIES {
            return Err(RibbonError::AuthenticationFailed);
        }

        let mut cursor = HEADER_LEN;
        let mut running_data_bytes: u64 = 0;
        let mut used_names = HashSet::with_capacity(entry_count as usize);
        let mut entries = Vec::with_capacity(entry_count as usize);

        for _ in 0..entry_count {
            if bytes.len().saturating_sub(cursor) < ENTRY_FIXED_LEN {
                return Err(RibbonError::AuthenticationFailed);
            }
            let path_len = usize::from(u16::from_le_bytes([bytes[cursor], bytes[cursor + 1]]));
            let raw_len = u64::from_le_bytes(
                bytes[cursor + 2..cursor + 10]
                    .try_into()
                    .map_err(|_| RibbonError::AuthenticationFailed)?,
            );
            let mtime_unix = u64::from_le_bytes(
                bytes[cursor + 10..cursor + 18]
                    .try_into()
                    .map_err(|_| RibbonError::AuthenticationFailed)?,
            );
            let mut blake3_digest = [0u8; 32];
            blake3_digest.copy_from_slice(&bytes[cursor + 18..cursor + 50]);
            cursor += ENTRY_FIXED_LEN;

            if path_len == 0 || path_len > MAX_VAULT_PATH_LEN {
                return Err(RibbonError::AuthenticationFailed);
            }
            running_data_bytes = running_data_bytes
                .checked_add(raw_len)
                .ok_or(RibbonError::AuthenticationFailed)?;
            if running_data_bytes > max_total_bytes {
                return Err(RibbonError::DecompressionLimitExceeded {
                    declared: running_data_bytes,
                    max: max_total_bytes,
                });
            }

            let raw_len_usize =
                usize::try_from(raw_len).map_err(|_| RibbonError::AuthenticationFailed)?;
            let needed = path_len
                .checked_add(raw_len_usize)
                .ok_or(RibbonError::AuthenticationFailed)?;
            if bytes.len().saturating_sub(cursor) < needed {
                return Err(RibbonError::AuthenticationFailed);
            }

            let raw_name = std::str::from_utf8(&bytes[cursor..cursor + path_len])
                .map_err(|_| RibbonError::AuthenticationFailed)?
                .to_owned();
            cursor += path_len;

            let data_slice = &bytes[cursor..cursor + raw_len_usize];
            cursor += raw_len_usize;

            if blake3::hash(data_slice).as_bytes() != &blake3_digest {
                return Err(RibbonError::AuthenticationFailed);
            }

            let base_sanitized = sanitize_filename(&raw_name);
            let sanitized_name = deduplicate_sanitized_name(&base_sanitized, &mut used_names);

            entries.push(VaultEntry {
                raw_name,
                sanitized_name,
                mtime_unix,
                blake3_digest,
                data: Zeroizing::new(data_slice.to_vec()),
            });
        }

        if cursor != bytes.len() {
            return Err(RibbonError::AuthenticationFailed);
        }

        Ok(Self { entries })
    }
}

fn deduplicate_sanitized_name(base: &str, used_lower: &mut HashSet<String>) -> String {
    if used_lower.insert(base.to_lowercase()) {
        return base.to_owned();
    }
    let (stem, ext) = match base.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.is_empty() => (s, Some(e)),
        _ => (base, None),
    };
    let mut counter = 2usize;
    loop {
        let candidate = match ext {
            Some(e) => format!("{stem} ({counter}).{e}"),
            None => format!("{base} ({counter})"),
        };
        if used_lower.insert(candidate.to_lowercase()) {
            return candidate;
        }
        counter += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::{RibbonVault, VaultEntry};
    use crate::error::RibbonError;

    #[test]
    fn dedup_folds_unicode_case_like_ntfs() {
        // `\u{C9}.txt` and `\u{E9}.txt` are the same file on NTFS (audit CF-05).
        let vault = RibbonVault {
            entries: vec![
                VaultEntry::from_bytes("\u{C9}.txt", b"upper".to_vec(), 0).unwrap(),
                VaultEntry::from_bytes("\u{E9}.txt", b"lower".to_vec(), 0).unwrap(),
                VaultEntry::from_bytes("README.md", b"a".to_vec(), 0).unwrap(),
                VaultEntry::from_bytes("readme.MD", b"b".to_vec(), 0).unwrap(),
            ],
        };
        let raw = vault.to_bytes().unwrap();
        let decoded = RibbonVault::from_bytes(&raw, 1024).unwrap();
        let names: Vec<&str> = decoded.entries.iter().map(|e| e.sanitized_name.as_str()).collect();
        assert_eq!(names, ["\u{C9}.txt", "\u{E9} (2).txt", "README.md", "readme (2).MD"]);
    }

    #[test]
    fn vault_roundtrip_and_collision_sanitization() {
        let e1 = VaultEntry::from_bytes("../../secret/艦上LOYALTY.txt", b"hello 1".to_vec(), 0)
            .unwrap();
        let e2 = VaultEntry::from_bytes("dir_a/notes.txt", b"second secret".to_vec(), 1_700_000_000)
            .unwrap();
        let e3 = VaultEntry::from_bytes("dir_b/notes.txt", b"third secret".to_vec(), 0).unwrap();
        let e4 = VaultEntry::from_bytes("C:\\temp\\CON.txt", b"device safe".to_vec(), 0).unwrap();

        let vault = RibbonVault {
            entries: vec![e1, e2, e3, e4],
        };
        let raw = vault.to_bytes().unwrap();
        let decoded = RibbonVault::from_bytes(&raw, 1024 * 1024).unwrap();

        assert_eq!(decoded.entries.len(), 4);
        assert_eq!(decoded.entries[0].sanitized_name, "艦上LOYALTY.txt");
        assert_eq!(decoded.entries[1].sanitized_name, "notes.txt");
        assert_eq!(decoded.entries[2].sanitized_name, "notes (2).txt");
        assert_eq!(decoded.entries[3].sanitized_name, "_CON.txt");
        assert_eq!(&*decoded.entries[2].data, b"third secret");
    }

    #[test]
    fn vault_rejects_bomb_cap_tamper_and_truncation() {
        let e1 = VaultEntry::from_bytes("a.bin", vec![0x41u8; 256], 0).unwrap();
        let vault = RibbonVault { entries: vec![e1] };
        let mut raw = vault.to_bytes().unwrap();

        assert!(matches!(
            RibbonVault::from_bytes(&raw, 128),
            Err(RibbonError::DecompressionLimitExceeded { .. })
        ));

        // Flip 1 byte in file payload -> per-entry BLAKE3 fails
        let last = raw.len() - 1;
        raw[last] ^= 0x01;
        assert!(matches!(
            RibbonVault::from_bytes(&raw, 1024),
            Err(RibbonError::AuthenticationFailed)
        ));

        // Truncated buffer fails cleanly
        assert!(matches!(
            RibbonVault::from_bytes(&raw[..raw.len() - 5], 1024),
            Err(RibbonError::AuthenticationFailed)
        ));
    }
}
