//! Secure password acquisition for `ribbon-cli` (no raw `--password` CLI flag).

use std::fs;
use std::path::PathBuf;

use clap::Args;
use zeroize::Zeroizing;

/// CLI arguments for supplying a passphrase without exposing it in process args.
#[derive(Debug, Args)]
pub struct PasswordArgs {
    /// Read passphrase from the named environment variable.
    #[arg(long, value_name = "VAR", conflicts_with = "password_file")]
    pub password_env: Option<String>,

    /// Read passphrase from a file (strips a single trailing newline if present).
    #[arg(long, value_name = "PATH", conflicts_with = "password_env")]
    pub password_file: Option<PathBuf>,
}

impl PasswordArgs {
    /// Resolves the passphrase into a [`Zeroizing<String>`].
    ///
    /// When neither `--password-env` nor `--password-file` is provided, prompts
    /// interactively without terminal echo (`confirm = true` prompts twice).
    pub fn resolve(&self, confirm: bool) -> Result<Zeroizing<String>, String> {
        let pw = if let Some(var) = &self.password_env {
            let val = std::env::var(var)
                .map_err(|_| format!("environment variable '{var}' is not set or invalid UTF-8"))?;
            Zeroizing::new(val)
        } else if let Some(path) = &self.password_file {
            let raw = fs::read_to_string(path)
                .map_err(|err| format!("failed to read password file '{}': {err}", path.display()))?;
            let mut val = Zeroizing::new(raw);
            if val.ends_with('\n') {
                val.pop();
                if val.ends_with('\r') {
                    val.pop();
                }
            }
            val
        } else {
            let first = Zeroizing::new(
                rpassword::prompt_password("Password: ")
                    .map_err(|err| format!("failed to read password from terminal: {err}"))?,
            );
            if confirm {
                let second = Zeroizing::new(
                    rpassword::prompt_password("Confirm password: ")
                        .map_err(|err| format!("failed to read password confirmation: {err}"))?,
                );
                if *first != *second {
                    return Err("passwords do not match".to_owned());
                }
            }
            first
        };

        if pw.is_empty() {
            return Err("password must not be empty".to_owned());
        }
        Ok(pw)
    }
}
