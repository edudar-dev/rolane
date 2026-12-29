//! Planning sessions: one harness turn that reads an issue and the code, proposes a plan
//! and is saved for the person to open (D18).

pub mod claude;
pub mod codex;
pub mod prompt;
pub mod turn;

use std::path::PathBuf;
use std::time::Duration;

/// Long enough for a plan over a large repository; a turn still running then is stuck.
pub const TURN_LIMIT: Duration = Duration::from_secs(30 * 60);

/// What a harness needs to start a planning session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanningSession {
    /// Shown in the harness's session list.
    pub name: String,
    /// The clone the session reads.
    pub folder: PathBuf,
    pub prompt: String,
}

/// The address that opens a saved session in the harness's desktop app. The ID comes from
/// the harness's output and is handed to the platform's opener, so only the characters
/// of an ID pass.
pub fn session_link(prefix: &str, id: &str) -> Result<String, String> {
    let is_id = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if id.is_empty() || !id.chars().all(is_id) {
        return Err(format!("the harness gave an unusable session ID: {id:?}"));
    }
    Ok(format!("{prefix}{id}"))
}
