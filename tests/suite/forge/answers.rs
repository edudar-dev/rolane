use rolane::forge::answers::{
    ContentsGrant, Installation, confirm_app, installation, installation_token, ordinary_token,
};
use rolane::forge::http::Response;

const FAKE_TOKEN: &str = "not-a-real-token";

fn response(status: u16, body: &str) -> Response {
    Response {
        status,
        body: body.to_owned(),
        headers: Default::default(),
    }
}

#[test]
fn found_installation_gives_its_id() {
    let found = found_with(r#"{"contents": "read", "metadata": "read"}"#);
    assert_eq!(
        found,
        Ok(Some(Installation {
            id: 42,
            contents: ContentsGrant::ReadOnly,
        }))
    );
}

fn found_with(permissions: &str) -> Result<Option<Installation>, String> {
    let body = format!(r#"{{"id": 42, "app_id": 1, "permissions": {permissions}}}"#);
    installation(&response(200, &body))
}

fn contents(permissions: &str) -> ContentsGrant {
    found_with(permissions).unwrap().expect("found").contents
}

#[test]
fn contents_that_cannot_be_written_need_no_cap() {
    for permissions in [r#"{"contents": "read"}"#, r#"{"issues": "write"}"#] {
        assert_eq!(
            contents(permissions),
            ContentsGrant::ReadOnly,
            "{permissions}"
        );
    }
}

#[test]
fn writable_contents_are_lowered_to_read_and_the_rest_is_kept() {
    for level in ["write", "admin"] {
        let permissions =
            format!(r#"{{"contents": "{level}", "pull_requests": "write", "metadata": "read"}}"#);
        let capped = [
            ("contents", "read"),
            ("metadata", "read"),
            ("pull_requests", "write"),
        ];
        let capped = capped.map(|(name, level)| (name.to_owned(), level.to_owned()));
        assert_eq!(
            contents(&permissions),
            ContentsGrant::Writable(capped.into()),
            "{level}"
        );
    }
}

#[test]
fn unknown_permissions_are_an_error_not_read_only() {
    for body in [
        r#"{"id": 42}"#,
        r#"{"id": 42, "permissions": null}"#,
        r#"{"id": 42, "permissions": {"contents": "maintain"}}"#,
    ] {
        let error = installation(&response(200, body)).expect_err(body);
        assert!(error.contains("permission"), "{body}: {error}");
    }
}

#[test]
fn an_ordinary_token_that_can_write_contents_is_refused() {
    for level in ["write", "admin"] {
        let body =
            format!(r#"{{"token": "not-a-real-token", "permissions": {{"contents": "{level}"}}}}"#);
        let error = ordinary_token(&response(201, &body)).expect_err(level);
        assert!(error.contains("contents"), "{error}");
        assert!(!error.contains(FAKE_TOKEN), "{error}");
    }
    let read = r#"{"token": "not-a-real-token", "permissions": {"contents": "read"}}"#;
    assert_eq!(
        ordinary_token(&response(201, read)).unwrap().expose(),
        FAKE_TOKEN
    );
}

#[test]
fn lookup_404_means_not_installed() {
    let missing = installation(&response(404, r#"{"message": "Not Found"}"#));
    assert_eq!(missing, Ok(None));
}

#[test]
fn any_other_lookup_answer_is_an_error() {
    for (status, body) in [
        (200, "<html>"),
        (200, r#"{"id": "42"}"#),
        (204, ""),
        (301, r#"{"message": "Moved Permanently"}"#),
        (401, r#"{"message": "Bad credentials"}"#),
        (403, ""),
        (410, ""),
        (500, "<html>"),
    ] {
        let outcome = installation(&response(status, body));
        assert!(outcome.is_err(), "{status} {body}: {outcome:?}");
    }
}

#[test]
fn app_answer_naming_the_configured_app_confirms_it() {
    let confirmed = confirm_app(&response(200, r#"{"id": 123456, "slug": "x"}"#), 123456);
    assert_eq!(confirmed, Ok(()));
}

#[test]
fn any_other_app_answer_does_not_confirm_it() {
    for (status, body) in [
        (200, r#"{"id": 1}"#),
        (200, "<html>"),
        (204, ""),
        (301, ""),
        (401, r#"{"message": "Bad credentials"}"#),
        (404, r#"{"message": "Integration not found"}"#),
        (500, ""),
    ] {
        let outcome = confirm_app(&response(status, body), 123456);
        assert!(outcome.is_err(), "{status} {body}: {outcome:?}");
    }
}

#[test]
fn created_token_is_read() {
    let body = r#"{"token": "not-a-real-token", "expires_at": "2030-01-01T00:00:00Z"}"#;
    let token = installation_token(&response(201, body)).unwrap();
    assert_eq!(token.expose(), FAKE_TOKEN);
}

#[test]
fn any_other_minting_answer_is_an_error() {
    for (status, body) in [
        (200, r#"{"token": "not-a-real-token"}"#),
        (201, r#"{"token": ""}"#),
        (201, r#"{"expires_at": "2030-01-01T00:00:00Z"}"#),
        (302, ""),
        (401, ""),
        (404, r#"{"message": "Not Found"}"#),
        (422, ""),
    ] {
        let outcome = installation_token(&response(status, body));
        assert!(outcome.is_err(), "{status} {body}: {outcome:?}");
    }
}

#[test]
fn refusal_reports_the_status_and_githubs_message() {
    let error = installation(&response(401, r#"{"message": "Bad credentials"}"#));
    assert_eq!(
        error,
        Err("GitHub answered 401: Bad credentials".to_owned())
    );
}

#[test]
fn unreadable_token_response_is_not_echoed() {
    for body in [
        r#"{"token": "not-a-real-token""#,
        r#"{"token": ["not-a-real-token"]}"#,
        r#""not-a-real-token""#,
    ] {
        let error = installation_token(&response(201, body)).unwrap_err();
        assert!(!error.contains(FAKE_TOKEN), "{error}");
    }
}
