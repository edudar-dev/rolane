//! Registering an app on GitHub from a manifest (D6). Both calls are unauthenticated:
//! the temporary code from the redirect is the credential for the first.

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
