use std::cell::RefCell;
use std::collections::VecDeque;

use std::ops::Deref;
use std::rc::Rc;

use rolane::forge::http::{Http, Method, Request, Response};
use rolane::forge::registration::{AppRegistry, Registration};

const FAKE_PEM: &str = "not-a-real-key";
const CONVERTED: &str = r#"{"id": 123456, "slug": "myname-reviewer", "pem": "not-a-real-key",
    "webhook_secret": "not-a-real-webhook-secret", "client_secret": "not-a-real-client-secret",
    "html_url": "https://github.com/apps/myname-reviewer"}"#;

/// Answers with the scripted replies in order and records the request lines.
#[derive(Default)]
struct FakeHttp {
    replies: RefCell<VecDeque<Result<(u16, &'static str), &'static str>>>,
    sent: Rc<RefCell<Vec<String>>>,
}

impl Http for FakeHttp {
    fn send(&self, request: &Request) -> Result<Response, String> {
        assert!(request.bearer.is_none(), "these calls are unauthenticated");
        let line = match &request.method {
            Method::Post(body) => format!("POST {} {body}", request.path),
            _ => format!("GET {}", request.path),
        };
        self.sent.borrow_mut().push(line);
        let reply = self.replies.borrow_mut().pop_front().expect("a reply");
        reply
            .map(|(status, body)| Response {
                status,
                body: body.to_owned(),
                headers: Default::default(),
            })
            .map_err(str::to_owned)
    }
}

struct Fixture {
    registration: Registration<FakeHttp>,
    sent: Rc<RefCell<Vec<String>>>,
}

impl Deref for Fixture {
    type Target = Registration<FakeHttp>;

    fn deref(&self) -> &Self::Target {
        &self.registration
    }
}

fn registration(reply: Result<(u16, &'static str), &'static str>) -> Fixture {
    let http = FakeHttp::default();
    http.replies.borrow_mut().push_back(reply);
    let sent = Rc::clone(&http.sent);
    Fixture {
        registration: Registration::new(http),
        sent,
    }
}

#[test]
fn conversion_posts_the_code_and_keeps_only_id_slug_and_key() {
    let registration = registration(Ok((201, CONVERTED)));
    let app = registration.convert_manifest("c0de").unwrap();
    assert_eq!(
        registration.sent.borrow()[0],
        "POST app-manifests/c0de/conversions {}"
    );
    assert_eq!((app.app_id, app.slug.as_str()), (123456, "myname-reviewer"));
    assert_eq!(app.key.expose(), FAKE_PEM.as_bytes());
}

#[test]
fn the_converted_app_prints_without_its_key() {
    let app = registration(Ok((201, CONVERTED)))
        .convert_manifest("c0de")
        .unwrap();
    let printed = format!("{app:?}");
    assert!(!printed.contains(FAKE_PEM), "{printed}");
    assert!(!printed.contains("not-a-real-webhook-secret"), "{printed}");
}

#[test]
fn a_refused_or_unreadable_conversion_is_an_error_without_the_body() {
    for (status, body) in [
        (404, r#"{"message": "Not Found"}"#),
        (200, CONVERTED),
        (201, r#"{"id": 1, "slug": "a", "pem": ["not-a-real-key"]}"#),
        (201, r#"{"id": 1, "slug": "a", "pem": ""}"#),
        (
            201,
            r#"{"id": 1, "slug": "a/../b", "pem": "not-a-real-key"}"#,
        ),
    ] {
        let error = registration(Ok((status, body)))
            .convert_manifest("c0de")
            .unwrap_err();
        assert!(
            error.starts_with("cannot convert the app manifest"),
            "{error}"
        );
        assert!(!error.contains(FAKE_PEM), "{error}");
    }
}

#[test]
fn a_code_that_could_change_the_path_is_refused_before_any_request() {
    let registration = registration(Ok((201, CONVERTED)));
    for code in ["", "a/b", "../x", "a?b", "a b"] {
        assert!(registration.convert_manifest(code).is_err(), "{code}");
    }
    assert!(registration.sent.borrow().is_empty());
}

#[test]
fn the_bot_user_id_comes_from_the_escaped_bot_login() {
    let registration = registration(Ok((200, r#"{"id": 987654321, "type": "Bot"}"#)));
    assert_eq!(registration.bot_user_id("myname-reviewer"), Ok(987654321));
    assert_eq!(
        registration.sent.borrow()[0],
        "GET users/myname-reviewer%5Bbot%5D"
    );
}

#[test]
fn a_missing_bot_account_or_transport_failure_is_an_error() {
    for reply in [
        Ok((404, r#"{"message": "Not Found"}"#)),
        Ok((200, "<html>")),
        Err("offline"),
    ] {
        let error = registration(reply)
            .bot_user_id("myname-reviewer")
            .unwrap_err();
        assert!(
            error.starts_with("cannot look up the bot account"),
            "{error}"
        );
    }
}
