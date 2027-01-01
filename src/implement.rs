//! Handing an issue to a harness to implement (D18). The harness makes its own worktree
//! and does the work with its own skills; rolane only starts one session at a time.

use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::cli::Harness;
use crate::config::{Repo, clone_command, start_error};
use crate::issue::Assignment;
use crate::session_log;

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
    let mut command = clone_command("codex", folder);
    command
        .args(["exec", "--worktree", "--approve-for-me"])
        .arg(request(issue))
        .stdin(Stdio::null());
    session_log::write_into(&mut command, log)?;
    Ok(command)
}

/// A harness that implements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Implementer {
    Claude,
    Codex,
}

impl TryFrom<Harness> for Implementer {
    /// Why the harness cannot implement.
    type Error = &'static str;

    fn try_from(harness: Harness) -> Result<Self, Self::Error> {
        match harness {
            Harness::Claude => Ok(Self::Claude),
            Harness::Codex => Ok(Self::Codex),
            // Its sandbox does not let a session commit or push without opening the clone.
            Harness::Agy => {
                Err("`implement` does not work with agy yet; use `with claude` or `with codex`")
            }
        }
    }
}

/// Why no implementing session may start.
#[derive(Debug)]
pub enum Refusal {
    /// One already works on the issue.
    Busy(String),
    Failed(String),
}

/// Takes the issue for one implementing session and returns its log, which is to be
/// held until the session has started, so that two cannot both pass.
pub fn claim_issue(
    home: &Path,
    repo: &Repo,
    number: u64,
    claude_agents: impl FnOnce() -> Result<Option<String>, String>,
) -> Result<File, Refusal> {
    let issue = format!("{}/{}#{number}", repo.owner, repo.name);
    let path = session_log::log_path(home, repo, number);
    let log = session_log::claim(&path)
        .map_err(Refusal::Failed)?
        .ok_or_else(|| {
            Refusal::Busy(format!(
                "a session already works on {issue}; its output is in {}",
                path.display()
            ))
        })?;
    let Some(agents) = claude_agents().map_err(Refusal::Failed)? else {
        return Ok(log);
    };
    match unfinished_claude_session(&agents, repo, number).map_err(Refusal::Failed)? {
        Some(id) => Err(Refusal::Busy(format!(
            "a Claude Code session already works on {issue} or waits for you; open it with \
             `claude attach {id}`"
        ))),
        None => Ok(log),
    }
}

/// What `claude agents --json` prints, or `None` when Claude Code is not installed.
pub fn claude_agents() -> Result<Option<String>, String> {
    let mut command = Command::new("claude");
    let output = match command.args(["agents", "--json"]).output() {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        output => output.map_err(|error| start_error(&command, &error))?,
    };
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`claude agents --json` failed: {}", reason.trim()));
    }
    Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()))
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
