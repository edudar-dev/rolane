use std::io::Read;

use rolane::input::read_body;

#[test]
fn reads_everything_and_drops_trailing_whitespace() {
    let input = "Fixed in abc1234.\n\nThanks!\n\n";
    assert_eq!(
        read_body(input.as_bytes()).unwrap(),
        "Fixed in abc1234.\n\nThanks!"
    );
}

#[test]
fn keeps_leading_indentation() {
    assert_eq!(read_body("    code\n".as_bytes()).unwrap(), "    code");
}

#[test]
fn empty_or_blank_input_is_an_error() {
    for input in ["", "\n", " \t\r\n\n"] {
        let error = read_body(input.as_bytes()).unwrap_err();
        assert!(error.contains("empty"), "{input:?}: {error}");
    }
}

#[test]
fn invalid_utf8_is_an_error() {
    let error = read_body(&b"ok \xff\xfe"[..]).unwrap_err();
    assert!(error.contains("UTF-8"), "{error}");
}

struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed"))
    }
}

#[test]
fn read_failure_is_an_error() {
    assert!(read_body(Broken).unwrap_err().contains("closed"));
}
