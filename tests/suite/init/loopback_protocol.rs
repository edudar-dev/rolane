use std::io::{Cursor, Read, Write};
use std::time::{Duration, Instant};

use rolane::init::loopback::protocol::{Connection, Outcome, RequestContext, handle};

struct Client {
    input: Cursor<Vec<u8>>,
    output: Vec<u8>,
}

impl Read for Client {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        self.input.read(bytes)
    }
}
impl Write for Client {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.output.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Connection for Client {
    fn set_blocking(&mut self) -> std::io::Result<()> {
        Ok(())
    }
    fn set_read_timeout(&mut self, _: Duration) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn serves_the_form_to_the_bound_host() {
    let now = Instant::now();
    let mut client = Client {
        input: Cursor::new(b"GET / HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n".to_vec()),
        output: Vec::new(),
    };
    let context = RequestContext {
        page: "form",
        state: "state",
        port: 1234,
        flow_deadline: now + Duration::from_secs(30),
        head_timeout: Duration::from_secs(5),
    };
    assert_eq!(handle(&mut client, &context, || now), Outcome::KeepWaiting);
    let output = String::from_utf8(client.output).unwrap();
    assert!(output.starts_with("HTTP/1.1 200 OK\r\n"), "{output}");
    assert!(output.ends_with("\r\n\r\nform"), "{output}");
}

fn serve(raw: &str) -> (Outcome, String) {
    let now = Instant::now();
    let mut client = Client {
        input: Cursor::new(raw.as_bytes().to_vec()),
        output: Vec::new(),
    };
    let context = RequestContext {
        page: "form page",
        state: "abc123",
        port: 1234,
        flow_deadline: now + Duration::from_secs(30),
        head_timeout: Duration::from_secs(5),
    };
    let outcome = handle(&mut client, &context, || now);
    (outcome, String::from_utf8(client.output).unwrap())
}

#[test]
fn accepted_callback_returns_its_code() {
    let (outcome, response) =
        serve("GET /callback?code=c0de&state=abc123 HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n");
    assert_eq!(outcome, Outcome::Code("c0de".into()));
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("GitHub App was created"));
}

#[test]
fn unrelated_and_forged_requests_are_rejected_without_ending_the_flow() {
    for (target, status) in [
        ("/favicon.ico", "404 Not Found"),
        ("/callback?code=evil&state=wrong", "400 Bad Request"),
        ("/callback?code=evil", "400 Bad Request"),
    ] {
        let raw = format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n");
        let (outcome, response) = serve(&raw);
        assert_eq!(outcome, Outcome::KeepWaiting, "{target}");
        assert!(
            response.starts_with(&format!("HTTP/1.1 {status}")),
            "{response}"
        );
    }
}

#[test]
fn post_is_refused_without_ending_the_flow() {
    let (outcome, response) = serve("POST /callback?code=c&state=abc123 HTTP/1.1\r\n\r\n");
    assert_eq!(outcome, Outcome::KeepWaiting);
    assert!(response.starts_with("HTTP/1.1 405 Method Not Allowed"));
}

#[test]
fn github_error_for_the_expected_state_ends_the_flow() {
    let raw = "GET /callback?state=abc123&error=access_denied&error_description=No HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n";
    let (outcome, response) = serve(raw);
    assert_eq!(
        outcome,
        Outcome::Failed("GitHub reported an error: access_denied No".into())
    );
    assert!(response.starts_with("HTTP/1.1 400 Bad Request"));
}

#[test]
fn missing_foreign_or_duplicate_host_does_not_reveal_the_form() {
    for headers in [
        "",
        "Host: evil.example:1234\r\n",
        "Host: 127.0.0.1\r\n",
        "Host: localhost:1234\r\n",
        "Host: 127.0.0.1:1234\r\nHost: evil.example:1234\r\n",
    ] {
        for target in ["/", "/callback?code=evil&state=abc123"] {
            let raw = format!("GET {target} HTTP/1.1\r\n{headers}\r\n");
            let (outcome, response) = serve(&raw);
            assert_eq!(outcome, Outcome::KeepWaiting, "{headers:?}");
            assert!(
                response.starts_with("HTTP/1.1 400 Bad Request"),
                "{headers:?}"
            );
            assert!(!response.contains("form page"));
        }
    }
}

#[test]
fn host_header_name_is_case_insensitive() {
    let (outcome, response) = serve("GET / HTTP/1.1\r\nhOsT: 127.0.0.1:1234\r\n\r\n");
    assert_eq!(outcome, Outcome::KeepWaiting);
    assert!(response.ends_with("\r\n\r\nform page"));
}
