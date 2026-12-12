//! Handle one browser callback request.

use std::io::{Read, Write};
use std::time::{Duration, Instant};

use super::super::callback::{CallbackRequest, classify_callback};

/// A request line and headers beyond this size are not a browser's.
const MAX_REQUEST_HEAD: usize = 8 * 1024;
const HEAD_END: &[u8] = b"\r\n\r\n";

const CREATED_PAGE: &str = "<!doctype html><meta charset=\"utf-8\"><title>rolane init</title>\
    <p>The GitHub App was created. You can close this tab and return to the terminal.</p>";

/// The operations needed to read a single HTTP connection.
pub(super) trait Connection: Read + Write {
    fn set_blocking(&mut self) -> std::io::Result<()>;
    fn set_read_timeout(&mut self, timeout: Duration) -> std::io::Result<()>;
}

/// The request context for one accepted connection.
pub(super) struct RequestContext<'a> {
    pub(super) page: &'a str,
    pub(super) state: &'a str,
    pub(super) port: u16,
    pub(super) flow_deadline: Instant,
    pub(super) head_timeout: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    KeepWaiting,
    Code(String),
    Failed(String),
}

impl Connection for std::net::TcpStream {
    fn set_blocking(&mut self) -> std::io::Result<()> {
        self.set_nonblocking(false)
    }
    fn set_read_timeout(&mut self, timeout: Duration) -> std::io::Result<()> {
        std::net::TcpStream::set_read_timeout(self, Some(timeout))
    }
}

/// Handle one request and return the flow outcome.
pub(super) fn handle(
    stream: &mut impl Connection,
    context: &RequestContext<'_>,
    now: impl Fn() -> Instant,
) -> Outcome {
    let deadline = (now() + context.head_timeout).min(context.flow_deadline);
    let Some(head) = read_get_head(stream, deadline, &now) else {
        let _ = respond(stream, "405 Method Not Allowed", "text/plain", "GET only");
        return Outcome::KeepWaiting;
    };
    if head.hosts != [format!("127.0.0.1:{}", context.port)] {
        let _ = respond(stream, "400 Bad Request", "text/plain", "unexpected Host");
        return Outcome::KeepWaiting;
    }
    respond_to_target(stream, &head.target, context.page, context.state)
}

fn respond_to_target(
    stream: &mut impl Connection,
    target: &str,
    page: &str,
    state: &str,
) -> Outcome {
    let path = target.split('?').next().unwrap_or_default();
    if path == "/" {
        let _ = respond(stream, "200 OK", "text/html; charset=utf-8", page);
        return Outcome::KeepWaiting;
    }
    match classify_callback(target, state) {
        CallbackRequest::Unrelated => {
            let _ = respond(stream, "404 Not Found", "text/plain", "not found");
            Outcome::KeepWaiting
        }
        CallbackRequest::Rejected(reason) => {
            let _ = respond(stream, "400 Bad Request", "text/plain", reason);
            Outcome::KeepWaiting
        }
        CallbackRequest::Failed(message) => {
            let _ = respond(stream, "400 Bad Request", "text/plain", &message);
            Outcome::Failed(message)
        }
        CallbackRequest::Code(code) => {
            let _ = respond(stream, "200 OK", "text/html; charset=utf-8", CREATED_PAGE);
            Outcome::Code(code)
        }
    }
}

/// What the server reads of a `GET`.
struct Head {
    target: String,
    /// Every `Host` header, since a request with two is ambiguous.
    hosts: Vec<String>,
}

/// The target and `Host` headers of a `GET` whose head arrives by `deadline`, or `None`
/// for anything else or an unreadable or late request.
fn read_get_head(
    stream: &mut impl Connection,
    deadline: Instant,
    now: &impl Fn() -> Instant,
) -> Option<Head> {
    // The listener is non-blocking and some platforms pass that on to accepted sockets.
    stream.set_blocking().ok()?;
    let mut head = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !head
        .windows(HEAD_END.len())
        .any(|window| window == HEAD_END)
    {
        if head.len() > MAX_REQUEST_HEAD {
            return None;
        }
        // A zero timeout is an error, so an expired deadline ends the loop here.
        let remaining = deadline.checked_duration_since(now())?;
        stream.set_read_timeout(remaining).ok()?;
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(count) => head.extend_from_slice(&chunk[..count]),
        }
    }
    let text = String::from_utf8_lossy(&head);
    let mut lines = text.lines();
    let mut request_line = lines.next()?.split(' ');
    let target = (request_line.next()? == "GET").then(|| request_line.next())??;
    let hosts = lines
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim().to_owned())
        .collect();
    Some(Head {
        target: target.to_owned(),
        hosts,
    })
}

fn respond(
    stream: &mut impl Connection,
    status: &str,
    content_type: &str,
    body: &str,
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
