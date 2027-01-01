//! Reviewing a pull request as the caller's own `gh` login, for a repository where the
//! app is not installed (D11). rolane builds every argument; none comes from the caller.

use serde::Deserialize;

use super::ReviewThread;
use super::answers::body;
use super::http::Response;
use super::review_wire::{
    diff_text, posted_review, pull_path, pull_request, review_request, reviews_path,
};
use super::threads::{all_unresolved_threads, resolve_request, thread_resolved};
use crate::config::Repo;
use crate::review::{
    ActingAs, PostError, PullRequest, PullRequestReviews, ReviewPost, ThreadResolution,
};

/// The one program the backend runs: `gh api`, which this trait leaves to the edge.
pub trait GhApi {
    /// Runs `gh api <args>` with `stdin` as its input, if any, and returns standard
    /// output. A failing `gh` is an error carrying what it said.
    fn api(&self, args: &[&str], stdin: Option<&str>) -> Result<String, String>;
}

/// `gh api`'s input option for a request body on standard input.
const BODY_FROM_STDIN: [&str; 2] = ["--input", "-"];
const DIFF_ACCEPT: [&str; 2] = ["-H", "Accept: application/vnd.github.diff"];

pub struct GhReviews<G> {
    gh: G,
    repo: Repo,
    login: String,
}

/// `gh api` prints the body of a successful call, so a success is a `200` here; a
/// failure arrives as an error from [`GhApi::api`].
fn success(body: String) -> Response {
    Response {
        status: 200,
        body,
        headers: Default::default(),
    }
}

impl<G: GhApi> GhReviews<G> {
    /// Asks `gh` who is logged in, since that is who the review will be by.
    pub fn new(gh: G, repo: Repo) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct User {
            login: String,
        }
        let user: User = gh
            .api(&["user"], None)
            .and_then(|output| body(&success(output)))
            .map_err(|error| format!("cannot read your `gh` login: {error}"))?;
        Ok(Self {
            gh,
            repo,
            login: user.login,
        })
    }

    fn name(&self, pr: u64) -> String {
        let Repo { owner, name } = &self.repo;
        format!("{owner}/{name}#{pr}")
    }

    fn graphql(&self, request: &str) -> Result<Response, String> {
        let mut args = vec!["graphql"];
        args.extend(BODY_FROM_STDIN);
        self.gh.api(&args, Some(request)).map(success)
    }
}

impl<G: GhApi> PullRequestReviews for GhReviews<G> {
    fn acting_login(&self) -> &str {
        &self.login
    }

    fn acting_as(&self) -> ActingAs {
        ActingAs::Person
    }

    fn thread_resolution(&self) -> ThreadResolution {
        ThreadResolution::Resolves
    }

    fn pull_request(&self, pr: u64) -> Result<PullRequest, String> {
        let path = pull_path(&self.repo, pr);
        self.gh
            .api(&[&path], None)
            .and_then(|output| pull_request(&success(output)))
            .map_err(|error| format!("cannot read pull request {}: {error}", self.name(pr)))
    }

    fn diff(&self, pr: u64) -> Result<String, String> {
        let path = pull_path(&self.repo, pr);
        let mut args = Vec::from(DIFF_ACCEPT);
        args.push(&path);
        self.gh
            .api(&args, None)
            .and_then(|output| diff_text(&success(output)))
            .map_err(|error| format!("cannot read the diff of {}: {error}", self.name(pr)))
    }

    fn unresolved_threads(&self, pr: u64) -> Result<Vec<ReviewThread>, String> {
        all_unresolved_threads(&self.repo, pr, |request| self.graphql(&request))
    }

    fn post_review(&self, pr: u64, review: &ReviewPost<'_>) -> Result<String, PostError> {
        let path = reviews_path(&self.repo, pr);
        let mut args = vec!["--method", "POST", &path];
        args.extend(BODY_FROM_STDIN);
        let context = format!("cannot post the review on {}", self.name(pr));
        // `gh` does not say whether GitHub refused the request or the call was lost, so
        // every `gh` failure leaves the outcome unknown.
        let output = self
            .gh
            .api(&args, Some(&review_request(review)))
            .map_err(|error| PostError::Unknown(format!("{context}: {error}")))?;
        posted_review(&success(output)).map_err(|error| error.prefixed(&context))
    }

    fn resolve_thread(&self, thread_id: &str) -> Result<(), String> {
        self.graphql(&resolve_request(thread_id))
            .and_then(|response| thread_resolved(&response))
            .map_err(|error| format!("cannot resolve review thread {thread_id}: {error}"))
    }
}
