//! Headless CLI stub for Flower Ribbon.

fn main() {
    println!(
        "flower-ribbon cli v{} (format v{})",
        env!("CARGO_PKG_VERSION"),
        ribbon_eval::core_format_version()
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn phase0_smoke_cli_links_workspace() {
        assert_eq!(ribbon_core::FORMAT_VERSION, ribbon_eval::core_format_version());
    }
}
