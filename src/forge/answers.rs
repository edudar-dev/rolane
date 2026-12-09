//! What GitHub's responses to the authentication calls mean. Pure: no I/O.

use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::Token;
use super::http::Response;

/// The installation's ID, or `None` on a `404`. Only this lookup gives a `404` a meaning,
/// and it means "not installed" only once [`confirm_app`] has accepted the app (D3).
pub(super) fn installation_id(response: &Response) -> Result<Option<u64>, String> {
    #[derive(Deserialize)]
    struct Installation {
        id: u64,
    }
    match response.status {
        200 => body::<Installation>(response).map(|installation| Some(installation.id)),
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
        let found = installation_id(&response(200, r#"{"id": 42, "app_id": 1}"#));
        assert_eq!(found, Ok(Some(42)));
    }

    #[test]
    fn lookup_404_means_not_installed() {
        let missing = installation_id(&response(404, r#"{"message": "Not Found"}"#));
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
            let outcome = installation_id(&response(status, body));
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
        let error = installation_id(&response(401, r#"{"message": "Bad credentials"}"#));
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
