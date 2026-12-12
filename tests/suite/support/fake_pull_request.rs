//! An in-memory pull request for tests: scripted answers, and a record of every call.

use std::cell::RefCell;

use rolane::cli::ReviewEvent;
use rolane::forge::ReviewThread;
use rolane::review::{
    ActingAs, PostError, PullRequest, PullRequestReviews, ReviewPost, ThreadResolution,
};

pub(crate) const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
/// Shows lines 1 to 3 of `f` on the new side.
pub(crate) const DIFF: &str = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,3 @@\n a\n+b\n c\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Call {
    PullRequest,
    Diff,
    Threads,
    Post {
        event: ReviewEvent,
        commit_sha: String,
        body: String,
        inline: usize,
    },
    Resolve(String),
}

impl Call {
    pub(crate) fn is_write(&self) -> bool {
        matches!(self, Self::Post { .. } | Self::Resolve(_))
    }
}

pub(crate) struct FakePullRequest {
    pub(crate) login: String,
    pub(crate) acting_as: ActingAs,
    pub(crate) resolution: ThreadResolution,
    pub(crate) pull_request: PullRequest,
    pub(crate) diff: String,
    pub(crate) threads: Vec<ReviewThread>,
    pub(crate) post_error: Option<PostError>,
    pub(crate) failing_thread_ids: Vec<String>,
    calls: RefCell<Vec<Call>>,
}

impl FakePullRequest {
    /// A pull request by `octocat` at [`HEAD`], reviewed by `myname-reviewer[bot]`.
    pub(crate) fn new() -> Self {
        Self {
            login: "myname-reviewer[bot]".into(),
            acting_as: ActingAs::RoleBot,
            resolution: ThreadResolution::Resolves,
            pull_request: PullRequest {
                head_sha: HEAD.into(),
                author_login: "octocat".into(),
            },
            diff: DIFF.into(),
            threads: Vec::new(),
            post_error: None,
            failing_thread_ids: Vec::new(),
            calls: RefCell::default(),
        }
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }

    pub(crate) fn writes(&self) -> Vec<Call> {
        self.calls().into_iter().filter(Call::is_write).collect()
    }

    fn record(&self, call: Call) {
        self.calls.borrow_mut().push(call);
    }
}

impl PullRequestReviews for FakePullRequest {
    fn acting_login(&self) -> &str {
        &self.login
    }

    fn acting_as(&self) -> ActingAs {
        self.acting_as
    }

    fn thread_resolution(&self) -> ThreadResolution {
        self.resolution
    }

    fn pull_request(&self, _pr: u64) -> Result<PullRequest, String> {
        self.record(Call::PullRequest);
        Ok(self.pull_request.clone())
    }

    fn diff(&self, _pr: u64) -> Result<String, String> {
        self.record(Call::Diff);
        Ok(self.diff.clone())
    }

    fn unresolved_threads(&self, _pr: u64) -> Result<Vec<ReviewThread>, String> {
        self.record(Call::Threads);
        Ok(self.threads.clone())
    }

    fn post_review(&self, _pr: u64, review: &ReviewPost<'_>) -> Result<String, PostError> {
        self.record(Call::Post {
            event: review.event,
            commit_sha: review.commit_sha.to_owned(),
            body: review.body.to_owned(),
            inline: review.comments.len(),
        });
        match &self.post_error {
            Some(error) => Err(error.clone()),
            None => Ok("https://example.test/pull/7#pullrequestreview-1".into()),
        }
    }

    fn resolve_thread(&self, thread_id: &str) -> Result<(), String> {
        self.record(Call::Resolve(thread_id.to_owned()));
        if self.failing_thread_ids.iter().any(|id| id == thread_id) {
            return Err("GitHub reported an error: forbidden".into());
        }
        Ok(())
    }
}
