//! Registering an app on GitHub from a manifest (D6). Both calls are unauthenticated:
//! the temporary code from the redirect is the credential for the first.
#![expect(dead_code, reason = "`init` uses the registry in a later commit")]

use serde::Deserialize;

use super::answers::{body, refusal};
use super::http::{Http, Method, Request, Response};
use crate::secrets::Secret;

/// An app that GitHub created from a manifest. Only its key is a secret; the webhook and
/// client secrets of the answer are discarded unread, as nothing uses them.
#[derive(Debug)]
pub(crate) struct NewApp {
    pub(crate) app_id: u64,
    pub(crate) slug: String,
    pub(crate) key: Secret,
}

/// GitHub's unauthenticated calls for registering an app.
pub(crate) trait AppRegistry {
    /// Exchanges the temporary code of the manifest redirect for the app and its key.
    fn convert_manifest(&self, code: &str) -> Result<NewApp, String>;
    /// The numeric ID of the app's bot account, which forms its co-author address (D4).
    fn bot_user_id(&self, slug: &str) -> Result<u64, String>;
}

pub(crate) fn app_registry() -> impl AppRegistry {
    Registration::new(super::http::UreqHttp::new())
}

pub(super) struct Registration<H> {
    http: H,
}

impl<H: Http> Registration<H> {
    pub(super) fn new(http: H) -> Self {
        Self { http }
    }

    fn send(&self, method: Method, path: &str) -> Result<Response, String> {
        self.http.send(&Request {
            method,
            path,
            bearer: None,
        })
    }
}

impl<H: Http> AppRegistry for Registration<H> {
    fn convert_manifest(&self, code: &str) -> Result<NewApp, String> {
        if !is_path_segment(code) {
            return Err("the code in GitHub's redirect has unexpected characters".to_owned());
        }
        // The call takes no parameters; the empty object only keeps the body valid JSON.
        self.send(
            Method::Post("{}".to_owned()),
            &format!("app-manifests/{code}/conversions"),
        )
        .and_then(|response| converted_app(&response))
        .map_err(|error| format!("cannot convert the app manifest: {error}"))
    }

    fn bot_user_id(&self, slug: &str) -> Result<u64, String> {
        if !is_path_segment(slug) {
            return Err(format!("the app slug `{slug}` has unexpected characters"));
        }
        // The bot account is named `<slug>[bot]`; the brackets go in the path escaped.
        self.send(Method::Get, &format!("users/{slug}%5Bbot%5D"))
            .and_then(|response| bot_id(&response))
            .map_err(|error| format!("cannot look up the bot account of `{slug}`: {error}"))
    }
}

/// Letters, digits, `-` and `_` only, so a value cannot change the path it is put in.
fn is_path_segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The app from the conversion answer. Only the ID, slug and key are read; the webhook
/// and client secrets in the answer are never parsed into anything that is kept.
fn converted_app(response: &Response) -> Result<NewApp, String> {
    #[derive(Deserialize)]
    struct Converted {
        id: u64,
        slug: String,
        pem: String,
    }
    if response.status != 201 {
        return Err(refusal(response));
    }
    let Converted { id, slug, pem } = body(response)?;
    if !is_path_segment(&slug) {
        return Err("GitHub returned an app slug with unexpected characters".to_owned());
    }
    if pem.is_empty() {
        return Err("GitHub returned an empty private key".to_owned());
    }
    Ok(NewApp {
        app_id: id,
        slug,
        key: Secret::new(pem.into_bytes()),
    })
}

fn bot_id(response: &Response) -> Result<u64, String> {
    #[derive(Deserialize)]
    struct User {
        id: u64,
    }
    if response.status != 200 {
        return Err(refusal(response));
    }
    body::<User>(response).map(|user| user.id)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;

    const FAKE_PEM: &str = "not-a-real-key";
    const CONVERTED: &str = r#"{"id": 123456, "slug": "myname-reviewer", "pem": "not-a-real-key",
        "webhook_secret": "not-a-real-webhook-secret", "client_secret": "not-a-real-client-secret",
        "html_url": "https://github.com/apps/myname-reviewer"}"#;

    /// Answers with the scripted replies in order and records the request lines.
    #[derive(Default)]
    struct FakeHttp {
        replies: RefCell<VecDeque<Result<(u16, &'static str), &'static str>>>,
        sent: RefCell<Vec<String>>,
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
                })
                .map_err(str::to_owned)
        }
    }

    fn registration(reply: Result<(u16, &'static str), &'static str>) -> Registration<FakeHttp> {
        let http = FakeHttp::default();
        http.replies.borrow_mut().push_back(reply);
        Registration::new(http)
    }

    #[test]
    fn conversion_posts_the_code_and_keeps_only_id_slug_and_key() {
        let registration = registration(Ok((201, CONVERTED)));
        let app = registration.convert_manifest("c0de").unwrap();
        assert_eq!(
            registration.http.sent.borrow()[0],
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
        assert!(registration.http.sent.borrow().is_empty());
    }

    #[test]
    fn the_bot_user_id_comes_from_the_escaped_bot_login() {
        let registration = registration(Ok((200, r#"{"id": 987654321, "type": "Bot"}"#)));
        assert_eq!(registration.bot_user_id("myname-reviewer"), Ok(987654321));
        assert_eq!(
            registration.http.sent.borrow()[0],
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
}
