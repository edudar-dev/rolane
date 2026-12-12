//! Submitting a review (D8-D11): the logic against one small interface that the GitHub
//! backends implement, so the same rules apply whether rolane acts as the installed app
//! or, in an uninstalled repository, as the caller's own `gh` login (D11).

#[cfg(test)]
mod fake;
mod guard;
#[cfg(test)]
#[path = "guard/tests.rs"]
mod guard_tests;
mod handover;
#[cfg(test)]
#[path = "handover/tests.rs"]
mod handover_tests;
mod input;
#[cfg(test)]
#[path = "input/tests.rs"]
mod input_tests;
mod submit;
#[cfg(test)]
#[path = "submit/tests.rs"]
mod submit_tests;

pub(crate) use guard::UnresolvedPolicy;
pub(crate) use input::parse_input;
pub(crate) use submit::{Mode, Plan, Request, Submission, submit_review};

use crate::cli::ReviewEvent;
use crate::diff::Comment;
use crate::forge::ReviewThread;

/// What a review needs to know about the pull request it is written against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PullRequest {
    pub(crate) head_sha: String,
    pub(crate) author_login: String,
}

/// A review as GitHub receives it. Nothing in `comments` is outside the diff.
#[derive(Debug)]
pub(crate) struct ReviewPost<'a> {
    pub(crate) event: ReviewEvent,
    pub(crate) commit_sha: &'a str,
    pub(crate) body: &'a str,
    pub(crate) comments: &'a [Comment],
}

/// Why a review is not known to be posted. A caller must not retry on `Unknown` without
/// looking at the pull request first, or it may post the review twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PostError {
    /// GitHub answered with a client error: nothing was posted.
    Refused(String),
    /// No clear answer (a timeout, a server error, an unreadable reply, a failing `gh`),
    /// so the review may exist.
    Unknown(String),
}

impl PostError {
    /// The same error with `context` in front of its message.
    pub(crate) fn prefixed(self, context: &str) -> Self {
        match self {
            Self::Refused(message) => Self::Refused(format!("{context}: {message}")),
            Self::Unknown(message) => Self::Unknown(format!("{context}: {message}")),
        }
    }
}

/// Whose name a review goes out under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActingAs {
    /// The role's own bot.
    RoleBot,
    /// The person behind the `gh` login, where the app is not installed (D11).
    Person,
}

/// What a backend does with the threads a review lists as verified (D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThreadResolution {
    /// The backend resolves them after the review is posted.
    Resolves,
    /// It may not, so the review asks the maintainer to.
    LeftToMaintainer,
}

/// One pull request in one repository, as one identity. The backend owns the
/// repository and the credential, so neither appears here and neither is returned.
pub(crate) trait PullRequestReviews {
    /// The login this backend acts as: the app's bot, or the person behind `gh`.
    fn acting_login(&self) -> &str;
    fn acting_as(&self) -> ActingAs;
    fn thread_resolution(&self) -> ThreadResolution;
    fn pull_request(&self, pr: u64) -> Result<PullRequest, String>;
    /// The pull request as a unified diff.
    fn diff(&self, pr: u64) -> Result<String, String>;
    /// Every unresolved thread, whoever opened it.
    fn unresolved_threads(&self, pr: u64) -> Result<Vec<ReviewThread>, String>;
    /// Posts the review and returns its URL.
    fn post_review(&self, pr: u64, review: &ReviewPost<'_>) -> Result<String, PostError>;
    fn resolve_thread(&self, thread_id: &str) -> Result<(), String>;
}

/// The name GitHub's REST API knows an event by.
pub(crate) fn event_name(event: ReviewEvent) -> &'static str {
    match event {
        ReviewEvent::Approve => "APPROVE",
        ReviewEvent::RequestChanges => "REQUEST_CHANGES",
        ReviewEvent::Comment => "COMMENT",
    }
}
