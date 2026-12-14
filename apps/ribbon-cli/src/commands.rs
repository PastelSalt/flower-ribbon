//! Subcommand definitions and handlers for `ribbon-cli` (PNG v1/v2 & Baseline JPEG).

use std::fs;
use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};
use ribbon_core::carrier::StealthBudgetTier;
use ribbon_core::codec::{CompressionId, DEFAULT_ZSTD_LEVEL, MAX_ZSTD_LEVEL, compress_adaptive};
use ribbon_core::crypto::aead::{AEAD_TAG_LEN, CASCADE_TAG_OVERHEAD};
use ribbon_core::format::{CarrierTypeId, EmbeddingMode};
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, detect_carrier_type, extract_auto_to_dir, hide_auto_to_file,
    inspect_carrier_capacity,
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
}

impl From<CliPngMode> for EmbeddingMode {
    fn from(m: CliPngMode) -> Self {
        match m {
            CliPngMode::PngV1 => Self::PngV1Lsb,
            CliPngMode::PngV2 => Self::PngV2HillStc7,
            CliPngMode::PngV3 => Self::PngV3HillStc10,
        }
    }
}

/// Available `ribbon-cli` subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Inspect PNG or Baseline JPEG carrier eligibility, capacity, and stealth budget density.
    Inspect(InspectArgs),
    /// Compress, encrypt, and embed a payload file into a PNG (v1/v2) or Baseline JPEG.
    Hide(HideArgs),
    /// Authenticate, decrypt, decompress, and safely extract a hidden payload.
    Extract(ExtractArgs),
    /// Run a full round-trip evaluation (PSNR/SSIM/Chi-Square/RS for PNG; bpnzAC/EXIF for JPEG).
    Eval(EvalArgs),
}

#[derive(Debug, Args)]
pub struct InspectArgs {
    /// Cover PNG or Baseline JPEG image path.
    #[arg(long, value_name = "IMAGE")]
    pub cover: PathBuf,

    /// Optional payload file to preview exact compressed stealth budget.
    #[arg(long, value_name = "FILE", conflicts_with = "payload_bytes")]
    pub payload: Option<PathBuf>,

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

    /// Secret payload file to embed.
    #[arg(long, value_name = "FILE")]
    pub payload: PathBuf,

    /// Destination stego image path (written atomically).
    #[arg(long, value_name = "IMAGE")]
    pub out: PathBuf,

    /// PNG embedding mode (`png-v1` ±1 LSB, `png-v2` HILL+STC h=7, `png-v3` HILL+STC h=10).
    #[arg(long, value_enum, default_value_t = CliPngMode::PngV1)]
    pub mode: CliPngMode,

    /// Opt-in Phase 6 randomized cascade (`XChaCha20 <-> AEGIS-256`, requires feature build).
    #[arg(long)]
    pub experimental_cascade: bool,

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
pub struct ExtractArgs {
    /// Stego PNG or Baseline JPEG image path.
    #[arg(long, value_name = "IMAGE")]
    pub stego: PathBuf,

    /// Output directory where the sanitized filename will be written.
    #[arg(long, value_name = "DIR")]
    pub out_dir: PathBuf,

    /// Maximum allowed decompressed payload size in MiB (`256` default).
    #[arg(long, default_value_t = 256)]
    pub max_decompressed_mb: u64,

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

    /// PNG embedding mode (`png-v1`, `png-v2`, or `png-v3`; ignored for JPEG).
    #[arg(long, value_enum, default_value_t = CliPngMode::PngV1)]
    pub mode: CliPngMode,

    /// Opt-in Phase 6 randomized cascade (`XChaCha20 <-> AEGIS-256`, requires feature build).
    #[arg(long)]
    pub experimental_cascade: bool,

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

/// Executes a parsed CLI command, returning a descriptive error message on failure.
pub fn execute(cmd: Command) -> Result<(), String> {
    match cmd {
        Command::Inspect(args) => run_inspect(args),
        Command::Hide(args) => run_hide(args),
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
    let preview_cipher_bytes = if let Some(payload_path) = &args.payload {
        let payload = Zeroizing::new(fs::read(payload_path).map_err(|err| {
            format!("failed to read payload '{}': {err}", payload_path.display())
        })?);
        let (_, compressed) =
            compress_adaptive(&payload, DEFAULT_ZSTD_LEVEL).map_err(|err| err.to_string())?;
        Some((compressed.len() + tag_overhead) as u64)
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

fn run_hide(args: HideArgs) -> Result<(), String> {
    let pw = args.password.resolve(true)?;
    let mut opts = HideOptions::default();
    opts.compression_level = args.compression_level;
    opts.oxipng_preset = args.oxipng_preset;
    opts.embedding_mode = args.mode.into();
    opts.experimental_cascade = args.experimental_cascade;

    let out = hide_auto_to_file(&args.cover, &args.payload, &args.out, pw.as_bytes(), &opts)
        .map_err(|err| err.to_string())?;

    let rate_unit = match out.carrier_type {
        CarrierTypeId::Png => "bpp",
        CarrierTypeId::Jpeg => "bpnzAC",
    };

    if matches!(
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
        "Embedded into {} ({}, {:?}, suite={:?}, {}x{}, codec={}, cipher={}B, density={:.4} {rate_unit} [{}], modified={}/{} slots, size={}B)",
        args.out.display(),
        carrier_label(out.carrier_type),
        out.embedding_mode,
        out.cipher_suite,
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

fn run_extract(args: ExtractArgs) -> Result<(), String> {
    let pw = args.password.resolve(false)?;
    let mut opts = ExtractOptions::default();
    opts.max_decompressed_bytes = args.max_decompressed_mb.saturating_mul(1024 * 1024);

    let (dest_path, extracted) =
        extract_auto_to_dir(&args.stego, &args.out_dir, pw.as_bytes(), &opts)
            .map_err(|err| err.to_string())?;

    println!(
        "Extracted {} ({} bytes, codec={}, mode={:?}, suite={:?})",
        dest_path.display(),
        extracted.data.len(),
        compression_label(extracted.compression),
        extracted.embedding_mode,
        extracted.cipher_suite,
    );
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
