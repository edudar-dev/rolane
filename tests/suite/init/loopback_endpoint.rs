use std::net::Ipv4Addr;

use rolane::init::loopback::endpoint::{Endpoint, bind_address};

#[test]
fn binds_only_to_an_ephemeral_loopback_address() {
    let address = bind_address();
    assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
    assert_eq!(address.port(), 0);
}

#[test]
fn addresses_name_the_bound_port_and_callback_path() {
    let endpoint = Endpoint(1234);
    assert_eq!(endpoint.page_url(), "http://127.0.0.1:1234/");
    assert_eq!(endpoint.redirect_url(), "http://127.0.0.1:1234/callback");
}
