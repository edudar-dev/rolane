use rolane::forge::Token;
use rolane::forge::http::{Method, Request, policy, wire};
use ureq::http;

const FAKE_TOKEN: &str = "not-a-real-token";

fn wire(method: Method, path: &str) -> http::Request<Option<String>> {
    let bearer = Token::new(FAKE_TOKEN.into());
    let request = Request {
        method,
        path,
        bearer: Some(&bearer),
    };
    wire::request(&request).expect("builds")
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
    let request = wire::request(&Request {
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
    const EXCHANGE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
    let config = policy::config();
    assert_eq!(config.max_redirects(), 0);
    assert!(!config.http_status_as_error());
    assert!(config.https_only());
    assert_eq!(config.timeouts().global, Some(EXCHANGE_TIMEOUT));
}

#[test]
fn a_conditional_get_carries_the_entity_tag() {
    let request = wire(
        Method::GetIfChanged("\"abc\"".into()),
        "repos/my-org/widget",
    );
    assert_eq!(request.method(), http::Method::GET);
    assert_eq!(request.headers()["if-none-match"], "\"abc\"");
}
