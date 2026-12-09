//! Opening a URL in the user's browser.

use std::process::{Command, Stdio};

/// Opens URLs for the person running `init`.
pub(crate) trait Browser {
    fn open(&self, url: &str) -> Result<(), String>;
}

/// The platform's own opener: `open`, `xdg-open` or `cmd /C start`.
pub(crate) struct SystemBrowser;

impl Browser for SystemBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        if !is_plain_url(url) {
            return Err("refusing to open a URL with unexpected characters".to_owned());
        }
        start_detached(opener(url))
    }
}

/// Starts the opener and returns without waiting for it: on Linux `xdg-open` can run the
/// browser in the foreground and exit only when the browser does. Only a failure to start
/// is reported, and the caller then prints the address; how the opener ends is not known.
fn start_detached(mut command: Command) -> Result<(), String> {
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
fn is_plain_url(url: &str) -> bool {
    ["http://", "https://"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
        && url
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":/.-_?=".contains(c))
}

#[cfg(target_os = "macos")]
fn opener(url: &str) -> Command {
    let mut command = Command::new("open");
    command.arg(url);
    command
}

#[cfg(windows)]
fn opener(url: &str) -> Command {
    // The empty string is `start`'s window title; without it a quoted URL would be one.
    let mut command = Command::new("cmd");
    command.args(["/C", "start", "", url]);
    command
}

#[cfg(not(any(target_os = "macos", windows)))]
fn opener(url: &str) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(url);
    command
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn the_opener_gets_the_url_as_one_argument() {
        let command = opener("https://github.com/apps/my-app/installations/new");
        let args = command.get_args().collect::<Vec<_>>();
        assert_eq!(
            args.last().copied(),
            Some(OsStr::new(
                "https://github.com/apps/my-app/installations/new"
            ))
        );
        #[cfg(target_os = "macos")]
        assert_eq!(command.get_program(), "open");
        #[cfg(windows)]
        assert_eq!(
            args,
            [
                "/C",
                "start",
                "",
                "https://github.com/apps/my-app/installations/new"
            ]
        );
        #[cfg(not(any(target_os = "macos", windows)))]
        assert_eq!(command.get_program(), "xdg-open");
    }

    #[test]
    fn ordinary_urls_are_plain() {
        assert!(is_plain_url("http://127.0.0.1:5555/"));
        assert!(is_plain_url(
            "https://github.com/apps/my-app_1/installations/new"
        ));
    }

    #[test]
    fn urls_with_shell_syntax_or_other_schemes_are_not_plain() {
        for url in [
            "https://x.test/?a=1&calc",
            "https://x.test/|calc",
            "https://x.test/%PATH%",
            "https://x.test/^",
            "https://x.test/ a",
            "https://x.test/\"",
            "file:///etc/passwd",
            "calc",
        ] {
            assert!(!is_plain_url(url), "{url}");
        }
    }

    #[test]
    fn an_unplain_url_is_refused_before_anything_starts() {
        let error = SystemBrowser.open("https://x.test/?a&b").unwrap_err();
        assert!(error.contains("refusing"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_slow_opener_does_not_block_the_caller() {
        const OPENER_RUNS_FOR: &str = "5";
        let mut command = Command::new("sleep");
        command.arg(OPENER_RUNS_FOR);
        let started = std::time::Instant::now();
        assert_eq!(start_detached(command), Ok(()));
        assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
    }

    #[test]
    fn an_opener_that_cannot_start_is_an_error() {
        let command = Command::new("rolane-no-such-opener");
        let error = start_detached(command).unwrap_err();
        assert!(error.contains("cannot start the browser opener"), "{error}");
    }
}
