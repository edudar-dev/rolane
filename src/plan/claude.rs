//! A planning session in Claude Code, which its desktop app can open once the turn ends.

use std::process::Command;

use serde::Deserialize;
use serde_json::Value;

use super::turn::{Finished, run};
use super::{PlanningSession, TURN_LIMIT, session_link};

const PROGRAM: &str = "claude";
/// The only tools the session gets. Without a shell, an editor or MCP servers it cannot
/// change files, whatever the issue asks; plan mode alone leaves it a shell.
const READING_TOOLS: &str = "Read,Grep,Glob";
/// What `claude --desktop --resume <id>` opens. That command needs a terminal, and this
/// link does not.
const LINK_PREFIX: &str = "claude://resume?session=";

/// Runs the planning turn and returns the link to the saved session.
pub fn plan(session: &PlanningSession) -> Result<String, String> {
    run(command(session), &session.prompt, TURN_LIMIT).and_then(|finished| saved_session(&finished))
}

/// The command for one turn, which takes the prompt on standard input because an issue can
/// be longer than an argument may be.
pub fn command(session: &PlanningSession) -> Command {
    let mut command = Command::new(PROGRAM);
    command
        .current_dir(&session.folder)
        .args(["--print", "--output-format", "json"])
        .args(["--permission-mode", "plan"])
        .args(["--tools", READING_TOOLS, "--strict-mcp-config"])
        .args(["--name", &session.name]);
    command
}

#[derive(Deserialize)]
struct TurnResult {
    is_error: bool,
    result: Option<String>,
    session_id: String,
}

/// The link to the session that a finished turn saved, or why there is no plan.
pub fn saved_session(finished: &Finished) -> Result<String, String> {
    match turn_result(&finished.stdout) {
        Ok(turn) if finished.succeeded && !turn.is_error => {
            session_link(LINK_PREFIX, &turn.session_id)
        }
        Ok(turn) => Err(failure(turn.result.as_deref().unwrap_or("no reason given"))),
        Err(_) if !finished.succeeded => Err(failure(&finished.stderr)),
        Err(error) => Err(format!("unexpected answer from `{PROGRAM}`: {error}")),
    }
}

fn failure(reason: &str) -> String {
    format!("`{PROGRAM}` did not finish the plan: {}", reason.trim())
}

/// With Claude's `verbose` setting the result is the last message of an array.
fn turn_result(stdout: &str) -> Result<TurnResult, serde_json::Error> {
    let last = match serde_json::from_str(stdout)? {
        Value::Array(messages) => messages.into_iter().next_back().unwrap_or_default(),
        single => single,
    };
    serde_json::from_value(last)
}
