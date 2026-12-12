use std::cell::Cell;
use std::io::{self, Cursor, Read, Write};
use std::time::{Duration, Instant};

use rolane::init::loopback::protocol::Connection;
use rolane::init::loopback::wait::{Flow, Incoming, wait};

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

struct DrippingClient {
    input: Cursor<Vec<u8>>,
    clock: std::rc::Rc<Cell<Instant>>,
    advance: Duration,
    output: std::rc::Rc<std::cell::RefCell<Vec<u8>>>,
}
impl Read for DrippingClient {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let count = self.input.read(&mut bytes[..1])?;
        self.clock.set(self.clock.get() + self.advance);
        Ok(count)
    }
}
impl Write for DrippingClient {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.output.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Connection for DrippingClient {
    fn set_blocking(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn set_read_timeout(&mut self, timeout: Duration) -> io::Result<()> {
        if timeout.is_zero() {
            Err(io::ErrorKind::InvalidInput.into())
        } else {
            Ok(())
        }
    }
}
struct Scripted(std::cell::RefCell<std::collections::VecDeque<DrippingClient>>);
impl Incoming for Scripted {
    type Client = DrippingClient;
    fn accept(&self) -> io::Result<DrippingClient> {
        self.0
            .borrow_mut()
            .pop_front()
            .ok_or_else(|| io::ErrorKind::WouldBlock.into())
    }
}
fn client(raw: &str, clock: &std::rc::Rc<Cell<Instant>>, advance: Duration) -> DrippingClient {
    DrippingClient {
        input: Cursor::new(raw.as_bytes().to_vec()),
        clock: std::rc::Rc::clone(clock),
        advance,
        output: Default::default(),
    }
}

#[test]
fn slow_head_is_cut_off_and_the_next_callback_can_succeed() {
    let clock = std::rc::Rc::new(Cell::new(Instant::now()));
    let tick = Duration::from_secs(1);
    let head_timeout = Duration::from_secs(2);
    let flow = Flow {
        page: "form",
        state: "state",
        port: 1234,
        head_timeout,
        timeout: Duration::from_secs(20),
    };
    let slow = client(
        "GET / HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n",
        &clock,
        tick,
    );
    let output = std::rc::Rc::clone(&slow.output);
    let valid = client(
        "GET /callback?code=ok&state=state HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n",
        &clock,
        Duration::ZERO,
    );
    let incoming = Scripted(std::cell::RefCell::new([slow, valid].into()));
    assert_eq!(
        wait(
            &incoming,
            &flow,
            || clock.get(),
            || clock.set(clock.get() + tick)
        ),
        Ok("ok".into())
    );
    assert!(
        String::from_utf8(output.borrow().clone())
            .unwrap()
            .starts_with("HTTP/1.1 405")
    );
}

#[test]
fn slow_client_cannot_outlast_the_flow_deadline() {
    let clock = std::rc::Rc::new(Cell::new(Instant::now()));
    let tick = Duration::from_secs(1);
    let flow = Flow {
        page: "form",
        state: "state",
        port: 1234,
        head_timeout: Duration::from_secs(5),
        timeout: Duration::from_secs(2),
    };
    let slow = client(
        "GET / HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n",
        &clock,
        tick,
    );
    let incoming = Scripted(std::cell::RefCell::new([slow].into()));
    let error = wait(
        &incoming,
        &flow,
        || clock.get(),
        || clock.set(clock.get() + tick),
    )
    .unwrap_err();
    assert!(error.contains("did not redirect back"), "{error}");
}
