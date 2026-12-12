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
