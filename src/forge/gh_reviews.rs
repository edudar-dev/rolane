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
pub(crate) trait GhApi {
    /// Runs `gh api <args>` with `stdin` as its input, if any, and returns standard
    /// output. A failing `gh` is an error carrying what it said.
    fn api(&self, args: &[&str], stdin: Option<&str>) -> Result<String, String>;
}

/// `gh api`'s input option for a request body on standard input.
const BODY_FROM_STDIN: [&str; 2] = ["--input", "-"];
const DIFF_ACCEPT: [&str; 2] = ["-H", "Accept: application/vnd.github.diff"];

pub(super) struct GhReviews<G> {
    gh: G,
    repo: Repo,
    login: String,
}

/// `gh api` prints the body of a successful call, so a success is a `200` here; a
/// failure arrives as an error from [`GhApi::api`].
fn success(body: String) -> Response {
    Response { status: 200, body }
}

impl<G: GhApi> GhReviews<G> {
    /// Asks `gh` who is logged in, since that is who the review will be by.
    pub(super) fn new(gh: G, repo: Repo) -> Result<Self, String> {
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

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;
    use crate::cli::ReviewEvent;

    type Reply = Result<&'static str, &'static str>;

    /// Answers with the scripted replies in order and records `(arguments, stdin)`.
    #[derive(Default)]
    struct FakeGh {
        replies: RefCell<VecDeque<Reply>>,
        calls: RefCell<Vec<(Vec<String>, Option<String>)>>,
    }

    impl GhApi for &FakeGh {
        fn api(&self, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
            let args = args.iter().map(|arg| (*arg).to_owned()).collect();
            self.calls
                .borrow_mut()
                .push((args, stdin.map(str::to_owned)));
            let reply = self.replies.borrow_mut().pop_front().expect("a reply");
            reply.map(str::to_owned).map_err(str::to_owned)
        }
    }

    const USER: Reply = Ok(r#"{"login": "octocat", "id": 1}"#);

    fn fake(replies: &[Reply]) -> FakeGh {
        let gh = FakeGh::default();
        gh.replies.borrow_mut().extend(replies);
        gh
    }

    fn repo() -> Repo {
        Repo {
            owner: "my-org".into(),
            name: "widget".into(),
        }
    }

    fn reviews(gh: &FakeGh) -> GhReviews<&FakeGh> {
        GhReviews::new(gh, repo()).expect("logged in")
    }

    /// The arguments of call `index`, joined for comparison.
    fn args(gh: &FakeGh, index: usize) -> String {
        gh.calls.borrow()[index].0.join(" ")
    }

    #[test]
    fn acts_as_the_login_gh_reports() {
        let gh = fake(&[USER]);
        assert_eq!(reviews(&gh).acting_login(), "octocat");
        assert_eq!(args(&gh, 0), "user");
    }

    #[test]
    fn a_gh_login_is_a_person_not_the_role() {
        let gh = fake(&[Ok(r#"{"login":"octocat"}"#)]);
        assert_eq!(reviews(&gh).acting_as(), ActingAs::Person);
    }

    #[test]
    fn a_gh_login_resolves_threads_itself() {
        let gh = fake(&[USER]);
        assert_eq!(reviews(&gh).thread_resolution(), ThreadResolution::Resolves);
    }

    #[test]
    fn a_failing_login_lookup_is_an_error() {
        for reply in [
            Err("gh: To get started with GitHub CLI, please run: gh auth login"),
            Ok("{}"),
            Ok("<html>"),
        ] {
            let gh = fake(&[reply]);
            let error = GhReviews::new(&gh, repo()).err().expect("an error");
            assert!(error.contains("login"), "{error}");
        }
    }

    #[test]
    fn reads_the_pull_request_from_a_fixed_endpoint() {
        let body = r#"{"head": {"sha": "abc123"}, "user": {"login": "octocat"}}"#;
        let gh = fake(&[USER, Ok(body)]);
        let pull = reviews(&gh).pull_request(7).unwrap();
        assert_eq!(pull.head_sha, "abc123");
        assert_eq!(args(&gh, 1), "repos/my-org/widget/pulls/7");
    }

    #[test]
    fn reads_the_diff_with_the_diff_media_type() {
        let gh = fake(&[USER, Ok("diff --git a/f b/f\n")]);
        assert_eq!(reviews(&gh).diff(7).unwrap(), "diff --git a/f b/f\n");
        assert_eq!(
            args(&gh, 1),
            "-H Accept: application/vnd.github.diff repos/my-org/widget/pulls/7"
        );
    }

    #[test]
    fn lists_threads_through_graphql_with_the_query_on_stdin() {
        let empty = r#"{"data": {"repository": {"pullRequest": {"reviewThreads":
            {"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": []}}}}}"#;
        let gh = fake(&[USER, Ok(empty)]);
        assert!(reviews(&gh).unresolved_threads(7).unwrap().is_empty());
        assert_eq!(args(&gh, 1), "graphql --input -");
        assert!(
            gh.calls.borrow()[1]
                .1
                .as_deref()
                .unwrap()
                .contains(r#""number":7"#)
        );
    }

    #[test]
    fn posts_the_review_as_json_on_stdin() {
        let gh = fake(&[USER, Ok(r#"{"html_url": "https://example.test/r/1"}"#)]);
        let post = ReviewPost {
            event: ReviewEvent::Comment,
            commit_sha: "abc123",
            body: "Summary.",
            comments: &[],
        };
        assert_eq!(
            reviews(&gh).post_review(7, &post).unwrap(),
            "https://example.test/r/1"
        );
        assert_eq!(
            args(&gh, 1),
            "--method POST repos/my-org/widget/pulls/7/reviews --input -"
        );
        let stdin = gh.calls.borrow()[1].1.clone().unwrap();
        assert!(stdin.contains(r#""commit_id":"abc123""#) && stdin.contains("Summary."));
    }

    #[test]
    fn resolves_a_thread_through_graphql() {
        let done =
            r#"{"data": {"resolveReviewThread": {"thread": {"id": "T1", "isResolved": true}}}}"#;
        let gh = fake(&[USER, Ok(done)]);
        reviews(&gh).resolve_thread("T1").unwrap();
        assert_eq!(args(&gh, 1), "graphql --input -");
        assert!(
            gh.calls.borrow()[1]
                .1
                .as_deref()
                .unwrap()
                .contains(r#""thread":"T1""#)
        );
    }

    #[test]
    fn gh_failures_name_what_failed_and_what_gh_said() {
        let post = ReviewPost {
            event: ReviewEvent::Comment,
            commit_sha: "abc123",
            body: "x",
            comments: &[],
        };
        let broken = || fake(&[USER, Err("gh: Not Found (HTTP 404)")]);
        let (a, b, c, d, e) = (broken(), broken(), broken(), broken(), broken());
        let errors = [
            ("pull request", reviews(&a).pull_request(7).unwrap_err()),
            ("diff", reviews(&b).diff(7).unwrap_err()),
            (
                "review threads",
                reviews(&c).unresolved_threads(7).unwrap_err(),
            ),
            (
                "post",
                match reviews(&d).post_review(7, &post).unwrap_err() {
                    PostError::Unknown(message) => message,
                    PostError::Refused(message) => panic!("gh failures are unknown: {message}"),
                },
            ),
            ("resolve", reviews(&e).resolve_thread("T1").unwrap_err()),
        ];
        for (what, error) in errors {
            assert!(
                error.contains(what) && error.contains("Not Found"),
                "{what}: {error}"
            );
        }
    }
}
