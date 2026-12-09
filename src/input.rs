//! Text a command reads from standard input.

use std::io::Read;

/// The whole input as UTF-8 text without trailing whitespace. Empty input is an error:
/// nothing useful is posted from it.
pub(crate) fn read_body(mut reader: impl Read) -> Result<String, String> {
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read standard input: {error}"))?;
    let text = String::from_utf8(bytes).map_err(|_| "standard input is not valid UTF-8")?;
    let body = text.trim_end();
    if body.trim_start().is_empty() {
        return Err("the body on standard input is empty".to_owned());
    }
    Ok(body.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
