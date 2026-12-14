//! Quantitative evaluation and statistical steganalysis workbench for Flower Ribbon.

pub mod psnr;
pub mod report;
pub mod ssim;
pub mod steganalysis;

/// Returns the manifest format version exported by `ribbon-core`.
#[must_use]
pub const fn core_format_version() -> u16 {
    ribbon_core::FORMAT_VERSION
}

#[cfg(test)]
mod tests {
    use super::core_format_version;

    #[test]
    fn eval_links_core_version() {
        assert_eq!(core_format_version(), 1);
    }
}
