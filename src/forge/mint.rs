//! Minting installation tokens. A token for ordinary use never writes contents (D5).

use super::Token;
use super::answers::{ContentsGrant, Installation, ordinary_token};
use super::http::{Http, Method, Request, Response};

fn mint(
    http: &impl Http,
    jwt: &Token,
    installation: u64,
    request: String,
) -> Result<Response, String> {
    let path = format!("app/installations/{installation}/access_tokens");
    http.send(&Request {
        method: Method::Post(request),
        path: &path,
        bearer: Some(jwt),
    })
}

/// The token a role acts with on `repository`.
pub(super) fn repository_token(
    http: &impl Http,
    jwt: &Token,
    installation: &Installation,
    repository: &str,
) -> Result<Token, String> {
    let mut request = serde_json::json!({ "repositories": [repository] });
    // A listed set replaces the installation's own, so it carries all the others too.
    if let ContentsGrant::Writable(capped) = &installation.contents {
        request["permissions"] = serde_json::json!(capped);
    }
    mint(http, jwt, installation.id, request.to_string())
        .and_then(|response| ordinary_token(&response))
}
