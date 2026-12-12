//! Address the loopback callback server.

use super::super::callback::CALLBACK_PATH;
use std::net::{Ipv4Addr, SocketAddr};

/// Address requested when binding the server.
pub(super) fn bind_address() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, 0))
}

/// The callback server's bound port.
pub(super) struct Endpoint(pub(super) u16);

impl Endpoint {
    pub(super) fn page_url(&self) -> String {
        format!("http://{}:{}/", Ipv4Addr::LOCALHOST, self.0)
    }

    pub(super) fn redirect_url(&self) -> String {
        format!("http://{}:{}{CALLBACK_PATH}", Ipv4Addr::LOCALHOST, self.0)
    }
}
