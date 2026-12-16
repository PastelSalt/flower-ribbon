//! Adaptive Zstandard compression and bomb-safe bounded decompression.

use std::io::{Read, Write};
use zeroize::Zeroizing;

use crate::error::{Result, RibbonError};

/// Default Zstandard compression effort level (`9`).
pub const DEFAULT_ZSTD_LEVEL: i32 = 9;
/// Maximum supported Zstandard compression effort level (`19`).
pub const MAX_ZSTD_LEVEL: i32 = 19;
/// Default maximum decompressed payload cap (`256 MiB`).
pub const DEFAULT_MAX_DECOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

const DECODE_CHUNK_BYTES: usize = 16 * 1024;
const MAX_PREALLOC_BYTES: u64 = 1024 * 1024;

/// Payload compression algorithm identifier stored in the Manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CompressionId {
    /// Uncompressed raw payload bytes.
    Raw = 0x00,
    /// Zstandard compressed stream.
    Zstd = 0x01,
}

impl TryFrom<u8> for CompressionId {
    type Error = RibbonError;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0x00 => Ok(Self::Raw),
            0x01 => Ok(Self::Zstd),
            _ => Err(RibbonError::AuthenticationFailed),
        }
    }
}

/// Probes whether a representative byte slice resists fast Zstandard compression (`< 2%` savings).
pub fn is_sample_incompressible(sample: &[u8], level: i32) -> Result<bool> {
    if !(0..=MAX_ZSTD_LEVEL).contains(&level) {
        return Err(RibbonError::InvalidInput(format!(
            "zstd compression level {level} outside valid range 0..={MAX_ZSTD_LEVEL}"
        )));
    }
    if sample.is_empty() {
        return Ok(false);
    }
    let mut probe_encoder = zstd::stream::Encoder::new(Vec::new(), level.min(3))
        .map_err(|err| RibbonError::Codec(format!("zstd probe init failed: {err}")))?;
    probe_encoder
        .write_all(sample)
        .map_err(|err| RibbonError::Codec(format!("zstd probe encode failed: {err}")))?;
    let probe_out = probe_encoder
        .finish()
        .map_err(|err| RibbonError::Codec(format!("zstd probe finish failed: {err}")))?;
    Ok(probe_out.len() * 100 >= sample.len() * 98)
}

/// Attempts Zstandard compression and retains compressed output only if it is
/// strictly smaller than `raw.len()`.
pub fn compress_adaptive(raw: &[u8], level: i32) -> Result<(CompressionId, Zeroizing<Vec<u8>>)> {
    if !(0..=MAX_ZSTD_LEVEL).contains(&level) {
        return Err(RibbonError::InvalidInput(format!(
            "zstd compression level {level} outside valid range 0..={MAX_ZSTD_LEVEL}"
        )));
    }

    // Fast-path for large pre-compressed files (videos, archives, encrypted blobs):
    // probe a 64 KiB slice from the middle before committing to full-file Zstd.
    const PROBE_THRESHOLD_BYTES: usize = 2 * 1024 * 1024;
    const PROBE_SAMPLE_BYTES: usize = 64 * 1024;
    if raw.len() > PROBE_THRESHOLD_BYTES {
        let mid_start = (raw.len() - PROBE_SAMPLE_BYTES) / 2;
        let sample = &raw[mid_start..mid_start + PROBE_SAMPLE_BYTES];
        if is_sample_incompressible(sample, level)? {
            return Ok((CompressionId::Raw, Zeroizing::new(raw.to_vec())));
        }
    }

    let mut encoder = zstd::stream::Encoder::new(Vec::new(), level)
        .map_err(|err| RibbonError::Codec(format!("failed to initialize zstd encoder: {err}")))?;
    encoder
        .write_all(raw)
        .map_err(|err| RibbonError::Codec(format!("zstd write failed: {err}")))?;
    let compressed = Zeroizing::new(
        encoder
            .finish()
            .map_err(|err| RibbonError::Codec(format!("zstd finish failed: {err}")))?,
    );

    if compressed.len() < raw.len() {
        Ok((CompressionId::Zstd, compressed))
    } else {
        Ok((CompressionId::Raw, Zeroizing::new(raw.to_vec())))
    }
}

/// Decompresses payload bytes while enforcing `max_decompressed_bytes` and exact
/// `declared_raw_len` bounds to defeat decompression bombs.
pub fn decompress_bounded(
    data: &[u8],
    compression: CompressionId,
    declared_raw_len: u64,
    max_decompressed_bytes: u64,
) -> Result<Zeroizing<Vec<u8>>> {
    if declared_raw_len > max_decompressed_bytes {
        return Err(RibbonError::DecompressionLimitExceeded {
            declared: declared_raw_len,
            max: max_decompressed_bytes,
        });
    }

    match compression {
        CompressionId::Raw => {
            let actual = data.len() as u64;
            if actual != declared_raw_len {
                return Err(RibbonError::DecompressionSizeMismatch {
                    expected: declared_raw_len,
                    actual,
                });
            }
            Ok(Zeroizing::new(data.to_vec()))
        }
        CompressionId::Zstd => {
            let decoder = zstd::stream::read::Decoder::new(data).map_err(|err| {
                RibbonError::Codec(format!("failed to initialize zstd decoder: {err}"))
            })?;
            let mut limited = decoder.take(declared_raw_len.saturating_add(1));

            let prealloc = usize::try_from(declared_raw_len.min(MAX_PREALLOC_BYTES)).unwrap_or(0);
            let mut out = Zeroizing::new(Vec::with_capacity(prealloc));
            let mut chunk = Zeroizing::new([0u8; DECODE_CHUNK_BYTES]);
            let mut total: u64 = 0;

            loop {
                let n = limited
                    .read(chunk.as_mut_slice())
                    .map_err(|err| RibbonError::Codec(format!("zstd decode failed: {err}")))?;
                if n == 0 {
                    break;
                }
                total = total.saturating_add(n as u64);
                if total > declared_raw_len {
                    return Err(RibbonError::DecompressionLimitExceeded {
                        declared: total,
                        max: declared_raw_len,
                    });
                }
                out.extend_from_slice(&chunk[..n]);
            }

            if total != declared_raw_len {
                return Err(RibbonError::DecompressionSizeMismatch {
                    expected: declared_raw_len,
                    actual: total,
                });
            }
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CompressionId, DEFAULT_MAX_DECOMPRESSED_BYTES, DEFAULT_ZSTD_LEVEL, compress_adaptive,
        decompress_bounded,
    };
    use crate::error::RibbonError;

    #[test]
    fn adaptive_rule_stores_raw_for_incompressible_and_zstd_for_repetitive() {
        let mut pseudo_random = vec![0u8; 512];
        let mut h = blake3::Hasher::new();
        for (idx, chunk) in pseudo_random.chunks_mut(32).enumerate() {
            h.update(&[idx as u8]);
            chunk.copy_from_slice(h.finalize().as_bytes());
        }
        let (id_rand, buf_rand) = compress_adaptive(&pseudo_random, DEFAULT_ZSTD_LEVEL).unwrap();
        assert_eq!(id_rand, CompressionId::Raw);
        assert_eq!(&*buf_rand, &pseudo_random);

        let repetitive = vec![b'A'; 4096];
        let (id_rep, buf_rep) = compress_adaptive(&repetitive, DEFAULT_ZSTD_LEVEL).unwrap();
        assert_eq!(id_rep, CompressionId::Zstd);
        assert!(buf_rep.len() < repetitive.len());

        let restored = decompress_bounded(
            &buf_rep,
            id_rep,
            repetitive.len() as u64,
            DEFAULT_MAX_DECOMPRESSED_BYTES,
        )
        .unwrap();
        assert_eq!(&*restored, &repetitive);
    }

    #[test]
    fn decompression_bomb_declared_and_streamed_caps_abort_safely() {
        // 1. Declared raw size exceeding configured cap aborts immediately
        let res = decompress_bounded(&[0u8; 4], CompressionId::Zstd, 500_000_000, 1024);
        assert!(matches!(
            res,
            Err(RibbonError::DecompressionLimitExceeded {
                declared: 500_000_000,
                max: 1024
            })
        ));

        // 2. Crafted Zstd stream expanding beyond declared_raw_len aborts without full alloc
        let big_zeros = vec![0u8; 2 * 1024 * 1024];
        let (id, compressed) = compress_adaptive(&big_zeros, DEFAULT_ZSTD_LEVEL).unwrap();
        assert_eq!(id, CompressionId::Zstd);

        let bomb_res = decompress_bounded(&compressed, CompressionId::Zstd, 64, 4 * 1024 * 1024);
        assert!(matches!(
            bomb_res,
            Err(RibbonError::DecompressionLimitExceeded { max: 64, .. })
        ));
    }

    #[test]
    fn raw_size_mismatch_returns_error() {
        let res = decompress_bounded(&[1, 2, 3], CompressionId::Raw, 4, 1024);
        assert!(matches!(
            res,
            Err(RibbonError::DecompressionSizeMismatch {
                expected: 4,
                actual: 3
            })
        ));
    }
}
