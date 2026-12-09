//! Submitting a review (D8-D11): the logic against one small interface that the GitHub
//! backends implement, so the same rules apply whether rolane acts as the installed app
//! or, in an uninstalled repository, as the caller's own `gh` login (D11).

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "consumed by the submit-review command, #7 Part B")
)]

#[cfg(test)]
mod fake;
mod guard;
mod input;
mod submit;

pub(crate) use submit::{Plan, Submission};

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

/// One pull request in one repository, as one identity. The backend owns the
/// repository and the credential, so neither appears here and neither is returned.
pub(crate) trait PullRequestReviews {
    /// The login this backend acts as: the app's bot, or the person behind `gh`.
    fn acting_login(&self) -> &str;
    fn pull_request(&self, pr: u64) -> Result<PullRequest, String>;
    /// The pull request as a unified diff.
    fn diff(&self, pr: u64) -> Result<String, String>;
    /// Every unresolved thread, whoever opened it.
    fn unresolved_threads(&self, pr: u64) -> Result<Vec<ReviewThread>, String>;
    /// Posts the review and returns its URL.
    fn post_review(&self, pr: u64, review: &ReviewPost<'_>) -> Result<String, String>;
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
