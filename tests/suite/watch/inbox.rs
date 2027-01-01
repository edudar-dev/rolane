use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use crate::support::memory_store::MemoryStore;
use crate::support::test_key;
use rolane::config::{Provider, Repo, Role};
use rolane::forge::http::{Headers, Http, Method, Request, Response};
use rolane::secrets::SecretStore;
use rolane::watch::inbox::{Failure, GithubInbox, Inbox, Polled};

const INSTALLATION: &str = r#"{"id": 5, "permissions": {"issues": "write"}}"#;
const MINTED: &str = r#"{"token": "not-a-real-token"}"#;
const PAGE_SIZE: usize = 100;
const SINCE: &str = "2026-01-02T00:00:00Z";

#[derive(Default)]
struct Wire {
    replies: RefCell<VecDeque<(u16, String, Headers)>>,
    sent: RefCell<Vec<String>>,
}

#[derive(Clone, Default)]
struct FakeHttp(Rc<Wire>);

impl Http for FakeHttp {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let line = match &request.method {
            Method::Get => format!("GET {}", request.path),
            Method::GetIfChanged(tag) => format!("GET {} unless {tag}", request.path),
            Method::GetDiff => format!("GET-DIFF {}", request.path),
            Method::Post(body) => format!("POST {} {body}", request.path),
        };
        self.0.sent.borrow_mut().push(line);
        let (status, body, headers) = self.0.replies.borrow_mut().pop_front().expect("a reply");
        Ok(Response {
            status,
            body,
            headers,
        })
    }
}

impl FakeHttp {
    fn answers(&self, status: u16, body: &str) -> &Self {
        self.answers_with(status, body, Headers::default())
    }

    fn answers_with(&self, status: u16, body: &str, headers: Headers) -> &Self {
        let reply = (status, body.to_owned(), headers);
        self.0.replies.borrow_mut().push_back(reply);
        self
    }

    fn installed(&self) -> &Self {
        self.answers(200, INSTALLATION).answers(201, MINTED)
    }

    /// The requests sent so far, which are then forgotten.
    fn sent(&self) -> Vec<String> {
        self.0.sent.take()
    }
}

thread_local! {
    static CLOCK_SECONDS: Cell<u64> = const { Cell::new(1_700_000_000) };
}

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(CLOCK_SECONDS.get())
}

fn inbox() -> (GithubInbox<FakeHttp>, FakeHttp) {
    let keys = MemoryStore::default();
    keys.set("implementer", &test_key::generate().pem).unwrap();
    let role = Role {
        provider: Provider::Github,
        app_id: 123,
        slug: "old-name".into(),
        bot_user_id: 1,
    };
    let http = FakeHttp::default();
    let inbox = GithubInbox::new("implementer", &role, &keys, http.clone(), now);
    (inbox.unwrap(), http)
}

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

fn page(comments: usize, created_at: &str) -> String {
    let comment = serde_json::json!({
        "id": 1, "body": "hello", "created_at": created_at,
        "html_url": "https://github.com/my-org/widget/issues/7#issuecomment-1",
        "issue_url": "https://api.github.com/repos/my-org/widget/issues/7",
        "user": {"login": "octocat", "type": "User"},
    });
    serde_json::Value::from(vec![comment; comments]).to_string()
}

fn count(polled: Result<Polled, Failure>) -> usize {
    match polled {
        Ok(Polled::Comments(comments)) => comments.len(),
        other => panic!("no comments: {other:?}"),
    }
}

fn tagged() -> Headers {
    Headers {
        etag: Some("\"v1\"".into()),
        ..Headers::default()
    }
}

#[test]
fn the_name_comes_from_github_and_not_from_the_config() {
    let (mut inbox, http) = inbox();
    http.answers(200, r#"{"slug": "new-name"}"#);
    assert_eq!(inbox.bot_name(), Ok("new-name".to_owned()));
    assert_eq!(inbox.bot_name(), Ok("new-name".to_owned()));
    assert_eq!(http.sent(), ["GET app"]);
}

#[test]
fn a_second_look_reuses_the_token_and_asks_only_for_changes() {
    let (mut inbox, http) = inbox();
    http.installed()
        .answers_with(200, &page(1, SINCE), tagged())
        .answers(304, "");
    assert_eq!(count(inbox.comments(&widget(), Some(SINCE))), 1);
    http.sent();
    let second = inbox.comments(&widget(), Some(SINCE));
    assert_eq!(second, Ok(Polled::Unchanged));
    let sent = http.sent();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].ends_with("unless \"v1\""), "{sent:?}");
}

#[test]
fn another_starting_time_is_asked_for_in_full() {
    let (mut inbox, http) = inbox();
    http.installed()
        .answers_with(200, &page(1, SINCE), tagged())
        .answers(200, "[]");
    count(inbox.comments(&widget(), Some(SINCE)));
    http.sent();
    count(inbox.comments(&widget(), Some("2026-01-03T00:00:00Z")));
    assert!(!http.sent()[0].contains("unless"));
}

#[test]
fn full_pages_are_followed_until_the_starting_time() {
    let (mut inbox, http) = inbox();
    http.installed()
        .answers(200, &page(PAGE_SIZE, SINCE))
        .answers(200, &page(PAGE_SIZE, "2026-01-01T00:00:00Z"));
    let found = count(inbox.comments(&widget(), Some(SINCE)));
    assert_eq!(found, 2 * PAGE_SIZE);
}

#[test]
fn a_failed_later_page_is_asked_for_again_without_the_tag() {
    let (mut inbox, http) = inbox();
    http.installed()
        .answers_with(200, &page(PAGE_SIZE, SINCE), tagged())
        .answers(500, "")
        .answers(200, "[]");
    assert!(inbox.comments(&widget(), Some(SINCE)).is_err());
    http.sent();
    count(inbox.comments(&widget(), Some(SINCE)));
    assert!(!http.sent()[0].contains("unless"));
}

#[test]
fn after_a_rate_limited_post_the_listing_is_asked_for_without_the_tag() {
    let (mut inbox, http) = inbox();
    http.installed().answers_with(200, "[]", tagged());
    count(inbox.comments(&widget(), Some(SINCE)));
    let headers = Headers {
        retry_after: Some(120),
        ..Headers::default()
    };
    http.answers_with(403, "", headers).answers(200, "[]");
    assert!(inbox.reply(&widget(), 7, "hello").is_err());
    http.sent();
    count(inbox.comments(&widget(), Some(SINCE)));
    assert!(!http.sent()[0].contains("unless"));
}

#[test]
fn without_a_starting_time_one_page_is_enough() {
    let (mut inbox, http) = inbox();
    http.installed().answers(200, &page(PAGE_SIZE, SINCE));
    assert_eq!(count(inbox.comments(&widget(), None)), PAGE_SIZE);
}

#[test]
fn a_repository_without_the_app_is_not_asked_again_for_a_while() {
    let (mut inbox, http) = inbox();
    http.answers(404, "").answers(200, r#"{"id": 123}"#);
    for _ in 0..2 {
        let polled = inbox.comments(&widget(), None);
        assert_eq!(polled, Ok(Polled::NotInstalled));
    }
    assert_eq!(http.sent().len(), 2);
}

#[test]
fn a_token_near_the_end_of_its_hour_is_replaced() {
    let (mut inbox, http) = inbox();
    http.installed().answers(200, "[]");
    count(inbox.comments(&widget(), None));
    CLOCK_SECONDS.set(CLOCK_SECONDS.get() + 55 * 60);
    http.sent();
    http.installed().answers(200, "[]");
    count(inbox.comments(&widget(), None));
    assert_eq!(http.sent().len(), 3);
}

#[test]
fn a_refused_token_is_replaced_once_before_giving_up() {
    let (mut inbox, http) = inbox();
    http.installed()
        .answers(401, "")
        .installed()
        .answers(200, "[]");
    assert_eq!(count(inbox.comments(&widget(), None)), 0);
    http.answers(401, "").installed().answers(401, "");
    let refused = inbox.comments(&widget(), None);
    assert!(
        matches!(refused, Err(Failure::Unauthorized(_))),
        "{refused:?}"
    );
}

#[test]
fn refused_app_credentials_are_reported_as_such() {
    let (mut inbox, http) = inbox();
    http.answers(401, r#"{"message": "Bad credentials"}"#);
    let refused = inbox.comments(&widget(), None);
    assert!(
        matches!(&refused, Err(Failure::Unauthorized(why)) if why.contains("Bad credentials")),
        "{refused:?}"
    );
}

#[test]
fn an_app_id_github_does_not_know_counts_as_refused_credentials() {
    let unknown = r#"{"message": "Integration not found"}"#;
    let (mut inbox, http) = inbox();
    http.answers(404, unknown);
    let name = inbox.bot_name();
    assert!(matches!(name, Err(Failure::Unauthorized(_))), "{name:?}");
    http.answers(404, unknown).answers(404, unknown);
    let listed = inbox.comments(&widget(), None);
    assert!(
        matches!(listed, Err(Failure::Unauthorized(_))),
        "{listed:?}"
    );
}

#[test]
fn a_rate_limit_asks_for_a_pause() {
    let (mut inbox, http) = inbox();
    let headers = Headers {
        retry_after: Some(120),
        ..Headers::default()
    };
    http.installed().answers_with(403, "", headers);
    assert_eq!(
        inbox.comments(&widget(), None),
        Err(Failure::Limited(Some(Duration::from_secs(120))))
    );
}

#[test]
fn a_failure_of_one_repository_is_only_that() {
    let (mut inbox, http) = inbox();
    http.installed().answers(500, "");
    let failed = inbox.comments(&widget(), None);
    assert!(matches!(failed, Err(Failure::Other(_))), "{failed:?}");
}

#[test]
fn reacts_and_replies_with_the_repository_token() {
    let (mut inbox, http) = inbox();
    http.installed().answers(201, "{}").answers(201, "{}");
    assert_eq!(inbox.react(&widget(), 11), Ok(()));
    assert_eq!(inbox.reply(&widget(), 7, "Planning."), Ok(()));
    let sent = http.sent();
    assert_eq!(
        sent[2..],
        [
            r#"POST repos/my-org/widget/issues/comments/11/reactions {"content":"eyes"}"#,
            r#"POST repos/my-org/widget/issues/7/comments {"body":"Planning."}"#,
        ]
    );
}
