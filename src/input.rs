//! Text input for replies and reviews.

use std::io::Read;

/// The whole input as UTF-8 text without trailing whitespace. Empty input is an error:
/// nothing useful is posted from it.
pub fn read_body(reader: impl Read) -> Result<String, String> {
    read_text(reader, "standard input")
}

fn read_text(mut reader: impl Read, source: &str) -> Result<String, String> {
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read {source}: {error}"))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{source} is not valid UTF-8"))?;
    let body = text.trim_end();
    if body.trim_start().is_empty() {
        return Err(format!("the body on {source} is empty"));
    }
    Ok(body.to_owned())
}

/// Read the selected body, falling back to standard input.
pub fn read_source(source: &crate::cli::BodyArgs, stdin: impl Read) -> Result<String, String> {
    if let Some(body) = &source.body {
        return read_text(body.as_bytes(), "--body");
    }
    if let Some(path) = &source.body_file {
        let file = std::fs::File::open(path)
            .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        return read_text(file, &path.display().to_string());
    }
    read_body(stdin)
}
