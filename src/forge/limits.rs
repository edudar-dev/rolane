//! What a response says about the app's standing with GitHub: refused credentials, or a
//! rate limit. [`Meter`] looks at every exchange, so callers need not read statuses.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use super::http::{Http, Request, Response};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// GitHub no longer accepts the credentials.
    Unauthorized,
    /// GitHub asks for a pause, of this long when it says.
    Limited(Option<Duration>),
}

/// `401`, and the `404` that says GitHub does not know the app ID (D3), are refused
/// credentials. `429`, and a `403` that names a limit or a time to
/// wait, are a rate limit; other `403`s are missing permissions of one repository.
pub fn trouble(response: &Response, now: SystemTime) -> Option<Trouble> {
    let headers = &response.headers;
    let spent = headers.rate_limit_remaining == Some(0);
    let limited = match response.status {
        401 => return Some(Trouble::Unauthorized),
        404 if response.body.contains("Integration not found") => {
            return Some(Trouble::Unauthorized);
        }
        429 => true,
        403 => headers.retry_after.is_some() || spent || response.body.contains("rate limit"),
        _ => false,
    };
    limited.then(|| {
        let until_reset = || {
            let now = now.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
            let reset = headers.rate_limit_reset.filter(|_| spent)?;
            Some(reset.saturating_sub(now))
        };
        let wait = headers.retry_after.or_else(until_reset);
        Trouble::Limited(wait.map(Duration::from_secs))
    })
}

/// The trouble noted since it was last taken.
pub type Noted = Rc<Cell<Option<Trouble>>>;

/// An [`Http`] that notes the trouble in what it receives.
pub struct Meter<H> {
    http: H,
    noted: Noted,
    now: fn() -> SystemTime,
}

impl<H: Http> Meter<H> {
    pub fn new(http: H, now: fn() -> SystemTime) -> Self {
        Self {
            http,
            noted: Noted::default(),
            now,
        }
    }

    pub fn noted(&self) -> Noted {
        Rc::clone(&self.noted)
    }
}

impl<H: Http> Http for Meter<H> {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let response = self.http.send(request)?;
        if let Some(found) = trouble(&response, (self.now)()) {
            self.noted.set(Some(found));
        }
        Ok(response)
    }
}
