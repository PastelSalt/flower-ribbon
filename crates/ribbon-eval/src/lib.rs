//! Quantitative evaluation and statistical steganalysis workbench for Flower Ribbon.

/// Returns the manifest format version exported by `ribbon-core`.
#[must_use]
pub const fn core_format_version() -> u16 {
    ribbon_core::FORMAT_VERSION
}

/// Compile-time smoke check confirming `ribbon-eval` dependencies link cleanly.
#[doc(hidden)]
pub fn phase0_verify_eval_deps() -> usize {
    core::mem::size_of::<blake3::Hasher>()
        + core::mem::size_of::<png::Info<'static>>()
        + core::mem::size_of::<image::RgbImage>()
}

#[cfg(test)]
mod tests {
    use super::{core_format_version, phase0_verify_eval_deps};

    #[test]
    fn phase0_smoke_eval_links_core() {
        assert_eq!(core_format_version(), 1);
        assert!(phase0_verify_eval_deps() > 0);
    }
}
