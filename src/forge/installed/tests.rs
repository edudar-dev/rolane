use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Deref;
use std::rc::Rc;

use super::Token;
use super::http::{Http, Method, Request, Response};
use super::installed::InstalledReviews;
use crate::cli::ReviewEvent;
use crate::config::Repo;
use crate::review::{PostError, PullRequestReviews, ReviewPost};

const FAKE_TOKEN: &str = "not-a-real-token";
type Reply = Result<(u16, &'static str), &'static str>;

#[derive(Default)]
struct FakeHttp {
    replies: RefCell<VecDeque<Reply>>,
    sent: Rc<RefCell<Vec<(String, String)>>>,
}

impl Http for FakeHttp {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let line = match &request.method {
            Method::Get => format!("GET {}", request.path),
            Method::GetDiff => format!("GET-DIFF {}", request.path),
            Method::Post(body) => format!("POST {} {body}", request.path),
        };
        let bearer = request.bearer.expect("a bearer").expose().to_owned();
        self.sent.borrow_mut().push((line, bearer));
        let (status, body) = self.replies.borrow_mut().pop_front().expect("a reply")?;
        Ok(Response {
            status,
            body: body.to_owned(),
        })
    }
}

struct Fixture {
    reviews: InstalledReviews<FakeHttp>,
    sent: Rc<RefCell<Vec<(String, String)>>>,
}

impl Deref for Fixture {
    type Target = InstalledReviews<FakeHttp>;
    fn deref(&self) -> &Self::Target {
        &self.reviews
    }
}

fn reviews(replies: &[Reply]) -> Fixture {
    let http = FakeHttp::default();
    http.replies.borrow_mut().extend(replies);
    let sent = Rc::clone(&http.sent);
    let repo = Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    };
    let token = Token::new(FAKE_TOKEN.into());
    let reviews = InstalledReviews::new(http, token, None, repo, "myname-reviewer");
    Fixture { reviews, sent }
}

fn sent(reviews: &Fixture) -> Vec<String> {
    reviews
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
    let sent = reviews.sent.borrow();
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
fn a_refused_post_is_known_and_a_lost_answer_is_not() {
    let post = ReviewPost {
        event: ReviewEvent::Comment,
        commit_sha: "abc123",
        body: "x",
        comments: &[],
    };
    let refused = reviews(&[Ok((422, r#"{"message": "Unprocessable"}"#))]);
    assert!(matches!(
        refused.post_review(7, &post),
        Err(PostError::Refused(_))
    ));
    let lost = reviews(&[Err("timed out")]);
    assert!(matches!(
        lost.post_review(7, &post),
        Err(PostError::Unknown(_))
    ));
}
