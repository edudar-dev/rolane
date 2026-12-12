use super::answers::{ContentsGrant, Installation, installation};
use super::http::Response;

fn response(status: u16, body: &str) -> Response {
    Response {
        status,
        body: body.to_owned(),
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
