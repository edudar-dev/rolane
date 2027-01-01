//! Build GitHub HTTP requests from the forge request contract.

use super::{ACCEPT, ACCEPT_DIFF, API_ROOT, API_VERSION, Method, Request, USER_AGENT};
use ureq::http;

/// The request as it goes on the wire; a body is present only on a POST.
pub fn request(request: &Request) -> Result<http::Request<Option<String>>, String> {
    // The error leaves the value out, so the token cannot show up in it.
    let invalid = |error: &dyn std::fmt::Display| format!("cannot build the request: {error}");
    let accept = match request.method {
        Method::GetDiff => ACCEPT_DIFF,
        Method::Get | Method::GetIfChanged(_) | Method::Post(_) => ACCEPT,
    };
    let builder = http::Request::builder()
        .uri(format!("{API_ROOT}{}", request.path))
        .header(http::header::ACCEPT, accept)
        .header(http::header::USER_AGENT, USER_AGENT)
        .header("X-GitHub-Api-Version", API_VERSION);
    let builder = match request.bearer {
        Some(bearer) => {
            let mut authorization =
                http::HeaderValue::from_str(&format!("Bearer {}", bearer.expose()))
                    .map_err(|error| invalid(&error))?;
            authorization.set_sensitive(true);
            builder.header(http::header::AUTHORIZATION, authorization)
        }
        None => builder,
    };
    let (builder, body) = match &request.method {
        Method::Get | Method::GetDiff => (builder.method(http::Method::GET), None),
        Method::GetIfChanged(tag) => (
            builder
                .method(http::Method::GET)
                .header(http::header::IF_NONE_MATCH, tag),
            None,
        ),
        Method::Post(body) => (
            builder
                .method(http::Method::POST)
                .header(http::header::CONTENT_TYPE, "application/json"),
            Some(body.clone()),
        ),
    };
    builder.body(body).map_err(|error| invalid(&error))
}
