//! Headless CLI binary for Flower Ribbon (`hide`, `extract`, `eval`, `inspect`).

mod commands;
mod exit;
mod password;

use std::process::ExitCode;

use clap::Parser;

use crate::commands::Command;

#[derive(Debug, Parser)]
#[command(
    name = "ribbon-cli",
    version,
    about = "Flower Ribbon steganography CLI and evaluation workbench"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match commands::execute(cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            err.code()
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::Cli;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
