//! `agentapi`, the program the app gives its sidecars to create conversations with.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::sidecar::Conversations;
use crate::config::start_error;

/// How often to look whether the program has ended.
const LOOK: Duration = Duration::from_millis(50);

pub struct Agentapi {
    program: PathBuf,
    /// How long it may take before it is stopped, so that it cannot hold up other jobs.
    limit: Duration,
}

impl Agentapi {
    pub fn new(program: impl Into<PathBuf>, limit: Duration) -> Self {
        Self {
            program: program.into(),
            limit,
        }
    }

    /// The call that creates a conversation.
    pub fn command(&self, title: &str, prompt: &str) -> Command {
        let mut command = Command::new(&self.program);
        command
            .arg("new-conversation")
            .arg(format!("--title={title}"))
            // Whatever the prompt starts with, it is not read as a flag.
            .args(["--", prompt]);
        command
    }
}

#[derive(Deserialize)]
struct Answer {
    response: Response,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    new_conversation: NewConversation,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewConversation {
    conversation_id: String,
}

/// The id in what `agentapi new-conversation` printed.
pub fn conversation_id(printed: &str) -> Result<String, String> {
    let answer = serde_json::from_str::<Answer>(printed).ok();
    answer
        .map(|answer| answer.response.new_conversation.conversation_id)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| {
            format!(
                "`agentapi` named no conversation, though one may already exist; look in the \
                 Antigravity app before asking again. It printed: {}",
                printed.trim()
            )
        })
}

impl Conversations for Agentapi {
    fn create(&mut self, title: &str, prompt: &str) -> Result<String, String> {
        let (status, printed, errors) = run_within(self.command(title, prompt), self.limit)?;
        if !status.success() {
            return Err(format!("`agentapi` failed: {status}: {}", errors.trim()));
        }
        conversation_id(&printed)
    }
}

/// Runs `command`, stopping it after `limit`, and returns how it ended, what it printed and
/// what it reported.
fn run_within(
    mut command: Command,
    limit: Duration,
) -> Result<(ExitStatus, String, String), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| start_error(&command, &error))?;
    // Read as it comes, or a program that prints much would wait for the reader.
    let printed = child.stdout.take().map(read_apart);
    let errors = child.stderr.take().map(read_apart);
    let deadline = Instant::now() + limit;
    let status = loop {
        let ended = child.try_wait();
        if let Some(status) = ended.map_err(|error| format!("cannot wait for it: {error}"))? {
            break status;
        }
        if Instant::now() >= deadline {
            child
                .kill()
                .and_then(|()| child.wait())
                .map_err(|error| format!("cannot stop `agentapi`: {error}"))?;
            return Err(format!(
                "`agentapi` did not answer in {limit:?} and was stopped; a conversation may \
                 already exist"
            ));
        }
        std::thread::sleep(LOOK);
    };
    let text = |reader: Option<JoinHandle<std::io::Result<String>>>| match reader.map(|r| r.join())
    {
        Some(Ok(Ok(text))) => Ok(text),
        Some(Ok(Err(error))) => Err(format!("cannot read what `agentapi` printed: {error}")),
        Some(Err(_)) | None => Err("cannot read what `agentapi` printed".to_owned()),
    };
    Ok((status, text(printed)?, text(errors)?))
}

fn read_apart(mut from: impl Read + Send + 'static) -> JoinHandle<std::io::Result<String>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        from.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })
}
