//! Reviewing a pull request as the installed app: the installation token over HTTP.

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "wired into submit-review in a later commit")
)]

use super::http::{Http, Method, Request, Response};
use super::review_wire::{
    diff_text, posted_review_url, pull_path, pull_request, review_request, reviews_path,
};
use super::threads::{all_unresolved_threads, resolve_request, thread_resolved};
use super::{ReviewThread, Token};
use crate::config::Repo;
use crate::review::{PullRequest, PullRequestReviews, ReviewPost};

pub(super) struct InstalledReviews<H> {
    http: H,
    token: Token,
    repo: Repo,
    /// `<slug>[bot]`, how GitHub's REST API names the app's bot.
    login: String,
}

impl<H: Http> InstalledReviews<H> {
    pub(super) fn new(http: H, token: Token, repo: Repo, slug: &str) -> Self {
        Self {
            http,
            token,
            repo,
            login: format!("{slug}[bot]"),
        }
    }

    fn name(&self, pr: u64) -> String {
        let Repo { owner, name } = &self.repo;
        format!("{owner}/{name}#{pr}")
    }

    fn send(&self, method: Method, path: &str) -> Result<Response, String> {
        self.http.send(&Request {
            method,
            path,
            bearer: &self.token,
        })
    }

    fn graphql(&self, body: String) -> Result<Response, String> {
        self.send(Method::Post(body), "graphql")
    }
}

impl<H: Http> PullRequestReviews for InstalledReviews<H> {
    fn acting_login(&self) -> &str {
        &self.login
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

    fn post_review(&self, pr: u64, review: &ReviewPost<'_>) -> Result<String, String> {
        let path = reviews_path(&self.repo, pr);
        self.send(Method::Post(review_request(review)), &path)
            .and_then(|response| posted_review_url(&response))
            .map_err(|error| format!("cannot post the review on {}: {error}", self.name(pr)))
    }

    fn resolve_thread(&self, thread_id: &str) -> Result<(), String> {
        self.graphql(resolve_request(thread_id))
            .and_then(|response| thread_resolved(&response))
            .map_err(|error| format!("cannot resolve review thread {thread_id}: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;
    use crate::cli::ReviewEvent;

    const FAKE_TOKEN: &str = "not-a-real-token";

    type Reply = Result<(u16, &'static str), &'static str>;

    /// Answers with the scripted replies in order and records `(request line, bearer)`.
    #[derive(Default)]
    struct FakeHttp {
        replies: RefCell<VecDeque<Reply>>,
        sent: RefCell<Vec<(String, String)>>,
    }

    impl Http for FakeHttp {
        fn send(&self, request: &Request) -> Result<Response, String> {
            let line = match &request.method {
                Method::Get => format!("GET {}", request.path),
                Method::GetDiff => format!("GET-DIFF {}", request.path),
                Method::Post(body) => format!("POST {} {body}", request.path),
            };
            let bearer = request.bearer.expose().to_owned();
            self.sent.borrow_mut().push((line, bearer));
            let (status, body) = self.replies.borrow_mut().pop_front().expect("a reply")?;
            Ok(Response {
                status,
                body: body.to_owned(),
            })
        }
    }

    fn reviews(replies: &[Reply]) -> InstalledReviews<FakeHttp> {
        let http = FakeHttp::default();
        http.replies.borrow_mut().extend(replies);
        let repo = Repo {
            owner: "my-org".into(),
            name: "widget".into(),
        };
        InstalledReviews::new(http, Token::new(FAKE_TOKEN.into()), repo, "myname-reviewer")
    }

    fn sent(reviews: &InstalledReviews<FakeHttp>) -> Vec<String> {
        reviews
            .http
            .sent
            .borrow()
            .iter()
            .map(|(line, _)| line.clone())
            .collect()
    }

    #[test]
    fn acts_as_the_apps_bot() {
        assert_eq!(reviews(&[]).acting_login(), "myname-reviewer[bot]");
    }

    #[test]
    fn reads_head_and_author_of_the_pull_request() {
        let body = r#"{"head": {"sha": "abc123"}, "user": {"login": "octocat"}}"#;
        let reviews = reviews(&[Ok((200, body))]);
        let pull = reviews.pull_request(7).unwrap();
        assert_eq!(
            (pull.head_sha.as_str(), pull.author_login.as_str()),
            ("abc123", "octocat")
        );
        assert_eq!(sent(&reviews), ["GET repos/my-org/widget/pulls/7"]);
    }

    #[test]
    fn reads_the_diff_with_the_diff_media_type() {
        let reviews = reviews(&[Ok((200, "diff --git a/f b/f\n"))]);
        assert_eq!(reviews.diff(7).unwrap(), "diff --git a/f b/f\n");
        assert_eq!(sent(&reviews), ["GET-DIFF repos/my-org/widget/pulls/7"]);
    }

    #[test]
    fn lists_threads_through_graphql_with_the_installation_token() {
        let empty = r#"{"data": {"repository": {"pullRequest": {"reviewThreads":
            {"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": []}}}}}"#;
        let reviews = reviews(&[Ok((200, empty))]);
        assert!(reviews.unresolved_threads(7).unwrap().is_empty());
        let sent = reviews.http.sent.borrow();
        assert!(sent[0].0.starts_with("POST graphql ") && sent[0].0.contains(r#""number":7"#));
        assert_eq!(sent[0].1, FAKE_TOKEN);
    }

    #[test]
    fn posts_the_review_and_returns_its_url() {
        let reviews = reviews(&[Ok((200, r#"{"html_url": "https://example.test/r/1"}"#))]);
        let post = ReviewPost {
            event: ReviewEvent::Comment,
            commit_sha: "abc123",
            body: "Summary.",
            comments: &[],
        };
        assert_eq!(
            reviews.post_review(7, &post).unwrap(),
            "https://example.test/r/1"
        );
        let sent = sent(&reviews);
        assert!(
            sent[0].starts_with("POST repos/my-org/widget/pulls/7/reviews {"),
            "{sent:?}"
        );
        assert!(
            sent[0].contains(r#""commit_id":"abc123""#) && sent[0].contains(r#""event":"COMMENT""#)
        );
    }

    #[test]
    fn resolves_a_thread_through_graphql() {
        let done =
            r#"{"data": {"resolveReviewThread": {"thread": {"id": "T1", "isResolved": true}}}}"#;
        let reviews = reviews(&[Ok((200, done))]);
        reviews.resolve_thread("T1").unwrap();
        assert!(sent(&reviews)[0].contains(r#""thread":"T1""#));
    }

    #[test]
    fn failures_name_what_failed_and_never_the_token() {
        let post = ReviewPost {
            event: ReviewEvent::Comment,
            commit_sha: "abc123",
            body: "x",
            comments: &[],
        };
        let failure = || -> Reply { Ok((401, r#"{"message": "Bad credentials"}"#)) };
        let errors = [
            (
                "pull request",
                reviews(&[failure()]).pull_request(7).unwrap_err(),
            ),
            ("diff", reviews(&[failure()]).diff(7).unwrap_err()),
            (
                "threads",
                reviews(&[failure()]).unresolved_threads(7).unwrap_err(),
            ),
            (
                "post",
                reviews(&[failure()]).post_review(7, &post).unwrap_err(),
            ),
            (
                "resolve",
                reviews(&[Err("connection reset")])
                    .resolve_thread("T1")
                    .unwrap_err(),
            ),
        ];
        for (what, error) in errors {
            assert!(
                error.contains("my-org/widget") || what == "resolve",
                "{what}: {error}"
            );
            assert!(error.contains(what) || what == "threads", "{what}: {error}");
            assert!(!error.contains(FAKE_TOKEN), "{what}: {error}");
        }
    }
}
