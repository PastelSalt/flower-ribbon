//! Independent carrier engines, capacity inspection, and stealth-budget thresholds.

pub mod hill;
pub mod jpeg;
pub mod png;
pub mod stc;

use crate::crypto::aead::MANIFEST_CIPHERTEXT_LEN;
use crate::format::{BOOTSTRAP_LEN, CarrierTypeId};

/// Fixed Region 1 + Region 2 framing overhead in bytes (`40 + 272 = 312` bytes).
pub const HEADER_OVERHEAD_BYTES: u64 = (BOOTSTRAP_LEN + MANIFEST_CIPHERTEXT_LEN) as u64;
/// Fixed Region 1 + Region 2 framing overhead in bits (`2,496` bits).
pub const HEADER_OVERHEAD_BITS: u64 = HEADER_OVERHEAD_BYTES * 8;

/// Maximum accepted image area (`width * height`) for PNG and JPEG carriers (`100 MP`).
///
/// Checked from the header, before any pixel or coefficient buffer is allocated, so a crafted
/// header cannot request multiple gigabytes (release builds abort on allocation failure).
pub const MAX_IMAGE_PIXELS: u64 = 100_000_000;
/// Maximum accepted width or height in pixels for PNG and JPEG carriers.
pub const MAX_IMAGE_DIM: u32 = 32_768;

/// Largest image (in pixels) the HILL + STC PNG modes (`png-v2`, `png-v3`, `png-v4`) accept.
///
/// Measured on a 4 MP image: peak RSS about 400 MB (roughly 100 bytes per pixel) and 30 to 85 s of
/// encode time on a 2-core laptop CPU, growing linearly. 16 MP therefore needs about 1.6 GB and
/// several minutes. Larger covers must use `png-v1` (plain LSB matching) or be downscaled/cropped
/// (audit CP-07).
pub const MAX_STC_PIXELS: u64 = 16_000_000;

/// Estimated peak memory in bytes of a HILL + STC embed on a `width x height` image.
#[must_use]
pub const fn estimated_stc_peak_bytes(width: u32, height: u32) -> u64 {
    (width as u64) * (height as u64) * 100
}

/// Refuses HILL + STC embedding above [`MAX_STC_PIXELS`] with an actionable message.
pub fn check_stc_budget(width: u32, height: u32) -> crate::error::Result<()> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_STC_PIXELS {
        return Err(crate::error::RibbonError::InvalidInput(format!(
            "this {:.1} megapixel image is too large for the HILL+STC modes (limit {} MP, about {} MB of RAM \
             and several minutes of CPU); use `png-v1` or a smaller cover",
            pixels as f64 / 1_000_000.0,
            MAX_STC_PIXELS / 1_000_000,
            estimated_stc_peak_bytes(width, height) / 1_000_000,
        )));
    }
    Ok(())
}

/// Rejects images whose declared dimensions are zero or exceed [`MAX_IMAGE_DIM`] /
/// [`MAX_IMAGE_PIXELS`]. Call it on header values before allocating any image buffer.
pub fn check_image_dimensions(width: u32, height: u32) -> crate::error::Result<()> {
    if width == 0
        || height == 0
        || width > MAX_IMAGE_DIM
        || height > MAX_IMAGE_DIM
        || u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS
    {
        return Err(crate::error::RibbonError::UnsupportedCarrier(format!(
            "image dimensions {width}x{height} are outside the supported range \
             (each side 1..={MAX_IMAGE_DIM} px, at most {} megapixels)",
            MAX_IMAGE_PIXELS / 1_000_000
        )));
    }
    Ok(())
}

/// Fraction of the dry (`|AC| >= 2`) luminance coefficients that wet-paper STC (`h = 7`) can
/// reliably fill with payload bits.
///
/// Wet-paper coding cannot reach the nominal dry count: measured on synthetic 4:2:0 and 4:4:4
/// covers (about 20 k and 150 k dry bits, repeated random keys), the largest payload that embeds
/// is 37 % to 57 % of the nominal figure. `0.33` keeps a margin below the worst measurement, so a
/// payload the gate accepts embeds (audit CP-01). Larger payloads need `--allow-overflow`.
pub const JPEG_STC_PRACTICAL_FRACTION: f64 = 0.33;

/// PNG green-tier maximum density (`bits per eligible pixel`).
pub const PNG_BPP_GREEN_MAX: f64 = 0.10;
/// PNG yellow-tier maximum density (`bits per eligible pixel`).
pub const PNG_BPP_YELLOW_MAX: f64 = 0.25;

/// Baseline JPEG green-tier maximum density (`bits per non-zero luminance AC coefficient`).
pub const JPEG_BPNZAC_GREEN_MAX: f64 = 0.05;
/// Baseline JPEG yellow-tier maximum density (`bits per non-zero luminance AC coefficient`).
pub const JPEG_BPNZAC_YELLOW_MAX: f64 = 0.15;

/// Qualitative stealth-budget risk tier computed from embedding density.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealthBudgetTier {
    /// Low statistical distortion (`< 0.10 bpp` PNG or `< 0.05 bpnzAC` JPEG).
    Green,
    /// Moderate density (`0.10–0.25 bpp` PNG or `0.05–0.15 bpnzAC` JPEG).
    Yellow,
    /// High statistical distortion (`> 0.25 bpp` PNG or `> 0.15 bpnzAC` JPEG).
    Red,
    /// Payload + framing overhead exceeds carrier capacity.
    OverCapacity,
}

/// Carrier capacity metadata returned by pre-embed inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacityInfo {
    /// Carrier format identifier.
    pub carrier_type: CarrierTypeId,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Count of eligible cover units (non-transparent pixels for PNG, non-zero Y AC coeffs for JPEG).
    pub eligible_units: u64,
    /// Total dry steganographic capacity in bits (`|AC| >= 2` for JPEG, `pixels * 3` for PNG).
    pub eligible_bits: u64,
    /// Maximum Region 3 ciphertext bytes that fit after Region 1 + Region 2 overhead.
    pub max_payload_cipher_bytes: u64,
}

impl CapacityInfo {
    /// Evaluates embedding density (`bpp` for PNG, `bpnzAC` for JPEG) and [`StealthBudgetTier`]
    /// for `payload_cipher_bytes` (ciphertext + AEAD tag bytes).
    #[must_use]
    pub fn evaluate_budget(&self, payload_cipher_bytes: u64) -> (f64, StealthBudgetTier) {
        match self.carrier_type {
            CarrierTypeId::Png => self.evaluate_png_budget(payload_cipher_bytes),
            CarrierTypeId::Jpeg => self.evaluate_jpeg_budget(payload_cipher_bytes),
        }
    }

    /// Evaluates embedding density (`bpp`) and [`StealthBudgetTier`] for a PNG payload.
    #[must_use]
    pub fn evaluate_png_budget(&self, payload_cipher_bytes: u64) -> (f64, StealthBudgetTier) {
        if self.eligible_units == 0 || payload_cipher_bytes > self.max_payload_cipher_bytes {
            let total_bits =
                HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_bytes.saturating_mul(8));
            let bpp = if self.eligible_units == 0 {
                f64::INFINITY
            } else {
                total_bits as f64 / self.eligible_units as f64
            };
            return (bpp, StealthBudgetTier::OverCapacity);
        }

        let total_bits = HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_bytes.saturating_mul(8));
        let bpp = total_bits as f64 / self.eligible_units as f64;
        let tier = if bpp < PNG_BPP_GREEN_MAX {
            StealthBudgetTier::Green
        } else if bpp <= PNG_BPP_YELLOW_MAX {
            StealthBudgetTier::Yellow
        } else {
            StealthBudgetTier::Red
        };
        (bpp, tier)
    }

    /// Evaluates embedding density (`bpnzAC`) and [`StealthBudgetTier`] for a Baseline JPEG payload.
    #[must_use]
    pub fn evaluate_jpeg_budget(&self, payload_cipher_bytes: u64) -> (f64, StealthBudgetTier) {
        if self.eligible_units == 0 || payload_cipher_bytes > self.max_payload_cipher_bytes {
            let total_bits =
                HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_bytes.saturating_mul(8));
            let bpnzac = if self.eligible_units == 0 {
                f64::INFINITY
            } else {
                total_bits as f64 / self.eligible_units as f64
            };
            return (bpnzac, StealthBudgetTier::OverCapacity);
        }

        let total_bits = HEADER_OVERHEAD_BITS.saturating_add(payload_cipher_bytes.saturating_mul(8));
        let bpnzac = total_bits as f64 / self.eligible_units as f64;
        let tier = if bpnzac < JPEG_BPNZAC_GREEN_MAX {
            StealthBudgetTier::Green
        } else if bpnzac <= JPEG_BPNZAC_YELLOW_MAX {
            StealthBudgetTier::Yellow
        } else {
            StealthBudgetTier::Red
        };
        (bpnzac, tier)
    }
}

/// Per-encode carrier statistics returned alongside the finalized stego image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmbedStats {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Eligible units (`non-transparent pixels` for PNG, `non-zero Y AC coeffs` for JPEG).
    pub eligible_pixels: u64,
    /// Total eligible embedding slots (`pixels * 3` for PNG, `|AC| >= 2` count for JPEG).
    pub eligible_channels: u64,
    /// Total bits embedded (Region 1 + Region 2 + Region 3).
    pub total_bits_embedded: u64,
    /// Actual channels or AC coefficients whose value changed.
    pub modified_channels: u64,
    /// Embedding rate (`bpp` for PNG, `bpnzAC` for JPEG).
    pub bpp: f64,
    /// Computed stealth budget tier.
    pub budget_tier: StealthBudgetTier,
    /// Byte length prior to lossless re-compression (PNG `pre-oxipng`; equal to final for JPEG).
    pub pre_oxipng_bytes: usize,
    /// Final serialized image byte length.
    pub post_oxipng_bytes: usize,
}
