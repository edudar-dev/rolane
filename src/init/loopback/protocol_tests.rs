use std::io::{Cursor, Read, Write};
use std::time::{Duration, Instant};

use super::protocol::{Connection, Outcome, RequestContext, handle};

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
