//! Secure password acquisition for `ribbon-cli` (no raw `--password` CLI flag).
//!
//! Every command reads passphrases through [`read_passphrase`], so one rule applies everywhere:
//! the value is the whole env var or file content minus **one** trailing newline (`\n` or `\r\n`),
//! with no other trimming. `hide`, `hide-dual`, `extract` and `ls` therefore always agree.

use std::fs;
use std::path::{Path, PathBuf};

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
        read_passphrase(
            "",
            self.password_env.as_deref(),
            self.password_file.as_deref(),
            confirm,
        )
    }
}

/// Strips exactly one trailing line ending (`\n` or `\r\n`) and nothing else.
fn strip_one_newline(mut val: Zeroizing<String>) -> Zeroizing<String> {
    if val.ends_with('\n') {
        val.pop();
        if val.ends_with('\r') {
            val.pop();
        }
    }
    val
}

/// Reads one passphrase from an env var, a file or an interactive prompt.
///
/// `label` names the passphrase in messages (`""` for the single-passphrase commands).
pub fn read_passphrase(
    label: &str,
    env_var: Option<&str>,
    file: Option<&Path>,
    confirm: bool,
) -> Result<Zeroizing<String>, String> {
    let what = if label.is_empty() {
        "passphrase".to_owned()
    } else {
        format!("{label} passphrase")
    };
    let pw = if let Some(var) = env_var {
        let val = std::env::var(var)
            .map_err(|_| format!("environment variable '{var}' for the {what} is not set or invalid UTF-8"))?;
        strip_one_newline(Zeroizing::new(val))
    } else if let Some(path) = file {
        let raw = fs::read_to_string(path)
            .map_err(|err| format!("failed to read {what} file '{}': {err}", path.display()))?;
        strip_one_newline(Zeroizing::new(raw))
    } else {
        let first = Zeroizing::new(
            rpassword::prompt_password(format!("Enter {what}: "))
                .map_err(|err| format!("failed to read {what} from terminal: {err}"))?,
        );
        if confirm && !first.is_empty() {
            let second = Zeroizing::new(
                rpassword::prompt_password(format!("Confirm {what}: "))
                    .map_err(|err| format!("failed to read {what} confirmation: {err}"))?,
            );
            if *first != *second {
                return Err(format!("{what}s do not match"));
            }
        }
        first
    };

    if pw.is_empty() {
        return Err(format!("the {what} must not be empty"));
    }
    Ok(pw)
}

#[cfg(test)]
mod tests {
    use super::{read_passphrase, strip_one_newline};
    use zeroize::Zeroizing;

    fn s(v: &str) -> String {
        strip_one_newline(Zeroizing::new(v.to_owned())).to_string()
    }

    #[test]
    fn strips_exactly_one_trailing_newline() {
        assert_eq!(s("pw"), "pw");
        assert_eq!(s("pw\n"), "pw");
        assert_eq!(s("pw\r\n"), "pw");
        assert_eq!(s("pw\n\n"), "pw\n");
        assert_eq!(s("  pw  \n"), "  pw  ");
    }

    #[test]
    fn env_and_file_follow_the_same_rule() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pw.txt");
        std::fs::write(&path, "same-pass\n\n").unwrap();
        // SAFETY-free: unique variable name, only this test touches it.
        unsafe { std::env::set_var("RIBBON_TEST_PW_RULE", "same-pass\n\n") };
        let from_env = read_passphrase("x", Some("RIBBON_TEST_PW_RULE"), None, false).unwrap();
        let from_file = read_passphrase("x", None, Some(&path), false).unwrap();
        assert_eq!(*from_env, *from_file);
        assert_eq!(&**from_file, "same-pass\n");
    }
}
