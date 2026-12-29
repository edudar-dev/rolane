//! Running a harness program for one turn.

use std::io::{ErrorKind, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread::spawn;
use std::time::{Duration, Instant};

/// What a finished program printed.
pub struct Finished {
    pub succeeded: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Starts a harness program, which the person may not have installed.
pub fn start(command: &mut Command) -> Result<Child, String> {
    command.spawn().map_err(|error| {
        let program = command.get_program().to_string_lossy();
        match error.kind() {
            ErrorKind::NotFound => format!("`{program}` is not installed or not on PATH"),
            _ => format!("cannot run `{program}`: {error}"),
        }
    })
}

/// Runs the program with `input` on its standard input until it ends. One that is still
/// running after `limit` is stopped, which is an error.
pub fn run(mut command: Command, input: &str, limit: Duration) -> Result<Finished, String> {
    let deadline = Instant::now() + limit;
    let program = command.get_program().to_string_lossy().into_owned();
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = start(&mut command)?;
    // Each pipe has its own thread, so a full one cannot block the others.
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.to_owned();
        // A program that ends without reading its input says why in its output.
        spawn(move || drop(stdin.write_all(input.as_bytes())));
    }
    let stdout = child.stdout.take().map(read_all);
    let stderr = child.stderr.take().map(read_all);
    let text = |output: Option<Receiver<Vec<u8>>>| {
        let left = deadline.saturating_duration_since(Instant::now());
        let bytes = output.and_then(|output| output.recv_timeout(left).ok())?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    let (Some(stdout), Some(stderr)) = (text(stdout), text(stderr)) else {
        // It may have ended by itself just now, which leaves nothing to stop.
        let _ = child.kill();
        let _ = child.wait();
        let minutes = limit.as_secs() / 60;
        return Err(format!(
            "`{program}` did not finish within {minutes} minutes"
        ));
    };
    let status = child
        .wait()
        .map_err(|error| format!("cannot run `{program}`: {error}"))?;
    Ok(Finished {
        succeeded: status.success(),
        stdout,
        stderr,
    })
}

/// Everything the pipe delivers until it closes.
fn read_all(mut pipe: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (sender, receiver) = channel();
    spawn(move || {
        let mut bytes = Vec::new();
        // On an error the sender is dropped, which the receiver sees as no output.
        if pipe.read_to_end(&mut bytes).is_ok() {
            // Nobody listens any more once the limit has passed.
            let _ = sender.send(bytes);
        }
    });
    receiver
}
