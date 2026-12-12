use std::cell::Cell;
use std::io::{self, Cursor, Read, Write};
use std::time::{Duration, Instant};

use super::protocol::Connection;
use super::wait::{Flow, Incoming, wait};

struct Client(Cursor<Vec<u8>>);
impl Read for Client {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer)
    }
}
impl Write for Client {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Connection for Client {
    fn set_blocking(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn set_read_timeout(&mut self, _: Duration) -> io::Result<()> {
        Ok(())
    }
}
struct Quiet;
impl Incoming for Quiet {
    type Client = Client;
    fn accept(&self) -> io::Result<Client> {
        Err(io::ErrorKind::WouldBlock.into())
    }
}

#[test]
fn no_callback_before_the_deadline_is_an_error() {
    let start = Instant::now();
    let clock = Cell::new(start);
    let duration = Duration::from_secs(2);
    let flow = Flow {
        page: "form",
        state: "state",
        port: 1234,
        head_timeout: duration,
        timeout: duration,
    };
    let error = wait(
        &Quiet,
        &flow,
        || clock.get(),
        || clock.set(clock.get() + duration),
    )
    .unwrap_err();
    assert!(error.contains("did not redirect back"), "{error}");
}
