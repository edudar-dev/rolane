use std::cell::RefCell;
use std::collections::VecDeque;

use rolane::cli::ReviewEvent;
use rolane::config::Repo;
use rolane::forge::GhApi;
use rolane::forge::gh_reviews::GhReviews;
use rolane::review::{ActingAs, PostError, PullRequestReviews, ReviewPost, ThreadResolution};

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
    let done = r#"{"data": {"resolveReviewThread": {"thread": {"id": "T1", "isResolved": true}}}}"#;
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
