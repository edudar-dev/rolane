//! Construct and launch the platform browser opener.

use std::process::{Command, Stdio};

/// Starts the opener and returns without waiting for it: on Linux `xdg-open` can run the
/// browser in the foreground and exit only when the browser does. Only a failure to start
/// is reported, and the caller then prints the address; how the opener ends is not known.
pub(in crate::init) fn start_detached(mut command: Command) -> Result<(), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot start the browser opener: {error}"))?;
    // Reaps the child when it exits, so none is left as a zombie, without blocking us.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Only characters that `cmd` and URLs agree are harmless, because on Windows the URL
/// passes through `cmd`, which treats `&`, `|`, `^` and `%` as syntax.
pub(in crate::init) fn is_plain_url(url: &str) -> bool {
    ["http://", "https://"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
        && url
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":/.-_?=".contains(c))
}

#[cfg(target_os = "macos")]
pub(in crate::init) fn opener(url: &str) -> Command {
    let mut command = Command::new("open");
    command.arg(url);
    command
}

#[cfg(windows)]
pub(in crate::init) fn opener(url: &str) -> Command {
    // The empty string is `start`'s window title; without it a quoted URL would be one.
    let mut command = Command::new("cmd");
    command.args(["/C", "start", "", url]);
    command
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(in crate::init) fn opener(url: &str) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(url);
    command
}
