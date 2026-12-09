//! The forge behind a role: authentication now, pull request calls from #6.

mod answers;
mod app_jwt;
mod github;
mod http;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the thread commands use these from the next commits of #6"
    )
)]
mod threads;

use std::fmt;
use std::time::SystemTime;

use crate::config::{Repo, Role};
use crate::secrets::KeyringStore;

/// A bearer credential, held only in memory. `Debug` is redacted so it cannot reach
/// logs or messages.
pub(crate) struct Token(String);

impl Token {
    pub(crate) fn new(token: String) -> Self {
        Self(token)
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(<redacted>)")
    }
}

/// How a role can act on a repository (D3).
#[derive(Debug)]
pub(crate) enum Access {
    /// As the role, with a token limited to that repository.
    Installed(Token),
    /// The role is not installed there, so normal authentication applies (D11).
    NotInstalled,
}

pub(crate) use threads::{PostedReply, ReviewThread};

/// Review threads on pull requests, as the bearer of an installation token.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "`threads` and `reply` call this in the next commit of #6"
    )
)]
pub(crate) trait ReviewThreads {
    /// Every unresolved thread of the pull request, across all pages.
    fn unresolved_threads(
        &self,
        token: &Token,
        repo: &Repo,
        pr: u64,
    ) -> Result<Vec<ReviewThread>, String>;
    /// Adds a reply to the thread. The thread is left as it was, resolved or not (D8).
    fn reply(&self, token: &Token, thread_id: &str, body: &str) -> Result<PostedReply, String>;
}

pub(crate) trait Forge {
    /// Every failure is an error; none of them means `NotInstalled` (D11).
    fn access(&self, repo: &Repo) -> Result<Access, String>;
}

/// The forge for a configured role, with its key from the OS keyring (D6).
pub(crate) fn connect(
    role_name: &str,
    role: &Role,
) -> Result<impl Forge + ReviewThreads + use<>, String> {
    // GitHub is the only provider a `Role` can name (D2).
    let http = http::UreqHttp::new();
    github::Github::new(role_name, role, &KeyringStore, http, SystemTime::now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_debug_is_redacted() {
        let token = Token::new("not-a-real-token".into());
        assert_eq!(format!("{token:?}"), "Token(<redacted>)");
    }
}
