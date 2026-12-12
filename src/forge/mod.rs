//! The forge behind a role: authentication and review thread calls.

mod answers;
#[cfg(test)]
#[path = "answers/tests.rs"]
mod answers_tests;
mod app_jwt;
#[cfg(test)]
#[path = "app_jwt/tests.rs"]
mod app_jwt_tests;
mod gh_reviews;
#[cfg(test)]
#[path = "gh_reviews/tests.rs"]
mod gh_reviews_tests;
mod github;
#[cfg(test)]
#[path = "github/tests.rs"]
mod github_tests;
mod http;
#[cfg(test)]
#[path = "http/tests.rs"]
mod http_tests;
mod installed;
#[cfg(test)]
#[path = "installed/tests.rs"]
mod installed_tests;
mod mint;
mod registration;
#[cfg(test)]
#[path = "registration/tests.rs"]
mod registration_tests;
mod review_wire;
#[cfg(test)]
#[path = "review_wire/tests.rs"]
mod review_wire_tests;
mod threads;
#[cfg(test)]
#[path = "threads/tests.rs"]
mod threads_tests;

use std::fmt;
use std::time::SystemTime;

use crate::config::{Repo, Role};
use crate::review::PullRequestReviews;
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
    /// As the role, with a token limited to that repository that cannot write contents.
    /// The resolver is there only if the app may resolve review threads (D8).
    Installed(Token, Option<ThreadResolver>),
    /// The role is not installed there, so normal authentication applies (D11).
    NotInstalled,
}

pub(crate) use gh_reviews::GhApi;
pub(crate) use mint::ThreadResolver;
pub(crate) use registration::{AppRegistry, app_registry};
// Only fakes of `AppRegistry` build one.
#[cfg(test)]
pub(crate) use registration::NewApp;
pub(crate) use threads::{PostedReply, ReviewThread};

/// Review threads on pull requests, as the bearer of an installation token.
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

/// The installed app's view of one repository's pull requests, with its own HTTP client.
pub(crate) fn installed_reviews(
    token: Token,
    resolver: Option<ThreadResolver>,
    repo: Repo,
    role: &Role,
) -> impl PullRequestReviews + use<> {
    let http = http::UreqHttp::new();
    installed::InstalledReviews::new(http, token, resolver, repo, &role.slug)
}

/// The caller's own `gh` login as the reviewer, for a repository without the app (D11).
pub(crate) fn gh_login_reviews(repo: Repo) -> Result<impl PullRequestReviews + use<>, String> {
    let gh = crate::gh::GhProcess { repo: repo.clone() };
    gh_reviews::GhReviews::new(gh, repo)
}
