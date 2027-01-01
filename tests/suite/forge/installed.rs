use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Deref;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use crate::support::memory_store::MemoryStore;
use crate::support::test_key;
use rolane::cli::ReviewEvent;
use rolane::config::{Provider, Repo, Role};
use rolane::forge::ThreadResolver;
use rolane::forge::Token;
use rolane::forge::answers::{ContentsGrant, Installation};
use rolane::forge::github::Github;
use rolane::forge::http::{Http, Method, Request, Response};
use rolane::forge::installed::InstalledReviews;
use rolane::review::input::ReviewInput;
use rolane::review::submit::prepare_plan;
use rolane::review::{
    PostError, PullRequestReviews, Request as ReviewRequest, ReviewPost, ThreadResolution,
    UnresolvedPolicy,
};
use rolane::secrets::SecretStore;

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
            Method::Get | Method::GetIfChanged(_) => format!("GET {}", request.path),
            Method::GetDiff => format!("GET-DIFF {}", request.path),
            Method::Post(body) => format!("POST {} {body}", request.path),
        };
        let bearer = request.bearer.expect("a bearer").expose().to_owned();
        self.sent.borrow_mut().push((line, bearer));
        let (status, body) = self.replies.borrow_mut().pop_front().expect("a reply")?;
        Ok(Response {
            status,
            body: body.to_owned(),
            headers: Default::default(),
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
fn renamed_app_guardrails_recognise_its_threads_and_pull_requests() {
    let keys = MemoryStore::default();
    keys.set("reviewer", &test_key::generate().pem).unwrap();
    let role = Role {
        provider: Provider::Github,
        app_id: 123456,
        slug: "myname-reviewer".into(),
        bot_user_id: 123456789,
    };
    let app_http = FakeHttp::default();
    app_http
        .replies
        .borrow_mut()
        .push_back(Ok((200, r#"{"id": 123456, "slug": "renamed-reviewer"}"#)));
    let now = || SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let github = Github::new("reviewer", &role, &keys, app_http, now).unwrap();
    let slug = github.app_slug().unwrap();
    assert_eq!(slug, "renamed-reviewer");

    let repo = Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    };
    let make_request = |event| ReviewRequest {
        pr: 7,
        head: "0123456789abcdef0123456789abcdef01234567".into(),
        event,
        unresolved: UnresolvedPolicy::Block,
        mode: rolane::review::Mode::DryRun,
        input: ReviewInput {
            body: "Looks good.".into(),
            comments: Vec::new(),
            resolve_thread_ids: Vec::new(),
        },
    };
    let pr_json = r#"{"head": {"sha": "0123456789abcdef0123456789abcdef01234567"}, "user": {"login": "renamed-reviewer[bot]"}}"#;
    let renamed_thread = r#"{"data": {"repository": {"pullRequest": {"reviewThreads": {
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [{
            "id": "PRRT_renamed",
            "isResolved": false,
            "isOutdated": false,
            "path": "src/lib.rs",
            "line": 3,
            "originalLine": 3,
            "comments": {"nodes": [{"url": "https://example.test/c", "body": "fix", "author": {"login": "renamed-reviewer"}}]},
            "opening": {"nodes": [{"author": {"login": "renamed-reviewer"}}]}
        }]
    }}}}}"#;
    let old_name_thread = r#"{"data": {"repository": {"pullRequest": {"reviewThreads": {
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [{
            "id": "PRRT_old",
            "isResolved": false,
            "isOutdated": false,
            "path": "src/lib.rs",
            "line": 3,
            "originalLine": 3,
            "comments": {"nodes": [{"url": "https://example.test/c", "body": "fix", "author": {"login": "myname-reviewer"}}]},
            "opening": {"nodes": [{"author": {"login": "myname-reviewer"}}]}
        }]
    }}}}}"#;

    let blocked_http = FakeHttp::default();
    blocked_http
        .replies
        .borrow_mut()
        .extend([Ok((200, pr_json)), Ok((200, renamed_thread))]);
    let blocked = InstalledReviews::new(
        blocked_http,
        Token::new(FAKE_TOKEN.into()),
        None,
        repo.clone(),
        &slug,
    );
    let error = prepare_plan(&blocked, &make_request(ReviewEvent::Approve)).unwrap_err();
    assert!(
        error.contains("PRRT_renamed") && error.contains("renamed-reviewer[bot]"),
        "{error}"
    );

    let own_pr_http = FakeHttp::default();
    own_pr_http.replies.borrow_mut().extend([
        Ok((200, pr_json)),
        Ok((200, old_name_thread)),
        Ok((200, "diff --git a/f b/f\n")),
    ]);
    let own_pr = InstalledReviews::new(
        own_pr_http,
        Token::new(FAKE_TOKEN.into()),
        None,
        repo,
        &slug,
    );
    let plan = prepare_plan(&own_pr, &make_request(ReviewEvent::Approve)).unwrap();
    assert_eq!(plan.event, ReviewEvent::Comment);
    assert!(
        plan.notices
            .iter()
            .any(|notice| notice.contains("renamed-reviewer[bot]")
                && notice.contains("own pull request")),
        "{:?}",
        plan.notices
    );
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

const FAKE_JWT: &str = "not-a-real-jwt";
const WRITE_TOKEN: &str = "not-a-real-write-token";
const MINTED: Reply = Ok((201, r#"{"token": "not-a-real-write-token"}"#));
const RESOLVED: Reply = Ok((
    200,
    r#"{"data": {"resolveReviewThread": {"thread": {"id": "T1", "isResolved": true}}}}"#,
));

/// A backend for an app that was granted Contents: write.
fn resolving(replies: &[Reply]) -> Fixture {
    let http = FakeHttp::default();
    http.replies.borrow_mut().extend(replies);
    let sent = Rc::clone(&http.sent);
    let installation = Installation {
        id: 42,
        contents: ContentsGrant::Writable(Default::default()),
    };
    let jwt = Token::new(FAKE_JWT.into());
    let resolver = ThreadResolver::for_installation(jwt, &installation, "widget");
    let repo = Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    };
    let reviews = InstalledReviews::new(
        http,
        Token::new(FAKE_TOKEN.into()),
        resolver,
        repo,
        "myname-reviewer",
    );
    Fixture { reviews, sent }
}

#[test]
fn resolves_threads_with_one_token_minted_for_that_alone() {
    let reviews = resolving(&[MINTED, RESOLVED, RESOLVED]);
    reviews.resolve_thread("T1").unwrap();
    reviews.resolve_thread("T2").unwrap();
    let sent = reviews.sent.borrow();
    let mint = r#"POST app/installations/42/access_tokens {"permissions":{"contents":"write","pull_requests":"write"},"repositories":["widget"]}"#;
    assert_eq!((sent[0].0.as_str(), sent[0].1.as_str()), (mint, FAKE_JWT));
    assert!(sent[1].0.contains(r#""thread":"T1""#) && sent[2].0.contains(r#""thread":"T2""#));
    assert_eq!([&sent[1].1, &sent[2].1], [WRITE_TOKEN, WRITE_TOKEN]);
    assert_eq!(sent.len(), 3);
}

#[test]
fn reading_and_posting_never_use_the_write_token() {
    let reviews = resolving(&[
        Ok((200, "diff --git a/f b/f\n")),
        Ok((200, r#"{"html_url": "https://example.test/r/1"}"#)),
    ]);
    reviews.diff(7).unwrap();
    let post = ReviewPost {
        event: ReviewEvent::Comment,
        commit_sha: "abc123",
        body: "x",
        comments: &[],
    };
    reviews.post_review(7, &post).unwrap();
    let sent = reviews.sent.borrow();
    assert!(sent.iter().all(|(_, bearer)| bearer == FAKE_TOKEN));
    assert_eq!(sent.len(), 2);
}

#[test]
fn a_failed_mint_is_not_retried_for_every_thread() {
    let reviews = resolving(&[Ok((422, r#"{"message": "Unprocessable"}"#))]);
    for thread in ["T1", "T2"] {
        let error = reviews.resolve_thread(thread).unwrap_err();
        assert!(error.contains(thread) && error.contains("422"), "{error}");
        assert!(!error.contains(FAKE_JWT), "{error}");
    }
    assert_eq!(sent(&reviews).len(), 1);
}

#[test]
fn resolves_threads_only_when_the_app_was_granted_it() {
    assert_eq!(
        reviews(&[]).thread_resolution(),
        ThreadResolution::LeftToMaintainer
    );
    assert_eq!(
        resolving(&[]).thread_resolution(),
        ThreadResolution::Resolves
    );
}

#[test]
fn without_the_permission_nothing_is_sent_to_resolve() {
    let reviews = reviews(&[]);
    let error = reviews.resolve_thread("T1").unwrap_err();
    assert!(error.contains("Contents: write"), "{error}");
    assert!(sent(&reviews).is_empty());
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
            match reviews(&[failure()]).post_review(7, &post).unwrap_err() {
                PostError::Refused(message) | PostError::Unknown(message) => message,
            },
        ),
        (
            "resolve",
            resolving(&[MINTED, Err("connection reset")])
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
        assert!(!error.contains(WRITE_TOKEN), "{what}: {error}");
    }
}
