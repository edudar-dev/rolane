//! The network edge: one HTTPS exchange with the GitHub API. It reports every status
//! as received and leaves its meaning to the caller.

pub mod policy;
pub mod wire;

use ureq::http;

use super::Token;

/// Every request goes under this root, so no path can send a token to another host.
const API_ROOT: &str = "https://api.github.com/";
const ACCEPT: &str = "application/vnd.github+json";
const ACCEPT_DIFF: &str = "application/vnd.github.diff";
const API_VERSION: &str = "2022-11-28";
const USER_AGENT: &str = concat!("rolane/", env!("CARGO_PKG_VERSION"));

#[derive(Clone)]
pub enum Method {
    Get,
    /// A `GET` that GitHub answers `304`, outside the rate limit, while the resource
    /// still has this entity tag.
    GetIfChanged(String),
    /// A `GET` that asks for the unified diff of a pull request.
    GetDiff,
    /// With a JSON body.
    Post(String),
}

pub struct Request<'a> {
    pub method: Method,
    /// Relative to the API root, without a leading slash.
    pub path: &'a str,
    /// `None` for the few calls that GitHub answers without authentication.
    pub bearer: Option<&'a Token>,
}

pub struct Response {
    pub status: u16,
    pub body: String,
    pub headers: Headers,
}

/// What a response says about caching and rate limits.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Headers {
    pub etag: Option<String>,
    /// Seconds GitHub asks to wait.
    pub retry_after: Option<u64>,
    pub rate_limit_remaining: Option<u64>,
    /// When the limit starts over, in Unix seconds.
    pub rate_limit_reset: Option<u64>,
}

pub trait Http {
    /// An error means that no response arrived; any status is a response.
    fn send(&self, request: &Request) -> Result<Response, String>;
}

pub struct UreqHttp(ureq::Agent);

impl UreqHttp {
    pub fn new() -> Self {
        // No redirects, so the `Authorization` header only ever goes where it was
        // sent; a 3xx comes back as an ordinary status.
        let config = policy::config();
        Self(config.new_agent())
    }
}

impl Default for UreqHttp {
    fn default() -> Self {
        Self::new()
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
        let text = |name: &str| response.headers().get(name)?.to_str().ok();
        let number = |name: &str| text(name)?.parse().ok();
        let headers = Headers {
            etag: text("etag").map(str::to_owned),
            retry_after: number("retry-after"),
            rate_limit_remaining: number("x-ratelimit-remaining"),
            rate_limit_reset: number("x-ratelimit-reset"),
        };
        Ok(Response {
            headers,
            status: response.status().as_u16(),
            body: response.body_mut().read_to_string().map_err(failed)?,
        })
    }
}
