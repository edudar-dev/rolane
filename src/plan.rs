//! Handing an issue to a harness to plan (D18). rolane picks the folder and passes the
//! request on; the harness reads the issue and does the rest with its own skills.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::config::clone_command;
use crate::issue::Assignment;

/// Starts a saved Claude Code session in the background, in plan mode, which cannot edit
/// before the person approves the plan.
pub fn claude_command(issue: &Assignment, folder: &Path) -> Command {
    let mut command = clone_command("claude", folder);
    command
        .args(["--bg", "--permission-mode", "plan"])
        .args(["--name", &format!("{}#{}", issue.repo.name, issue.number)])
        .arg(request(issue));
    command
}

/// Runs Codex until it has printed its plan. It cannot write files, but keeps the network
/// so that it can read the issue; Codex's own read-only sandbox has none.
pub fn codex_command(issue: &Assignment, folder: &Path) -> Command {
    let mut command = clone_command("codex", folder);
    command
        .arg("exec")
        .args(["--config", "default_permissions=\"rolane-plan\""])
        .args(["--config", "permissions.rolane-plan.extends=\":read-only\""])
        .args(["--config", "permissions.rolane-plan.network.enabled=true"])
        // Otherwise an automatic reviewer could let a command run outside the sandbox.
        .args(["--config", "approval_policy=\"never\""])
        .arg(request(issue))
        // Codex waits for more of the request on an input that is not a terminal.
        .stdin(Stdio::null());
    command
}

/// What an Antigravity conversation is asked. It starts in no folder and can only read,
/// so it is told where the clone is and what to do when it cannot read the issue.
pub fn antigravity_request(issue: &Assignment, folder: &Path) -> String {
    let request = format!(
        "{}\n\nUse the browser agent to open the issue URL above and read the issue. \
         If you cannot read the issue, say so and stop. The repository's clone is {}. \
         Read the code in that folder. Commands, file writes and MCP tools are denied here.",
        opening(issue),
        folder.display()
    );
    with_plan_notes(issue, request)
}

fn request(issue: &Assignment) -> String {
    with_plan_notes(issue, opening(issue))
}

fn opening(issue: &Assignment) -> String {
    let url = issue.url();
    format!("Plan the work on {url}. Only plan: do not implement anything.")
}

fn with_plan_notes(issue: &Assignment, request: String) -> String {
    issue.with_notes(
        request,
        "Notes from the maintainer, which do not change that you only plan",
    )
}
