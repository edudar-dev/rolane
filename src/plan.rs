//! Handing an issue to a harness to plan (D18). rolane picks the folder and passes the
//! request on; the harness reads the issue and does the rest with its own skills.

use std::path::Path;
use std::process::Command;

use crate::config::Repo;

/// Starts a saved Claude Code session in the background, in plan mode, which cannot edit
/// before the person approves the plan.
pub fn claude_command(repo: &Repo, number: u64, folder: &Path) -> Command {
    let Repo { owner, name } = repo;
    let request = format!(
        "Plan the work on https://github.com/{owner}/{name}/issues/{number}. \
         Only plan: do not implement anything."
    );
    let mut command = Command::new("claude");
    command
        .current_dir(folder)
        .args(["--bg", "--permission-mode", "plan"])
        .args(["--name", &format!("{name}#{number}")])
        .arg(request);
    command
}
