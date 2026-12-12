//! Reviewing a pull request as the installed app: the installation token over HTTP.

use std::cell::OnceCell;

use super::http::{Http, Method, Request, Response};
use super::mint::ThreadResolver;
use super::review_wire::{
    diff_text, posted_review, pull_path, pull_request, review_request, reviews_path,
};
use super::threads::{all_unresolved_threads, resolve_request, thread_resolved};
use super::{ReviewThread, Token};
use crate::config::Repo;
use crate::review::{
    ActingAs, PostError, PullRequest, PullRequestReviews, ReviewPost, ThreadResolution,
};

pub(super) struct InstalledReviews<H> {
    http: H,
    token: Token,
    repo: Repo,
    /// `<slug>[bot]`, how GitHub's REST API names the app's bot.
    login: String,
    resolver: Option<ThreadResolver>,
    /// Minted for the first thread to resolve, and never leaves this backend.
    resolver_token: OnceCell<Result<Token, String>>,
}

impl<H: Http> InstalledReviews<H> {
    pub(super) fn new(
        http: H,
        token: Token,
        resolver: Option<ThreadResolver>,
        repo: Repo,
        slug: &str,
    ) -> Self {
        Self {
            http,
            token,
            repo,
            login: format!("{slug}[bot]"),
            resolver,
            resolver_token: OnceCell::new(),
        }
    }

    fn name(&self, pr: u64) -> String {
        let Repo { owner, name } = &self.repo;
        format!("{owner}/{name}#{pr}")
    }

    fn send(&self, method: Method, path: &str) -> Result<Response, String> {
        self.send_as(&self.token, method, path)
    }

    fn send_as(&self, bearer: &Token, method: Method, path: &str) -> Result<Response, String> {
        self.http.send(&Request {
            method,
            path,
            bearer: Some(bearer),
        })
    }

    /// The only token here that can write contents (D8).
    fn resolver_token(&self) -> Result<&Token, String> {
        let resolver = self
            .resolver
            .as_ref()
            .ok_or("the app has no Contents: write permission")?;
        self.resolver_token
            .get_or_init(|| {
                resolver
                    .token(&self.http)
                    .map_err(|error| format!("cannot mint a token to resolve with: {error}"))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    fn graphql(&self, body: String) -> Result<Response, String> {
        self.send(Method::Post(body), "graphql")
    }
}

impl<H: Http> PullRequestReviews for InstalledReviews<H> {
    fn acting_login(&self) -> &str {
        &self.login
    }

    fn acting_as(&self) -> ActingAs {
        ActingAs::RoleBot
    }

    fn thread_resolution(&self) -> ThreadResolution {
        match self.resolver {
            Some(_) => ThreadResolution::Resolves,
            None => ThreadResolution::LeftToMaintainer,
        }
    }

    fn pull_request(&self, pr: u64) -> Result<PullRequest, String> {
        let path = pull_path(&self.repo, pr);
        self.send(Method::Get, &path)
            .and_then(|response| pull_request(&response))
            .map_err(|error| format!("cannot read pull request {}: {error}", self.name(pr)))
    }

    fn diff(&self, pr: u64) -> Result<String, String> {
        let path = pull_path(&self.repo, pr);
        self.send(Method::GetDiff, &path)
            .and_then(|response| diff_text(&response))
            .map_err(|error| format!("cannot read the diff of {}: {error}", self.name(pr)))
    }

    fn unresolved_threads(&self, pr: u64) -> Result<Vec<ReviewThread>, String> {
        all_unresolved_threads(&self.repo, pr, |body| self.graphql(body))
    }

    fn post_review(&self, pr: u64, review: &ReviewPost<'_>) -> Result<String, PostError> {
        let path = reviews_path(&self.repo, pr);
        let context = format!("cannot post the review on {}", self.name(pr));
        // No answer at all, a timeout included, leaves the outcome unknown.
        let response = self
            .send(Method::Post(review_request(review)), &path)
            .map_err(|error| PostError::Unknown(format!("{context}: {error}")))?;
        posted_review(&response).map_err(|error| error.prefixed(&context))
    }

    fn resolve_thread(&self, thread_id: &str) -> Result<(), String> {
        let request = Method::Post(resolve_request(thread_id));
        self.resolver_token()
            .and_then(|token| self.send_as(token, request, "graphql"))
            .and_then(|response| thread_resolved(&response))
            .map_err(|error| format!("cannot resolve review thread {thread_id}: {error}"))
    }
}
