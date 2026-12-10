//! Minting installation tokens. A token for ordinary use never writes contents; only
//! resolving review threads gets one that does (D5, D8).

use super::Token;
use super::answers::{ContentsGrant, Installation, installation_token, ordinary_token};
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

/// What it takes to mint the token that resolves review threads, the app JWT included.
/// Only code in `forge` can use it, so that token is never handed out.
#[derive(Debug)]
pub(crate) struct ThreadResolver {
    jwt: Token,
    installation: u64,
    repository: String,
}

impl ThreadResolver {
    /// `None` unless the maintainer opted in by granting the app Contents: write.
    pub(super) fn for_installation(
        jwt: Token,
        installation: &Installation,
        repository: &str,
    ) -> Option<Self> {
        match installation.contents {
            ContentsGrant::ReadOnly => None,
            ContentsGrant::Writable(_) => Some(Self {
                jwt,
                installation: installation.id,
                repository: repository.to_owned(),
            }),
        }
    }

    /// A token for this repository with only what resolving a thread needs.
    pub(super) fn token(&self, http: &impl Http) -> Result<Token, String> {
        let request = serde_json::json!({
            "repositories": [self.repository],
            "permissions": { "contents": "write", "pull_requests": "write" },
        });
        mint(http, &self.jwt, self.installation, request.to_string())
            .and_then(|response| installation_token(&response))
    }
}
