//! The one-shot HTTP server on 127.0.0.1 that serves the manifest form and receives
//! GitHub's redirect. It is bound to the loopback interface only and answers requests
//! until the redirect with the right state arrives or the time runs out.

mod protocol;
#[cfg(test)]
#[path = "loopback/protocol_tests.rs"]
mod protocol_tests;

use std::io::ErrorKind;
#[cfg(test)]
use std::io::{Read, Write};
#[cfg(test)]
use std::net::TcpStream;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::time::{Duration, Instant};

use super::callback::CALLBACK_PATH;

/// How often a quiet listener looks at the clock.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// The whole request head must arrive within this time, however it is paced, so a client
/// that sends a byte at a time cannot hold up the single-threaded server.
const CLIENT_HEAD_DEADLINE: Duration = Duration::from_secs(5);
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
                Ok((mut stream, _)) => {
                    let context = protocol::RequestContext {
                        page,
                        state,
                        port: self.port,
                        flow_deadline: deadline,
                        head_timeout: self.head_deadline,
                    };
                    match protocol::handle(&mut stream, &context, Instant::now) {
                        protocol::Outcome::KeepWaiting => {}
                        protocol::Outcome::Code(code) => return Ok(code),
                        protocol::Outcome::Failed(message) => return Err(message),
                    }
                }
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
