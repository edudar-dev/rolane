//! A planning session in Codex, through the protocol of `codex app-server`: one JSON
//! message per line in each direction.

use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use super::turn::start;
use super::{PlanningSession, TURN_LIMIT, session_link};

const PROGRAM: &str = "codex";
/// Opening the link is also what lists the thread in the app's sidebar.
const LINK_PREFIX: &str = "codex://threads/";
/// Features that bring tools of their own: account connectors and plugins.
const TOOL_FEATURES: [&str; 2] = ["apps", "plugins"];
/// The JSON-RPC code for a method that is not available.
const METHOD_NOT_FOUND: i32 = -32601;

/// Runs the planning turn and returns the link to the saved thread.
pub fn plan(session: &PlanningSession) -> Result<String, String> {
    let mut command = Command::new(PROGRAM);
    command
        .arg("app-server")
        .args(
            TOOL_FEATURES
                .iter()
                .flat_map(|feature| ["--disable", feature]),
        )
        .current_dir(&session.folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut server = start(&mut command)?;
    let link = match (server.stdin.take(), server.stdout.take()) {
        (Some(mut stdin), Some(stdout)) => converse(
            session,
            |message| write_line(&mut stdin, &message),
            lines_within(TURN_LIMIT, stdout),
        ),
        _ => Err(format!("cannot talk to `{PROGRAM}`")),
    };
    // The server runs until it is stopped. It may have ended by itself, which is fine: the
    // thread is saved as the turn goes.
    let _ = server.kill();
    let _ = server.wait();
    link
}

fn write_line(stdin: &mut ChildStdin, message: &Value) -> Result<(), String> {
    writeln!(stdin, "{message}").map_err(|error| format!("cannot write to `{PROGRAM}`: {error}"))
}

/// The server's lines until it ends, or an error once `limit` has passed.
fn lines_within(
    limit: Duration,
    stdout: ChildStdout,
) -> impl Iterator<Item = Result<String, String>> {
    let deadline = Instant::now() + limit;
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let line = line.map_err(|error| format!("cannot read from `{PROGRAM}`: {error}"));
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    std::iter::from_fn(move || {
        let left = deadline.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(left) {
            Ok(line) => Some(line),
            Err(RecvTimeoutError::Disconnected) => None,
            Err(RecvTimeoutError::Timeout) => {
                let minutes = limit.as_secs() / 60;
                Some(Err(format!(
                    "`{PROGRAM}` did not finish within {minutes} minutes"
                )))
            }
        }
    })
}

/// Starts a read-only thread without tools from outside the sandbox, names it and runs the
/// planning turn in it. Returns the link to the thread once the turn is complete.
/// `messages` ends when the server does.
pub fn converse(
    session: &PlanningSession,
    send: impl FnMut(Value) -> Result<(), String>,
    messages: impl IntoIterator<Item = Result<String, String>>,
) -> Result<String, String> {
    let mut server = Server {
        send,
        messages: messages.into_iter(),
        next_id: 0,
    };
    let client = json!({"name": "rolane", "title": "rolane", "version": env!("CARGO_PKG_VERSION")});
    server.request("initialize", json!({"clientInfo": client}))?;
    (server.send)(json!({"method": "initialized"}))?;

    let folder = &session.folder;
    let config = server.request("config/read", json!({"cwd": folder}))?;
    let thread = json!({
        "cwd": folder,
        "sandbox": "read-only",
        // Anything that would need approval is refused instead.
        "approvalPolicy": "never",
        "config": {"mcp_servers": all_disabled(&config["config"]["mcp_servers"])},
    });
    let started = server.request("thread/start", thread)?;
    let thread_id = started["thread"]["id"].as_str().unwrap_or_default();
    let link = session_link(LINK_PREFIX, thread_id)?;
    refuse_outside_tools(&server.request("mcpServerStatus/list", json!({"threadId": thread_id}))?)?;

    let name = json!({"threadId": thread_id, "name": session.name});
    server.request("thread/name/set", name)?;
    let input = json!([{"type": "text", "text": session.prompt}]);
    server.request("turn/start", json!({"threadId": thread_id, "input": input}))?;
    server.wait_for_turn(thread_id)?;
    Ok(link)
}

/// MCP servers run outside the sandbox and can edit files. Codex merges this with its own
/// configuration, so an empty table would leave them all on.
fn all_disabled(servers: &Value) -> Value {
    let names = servers.as_object().into_iter().flat_map(Map::keys);
    names
        .map(|name| (name.clone(), json!({"enabled": false})))
        .collect::<Map<_, _>>()
        .into()
}

/// Checks the result of switching the tools off, because a session with one of them could
/// change files.
fn refuse_outside_tools(status: &Value) -> Result<(), String> {
    let has_no_tools = |server: &Value| server["tools"].as_object().is_some_and(Map::is_empty);
    match status["data"].as_array() {
        Some(servers) if status["nextCursor"].is_null() => {
            let Some(server) = servers.iter().find(|server| !has_no_tools(server)) else {
                return Ok(());
            };
            Err(format!(
                "cannot plan with `{PROGRAM}`: the MCP server {} stays on and could change files",
                server["name"]
            ))
        }
        _ => Err(format!("cannot tell which MCP servers `{PROGRAM}` uses")),
    }
}

struct Server<S, M> {
    send: S,
    messages: M,
    next_id: u64,
}

impl<S, M> Server<S, M>
where
    S: FnMut(Value) -> Result<(), String>,
    M: Iterator<Item = Result<String, String>>,
{
    /// Sends a request and returns its result.
    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        (self.send)(json!({"id": id, "method": method, "params": params}))?;
        loop {
            let mut message = self.next()?;
            if message["id"] != id {
                continue;
            }
            if let Some(reason) = message["error"]["message"].as_str() {
                return Err(format!("`{PROGRAM}` refused `{method}`: {reason}"));
            }
            return Ok(message["result"].take());
        }
    }

    /// Codex sends the answer to `turn/start` before the turn ends, so none is missed.
    fn wait_for_turn(&mut self, thread_id: &str) -> Result<(), String> {
        loop {
            let message = self.next()?;
            let params = &message["params"];
            if message["method"] != "turn/completed" || params["threadId"] != thread_id {
                continue;
            }
            let turn = &params["turn"];
            let status = turn["status"].as_str().unwrap_or("no status");
            if status == "completed" {
                return Ok(());
            }
            let reason = turn["error"]["message"].as_str().unwrap_or(status);
            return Err(format!("`{PROGRAM}` did not finish the plan: {reason}"));
        }
    }

    /// The next answer or notification. Requests from the server, such as approvals, are
    /// declined, since nobody is there to answer them.
    fn next(&mut self) -> Result<Value, String> {
        loop {
            let line = self
                .messages
                .next()
                .unwrap_or_else(|| Err(format!("`{PROGRAM}` ended before the plan was ready")))?;
            let message: Value = serde_json::from_str(&line)
                .map_err(|error| format!("unexpected message from `{PROGRAM}`: {error}"))?;
            let is_request = message.get("id").is_some() && message.get("method").is_some();
            if !is_request {
                return Ok(message);
            }
            let error =
                json!({"code": METHOD_NOT_FOUND, "message": "not available while planning"});
            (self.send)(json!({"id": message["id"], "error": error}))?;
        }
    }
}
