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
