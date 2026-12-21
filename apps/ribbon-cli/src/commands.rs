//! Subcommand definitions and handlers for `ribbon-cli` (PNG v1/v2 & Baseline JPEG).

use std::fs;
use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};
use ribbon_core::carrier::{HEADER_OVERHEAD_BITS, StealthBudgetTier};
use ribbon_core::codec::{CompressionId, DEFAULT_ZSTD_LEVEL, MAX_ZSTD_LEVEL, compress_adaptive};
use ribbon_core::crypto::aead::{AEAD_TAG_LEN, CASCADE_TAG_OVERHEAD};
use ribbon_core::error::RibbonError;
use ribbon_core::format::vault::{RibbonVault, VaultEntry};
use ribbon_core::format::{CarrierTypeId, EmbeddingMode};
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, Overwrite, detect_carrier_type, extract_vault_from_memory,
    extract_vault_to_dir, hide_dual_vault_to_file, hide_vault_to_file, inspect_carrier_capacity,
};
use ribbon_eval::report::{evaluate_jpeg_roundtrip, evaluate_png_roundtrip};
use serde::Serialize;
use zeroize::Zeroizing;

use crate::password::PasswordArgs;

/// Selectable PNG embedding algorithm mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliPngMode {
    /// PNG v1: Keyed `ChaCha20` scattered ±1 LSB matching.
    PngV1,
    /// PNG v2: Pure-Rust HILL cost map + Syndrome-Trellis Codes (`h = 7`).
    PngV2,
    /// PNG v3: Pure-Rust HILL cost map + high-efficiency Syndrome-Trellis Codes (`h = 10`).
    PngV3,
    /// PNG v4: Pure-Rust HILL cost map + ternary `±1` Syndrome-Trellis Codes (`h = 7`, ~1.585 bits/coeff).
    PngV4,
}

impl From<CliPngMode> for EmbeddingMode {
    fn from(m: CliPngMode) -> Self {
        match m {
            CliPngMode::PngV1 => Self::PngV1Lsb,
            CliPngMode::PngV2 => Self::PngV2HillStc7,
            CliPngMode::PngV3 => Self::PngV3HillStc10,
            CliPngMode::PngV4 => Self::PngV4TernaryStc,
        }
    }
}

/// Available `ribbon-cli` subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Inspect PNG or Baseline JPEG carrier eligibility, capacity, and stealth budget density.
    Inspect(InspectArgs),
    /// Compress, encrypt, and embed one or more payload files into a PNG (v1–v4) or Baseline JPEG.
    Hide(HideArgs),
    /// Embed both an outer Decoy Vault (Password A) and an inner Hidden Vault (Password B) into a PNG image.
    HideDual(HideDualArgs),
    /// List files inside an authenticated stego image vault in memory without writing to disk.
    Ls(LsArgs),
    /// Authenticate, decrypt, decompress, and safely extract hidden file(s).
    Extract(ExtractArgs),
    /// Run a full round-trip evaluation (PSNR/SSIM/Chi-Square/RS for PNG; bpnzAC/EXIF for JPEG).
    Eval(EvalArgs),
}

#[derive(Debug, Args)]
pub struct InspectArgs {
    /// Cover PNG or Baseline JPEG image path.
    #[arg(long, value_name = "IMAGE")]
    pub cover: PathBuf,

    /// Optional payload file(s) to preview exact compressed stealth budget (repeatable).
    #[arg(long, value_name = "FILE", conflicts_with = "payload_bytes")]
    pub payload: Vec<PathBuf>,

    /// Optional hypothetical payload byte length to preview stealth budget.
    #[arg(long, value_name = "BYTES", conflicts_with = "payload")]
    pub payload_bytes: Option<u64>,

    /// Account for Phase 6 experimental randomized cascade (`+32`B AEAD overhead).
    #[arg(long)]
    pub experimental_cascade: bool,

    /// Emit JSON instead of human-readable text.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct HideArgs {
    /// Cover 8-bit RGB/RGBA PNG or Baseline JPEG image.
    #[arg(long, value_name = "IMAGE")]
    pub cover: PathBuf,

    /// Secret payload file(s) to embed (repeat for multi-file vault).
    #[arg(long, value_name = "FILE")]
    pub payload: Vec<PathBuf>,

    /// Optional directory whose top-level files are packed into the vault.
    #[arg(long, value_name = "DIR")]
    pub payload_dir: Option<PathBuf>,

    /// Destination stego image path (written atomically).
    #[arg(long, value_name = "IMAGE")]
    pub out: PathBuf,

    /// Replace the output file if it already exists (default: refuse). The cover is never replaced.
    #[arg(long)]
    pub force: bool,

    /// Preserve source file modification timestamps inside the vault (default strips timestamps).
    #[arg(long)]
    pub keep_timestamps: bool,

    /// PNG embedding mode (`png-v1` ±1 LSB, `png-v2` HILL+STC h=7, `png-v3` HILL+STC h=10, `png-v4` Ternary ±1 STC).
    #[arg(long, value_enum, default_value_t = CliPngMode::PngV1)]
    pub mode: CliPngMode,

    /// Opt-in Phase 6 randomized cascade (`XChaCha20 <-> AEGIS-256`, requires feature build).
    #[arg(long)]
    pub experimental_cascade: bool,

    /// Allow payloads exceeding stego capacity by appending authenticated ciphertext after `IEND`/`EOI`
    /// (makes file size obviously larger; zero plaintext headers).
    #[arg(long)]
    pub allow_overflow: bool,

    /// Zstandard compression level (`0..=19`).
    #[arg(long, default_value_t = DEFAULT_ZSTD_LEVEL, value_parser = clap::value_parser!(i32).range(0..=i64::from(MAX_ZSTD_LEVEL)))]
    pub compression_level: i32,

    /// Lossless `oxipng` optimization preset (`0..=6`, PNG only).
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=6))]
    pub oxipng_preset: u8,

    #[command(flatten)]
    pub password: PasswordArgs,
}

#[derive(Debug, Args)]
pub struct HideDualArgs {
    /// Cover 8-bit non-interlaced RGB/RGBA PNG image.
    #[arg(long, value_name = "IMAGE")]
    pub cover: PathBuf,

    /// Outer Decoy Vault file(s) unlocked by Password A (repeatable).
    #[arg(long, value_name = "FILE")]
    pub decoy_payload: Vec<PathBuf>,

    /// Optional directory whose top-level files are packed into the Decoy Vault.
    #[arg(long, value_name = "DIR")]
    pub decoy_payload_dir: Option<PathBuf>,

    /// Inner Hidden Vault file(s) unlocked by Password B (repeatable).
    #[arg(long, value_name = "FILE")]
    pub hidden_payload: Vec<PathBuf>,

    /// Optional directory whose top-level files are packed into the Hidden Vault.
    #[arg(long, value_name = "DIR")]
    pub hidden_payload_dir: Option<PathBuf>,

    /// Destination dual-vault PNG path (written atomically).
    #[arg(long, value_name = "IMAGE")]
    pub out: PathBuf,

    /// Replace the output file if it already exists (default: refuse). The cover is never replaced.
    #[arg(long)]
    pub force: bool,

    /// Preserve source file modification timestamps inside both vaults (default strips timestamps).
    #[arg(long)]
    pub keep_timestamps: bool,

    /// Hidden Vault embedding mode (`png-v2`, `png-v3`, or `png-v4`).
    #[arg(long, value_enum, default_value_t = CliPngMode::PngV2)]
    pub mode: CliPngMode,

    /// Opt-in Phase 6 randomized cascade (`XChaCha20 <-> AEGIS-256`, requires feature build).
    #[arg(long)]
    pub experimental_cascade: bool,

    /// Allow payloads exceeding stego capacity by appending authenticated ciphertext after `IEND`/`EOI`
    /// (makes file size obviously larger; zero plaintext headers).
    #[arg(long)]
    pub allow_overflow: bool,

    /// Zstandard compression level (`0..=19`).
    #[arg(long, default_value_t = DEFAULT_ZSTD_LEVEL, value_parser = clap::value_parser!(i32).range(0..=i64::from(MAX_ZSTD_LEVEL)))]
    pub compression_level: i32,

    /// Lossless `oxipng` optimization preset (`0..=6`, PNG only).
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=6))]
    pub oxipng_preset: u8,

    /// Environment variable holding Decoy Vault Password A.
    #[arg(long, value_name = "ENV_VAR", conflicts_with = "decoy_password_file")]
    pub decoy_password_env: Option<String>,

    /// UTF-8 file containing Decoy Vault Password A (first line).
    #[arg(long, value_name = "FILE", conflicts_with = "decoy_password_env")]
    pub decoy_password_file: Option<PathBuf>,

    /// Environment variable holding Hidden Vault Password B.
    #[arg(long, value_name = "ENV_VAR", conflicts_with = "hidden_password_file")]
    pub hidden_password_env: Option<String>,

    /// UTF-8 file containing Hidden Vault Password B (first line).
    #[arg(long, value_name = "FILE", conflicts_with = "hidden_password_env")]
    pub hidden_password_file: Option<PathBuf>,

    /// Emit JSON instead of human-readable text.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ExtractArgs {
    /// Stego PNG or Baseline JPEG image path.
    #[arg(long, value_name = "IMAGE")]
    pub stego: PathBuf,

    /// Output directory where sanitized file(s) will be written.
    #[arg(long, value_name = "DIR")]
    pub out_dir: PathBuf,

    /// Replace files that already exist in the output directory (default: refuse).
    #[arg(long)]
    pub force: bool,

    /// Extract only matching sanitized or raw filename(s) (repeatable).
    #[arg(long, value_name = "NAME")]
    pub only: Vec<String>,

    /// Maximum allowed decompressed payload size in MiB (`256` default).
    #[arg(long, default_value_t = 256)]
    pub max_decompressed_mb: u64,

    #[command(flatten)]
    pub password: PasswordArgs,
}

#[derive(Debug, Args)]
pub struct LsArgs {
    /// Stego PNG or Baseline JPEG image path.
    #[arg(long, value_name = "IMAGE")]
    pub stego: PathBuf,

    /// Maximum allowed decompressed vault size in MiB (`256` default).
    #[arg(long, default_value_t = 256)]
    pub max_decompressed_mb: u64,

    /// Emit JSON instead of human-readable text.
    #[arg(long)]
    pub json: bool,

    #[command(flatten)]
    pub password: PasswordArgs,
}

#[derive(Debug, Args)]
pub struct EvalArgs {
    /// Cover PNG or Baseline JPEG image path.
    #[arg(long, value_name = "IMAGE")]
    pub cover: PathBuf,

    /// Payload file to benchmark in a full encode/decode round-trip.
    #[arg(long, value_name = "FILE")]
    pub payload: PathBuf,

    /// PNG embedding mode (`png-v1`, `png-v2`, `png-v3`, or `png-v4`; ignored for JPEG).
    #[arg(long, value_enum, default_value_t = CliPngMode::PngV1)]
    pub mode: CliPngMode,

    /// Opt-in Phase 6 randomized cascade (`XChaCha20 <-> AEGIS-256`, requires feature build).
    #[arg(long)]
    pub experimental_cascade: bool,

    /// Allow payloads exceeding stego capacity by appending authenticated ciphertext after `IEND`/`EOI`
    /// (makes file size obviously larger; zero plaintext headers).
    #[arg(long)]
    pub allow_overflow: bool,

    /// Zstandard compression level (`0..=19`).
    #[arg(long, default_value_t = DEFAULT_ZSTD_LEVEL, value_parser = clap::value_parser!(i32).range(0..=i64::from(MAX_ZSTD_LEVEL)))]
    pub compression_level: i32,

    /// Lossless `oxipng` optimization preset (`0..=6`, PNG only).
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=6))]
    pub oxipng_preset: u8,

    /// Emit JSON instead of human-readable text.
    #[arg(long)]
    pub json: bool,

    #[command(flatten)]
    pub password: PasswordArgs,
}

#[derive(Debug, Serialize)]
struct InspectJson {
    carrier_type: &'static str,
    width: u32,
    height: u32,
    eligible_units: u64,
    eligible_bits: u64,
    max_payload_cipher_bytes: u64,
    preview_cipher_bytes: Option<u64>,
    preview_density: Option<f64>,
    preview_budget_tier: Option<&'static str>,
}

#[derive(Debug, Serialize)]
struct EvalJson {
    carrier_type: &'static str,
    width: u32,
    height: u32,
    cover_file_bytes: usize,
    pre_oxipng_bytes: usize,
    stego_file_bytes: usize,
    size_delta_bytes: i64,
    size_delta_percent: f64,
    payload_raw_bytes: usize,
    payload_cipher_bytes: u64,
    compression: &'static str,
    bpp: f64,
    budget_tier: &'static str,
    modified_channels: u64,
    eligible_channels: u64,
    modification_rate_percent: f64,
    psnr_db: Option<f64>,
    ssim: f64,
    cover_chi_square_p: f64,
    stego_chi_square_p: f64,
    cover_rs_rate: f64,
    stego_rs_rate: f64,
    encode_ms: f64,
    decode_ms: f64,
    peak_rss_bytes: Option<u64>,
    format_compliant: bool,
    roundtrip_blake3_match: bool,
}

#[derive(Debug, Serialize)]
struct JpegEvalJson {
    carrier_type: &'static str,
    width: u32,
    height: u32,
    cover_file_bytes: usize,
    stego_file_bytes: usize,
    size_delta_bytes: i64,
    size_delta_percent: f64,
    payload_raw_bytes: usize,
    payload_cipher_bytes: u64,
    compression: &'static str,
    bpnzac: f64,
    budget_tier: &'static str,
    modified_ac_coeffs: u64,
    dry_ac_coeffs: u64,
    modification_rate_percent: f64,
    app_segments_preserved: bool,
    encode_ms: f64,
    decode_ms: f64,
    peak_rss_bytes: Option<u64>,
    format_compliant: bool,
    roundtrip_blake3_match: bool,
}

#[derive(Debug, Serialize)]
struct LsEntryJson {
    raw_name: String,
    sanitized_name: String,
    raw_bytes: usize,
    mtime_unix: u64,
    blake3: String,
}

#[derive(Debug, Serialize)]
struct LsJson {
    payload_kind: &'static str,
    embedding_mode: String,
    compression: &'static str,
    entry_count: usize,
    entries: Vec<LsEntryJson>,
}

/// Executes a parsed CLI command, returning a descriptive error message on failure.
pub fn execute(cmd: Command) -> Result<(), String> {
    match cmd {
        Command::Inspect(args) => run_inspect(args),
        Command::Hide(args) => run_hide(args),
        Command::HideDual(args) => run_hide_dual(args),
        Command::Ls(args) => run_ls(args),
        Command::Extract(args) => run_extract(args),
        Command::Eval(args) => run_eval(args),
    }
}

fn tier_label(tier: StealthBudgetTier) -> &'static str {
    match tier {
        StealthBudgetTier::Green => "Green",
        StealthBudgetTier::Yellow => "Yellow",
        StealthBudgetTier::Red => "Red",
        StealthBudgetTier::OverCapacity => "OverCapacity",
    }
}

fn compression_label(c: CompressionId) -> &'static str {
    match c {
        CompressionId::Raw => "RAW",
        CompressionId::Zstd => "Zstd",
    }
}

fn carrier_label(c: CarrierTypeId) -> &'static str {
    match c {
        CarrierTypeId::Png => "PNG",
        CarrierTypeId::Jpeg => "Baseline JPEG",
    }
}

fn run_inspect(args: InspectArgs) -> Result<(), String> {
    let cover_bytes = fs::read(&args.cover)
        .map_err(|err| format!("failed to read cover '{}': {err}", args.cover.display()))?;
    let cap = inspect_carrier_capacity(&cover_bytes).map_err(|err| err.to_string())?;

    let tag_overhead = if args.experimental_cascade {
        CASCADE_TAG_OVERHEAD
    } else {
        AEAD_TAG_LEN
    };
    let preview_cipher_bytes = if !args.payload.is_empty() {
        let compressed_len = if args.payload.len() == 1 {
            let payload = Zeroizing::new(fs::read(&args.payload[0]).map_err(|err| {
                format!(
                    "failed to read payload '{}': {err}",
                    args.payload[0].display()
                )
            })?);
            let (_, compressed) =
                compress_adaptive(&payload, DEFAULT_ZSTD_LEVEL).map_err(|err| err.to_string())?;
            compressed.len()
        } else {
            let mut entries = Vec::with_capacity(args.payload.len());
            for path in &args.payload {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or_else(|| "payload filename must be valid UTF-8".to_owned())?;
                let bytes = fs::read(path).map_err(|err| {
                    format!("failed to read payload '{}': {err}", path.display())
                })?;
                entries.push(
                    VaultEntry::from_bytes(name, bytes, 0).map_err(|err| err.to_string())?,
                );
            }
            let vault_bytes = (RibbonVault { entries })
                .to_bytes()
                .map_err(|err| err.to_string())?;
            let (_, compressed) = compress_adaptive(&vault_bytes, DEFAULT_ZSTD_LEVEL)
                .map_err(|err| err.to_string())?;
            compressed.len()
        };
        Some((compressed_len + tag_overhead) as u64)
    } else {
        args.payload_bytes
            .map(|n| n.saturating_add(tag_overhead as u64))
    };

    let (preview_density, preview_tier) = match preview_cipher_bytes {
        Some(cipher_len) => {
            let (d, tier) = cap.evaluate_budget(cipher_len);
            (Some(d), Some(tier))
        }
        None => (None, None),
    };

    if args.json {
        let dto = InspectJson {
            carrier_type: carrier_label(cap.carrier_type),
            width: cap.width,
            height: cap.height,
            eligible_units: cap.eligible_units,
            eligible_bits: cap.eligible_bits,
            max_payload_cipher_bytes: cap.max_payload_cipher_bytes,
            preview_cipher_bytes,
            preview_density,
            preview_budget_tier: preview_tier.map(tier_label),
        };
        let json = serde_json::to_string_pretty(&dto).map_err(|err| err.to_string())?;
        println!("{json}");
    } else {
        let unit = match cap.carrier_type {
            CarrierTypeId::Png => "eligible pixels",
            CarrierTypeId::Jpeg => "non-zero Y AC coeffs",
        };
        let rate_unit = match cap.carrier_type {
            CarrierTypeId::Png => "bpp",
            CarrierTypeId::Jpeg => "bpnzAC",
        };
        println!(
            "Cover: {} ({}, {}x{})",
            args.cover.display(),
            carrier_label(cap.carrier_type),
            cap.width,
            cap.height
        );
        println!("Eligible units: {} ({unit}) | {} dry bits", cap.eligible_units, cap.eligible_bits);
        println!("Max payload capacity (incl. AEAD tag): {} bytes", cap.max_payload_cipher_bytes);
        if let (Some(c_len), Some(d), Some(tier)) =
            (preview_cipher_bytes, preview_density, preview_tier)
        {
            println!(
                "Payload preview: {c_len} cipher bytes | {d:.4} {rate_unit} | Stealth Tier: {}",
                tier_label(tier)
            );
        }
    }
    Ok(())
}

fn collect_payload_paths(
    files: &[PathBuf],
    dir: Option<&PathBuf>,
    flag_desc: &str,
) -> Result<Vec<PathBuf>, String> {
    let mut paths = files.to_vec();
    if let Some(dir) = dir {
        let mut dir_files = Vec::new();
        let rd = fs::read_dir(dir)
            .map_err(|err| format!("failed to read payload dir '{}': {err}", dir.display()))?;
        for entry in rd {
            let entry = entry.map_err(|err| err.to_string())?;
            let p = entry.path();
            if p.is_file() {
                dir_files.push(p);
            }
        }
        dir_files.sort();
        paths.extend(dir_files);
    }
    if paths.is_empty() {
        return Err(format!("provide at least one file or non-empty directory for {flag_desc}"));
    }
    Ok(paths)
}

fn run_hide(args: HideArgs) -> Result<(), String> {
    let payload_paths = collect_payload_paths(
        &args.payload,
        args.payload_dir.as_ref(),
        "`--payload <FILE>` / `--payload-dir <DIR>`",
    )?;

    let pw = args.password.resolve(true)?;
    let mut opts = HideOptions::default();
    opts.compression_level = args.compression_level;
    opts.oxipng_preset = args.oxipng_preset;
    opts.embedding_mode = args.mode.into();
    opts.experimental_cascade = args.experimental_cascade;
    opts.allow_overflow = args.allow_overflow;
    opts.overwrite = overwrite_policy(args.force);

    let out = hide_vault_to_file(
        &args.cover,
        &payload_paths,
        &args.out,
        pw.as_bytes(),
        !args.keep_timestamps,
        &opts,
    )
    .map_err(|err| match err {
        RibbonError::InsufficientCapacity { available_bits, .. }
            if !args.allow_overflow && available_bits >= HEADER_OVERHEAD_BITS =>
        {
            format!(
                "{err} (hint: re-run with --allow-overflow to append encrypted ciphertext after IEND/EOI; visibly increases file size)"
            )
        }
        other => other.to_string(),
    })?;

    let rate_unit = match out.carrier_type {
        CarrierTypeId::Png => "bpp",
        CarrierTypeId::Jpeg => "bpnzAC",
    };

    if out.embedding_mode == EmbeddingMode::AppendedTail {
        eprintln!(
            "Warning: Overflow Mode (AppendedTail) used — output file size ({} bytes) is visibly larger than normal stego capacity (not covert against file-size checks), though the appended payload has no plaintext headers and cannot be decrypted without the exact passphrase.",
            out.stats.post_oxipng_bytes
        );
    } else if matches!(
        out.stats.budget_tier,
        StealthBudgetTier::Yellow | StealthBudgetTier::Red
    ) {
        eprintln!(
            "Warning: embedding density is {:.4} {rate_unit} ({} tier).",
            out.stats.bpp,
            tier_label(out.stats.budget_tier)
        );
    }

    println!(
        "Embedded {} file(s) into {} ({}, {:?}, suite={:?}, kind={:?}, {}x{}, codec={}, cipher={}B, density={:.4} {rate_unit} [{}], modified={}/{} slots, size={}B)",
        payload_paths.len(),
        args.out.display(),
        carrier_label(out.carrier_type),
        out.embedding_mode,
        out.cipher_suite,
        out.payload_kind,
        out.stats.width,
        out.stats.height,
        compression_label(out.compression),
        out.payload_cipher_len,
        out.stats.bpp,
        tier_label(out.stats.budget_tier),
        out.stats.modified_channels,
        out.stats.eligible_channels,
        out.stats.post_oxipng_bytes,
    );
    Ok(())
}

#[derive(Debug, Serialize)]
struct HideDualJson {
    out_path: String,
    width: u32,
    height: u32,
    hidden_mode: String,
    decoy_files: usize,
    hidden_files: usize,
    decoy_cipher_bytes: u64,
    hidden_cipher_bytes: u64,
    combined_bpp: f64,
    combined_budget_tier: &'static str,
    stego_file_bytes: usize,
}

fn resolve_named_password(
    label: &str,
    env_var: Option<&str>,
    file_path: Option<&PathBuf>,
) -> Result<Zeroizing<String>, String> {
    if let Some(var) = env_var {
        let val = std::env::var(var)
            .map_err(|_| format!("environment variable '{var}' for {label} passphrase is not set"))?;
        let trimmed = val.trim_end_matches(['\r', '\n']).to_owned();
        if trimmed.is_empty() {
            return Err(format!("{label} passphrase cannot be empty"));
        }
        return Ok(Zeroizing::new(trimmed));
    }
    if let Some(path) = file_path {
        let raw = fs::read_to_string(path).map_err(|e| {
            format!(
                "failed to read {label} passphrase file '{}': {e}",
                path.display()
            )
        })?;
        let trimmed = raw
            .lines()
            .next()
            .unwrap_or("")
            .trim_end_matches('\r')
            .to_owned();
        if trimmed.is_empty() {
            return Err(format!("{label} passphrase file cannot be empty"));
        }
        return Ok(Zeroizing::new(trimmed));
    }
    let first = Zeroizing::new(
        rpassword::prompt_password(format!("Enter {label} passphrase: "))
            .map_err(|e| format!("failed to read {label} passphrase: {e}"))?,
    );
    if first.is_empty() {
        return Err(format!("{label} passphrase cannot be empty"));
    }
    let confirm = Zeroizing::new(
        rpassword::prompt_password(format!("Confirm {label} passphrase: "))
            .map_err(|e| format!("failed to confirm {label} passphrase: {e}"))?,
    );
    if *first != *confirm {
        return Err(format!("{label} passphrases did not match"));
    }
    Ok(first)
}

fn run_hide_dual(args: HideDualArgs) -> Result<(), String> {
    let hidden_mode: EmbeddingMode = args.mode.into();
    if matches!(hidden_mode, EmbeddingMode::PngV1Lsb) {
        return Err(
            "Dual-Ribbon hidden vault requires HILL+STC mode (`--mode png-v2`, `png-v3`, or `png-v4`)"
                .into(),
        );
    }

    let decoy_paths = collect_payload_paths(
        &args.decoy_payload,
        args.decoy_payload_dir.as_ref(),
        "`--decoy-payload <FILE>` / `--decoy-payload-dir <DIR>`",
    )?;
    let hidden_paths = collect_payload_paths(
        &args.hidden_payload,
        args.hidden_payload_dir.as_ref(),
        "`--hidden-payload <FILE>` / `--hidden-payload-dir <DIR>`",
    )?;

    let decoy_pw = resolve_named_password(
        "decoy (Password A)",
        args.decoy_password_env.as_deref(),
        args.decoy_password_file.as_ref(),
    )?;
    let hidden_pw = resolve_named_password(
        "hidden (Password B)",
        args.hidden_password_env.as_deref(),
        args.hidden_password_file.as_ref(),
    )?;
    if *decoy_pw == *hidden_pw {
        return Err(
            "Dual-Ribbon decoy and hidden passphrases must be distinct".into(),
        );
    }

    let mut opts = HideOptions::default();
    opts.compression_level = args.compression_level;
    opts.oxipng_preset = args.oxipng_preset;
    opts.embedding_mode = hidden_mode;
    opts.experimental_cascade = args.experimental_cascade;
    opts.overwrite = overwrite_policy(args.force);

    let out = hide_dual_vault_to_file(
        &args.cover,
        &decoy_paths,
        decoy_pw.as_bytes(),
        &hidden_paths,
        hidden_pw.as_bytes(),
        &args.out,
        !args.keep_timestamps,
        &opts,
    )
    .map_err(|e| e.to_string())?;

    if matches!(
        out.combined_tier,
        StealthBudgetTier::Yellow | StealthBudgetTier::Red
    ) {
        eprintln!(
            "Warning: combined dual-vault density is {:.4} bpp ({} tier).",
            out.combined_bpp,
            tier_label(out.combined_tier)
        );
    }

    if args.json {
        let dto = HideDualJson {
            out_path: args.out.display().to_string(),
            width: out.decoy_stats.width,
            height: out.decoy_stats.height,
            hidden_mode: format!("{:?}", out.hidden_mode),
            decoy_files: decoy_paths.len(),
            hidden_files: hidden_paths.len(),
            decoy_cipher_bytes: out.decoy_cipher_len,
            hidden_cipher_bytes: out.hidden_cipher_len,
            combined_bpp: out.combined_bpp,
            combined_budget_tier: tier_label(out.combined_tier),
            stego_file_bytes: out.hidden_stats.post_oxipng_bytes,
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&dto).map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "Embedded Dual-Ribbon PNG into {} ({}x{}, hidden_mode={:?}, decoy={} file(s) {}B, hidden={} file(s) {}B, combined={:.4} bpp [{}], size={}B)",
            args.out.display(),
            out.decoy_stats.width,
            out.decoy_stats.height,
            out.hidden_mode,
            decoy_paths.len(),
            out.decoy_cipher_len,
            hidden_paths.len(),
            out.hidden_cipher_len,
            out.combined_bpp,
            tier_label(out.combined_tier),
            out.hidden_stats.post_oxipng_bytes,
        );
    }
    Ok(())
}

fn run_ls(args: LsArgs) -> Result<(), String> {
    let pw = args.password.resolve(false)?;
    let stego_bytes = fs::read(&args.stego)
        .map_err(|err| format!("failed to read stego '{}': {err}", args.stego.display()))?;
    let mut opts = ExtractOptions::default();
    opts.max_decompressed_bytes = args.max_decompressed_mb.saturating_mul(1024 * 1024);

    let extracted =
        extract_vault_from_memory(&stego_bytes, pw.as_bytes(), &opts).map_err(|e| e.to_string())?;
    let kind_label = match extracted.payload_kind {
        ribbon_core::format::PayloadKind::SingleFile => "SingleFile",
        ribbon_core::format::PayloadKind::VaultBundle => "VaultBundle",
    };

    if args.json {
        let dto = LsJson {
            payload_kind: kind_label,
            embedding_mode: format!("{:?}", extracted.embedding_mode),
            compression: compression_label(extracted.compression),
            entry_count: extracted.vault.entries.len(),
            entries: extracted
                .vault
                .entries
                .iter()
                .map(|e| LsEntryJson {
                    raw_name: e.raw_name.clone(),
                    sanitized_name: e.sanitized_name.clone(),
                    raw_bytes: e.data.len(),
                    mtime_unix: e.mtime_unix,
                    blake3: e.blake3_hex(),
                })
                .collect(),
        };
        let json = serde_json::to_string_pretty(&dto).map_err(|e| e.to_string())?;
        println!("{json}");
    } else {
        println!(
            "Vault ({kind_label}, mode={:?}, codec={}, {} file(s)):",
            extracted.embedding_mode,
            compression_label(extracted.compression),
            extracted.vault.entries.len()
        );
        for (idx, entry) in extracted.vault.entries.iter().enumerate() {
            let hex = entry.blake3_hex();
            println!(
                "  [{}] {} ({} bytes, mtime={}, blake3={}..)",
                idx + 1,
                entry.sanitized_name,
                entry.data.len(),
                entry.mtime_unix,
                &hex[..12]
            );
        }
    }
    Ok(())
}

fn overwrite_policy(force: bool) -> Overwrite {
    if force { Overwrite::Replace } else { Overwrite::Refuse }
}

fn run_extract(args: ExtractArgs) -> Result<(), String> {
    let pw = args.password.resolve(false)?;
    let mut opts = ExtractOptions::default();
    opts.overwrite = overwrite_policy(args.force);
    opts.max_decompressed_bytes = args.max_decompressed_mb.saturating_mul(1024 * 1024);

    let filter = if args.only.is_empty() {
        None
    } else {
        Some(args.only.as_slice())
    };
    let (written_paths, extracted) =
        extract_vault_to_dir(&args.stego, &args.out_dir, pw.as_bytes(), filter, &opts)
            .map_err(|err| err.to_string())?;

    if written_paths.len() == 1 {
        let matched = extracted
            .vault
            .entries
            .iter()
            .find(|e| written_paths[0].ends_with(&e.sanitized_name))
            .map(|e| e.data.len())
            .unwrap_or(0);
        println!(
            "Extracted {} ({} bytes, codec={}, mode={:?}, suite={:?})",
            written_paths[0].display(),
            matched,
            compression_label(extracted.compression),
            extracted.embedding_mode,
            extracted.cipher_suite,
        );
    } else {
        println!(
            "Extracted {} files into {} (codec={}, mode={:?}, suite={:?})",
            written_paths.len(),
            args.out_dir.display(),
            compression_label(extracted.compression),
            extracted.embedding_mode,
            extracted.cipher_suite,
        );
    }
    Ok(())
}

fn run_eval(args: EvalArgs) -> Result<(), String> {
    let pw = args.password.resolve(false)?;
    let cover_bytes = fs::read(&args.cover)
        .map_err(|err| format!("failed to read cover '{}': {err}", args.cover.display()))?;
    let payload_bytes = Zeroizing::new(fs::read(&args.payload).map_err(|err| {
        format!("failed to read payload '{}': {err}", args.payload.display())
    })?);
    let filename = args
        .payload
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "payload filename must be valid UTF-8".to_owned())?;

    let mut hide_opts = HideOptions::default();
    hide_opts.compression_level = args.compression_level;
    hide_opts.oxipng_preset = args.oxipng_preset;
    hide_opts.embedding_mode = args.mode.into();
    hide_opts.experimental_cascade = args.experimental_cascade;

    match detect_carrier_type(&cover_bytes).map_err(|err| err.to_string())? {
        CarrierTypeId::Png => {
            let r = evaluate_png_roundtrip(
                &cover_bytes,
                &payload_bytes,
                filename,
                pw.as_bytes(),
                &hide_opts,
                &ExtractOptions::default(),
            )
            .map_err(|err| err.to_string())?;

            if args.json {
                let dto = EvalJson {
                    carrier_type: "PNG",
                    width: r.width,
                    height: r.height,
                    cover_file_bytes: r.cover_file_bytes,
                    pre_oxipng_bytes: r.pre_oxipng_bytes,
                    stego_file_bytes: r.stego_file_bytes,
                    size_delta_bytes: r.size_delta_bytes,
                    size_delta_percent: r.size_delta_percent,
                    payload_raw_bytes: r.payload_raw_bytes,
                    payload_cipher_bytes: r.payload_cipher_bytes,
                    compression: compression_label(r.compression),
                    bpp: r.bpp,
                    budget_tier: tier_label(r.budget_tier),
                    modified_channels: r.modified_channels,
                    eligible_channels: r.eligible_channels,
                    modification_rate_percent: r.modification_rate_percent,
                    psnr_db: if r.psnr_db.is_finite() {
                        Some(r.psnr_db)
                    } else {
                        None
                    },
                    ssim: r.ssim,
                    cover_chi_square_p: r.cover_chi_square.p_value,
                    stego_chi_square_p: r.stego_chi_square.p_value,
                    cover_rs_rate: r.cover_rs.estimated_rate,
                    stego_rs_rate: r.stego_rs.estimated_rate,
                    encode_ms: r.encode_ms,
                    decode_ms: r.decode_ms,
                    peak_rss_bytes: r.peak_rss_bytes,
                    format_compliant: r.format_compliant,
                    roundtrip_blake3_match: r.roundtrip_blake3_match,
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&dto).map_err(|err| err.to_string())?
                );
            } else {
                println!(
                    "Flower Ribbon PNG Evaluation ({:?}, {}x{})",
                    hide_opts.embedding_mode, r.width, r.height
                );
                println!(
                    "  Size: cover={}B -> stego={}B (pre-oxipng={}B, delta={:+}B / {:+.2}%)",
                    r.cover_file_bytes,
                    r.stego_file_bytes,
                    r.pre_oxipng_bytes,
                    r.size_delta_bytes,
                    r.size_delta_percent
                );
                println!(
                    "  Payload: raw={}B -> cipher={}B (codec={}, bpp={:.4} [{}], mod={:.3}%)",
                    r.payload_raw_bytes,
                    r.payload_cipher_bytes,
                    compression_label(r.compression),
                    r.bpp,
                    tier_label(r.budget_tier),
                    r.modification_rate_percent
                );
                println!("  Fidelity: PSNR={:.2} dB | SSIM={:.6}", r.psnr_db, r.ssim);
                println!(
                    "  Steganalysis: ChiSq_p={:.4} -> {:.4} | RS_rate={:.4} -> {:.4}",
                    r.cover_chi_square.p_value,
                    r.stego_chi_square.p_value,
                    r.cover_rs.estimated_rate,
                    r.stego_rs.estimated_rate
                );
                println!(
                    "  Timing & Integrity: enc={:.1}ms, dec={:.1}ms, compliant={}, blake3_match={}",
                    r.encode_ms, r.decode_ms, r.format_compliant, r.roundtrip_blake3_match
                );
            }
        }
        CarrierTypeId::Jpeg => {
            let r = evaluate_jpeg_roundtrip(
                &cover_bytes,
                &payload_bytes,
                filename,
                pw.as_bytes(),
                &hide_opts,
                &ExtractOptions::default(),
            )
            .map_err(|err| err.to_string())?;

            if args.json {
                let dto = JpegEvalJson {
                    carrier_type: "Baseline JPEG",
                    width: r.width,
                    height: r.height,
                    cover_file_bytes: r.cover_file_bytes,
                    stego_file_bytes: r.stego_file_bytes,
                    size_delta_bytes: r.size_delta_bytes,
                    size_delta_percent: r.size_delta_percent,
                    payload_raw_bytes: r.payload_raw_bytes,
                    payload_cipher_bytes: r.payload_cipher_bytes,
                    compression: compression_label(r.compression),
                    bpnzac: r.bpnzac,
                    budget_tier: tier_label(r.budget_tier),
                    modified_ac_coeffs: r.modified_ac_coeffs,
                    dry_ac_coeffs: r.dry_ac_coeffs,
                    modification_rate_percent: r.modification_rate_percent,
                    app_segments_preserved: r.app_segments_preserved,
                    encode_ms: r.encode_ms,
                    decode_ms: r.decode_ms,
                    peak_rss_bytes: r.peak_rss_bytes,
                    format_compliant: r.format_compliant,
                    roundtrip_blake3_match: r.roundtrip_blake3_match,
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&dto).map_err(|err| err.to_string())?
                );
            } else {
                println!(
                    "Flower Ribbon Baseline JPEG Evaluation (UERD + Wet-Paper STC h=7, {}x{})",
                    r.width, r.height
                );
                println!(
                    "  Size: cover={}B -> stego={}B (delta={:+}B / {:+.2}%)",
                    r.cover_file_bytes,
                    r.stego_file_bytes,
                    r.size_delta_bytes,
                    r.size_delta_percent
                );
                println!(
                    "  Payload: raw={}B -> cipher={}B (codec={}, bpnzAC={:.4} [{}], mod={:.3}% of {} dry ACs)",
                    r.payload_raw_bytes,
                    r.payload_cipher_bytes,
                    compression_label(r.compression),
                    r.bpnzac,
                    tier_label(r.budget_tier),
                    r.modification_rate_percent,
                    r.dry_ac_coeffs
                );
                println!(
                    "  Metadata & Integrity: APP/EXIF_preserved={}, enc={:.1}ms, dec={:.1}ms, compliant={}, blake3_match={}",
                    r.app_segments_preserved,
                    r.encode_ms,
                    r.decode_ms,
                    r.format_compliant,
                    r.roundtrip_blake3_match
                );
            }
        }
    }

    Ok(())
}
