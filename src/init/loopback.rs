//! The one-shot HTTP server on 127.0.0.1 that serves the manifest form and receives
//! GitHub's redirect. It is bound to the loopback interface only and answers requests
//! until the redirect with the right state arrives or the time runs out.

mod protocol;
#[cfg(test)]
#[path = "loopback/protocol_tests.rs"]
mod protocol_tests;
mod wait;
#[cfg(test)]
#[path = "loopback/wait_tests.rs"]
mod wait_tests;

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
        let flow = wait::Flow {
            page,
            state,
            port: self.port,
            head_timeout: self.head_deadline,
            timeout,
        };
        wait::wait(&self.listener, &flow, Instant::now, || {
            std::thread::sleep(POLL_INTERVAL)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
