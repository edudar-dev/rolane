//! How long to wait between two looks.

use std::time::Duration;

use super::watcher::Pause;

/// GitHub's own comments can be polled this often, and a command waits at most as long.
const POLL: Duration = Duration::from_secs(60);
const FIRST_BACKOFF: Duration = Duration::from_secs(2 * 60);
const LONGEST_BACKOFF: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Default)]
pub struct Pace {
    /// The last wait for a pause GitHub gave no length for.
    backoff: Option<Duration>,
}

impl Pace {
    pub fn wait_after(&mut self, pause: Option<Pause>) -> Duration {
        match pause {
            Some(Pause(None)) => {
                let next = self.backoff.map_or(FIRST_BACKOFF, |last| last * 2);
                let next = next.min(LONGEST_BACKOFF);
                self.backoff = Some(next);
                next
            }
            Some(Pause(Some(wait))) => {
                self.backoff = None;
                wait.max(POLL)
            }
            None => {
                self.backoff = None;
                POLL
            }
        }
    }
}
