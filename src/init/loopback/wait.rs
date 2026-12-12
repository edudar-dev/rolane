//! Wait for a verified callback from incoming connections.

use super::protocol::Connection;
use std::io;
use std::time::{Duration, Instant};

/// Accepts the next callback connection.
pub(super) trait Incoming {
    type Client: Connection;
    fn accept(&self) -> io::Result<Self::Client>;
}

/// The current callback flow and its timeout.
pub(super) struct Flow<'a> {
    pub(super) page: &'a str,
    pub(super) state: &'a str,
    pub(super) port: u16,
    pub(super) head_timeout: Duration,
    pub(super) timeout: Duration,
}

impl Incoming for std::net::TcpListener {
    type Client = std::net::TcpStream;
    fn accept(&self) -> io::Result<Self::Client> {
        std::net::TcpListener::accept(self).map(|(stream, _)| stream)
    }
}

/// Wait until a verified callback arrives or the flow expires.
pub(super) fn wait(
    incoming: &impl Incoming,
    flow: &Flow<'_>,
    now: impl Fn() -> Instant,
    pause: impl Fn(),
) -> Result<String, String> {
    let deadline = now() + flow.timeout;
    loop {
        match incoming.accept() {
            Ok(mut stream) => {
                let context = super::protocol::RequestContext {
                    page: flow.page,
                    state: flow.state,
                    port: flow.port,
                    flow_deadline: deadline,
                    head_timeout: flow.head_timeout,
                };
                match super::protocol::handle(&mut stream, &context, &now) {
                    super::protocol::Outcome::KeepWaiting => {}
                    super::protocol::Outcome::Code(code) => return Ok(code),
                    super::protocol::Outcome::Failed(message) => return Err(message),
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if now() >= deadline {
                    return Err(format!(
                        "GitHub did not redirect back within {} seconds; run `rolane init` again",
                        flow.timeout.as_secs()
                    ));
                }
                pause();
            }
            Err(error) => return Err(format!("cannot accept GitHub's redirect: {error}")),
        }
    }
}
