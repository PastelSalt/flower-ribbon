#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Native Windows desktop GUI entry point for Flower Ribbon.

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;
    app.set_status_text(
        format!(
            "Flower Ribbon v{} (format v{})",
            env!("CARGO_PKG_VERSION"),
            ribbon_eval::core_format_version()
        )
        .into(),
    );
    app.run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn phase0_smoke_ui_links_core() {
        assert_eq!(ribbon_core::FORMAT_VERSION, ribbon_eval::core_format_version());
    }
}
