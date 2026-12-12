//! The network edge: one HTTPS exchange with the GitHub API. It reports every status
//! as received and leaves its meaning to the caller.

pub(super) mod policy;
pub(super) mod wire;

use ureq::http;

use super::Token;

/// Every request goes under this root, so no path can send a token to another host.
const API_ROOT: &str = "https://api.github.com/";
const ACCEPT: &str = "application/vnd.github+json";
const ACCEPT_DIFF: &str = "application/vnd.github.diff";
const API_VERSION: &str = "2022-11-28";
const USER_AGENT: &str = concat!("rolane/", env!("CARGO_PKG_VERSION"));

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
        let config = policy::config();
        Self(config.new_agent())
    }
}

impl Http for UreqHttp {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let (parts, body) = wire::request(request)?.into_parts();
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
