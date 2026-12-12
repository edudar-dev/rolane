//! Opening a URL in the user's browser.

pub(super) mod launch;
pub(super) mod reap;

use launch::{is_plain_url, opener, start_detached};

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

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::process::Command;

    use super::*;

    #[test]
    fn the_opener_gets_the_url_as_one_argument() {
        let command = launch::opener("https://github.com/apps/my-app/installations/new");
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
