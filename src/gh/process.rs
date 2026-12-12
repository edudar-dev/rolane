//! Build the pinned `gh api` process.

use std::ffi::OsString;
use std::process::Command;

use super::{Access, FORCED_TERMINAL_VARS, GITHUB_HOST, HOST_VAR, Repo, command};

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
