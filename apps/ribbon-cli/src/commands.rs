//! Subcommand definitions and handlers for `ribbon-cli`.

use std::fs;
use std::path::PathBuf;

use clap::{Args, Subcommand};
use ribbon_core::carrier::StealthBudgetTier;
use ribbon_core::carrier::png::inspect_png_capacity;
use ribbon_core::codec::{CompressionId, DEFAULT_ZSTD_LEVEL, MAX_ZSTD_LEVEL, compress_adaptive};
use ribbon_core::crypto::aead::AEAD_TAG_LEN;
use ribbon_core::pipeline::{
    ExtractOptions, HideOptions, extract_png_to_dir, hide_png_to_file,
};
use ribbon_eval::report::evaluate_png_roundtrip;
use serde::Serialize;
use zeroize::Zeroizing;

use crate::password::PasswordArgs;

/// Available `ribbon-cli` subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Inspect PNG carrier eligibility, max capacity, and stealth budget density.
    Inspect(InspectArgs),
    /// Compress, encrypt, and embed a payload file into an 8-bit RGB/RGBA PNG.
    Hide(HideArgs),
    /// Authenticate, decrypt, decompress, and safely extract a hidden payload.
    Extract(ExtractArgs),
    /// Run a full round-trip evaluation (PSNR, SSIM, Chi-Square/RS, size delta).
    Eval(EvalArgs),
}

#[derive(Debug, Args)]
pub struct InspectArgs {
    /// Cover PNG image path.
    #[arg(long, value_name = "PNG")]
    pub cover: PathBuf,

    /// Optional payload file to preview exact compressed stealth budget.
    #[arg(long, value_name = "FILE", conflicts_with = "payload_bytes")]
    pub payload: Option<PathBuf>,

    /// Optional hypothetical payload byte length to preview stealth budget.
    #[arg(long, value_name = "BYTES", conflicts_with = "payload")]
    pub payload_bytes: Option<u64>,

    /// Emit JSON instead of human-readable text.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct HideArgs {
    /// Cover 8-bit RGB/RGBA non-interlaced PNG image.
    #[arg(long, value_name = "PNG")]
    pub cover: PathBuf,

    /// Secret payload file to embed.
    #[arg(long, value_name = "FILE")]
    pub payload: PathBuf,

    /// Destination stego PNG path (written atomically).
    #[arg(long, value_name = "PNG")]
    pub out: PathBuf,

    /// Zstandard compression level (`0..=19`).
    #[arg(long, default_value_t = DEFAULT_ZSTD_LEVEL, value_parser = clap::value_parser!(i32).range(0..=i64::from(MAX_ZSTD_LEVEL)))]
    pub compression_level: i32,

    /// Lossless `oxipng` optimization preset (`0..=6`).
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=6))]
    pub oxipng_preset: u8,

    #[command(flatten)]
    pub password: PasswordArgs,
}

#[derive(Debug, Args)]
pub struct ExtractArgs {
    /// Stego PNG image path.
    #[arg(long, value_name = "PNG")]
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
    /// Cover 8-bit RGB/RGBA non-interlaced PNG image.
    #[arg(long, value_name = "PNG")]
    pub cover: PathBuf,

    /// Payload file to benchmark in a full encode/decode round-trip.
    #[arg(long, value_name = "FILE")]
    pub payload: PathBuf,

    /// Zstandard compression level (`0..=19`).
    #[arg(long, default_value_t = DEFAULT_ZSTD_LEVEL, value_parser = clap::value_parser!(i32).range(0..=i64::from(MAX_ZSTD_LEVEL)))]
    pub compression_level: i32,

    /// Lossless `oxipng` optimization preset (`0..=6`).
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
    width: u32,
    height: u32,
    eligible_pixels: u64,
    eligible_bits: u64,
    max_payload_cipher_bytes: u64,
    preview_cipher_bytes: Option<u64>,
    preview_bpp: Option<f64>,
    preview_budget_tier: Option<&'static str>,
}

#[derive(Debug, Serialize)]
struct EvalJson {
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

fn run_inspect(args: InspectArgs) -> Result<(), String> {
    let cover_bytes = fs::read(&args.cover)
        .map_err(|err| format!("failed to read cover '{}': {err}", args.cover.display()))?;
    let cap = inspect_png_capacity(&cover_bytes).map_err(|err| err.to_string())?;

    let preview_cipher_bytes = if let Some(payload_path) = &args.payload {
        let payload = Zeroizing::new(
            fs::read(payload_path)
                .map_err(|err| format!("failed to read payload '{}': {err}", payload_path.display()))?,
        );
        let (_, compressed) =
            compress_adaptive(&payload, DEFAULT_ZSTD_LEVEL).map_err(|err| err.to_string())?;
        Some((compressed.len() + AEAD_TAG_LEN) as u64)
    } else {
        args.payload_bytes
            .map(|n| n.saturating_add(AEAD_TAG_LEN as u64))
    };

    let (preview_bpp, preview_tier) = match preview_cipher_bytes {
        Some(cipher_len) => {
            let (bpp, tier) = cap.evaluate_png_budget(cipher_len);
            (Some(bpp), Some(tier))
        }
        None => (None, None),
    };

    if args.json {
        let dto = InspectJson {
            width: cap.width,
            height: cap.height,
            eligible_pixels: cap.eligible_units,
            eligible_bits: cap.eligible_bits,
            max_payload_cipher_bytes: cap.max_payload_cipher_bytes,
            preview_cipher_bytes,
            preview_bpp,
            preview_budget_tier: preview_tier.map(tier_label),
        };
        let json = serde_json::to_string_pretty(&dto).map_err(|err| err.to_string())?;
        println!("{json}");
    } else {
        println!("Cover: {} ({}x{})", args.cover.display(), cap.width, cap.height);
        println!("Eligible pixels: {} ({} bits)", cap.eligible_units, cap.eligible_bits);
        println!("Max payload capacity (incl. AEAD tag): {} bytes", cap.max_payload_cipher_bytes);
        if let (Some(c_len), Some(bpp), Some(tier)) =
            (preview_cipher_bytes, preview_bpp, preview_tier)
        {
            println!(
                "Payload preview: {c_len} cipher bytes | {bpp:.4} bpp | Stealth Tier: {}",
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
    let out = hide_png_to_file(
        &args.cover,
        &args.payload,
        &args.out,
        pw.as_bytes(),
        &opts,
    )
    .map_err(|err| err.to_string())?;

    if matches!(
        out.stats.budget_tier,
        StealthBudgetTier::Yellow | StealthBudgetTier::Red
    ) {
        eprintln!(
            "Warning: embedding density is {:.4} bpp ({} tier).",
            out.stats.bpp,
            tier_label(out.stats.budget_tier)
        );
    }

    println!(
        "Embedded into {} ({}x{}, codec={}, cipher={}B, bpp={:.4} [{}], modified={}/{} channels, size={}B -> {}B post-oxipng)",
        args.out.display(),
        out.stats.width,
        out.stats.height,
        compression_label(out.compression),
        out.payload_cipher_len,
        out.stats.bpp,
        tier_label(out.stats.budget_tier),
        out.stats.modified_channels,
        out.stats.eligible_channels,
        out.stats.pre_oxipng_bytes,
        out.stats.post_oxipng_bytes,
    );
    Ok(())
}

fn run_extract(args: ExtractArgs) -> Result<(), String> {
    let pw = args.password.resolve(false)?;
    let mut opts = ExtractOptions::default();
    opts.max_decompressed_bytes = args.max_decompressed_mb.saturating_mul(1024 * 1024);
    let (dest_path, extracted) =
        extract_png_to_dir(&args.stego, &args.out_dir, pw.as_bytes(), &opts)
            .map_err(|err| err.to_string())?;

    println!(
        "Extracted {} ({} bytes, codec={})",
        dest_path.display(),
        extracted.data.len(),
        compression_label(extracted.compression),
    );
    Ok(())
}

fn run_eval(args: EvalArgs) -> Result<(), String> {
    let pw = args.password.resolve(false)?;
    let cover_bytes = fs::read(&args.cover)
        .map_err(|err| format!("failed to read cover '{}': {err}", args.cover.display()))?;
    let payload_bytes = Zeroizing::new(
        fs::read(&args.payload)
            .map_err(|err| format!("failed to read payload '{}': {err}", args.payload.display()))?,
    );
    let filename = args
        .payload
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "payload filename must be valid UTF-8".to_owned())?;

    let mut hide_opts = HideOptions::default();
    hide_opts.compression_level = args.compression_level;
    hide_opts.oxipng_preset = args.oxipng_preset;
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
        let json = serde_json::to_string_pretty(&dto).map_err(|err| err.to_string())?;
        println!("{json}");
    } else {
        println!("Flower Ribbon Evaluation ({}x{})", r.width, r.height);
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

    Ok(())
}
