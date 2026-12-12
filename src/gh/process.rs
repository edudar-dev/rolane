//! Build the pinned `gh api` process.

use std::ffi::OsString;
use std::process::Command;

use super::{
    Access, FAILURE_STATUS, FORCED_TERMINAL_VARS, GITHUB_HOST, HOST_VAR, MAX_STDERR_CHARS, Repo,
    command,
};

/// The `gh api` command: normal authentication, but the host pinned so an inherited
/// `GH_HOST` cannot send the call to another server, and no forced terminal output.
pub(crate) fn api_command(repo: &Repo, args: &[&str]) -> Command {
    let mut all = vec![OsString::from("api")];
    all.extend(args.iter().map(OsString::from));
    let mut command = command(&Access::NotInstalled, repo, &all);
    command.env(HOST_VAR, GITHUB_HOST);
    for variable in FORCED_TERMINAL_VARS {
        command.env_remove(variable);
    }
    command
}
/// The start of what `gh` said, on one line, so an error stays short.
pub(crate) fn summary(stderr: &str) -> String {
    let line = stderr.trim().replace('\n', " ");
    match line.char_indices().nth(MAX_STDERR_CHARS) {
        Some((end, _)) => format!("{}...", &line[..end]),
        None => line,
    }
}

pub(crate) fn exit_status(code: Option<i32>) -> u8 {
    code.and_then(|code| u8::try_from(code).ok())
        .unwrap_or(FAILURE_STATUS)
}
