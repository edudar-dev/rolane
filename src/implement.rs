//! Handing an issue to a harness to implement (D18). The harness makes its own worktree
//! and does the work with its own skills; rolane only starts one session at a time.

use std::fs::File;
use std::path::Path;
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::config::{Repo, clone_command};
use crate::issue::Assignment;

/// Starts a saved Claude Code session in the background, in a worktree it creates.
pub fn claude_command(issue: &Assignment, folder: &Path) -> Command {
    let mut command = clone_command("claude", folder);
    command
        .arg("--bg")
        .args(["--worktree", &format!("rolane-issue-{}", issue.number)])
        .args(["--permission-mode", "auto"])
        .args(["--name", &session_name(issue.repo, issue.number)])
        .arg(request(issue));
    command
}

/// Runs Codex apart from the terminal, in a worktree it creates, with its output in `log`.
/// Its sandbox blocks commits and the network; `--approve-for-me` has its own reviewer
/// decide on each command that needs them.
pub fn codex_command(issue: &Assignment, folder: &Path, log: File) -> Result<Command, String> {
    let errors = log
        .try_clone()
        .map_err(|error| format!("cannot share the session log: {error}"))?;
    let mut command = clone_command("codex", folder);
    command
        .args(["exec", "--worktree", "--approve-for-me"])
        .arg(request(issue))
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors);
    detach(&mut command);
    Ok(command)
}

/// Keeps the session running when the terminal it was started from closes.
#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    const NEW_GROUP: i32 = 0;
    command.process_group(NEW_GROUP);
}

/// Keeps the session running when the console it was started from closes.
#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
}

/// An entry of `claude agents --json`; sessions open in a terminal have fewer fields.
#[derive(Deserialize)]
struct ClaudeSession {
    id: Option<String>,
    name: Option<String>,
    state: Option<String>,
}

/// The id of the unfinished Claude Code session that implements the issue, if any, in
/// what `claude agents --json` printed.
pub fn unfinished_claude_session(
    agents: &str,
    repo: &Repo,
    number: u64,
) -> Result<Option<String>, String> {
    let sessions = serde_json::from_str::<Vec<ClaudeSession>>(agents)
        .map_err(|error| format!("cannot read the output of `claude agents --json`: {error}"))?;
    let name = session_name(repo, number);
    // GitHub ignores case in names. Only background sessions have an id.
    Ok(sessions
        .into_iter()
        .filter(|session| session.state.as_deref() != Some("done"))
        .filter(|session| {
            let found = session.name.as_deref();
            found.is_some_and(|found| found.eq_ignore_ascii_case(&name))
        })
        .find_map(|session| session.id))
}

fn session_name(repo: &Repo, number: u64) -> String {
    format!("implement {}/{}#{number}", repo.owner, repo.name)
}

fn request(issue: &Assignment) -> String {
    let url = issue.url();
    let request = format!(
        "Implement {url}. Work in this worktree, on the issue's own branch from the latest \
         default branch, and finish with an open pull request. Do not merge it. If something \
         blocks you, stop and say what you need."
    );
    issue.with_notes(request, "Notes from the maintainer")
}
