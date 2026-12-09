//! The network edge: one HTTPS exchange with the GitHub API. It reports every status
//! as received and leaves its meaning to the caller.

use std::time::Duration;

use ureq::http;

use super::Token;

/// Every request goes under this root, so no path can send a token to another host.
const API_ROOT: &str = "https://api.github.com/";
const ACCEPT: &str = "application/vnd.github+json";
const ACCEPT_DIFF: &str = "application/vnd.github.diff";
const API_VERSION: &str = "2022-11-28";
const USER_AGENT: &str = concat!("rolane/", env!("CARGO_PKG_VERSION"));
/// The whole exchange, from name lookup to the last body byte.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) enum Method {
    Get,
    /// A `GET` that asks for the unified diff of a pull request.
    GetDiff,
    /// With a JSON body.
    Post(String),
}

pub(super) struct Request<'a> {
    pub(super) method: Method,
    /// Relative to the API root, without a leading slash.
    pub(super) path: &'a str,
    /// `None` for the few calls that GitHub answers without authentication.
    pub(super) bearer: Option<&'a Token>,
}

pub(super) struct Response {
    pub(super) status: u16,
    pub(super) body: String,
}

pub(super) trait Http {
    /// An error means that no response arrived; any status is a response.
    fn send(&self, request: &Request) -> Result<Response, String>;
}

pub(super) struct UreqHttp(ureq::Agent);

impl UreqHttp {
    pub(super) fn new() -> Self {
        // No redirects, so the `Authorization` header only ever goes where it was
        // sent; a 3xx comes back as an ordinary status.
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(REQUEST_TIMEOUT))
            .build();
        Self(config.new_agent())
    }
}

impl Http for UreqHttp {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let (parts, body) = wire_request(request)?.into_parts();
        let sent = match body {
            Some(body) => self.0.run(http::Request::from_parts(parts, body)),
            None => self.0.run(http::Request::from_parts(parts, ())),
        };
        let failed = |error: ureq::Error| format!("request to {API_ROOT} failed: {error}");
        let mut response = sent.map_err(failed)?;
        Ok(Response {
            status: response.status().as_u16(),
            body: response.body_mut().read_to_string().map_err(failed)?,
        })
    }
}

/// The request as it goes on the wire; a body is present only on a POST.
fn wire_request(request: &Request) -> Result<http::Request<Option<String>>, String> {
    // The error leaves the value out, so the token cannot show up in it.
    let invalid = |error: &dyn std::fmt::Display| format!("cannot build the request: {error}");
    let accept = match request.method {
        Method::GetDiff => ACCEPT_DIFF,
        Method::Get | Method::Post(_) => ACCEPT,
    };
    let builder = http::Request::builder()
        .uri(format!("{API_ROOT}{}", request.path))
        .header(http::header::ACCEPT, accept)
        .header(http::header::USER_AGENT, USER_AGENT)
        .header("X-GitHub-Api-Version", API_VERSION);
    let builder = match request.bearer {
        Some(bearer) => {
            let mut authorization =
                http::HeaderValue::from_str(&format!("Bearer {}", bearer.expose()))
                    .map_err(|error| invalid(&error))?;
            authorization.set_sensitive(true);
            builder.header(http::header::AUTHORIZATION, authorization)
        }
        None => builder,
    };
    let (builder, body) = match &request.method {
        Method::Get | Method::GetDiff => (builder.method(http::Method::GET), None),
        Method::Post(body) => (
            builder
                .method(http::Method::POST)
                .header(http::header::CONTENT_TYPE, "application/json"),
            Some(body.clone()),
        ),
    };
    builder.body(body).map_err(|error| invalid(&error))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE_TOKEN: &str = "not-a-real-token";

    fn wire(method: Method, path: &str) -> http::Request<Option<String>> {
        let bearer = Token::new(FAKE_TOKEN.into());
        let request = Request {
            method,
            path,
            bearer: Some(&bearer),
        };
        wire_request(&request).expect("builds")
    }

    #[test]
    fn request_carries_the_headers_github_requires() {
        let request = wire(Method::Get, "repos/my-org/widget/installation");
        assert_eq!(request.method(), http::Method::GET);
        assert_eq!(
            request.uri().to_string(),
            "https://api.github.com/repos/my-org/widget/installation"
        );
        let header = |name: &str| request.headers()[name].to_str().unwrap();
        assert_eq!(header("authorization"), "Bearer not-a-real-token");
        assert_eq!(header("accept"), "application/vnd.github+json");
        assert_eq!(header("x-github-api-version"), "2022-11-28");
        assert!(header("user-agent").starts_with("rolane/"));
        assert!(request.body().is_none());
    }

    #[test]
    fn a_request_without_a_bearer_carries_no_authorization() {
        let request = wire_request(&Request {
            method: Method::Get,
            path: "users/my-app%5Bbot%5D",
            bearer: None,
        })
        .expect("builds");
        assert!(!request.headers().contains_key("authorization"));
    }

    #[test]
    fn diff_request_asks_for_the_diff_media_type() {
        let request = wire(Method::GetDiff, "repos/my-org/widget/pulls/7");
        assert_eq!(request.method(), http::Method::GET);
        assert_eq!(request.headers()["accept"], "application/vnd.github.diff");
    }

    #[test]
    fn post_carries_its_json_body() {
        let request = wire(Method::Post("{}".into()), "app");
        assert_eq!(request.method(), http::Method::POST);
        assert_eq!(request.headers()["content-type"], "application/json");
        assert_eq!(request.body().as_deref(), Some("{}"));
    }

    #[test]
    fn a_path_cannot_change_the_host() {
        for path in ["@example.com/x", "/example.com/x", ".example.com/x"] {
            let request = wire(Method::Get, path);
            assert_eq!(request.uri().host(), Some("api.github.com"), "{path}");
        }
    }

    #[test]
    fn authorization_is_hidden_from_debug_output() {
        let request = wire(Method::Get, "app");
        assert!(!format!("{request:?}").contains(FAKE_TOKEN));
    }

    #[test]
    fn client_follows_no_redirect_and_leaves_statuses_to_the_caller() {
        let client = UreqHttp::new();
        let config = client.0.config();
        assert_eq!(config.max_redirects(), 0);
        assert!(!config.http_status_as_error());
        assert!(config.https_only());
        assert_eq!(config.timeouts().global, Some(REQUEST_TIMEOUT));
    }
}
