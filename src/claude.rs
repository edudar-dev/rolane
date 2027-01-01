//! Checking that Claude Code is ready before starting a session (D18).

use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::config::start_error;

/// What rolane reports when `claude auth status --json` says the CLI is not logged in.
pub const NOT_LOGGED_IN: &str =
    "Claude Code is not logged in; run `claude auth login` and try again";

#[derive(Deserialize)]
struct AuthStatus {
    #[serde(rename = "loggedIn")]
    logged_in: bool,
}

/// Checks that Claude Code is logged in before starting a session.
pub fn check_login() -> Result<(), String> {
    let mut command = Command::new("claude");
    let output = command
        .args(["auth", "status", "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| start_error(&command, &error))?;
    check_login_status(output.status.success(), &output.stdout, &output.stderr)
}

/// Checks the result of `claude auth status --json`.
pub fn check_login_status(succeeded: bool, stdout: &[u8], stderr: &[u8]) -> Result<(), String> {
    // An expired or missing login exits non-zero with `{"loggedIn": false}`.
    // Raw stdout is never echoed because older or text output can include account details.
    match serde_json::from_slice::<AuthStatus>(stdout) {
        Ok(status) if !status.logged_in => Err(NOT_LOGGED_IN.to_owned()),
        Ok(_) if succeeded => Ok(()),
        Ok(_) => Err(failure(stderr)),
        Err(_) if !succeeded => Err(failure(stderr)),
        Err(error) => Err(format!(
            "cannot read the output of `claude auth status --json`: {error}"
        )),
    }
}

fn failure(stderr: &[u8]) -> String {
    let reason = String::from_utf8_lossy(stderr);
    let reason = reason.trim();
    if reason.is_empty() {
        "`claude auth status --json` failed".to_owned()
    } else {
        format!("`claude auth status --json` failed: {reason}")
    }
}
