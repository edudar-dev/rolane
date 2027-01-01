use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Deref;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use crate::support::memory_store::MemoryStore;
use crate::support::test_key;
use rolane::config::{Provider, Repo, Role};
use rolane::forge::app_jwt::AppKey;
use rolane::forge::github::Github;
use rolane::forge::http::{Http, Method, Request, Response};
use rolane::forge::{Access, Forge, ReviewThreads, Token};
use rolane::secrets::{Secret, SecretStore};

const APP_ID: u64 = 123456;
const FAKE_TOKEN: &str = "not-a-real-token";
type Reply<'a> = Result<(u16, &'a str), &'a str>;

#[derive(Default)]
struct FakeHttp {
    replies: RefCell<VecDeque<Result<(u16, String), String>>>,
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
            body,
            headers: Default::default(),
        })
    }
}
struct Fixture {
    github: Github<FakeHttp>,
    sent: Rc<RefCell<Vec<(String, String)>>>,
}
impl Deref for Fixture {
    type Target = Github<FakeHttp>;
    fn deref(&self) -> &Self::Target {
        &self.github
    }
}
fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
}
fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

fn page(id: &str, resolved: bool, next: Option<&str>) -> String {
    let thread = serde_json::json!({
        "id": id, "isResolved": resolved, "isOutdated": false,
        "path": "src/lib.rs", "line": 3, "originalLine": 3,
        "comments": {"nodes": [{"url": "u", "body": "b", "author": {"login": "octocat"}}]},
        "opening": {"nodes": [{"author": {"login": "octocat"}}]},
    });
    let threads = serde_json::json!({
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
        "nodes": [thread],
    });
    let data = serde_json::json!({"repository": {"pullRequest": {"reviewThreads": threads}}});
    serde_json::json!({ "data": data }).to_string()
}

fn github(pem: &Secret, replies: &[Reply<'_>]) -> Fixture {
    let keys = MemoryStore::default();
    keys.set("reviewer", pem).unwrap();
    let http = FakeHttp::default();
    http.replies
        .borrow_mut()
        .extend(replies.iter().map(|reply| {
            reply
                .as_ref()
                .map(|(status, body)| (*status, (*body).to_owned()))
                .map_err(|error| (*error).to_owned())
        }));
    let sent = Rc::clone(&http.sent);
    let github = Github::new("reviewer", &role(), &keys, http, now).unwrap();
    Fixture { github, sent }
}

fn github_with(replies: &[Reply<'_>]) -> Fixture {
    github(&test_key::generate().pem, replies)
}

fn role() -> Role {
    Role {
        provider: Provider::Github,
        app_id: APP_ID,
        slug: "myname-reviewer".into(),
        bot_user_id: 123456789,
    }
}

fn access(replies: &[Reply<'_>]) -> (Result<Access, String>, Vec<String>) {
    let github = github(&test_key::generate().pem, replies);
    let outcome = github.access(&widget());
    let sent = github
        .sent
        .borrow()
        .iter()
        .map(|(line, _)| line.clone())
        .collect();
    (outcome, sent)
}

const LOOKUP: &str = "GET repos/my-org/widget/installation";
const FOUND: Reply<'static> = Ok((
    200,
    r#"{"id": 42, "permissions": {"contents": "read", "pull_requests": "write"}}"#,
));
const FOUND_WRITABLE: Reply<'static> = Ok((
    200,
    r#"{"id": 42, "permissions": {"contents": "write", "pull_requests": "write"}}"#,
));
const MISSING: Reply<'static> = Ok((404, r#"{"message": "Not Found"}"#));
const KNOWN_APP: Reply<'static> = Ok((200, r#"{"id": 123456}"#));
const MINTED: Reply<'static> = Ok((201, r#"{"token": "not-a-real-token"}"#));

#[test]
fn threads_are_collected_across_pages_as_the_given_token() {
    let (first, second) = (page("T1", false, Some("c1")), page("T2", true, None));
    let github = github_with(&[Ok((200, &first)), Ok((200, &second))]);
    let token = Token::new(FAKE_TOKEN.into());
    let threads = github.unresolved_threads(&token, &widget(), 15).unwrap();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].thread_id, "T1");
    let sent = github.sent.borrow();
    assert_eq!(sent.len(), 2);
    assert!(
        sent.iter()
            .all(|(line, bearer)| { line.starts_with("POST graphql ") && bearer == FAKE_TOKEN })
    );
    assert!(!sent[0].0.contains("c1") && sent[1].0.contains(r#""after":"c1""#));
}

#[test]
fn repeated_cursor_stops_instead_of_looping() {
    let looping = page("T1", false, Some("c1"));
    let github = github_with(&[
        Ok((200, &looping)),
        Ok((200, &looping)),
        Ok((200, &looping)),
    ]);
    let token = Token::new(FAKE_TOKEN.into());
    let error = github
        .unresolved_threads(&token, &widget(), 15)
        .unwrap_err();
    assert!(error.contains("repeated"), "{error}");
}

#[test]
fn failed_listing_names_the_pull_request_and_never_the_token() {
    for reply in [
        Ok((401, "")),
        Err("connection reset"),
        Ok((200, r#"{"errors": [{"message": "x"}]}"#)),
    ] {
        let github = github_with(&[reply]);
        let token = Token::new(FAKE_TOKEN.into());
        let error = github
            .unresolved_threads(&token, &widget(), 15)
            .unwrap_err();
        assert!(error.contains("my-org/widget#15"), "{reply:?}: {error}");
        assert!(!error.contains(FAKE_TOKEN), "{error}");
    }
}

#[test]
fn reply_posts_the_body_to_the_thread() {
    let created = Ok((
        200,
        r#"{"data": {"addPullRequestReviewThreadReply":
        {"comment": {"id": "C1", "url": "https://example.test/C1"}}}}"#,
    ));
    let github = github_with(&[created]);
    let token = Token::new(FAKE_TOKEN.into());
    let reply = github.reply(&token, "T1", "Fixed in abc1234.").unwrap();
    assert_eq!(reply.comment_id, "C1");
    let sent = github.sent.borrow();
    assert!(sent[0].0.starts_with("POST graphql "), "{}", sent[0].0);
    assert!(sent[0].0.contains(r#""thread":"T1""#) && sent[0].0.contains("Fixed in abc1234."));
    assert_eq!(sent[0].1, FAKE_TOKEN);
}

#[test]
fn failed_reply_is_an_error() {
    let github = github_with(&[Ok((200, r#"{"errors": [{"message": "no such thread"}]}"#))]);
    let token = Token::new(FAKE_TOKEN.into());
    let error = github.reply(&token, "T1", "x").unwrap_err();
    assert!(error.contains("no such thread"), "{error}");
}

#[test]
fn installed_repository_gets_a_token_limited_to_it() {
    let (outcome, sent) = access(&[FOUND, MINTED]);
    let Ok(Access::Installed(token, None)) = outcome else {
        panic!("expected a token, got {outcome:?}");
    };
    assert_eq!(token.expose(), FAKE_TOKEN);
    let mint = r#"POST app/installations/42/access_tokens {"repositories":["widget"]}"#;
    assert_eq!(sent, [LOOKUP, mint]);
}

#[test]
fn writable_contents_still_give_a_token_that_only_reads_them() {
    let (outcome, sent) = access(&[FOUND_WRITABLE, MINTED]);
    assert!(
        matches!(outcome, Ok(Access::Installed(_, Some(_)))),
        "{outcome:?}"
    );
    let mint = r#"POST app/installations/42/access_tokens {"permissions":{"contents":"read","pull_requests":"write"},"repositories":["widget"]}"#;
    assert_eq!(sent, [LOOKUP, mint]);
}

#[test]
fn access_debug_shows_neither_the_token_nor_the_app_jwt() {
    let (outcome, _) = access(&[FOUND_WRITABLE, MINTED]);
    let shown = format!("{outcome:?}");
    assert!(
        !shown.contains(FAKE_TOKEN) && !shown.contains("eyJ"),
        "{shown}"
    );
    assert!(shown.contains("ThreadResolver"), "{shown}");
}

#[test]
fn every_call_looks_up_the_installation_as_the_app() {
    let pem = test_key::generate().pem;
    let github = github(&pem, &[FOUND, MINTED, MISSING, KNOWN_APP]);
    github.access(&widget()).unwrap();
    github.access(&widget()).unwrap();

    // RS256 signatures are deterministic, so the same key and clock give this JWT.
    let jwt = AppKey::new(APP_ID, &pem).unwrap().sign(now()).unwrap();
    let sent = github.sent.borrow();
    assert_eq!(sent.len(), 4);
    assert!(sent.iter().all(|(_, bearer)| bearer == jwt.expose()));
    assert_eq!([&sent[0].0, &sent[2].0], [LOOKUP, LOOKUP]);
}

#[test]
fn lookup_404_for_a_known_app_means_not_installed() {
    let (outcome, sent) = access(&[MISSING, KNOWN_APP]);
    assert!(matches!(outcome, Ok(Access::NotInstalled)), "{outcome:?}");
    assert_eq!(sent, [LOOKUP, "GET app"]);
}

#[test]
fn lookup_404_for_an_unconfirmed_app_is_an_error() {
    for reply in [
        Ok((404, r#"{"message": "Integration not found"}"#)),
        Ok((401, "")),
        Ok((200, r#"{"id": 1}"#)),
        Err("connection reset"),
    ] {
        let (outcome, sent) = access(&[MISSING, reply]);
        let error = outcome.expect_err("an error");
        assert!(error.contains("`app_id`"), "{reply:?}: {error}");
        assert!(error.contains("role `reviewer`"), "{reply:?}: {error}");
        assert!(error.contains("my-org/widget"), "{reply:?}: {error}");
        assert_eq!(sent, [LOOKUP, "GET app"], "{reply:?}");
    }
}

#[test]
fn failed_lookup_is_an_error_and_mints_nothing() {
    for reply in [Ok((401, "")), Err("connection refused")] {
        let (outcome, sent) = access(&[reply]);
        let error = outcome.expect_err("an error");
        assert!(error.contains("look up"), "{reply:?}: {error}");
        assert!(error.contains("my-org/widget"), "{reply:?}: {error}");
        assert_eq!(sent, [LOOKUP], "{reply:?}");
    }
}

#[test]
fn failed_minting_is_an_error_even_on_404() {
    for reply in [Ok((404, "")), Err("connection reset")] {
        let (outcome, _) = access(&[FOUND, reply]);
        let error = outcome.expect_err("an error");
        assert!(error.contains("mint"), "{reply:?}: {error}");
        assert!(error.contains("my-org/widget"), "{reply:?}: {error}");
    }
}

#[test]
fn app_slug_reads_the_current_name_not_the_configured_one() {
    let pem = test_key::generate().pem;
    let github = github(
        &pem,
        &[Ok((200, r#"{"id": 123456, "slug": "renamed-reviewer"}"#))],
    );
    let jwt = AppKey::new(APP_ID, &pem).unwrap().sign(now()).unwrap();
    assert_eq!(github.app_slug(), Ok("renamed-reviewer".to_owned()));
    let sent = github.sent.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (sent[0].0.as_str(), sent[0].1.as_str()),
        ("GET app", jwt.expose())
    );
}

#[test]
fn app_slug_fails_loudly_on_error_or_empty_slug() {
    for reply in [
        Ok((401, r#"{"message": "Bad credentials"}"#)),
        Ok((200, r#"{"id": 123456, "slug": ""}"#)),
        Err("connection reset"),
    ] {
        let github = github_with(&[reply]);
        let error = github.app_slug().unwrap_err();
        assert!(error.contains("app's name"), "{reply:?}: {error}");
    }
}

#[test]
fn missing_or_invalid_key_is_an_error_naming_the_role() {
    let keys = MemoryStore::default();
    let new = |keys: &MemoryStore| {
        Github::new("reviewer", &role(), keys, FakeHttp::default(), now)
            .err()
            .expect("an error")
    };
    assert!(new(&keys).contains("no private key for role `reviewer`"));
    keys.set("reviewer", &Secret::new(b"not-a-real-key".to_vec()))
        .unwrap();
    assert!(new(&keys).contains("key for role `reviewer` is not an RSA"));
}
