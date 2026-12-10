//! What GitHub's responses to the authentication calls mean. Pure: no I/O.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::Token;
use super::http::Response;

/// GitHub's permission names, each with its level.
type Permissions = BTreeMap<String, String>;

const CONTENTS: &str = "contents";
const READ: &str = "read";

/// What the installation's contents permission asks of the tokens minted from it (D5).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ContentsGrant {
    /// Contents read or nothing, so no token of the installation can write them.
    ReadOnly,
    /// The maintainer granted writing. Holds the installation's permissions with
    /// contents lowered to read, which every token for ordinary use is limited to.
    Writable(Permissions),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Installation {
    pub(super) id: u64,
    pub(super) contents: ContentsGrant,
}

/// Whether a permission set can write contents. A level rolane does not know is an
/// error, so it is never mistaken for a harmless one.
fn writes_contents(permissions: &Permissions) -> Result<bool, String> {
    match permissions.get(CONTENTS).map(String::as_str) {
        None | Some(READ) => Ok(false),
        Some("write" | "admin") => Ok(true),
        Some(other) => Err(format!("unknown contents permission `{other}`")),
    }
}

fn contents_grant(mut permissions: Permissions) -> Result<ContentsGrant, String> {
    if !writes_contents(&permissions)? {
        return Ok(ContentsGrant::ReadOnly);
    }
    permissions.insert(CONTENTS.to_owned(), READ.to_owned());
    Ok(ContentsGrant::Writable(permissions))
}

/// The installation, or `None` on a `404`. Only this lookup gives a `404` a meaning, and
/// it means "not installed" only once [`confirm_app`] has accepted the app (D3).
pub(super) fn installation(response: &Response) -> Result<Option<Installation>, String> {
    #[derive(Deserialize)]
    struct Found {
        id: u64,
        permissions: Option<Permissions>,
    }
    match response.status {
        200 => {
            let Found { id, permissions } = body(response)?;
            // Guessing "read only" would mint tokens with whatever was really granted.
            let permissions = permissions.ok_or("GitHub did not report its permissions")?;
            let contents = contents_grant(permissions)?;
            Ok(Some(Installation { id, contents }))
        }
        404 => Ok(None),
        _ => Err(refusal(response)),
    }
}

/// Succeeds only when `GET /app` describes the configured app.
pub(super) fn confirm_app(response: &Response, app_id: u64) -> Result<(), String> {
    #[derive(Deserialize)]
    struct App {
        id: u64,
    }
    if response.status != 200 {
        return Err(refusal(response));
    }
    let App { id } = body(response)?;
    if id != app_id {
        return Err(format!("GitHub described app {id}, not {app_id}"));
    }
    Ok(())
}

pub(super) fn installation_token(response: &Response) -> Result<Token, String> {
    #[derive(Deserialize)]
    struct Minted {
        token: String,
    }
    if response.status != 201 {
        return Err(refusal(response));
    }
    let Minted { token } = body(response)?;
    // `gh` ignores an empty `GH_TOKEN` and would act as the person instead.
    if token.is_empty() {
        return Err("GitHub returned an empty token".to_owned());
    }
    Ok(Token::new(token))
}

/// A token for ordinary use, refused when GitHub says it can write contents: the
/// permission may be granted between the installation lookup and the mint.
pub(super) fn ordinary_token(response: &Response) -> Result<Token, String> {
    #[derive(Deserialize)]
    struct Granted {
        permissions: Option<Permissions>,
    }
    let token = installation_token(response)?;
    if let Granted {
        permissions: Some(permissions),
    } = body(response)?
        && writes_contents(&permissions)?
    {
        return Err("GitHub minted a token that can write contents; run again".to_owned());
    }
    Ok(token)
}

pub(super) fn body<T: DeserializeOwned>(response: &Response) -> Result<T, String> {
    // The parser's reason is dropped because it can quote the body, token included.
    serde_json::from_str(&response.body)
        .map_err(|_| format!("unreadable body in GitHub's {} response", response.status))
}

/// Why GitHub did not do what was asked.
pub(super) fn refusal(response: &Response) -> String {
    #[derive(Deserialize)]
    struct Refusal {
        message: String,
    }
    let status = response.status;
    match body::<Refusal>(response) {
        Ok(Refusal { message }) => format!("GitHub answered {status}: {message}"),
        Err(_) => format!("GitHub answered {status}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE_TOKEN: &str = "not-a-real-token";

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
            let permissions = format!(
                r#"{{"contents": "{level}", "pull_requests": "write", "metadata": "read"}}"#
            );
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
            let body = format!(
                r#"{{"token": "not-a-real-token", "permissions": {{"contents": "{level}"}}}}"#
            );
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
}
