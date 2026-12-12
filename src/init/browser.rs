//! Opening a URL in the user's browser.

pub mod launch;
pub mod reap;

use launch::{is_plain_url, opener, start_detached};

/// Opens URLs for the person running `init`.
pub trait Browser {
    fn open(&self, url: &str) -> Result<(), String>;
}

/// The platform's own opener: `open`, `xdg-open` or `cmd /C start`.
pub struct SystemBrowser;

impl Browser for SystemBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        if !is_plain_url(url) {
            return Err("refusing to open a URL with unexpected characters".to_owned());
        }
        start_detached(opener(url))
    }
}
