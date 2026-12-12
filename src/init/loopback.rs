//! The one-shot HTTP server on 127.0.0.1 that serves the manifest form and receives
//! GitHub's redirect. It is bound to the loopback interface only and answers requests
//! until the redirect with the right state arrives or the time runs out.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use super::callback::{CALLBACK_PATH, CallbackRequest, classify_callback};

/// How often a quiet listener looks at the clock.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// The whole request head must arrive within this time, however it is paced, so a client
/// that sends a byte at a time cannot hold up the single-threaded server.
const CLIENT_HEAD_DEADLINE: Duration = Duration::from_secs(5);
/// A request line and headers beyond this size are not a browser's.
const MAX_REQUEST_HEAD: usize = 8 * 1024;
const HEAD_END: &[u8] = b"\r\n\r\n";

const CREATED_PAGE: &str = "<!doctype html><meta charset=\"utf-8\"><title>rolane init</title>\
    <p>The GitHub App was created. You can close this tab and return to the terminal.</p>";

pub(crate) struct CallbackServer {
    listener: TcpListener,
    port: u16,
    head_deadline: Duration,
}

/// Binds the real loopback callback server.
pub(crate) struct LoopbackFactory;

impl super::create::CallbackFactory for LoopbackFactory {
    type Server = CallbackServer;

    fn bind(&self) -> Result<Self::Server, String> {
        CallbackServer::bind()
    }
}

impl super::create::CallbackFlow for CallbackServer {
    fn page_url(&self) -> String {
        CallbackServer::page_url(self)
    }
    fn redirect_url(&self) -> String {
        CallbackServer::redirect_url(self)
    }
    fn wait_for_code(&self, page: &str, state: &str, timeout: Duration) -> Result<String, String> {
        CallbackServer::wait_for_code(self, page, state, timeout)
    }
}

/// What to do after one connection.
enum Handled {
    KeepWaiting,
    Code(String),
    Failed(String),
}

impl CallbackServer {
    /// Binds an ephemeral port on 127.0.0.1.
    pub(crate) fn bind() -> Result<Self, String> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        let failed = |error: std::io::Error| {
            format!("cannot open a local port for GitHub's redirect: {error}")
        };
        let listener = TcpListener::bind(address).map_err(failed)?;
        listener.set_nonblocking(true).map_err(failed)?;
        let port = listener.local_addr().map_err(failed)?.port();
        Ok(Self {
            listener,
            port,
            head_deadline: CLIENT_HEAD_DEADLINE,
        })
    }

    /// Where the browser starts: the page that posts the manifest.
    pub(crate) fn page_url(&self) -> String {
        format!("http://{}:{}/", Ipv4Addr::LOCALHOST, self.port)
    }

    /// Where GitHub sends the browser once the app exists.
    pub(crate) fn redirect_url(&self) -> String {
        format!(
            "http://{}:{}{CALLBACK_PATH}",
            Ipv4Addr::LOCALHOST,
            self.port
        )
    }

    /// Serves `page` at `/` and waits for the redirect carrying `state`; returns its code.
    pub(crate) fn wait_for_code(
        &self,
        page: &str,
        state: &str,
        timeout: Duration,
    ) -> Result<String, String> {
        let deadline = Instant::now() + timeout;
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => match self.handle(stream, page, state, deadline) {
                    Handled::KeepWaiting => {}
                    Handled::Code(code) => return Ok(code),
                    Handled::Failed(message) => return Err(message),
                },
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        return Err(format!(
                            "GitHub did not redirect back within {} seconds; \
                             run `rolane init` again",
                            timeout.as_secs()
                        ));
                    }
                    std::thread::sleep(POLL_INTERVAL);
                }
                Err(error) => {
                    return Err(format!("cannot accept GitHub's redirect: {error}"));
                }
            }
        }
    }
}

impl CallbackServer {
    fn handle(
        &self,
        mut stream: TcpStream,
        page: &str,
        state: &str,
        flow_deadline: Instant,
    ) -> Handled {
        // Neither a slow client nor a quiet one may outlast the flow's own deadline.
        let head_deadline = (Instant::now() + self.head_deadline).min(flow_deadline);
        // A failure on one connection is that client's problem, not the flow's: the real
        // browser will connect again or the wait times out with a clear message.
        let Some(head) = read_get_head(&mut stream, head_deadline) else {
            let _ = respond(
                &mut stream,
                "405 Method Not Allowed",
                "text/plain",
                "GET only",
            );
            return Handled::KeepWaiting;
        };
        // A page that a foreign name has rebound to this address must not read the state
        // or plant a code, so only the address that was opened is served.
        if head.hosts != [format!("{}:{}", Ipv4Addr::LOCALHOST, self.port)] {
            let _ = respond(
                &mut stream,
                "400 Bad Request",
                "text/plain",
                "unexpected Host",
            );
            return Handled::KeepWaiting;
        }
        respond_to_target(&mut stream, &head.target, page, state)
    }
}

fn respond_to_target(stream: &mut TcpStream, target: &str, page: &str, state: &str) -> Handled {
    let path = target.split('?').next().unwrap_or_default();
    if path == "/" {
        let _ = respond(stream, "200 OK", "text/html; charset=utf-8", page);
        return Handled::KeepWaiting;
    }
    match classify_callback(target, state) {
        CallbackRequest::Unrelated => {
            let _ = respond(stream, "404 Not Found", "text/plain", "not found");
            Handled::KeepWaiting
        }
        CallbackRequest::Rejected(reason) => {
            let _ = respond(stream, "400 Bad Request", "text/plain", reason);
            Handled::KeepWaiting
        }
        CallbackRequest::Failed(message) => {
            let _ = respond(stream, "400 Bad Request", "text/plain", &message);
            Handled::Failed(message)
        }
        CallbackRequest::Code(code) => {
            let _ = respond(stream, "200 OK", "text/html; charset=utf-8", CREATED_PAGE);
            Handled::Code(code)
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
fn read_get_head(stream: &mut TcpStream, deadline: Instant) -> Option<Head> {
    // The listener is non-blocking and some platforms pass that on to accepted sockets.
    stream.set_nonblocking(false).ok()?;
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
        let remaining = deadline.checked_duration_since(Instant::now())?;
        stream.set_read_timeout(Some(remaining)).ok()?;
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
    stream: &mut TcpStream,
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

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    const STATE: &str = "abc123";
    const PAGE: &str = "<p>form page</p>";
    const PATIENCE: Duration = Duration::from_secs(30);
    /// How long a test client waits for an answer before the test fails instead of hanging.
    const CLIENT_TEST_PATIENCE: Duration = Duration::from_secs(10);

    /// What a client got: the status line and the body.
    type Answer = (String, String);

    fn request(port: u16, raw: &str) -> Answer {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connects");
        stream.write_all(raw.as_bytes()).expect("writes");
        stream
            .set_read_timeout(Some(CLIENT_TEST_PATIENCE))
            .expect("sets");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("reads");
        let (head, body) = answer.split_once("\r\n\r\n").expect("a complete answer");
        let status = head.lines().next().expect("a status line");
        (status.to_owned(), body.to_owned())
    }

    fn get(port: u16, target: &str) -> Answer {
        request(
            port,
            &format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
        )
    }

    /// Sends the requests one after another from a client thread while the server waits.
    fn wait_while_requesting(requests: Vec<&'static str>) -> (Result<String, String>, Vec<Answer>) {
        let server = CallbackServer::bind().expect("binds");
        let port = server.port;
        let client = thread::spawn(move || {
            requests
                .into_iter()
                .map(|target| get(port, target))
                .collect::<Vec<_>>()
        });
        let outcome = server.wait_for_code(PAGE, STATE, PATIENCE);
        (outcome, client.join().expect("client"))
    }

    #[test]
    fn serves_the_form_page_then_returns_the_code_of_the_redirect() {
        let (outcome, answers) =
            wait_while_requesting(vec!["/", "/callback?code=c0de&state=abc123"]);
        assert_eq!(outcome, Ok("c0de".to_owned()));
        assert_eq!(answers[0], ("HTTP/1.1 200 OK".to_owned(), PAGE.to_owned()));
        assert_eq!(answers[1].0, "HTTP/1.1 200 OK");
        assert!(answers[1].1.contains("GitHub App was created"));
    }

    #[test]
    fn unrelated_and_forged_requests_do_not_end_the_wait() {
        let (outcome, answers) = wait_while_requesting(vec![
            "/favicon.ico",
            "/callback?code=evil&state=wrong",
            "/callback?code=evil",
            "/callback?code=c0de&state=abc123",
        ]);
        assert_eq!(outcome, Ok("c0de".to_owned()));
        let statuses = answers
            .iter()
            .map(|(status, _)| status.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            statuses,
            [
                "HTTP/1.1 404 Not Found",
                "HTTP/1.1 400 Bad Request",
                "HTTP/1.1 400 Bad Request",
                "HTTP/1.1 200 OK",
            ]
        );
    }

    #[test]
    fn a_post_is_refused_and_ignored() {
        let server = CallbackServer::bind().expect("binds");
        let port = server.port;
        let client = thread::spawn(move || {
            let refused = request(port, "POST /callback?code=c&state=abc123 HTTP/1.1\r\n\r\n");
            (refused, get(port, "/callback?code=c0de&state=abc123"))
        });
        let outcome = server.wait_for_code(PAGE, STATE, PATIENCE);
        let (refused, _) = client.join().expect("client");
        assert_eq!(refused.0, "HTTP/1.1 405 Method Not Allowed");
        assert_eq!(outcome, Ok("c0de".to_owned()));
    }

    #[test]
    fn an_error_from_github_with_the_right_state_ends_the_wait_with_it() {
        let (outcome, answers) = wait_while_requesting(vec![
            "/callback?state=abc123&error=access_denied&error_description=No",
        ]);
        assert_eq!(
            outcome,
            Err("GitHub reported an error: access_denied No".to_owned())
        );
        assert_eq!(answers[0].0, "HTTP/1.1 400 Bad Request");
    }

    #[test]
    fn nothing_arriving_in_time_is_an_error() {
        let server = CallbackServer::bind().expect("binds");
        let error = server
            .wait_for_code(PAGE, STATE, Duration::ZERO)
            .unwrap_err();
        assert!(error.contains("did not redirect back"), "{error}");
    }

    #[test]
    fn listens_on_the_loopback_interface_only() {
        let server = CallbackServer::bind().expect("binds");
        let address = server.listener.local_addr().expect("address");
        assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
        assert_eq!(
            server.page_url(),
            format!("http://127.0.0.1:{}/", address.port())
        );
        assert_eq!(
            server.redirect_url(),
            format!("http://127.0.0.1:{}/callback", address.port())
        );
    }

    /// Sends `/` and the good callback with the given `Host` header lines, then a
    /// well-formed callback so the wait ends.
    fn with_host_lines(lines: &str) -> (Result<String, String>, Vec<Answer>) {
        let server = CallbackServer::bind().expect("binds");
        let port = server.port;
        let lines = lines.replace("{port}", &port.to_string());
        let client = thread::spawn(move || {
            let send =
                |target: &str| request(port, &format!("GET {target} HTTP/1.1\r\n{lines}\r\n"));
            let answers = vec![send("/"), send("/callback?code=evil&state=abc123")];
            (answers, get(port, "/callback?code=c0de&state=abc123"))
        });
        let outcome = server.wait_for_code(PAGE, STATE, PATIENCE);
        let (mut answers, last) = client.join().expect("client");
        answers.push(last);
        (outcome, answers)
    }

    #[test]
    fn a_missing_or_foreign_host_gets_400_and_the_wait_goes_on() {
        for lines in [
            "",
            "Host: evil.example:{port}\r\n",
            "Host: 127.0.0.1\r\n",
            "Host: localhost:{port}\r\n",
            "Host: 127.0.0.1:{port}\r\nHost: evil.example:{port}\r\n",
        ] {
            let (outcome, answers) = with_host_lines(lines);
            assert_eq!(outcome, Ok("c0de".to_owned()), "{lines:?}");
            assert_eq!(answers[0].0, "HTTP/1.1 400 Bad Request", "{lines:?}");
            assert!(!answers[0].1.contains("form page"), "{lines:?}");
            assert_eq!(answers[1].0, "HTTP/1.1 400 Bad Request", "{lines:?}");
        }
    }

    #[test]
    fn the_host_header_name_is_case_insensitive() {
        let server = CallbackServer::bind().expect("binds");
        let port = server.port;
        let client = thread::spawn(move || {
            let raw =
                |target: &str| format!("GET {target} HTTP/1.1\r\nhOsT: 127.0.0.1:{port}\r\n\r\n");
            let page = request(port, &raw("/"));
            request(port, &raw("/callback?code=c0de&state=abc123"));
            page
        });
        let outcome = server.wait_for_code(PAGE, STATE, PATIENCE);
        assert_eq!(outcome, Ok("c0de".to_owned()));
        assert_eq!(client.join().expect("client").1, PAGE);
    }

    #[test]
    fn a_client_that_drips_its_request_is_cut_off_at_the_head_deadline() {
        const DRIP_PAUSE: Duration = Duration::from_millis(50);
        const DRIPS: usize = 40;
        let mut server = CallbackServer::bind().expect("binds");
        server.head_deadline = Duration::from_millis(200);
        let port = server.port;
        let started = Instant::now();
        let dripper = thread::spawn(move || {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connects");
            for _ in 0..DRIPS {
                // The server hangs up once the deadline passes, which ends the drip.
                if stream.write_all(b"G").is_err() {
                    break;
                }
                thread::sleep(DRIP_PAUSE);
            }
        });
        let honest = thread::spawn(move || {
            // Connects while the dripper is being read, so it must wait for its cut-off.
            thread::sleep(DRIP_PAUSE);
            get(port, "/callback?code=c0de&state=abc123");
            started.elapsed()
        });
        let outcome = server.wait_for_code(PAGE, STATE, PATIENCE);
        assert_eq!(outcome, Ok("c0de".to_owned()));
        let waited = honest.join().expect("honest client");
        assert!(
            waited < DRIP_PAUSE * DRIPS as u32 / 2,
            "served after {waited:?}"
        );
        dripper.join().expect("dripper");
    }

    #[test]
    fn a_slow_client_cannot_hold_the_wait_past_the_flow_deadline() {
        let server = CallbackServer::bind().expect("binds");
        // Connected before the wait starts, so the server is certain to meet it.
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port)).expect("connects");
        stream.write_all(b"G").expect("writes");
        stream
            .set_read_timeout(Some(CLIENT_TEST_PATIENCE))
            .expect("sets");
        let quiet = thread::spawn(move || {
            let mut rest = String::new();
            // Ends when the server gives up on this connection.
            let _ = stream.read_to_string(&mut rest);
        });
        let started = Instant::now();
        let error = server
            .wait_for_code(PAGE, STATE, Duration::from_millis(100))
            .unwrap_err();
        assert!(error.contains("did not redirect back"), "{error}");
        assert!(
            started.elapsed() < CLIENT_HEAD_DEADLINE,
            "{:?}",
            started.elapsed()
        );
        drop(server);
        quiet.join().expect("quiet client");
    }
}
