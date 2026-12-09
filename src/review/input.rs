//! The review a caller writes on standard input.

use serde_json::Value;

use crate::diff::{Comment, Side};

/// A parsed review: what the caller wants said and which threads they verified fixed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ReviewInput {
    pub(crate) body: String,
    pub(crate) comments: Vec<Comment>,
    pub(crate) resolve_thread_ids: Vec<String>,
}

type Fields = serde_json::Map<String, Value>;

/// Parses the JSON object documented in the README. Every problem is an error naming
/// the field: a typo must not quietly drop a comment or a thread to resolve.
pub(crate) fn parse_input(text: &str) -> Result<ReviewInput, String> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| format!("the review is not valid JSON: {error}"))?;
    let Value::Object(mut fields) = value else {
        return Err("the review must be a JSON object".to_owned());
    };
    let body = match fields.remove("body") {
        None => return Err("`body` is required (it may be an empty string)".to_owned()),
        Some(Value::String(body)) => body,
        Some(_) => return Err("`body` must be a string".to_owned()),
    };
    let comments = match fields.remove("comments") {
        None => Vec::new(),
        Some(Value::Array(items)) => comments(items)?,
        Some(_) => return Err("`comments` must be an array".to_owned()),
    };
    let resolve_thread_ids = match fields.remove("resolve_thread_ids") {
        None => Vec::new(),
        Some(Value::Array(items)) => thread_ids(items)?,
        Some(_) => return Err("`resolve_thread_ids` must be an array".to_owned()),
    };
    if let Some(unknown) = fields.keys().next() {
        return Err(format!("unknown field `{unknown}`"));
    }
    Ok(ReviewInput {
        body,
        comments,
        resolve_thread_ids,
    })
}

fn comments(items: Vec<Value>) -> Result<Vec<Comment>, String> {
    let mut comments = Vec::new();
    for (index, item) in items.into_iter().enumerate() {
        let name = format!("comments[{index}]");
        let Value::Object(fields) = item else {
            return Err(format!("`{name}` must be an object"));
        };
        comments.push(comment(&name, fields)?);
    }
    Ok(comments)
}

fn comment(name: &str, mut fields: Fields) -> Result<Comment, String> {
    let path = required_text(&mut fields, name, "path")?;
    let line = line_number(fields.remove("line"), name, "line")?
        .ok_or_else(|| format!("`{name}.line` is required"))?;
    let start_line = line_number(fields.remove("start_line"), name, "start_line")?;
    let side = match fields.remove("side") {
        None => Side::Right,
        Some(Value::String(side)) if side == "RIGHT" => Side::Right,
        Some(Value::String(side)) if side == "LEFT" => Side::Left,
        Some(_) => return Err(format!("`{name}.side` must be \"LEFT\" or \"RIGHT\"")),
    };
    let body = required_text(&mut fields, name, "body")?;
    if let Some(unknown) = fields.keys().next() {
        return Err(format!("`{name}`: unknown field `{unknown}`"));
    }
    Ok(Comment {
        path,
        side,
        start_line,
        line,
        body,
    })
}

/// A string that must be there and say something.
fn required_text(fields: &mut Fields, name: &str, field: &str) -> Result<String, String> {
    match fields.remove(field) {
        None => Err(format!("`{name}.{field}` is required")),
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(text),
        Some(Value::String(_)) => Err(format!("`{name}.{field}` must not be empty")),
        Some(_) => Err(format!("`{name}.{field}` must be a string")),
    }
}

fn line_number(value: Option<Value>, name: &str, field: &str) -> Result<Option<u32>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    value
        .as_u64()
        .and_then(|line| u32::try_from(line).ok())
        .filter(|&line| line > 0)
        .map(Some)
        .ok_or_else(|| format!("`{name}.{field}` must be a positive integer"))
}

fn thread_ids(items: Vec<Value>) -> Result<Vec<String>, String> {
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| match item {
            Value::String(id) if !id.trim().is_empty() => Ok(id),
            Value::String(_) => Err(format!("`resolve_thread_ids[{index}]` must not be empty")),
            _ => Err(format!("`resolve_thread_ids[{index}]` must be a string")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<ReviewInput, String> {
        parse_input(text)
    }

    fn rejected(text: &str, wanted: &str) {
        let error = parse(text).expect_err(text);
        assert!(error.contains(wanted), "{text}\n  -> {error}");
    }

    #[test]
    fn body_alone_is_a_review() {
        let input = parse(r#"{"body": "Looks good."}"#).unwrap();
        assert_eq!(input.body, "Looks good.");
        assert!(input.comments.is_empty() && input.resolve_thread_ids.is_empty());
    }

    #[test]
    fn full_review_keeps_every_field() {
        let input = parse(
            r#"{"body": "", "resolve_thread_ids": ["PRRT_a", "PRRT_b"], "comments": [
                {"path": "src/lib.rs", "line": 12, "body": "P2: rename."},
                {"path": "src/lib.rs", "line": 9, "start_line": 7, "side": "LEFT", "body": "Why?"}
            ]}"#,
        )
        .unwrap();
        assert_eq!(input.resolve_thread_ids, ["PRRT_a", "PRRT_b"]);
        let expected = |side, start_line, line, body: &str| Comment {
            path: "src/lib.rs".into(),
            side,
            start_line,
            line,
            body: body.into(),
        };
        assert_eq!(
            input.comments,
            [
                expected(Side::Right, None, 12, "P2: rename."),
                expected(Side::Left, Some(7), 9, "Why?"),
            ]
        );
    }

    #[test]
    fn invalid_input_names_the_field() {
        let cases = [
            ("", "not valid JSON"),
            ("[]", "must be a JSON object"),
            (r#"{}"#, "`body` is required"),
            (r#"{"body": 3}"#, "`body` must be a string"),
            (r#"{"body": "x", "bodyy": ""}"#, "unknown field `bodyy`"),
            (
                r#"{"body": "x", "comments": {}}"#,
                "`comments` must be an array",
            ),
            (
                r#"{"body": "x", "comments": [1]}"#,
                "`comments[0]` must be an object",
            ),
            (
                r#"{"body": "x", "comments": [{"line": 1, "body": "b"}]}"#,
                "`comments[0].path` is required",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "", "line": 1, "body": "b"}]}"#,
                "`comments[0].path` must not be empty",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "f", "body": "b"}]}"#,
                "`comments[0].line` is required",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "f", "line": 0, "body": "b"}]}"#,
                "`comments[0].line` must be a positive integer",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "f", "line": 5000000000, "body": "b"}]}"#,
                "`comments[0].line` must be a positive integer",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "f", "line": 2, "start_line": -1, "body": "b"}]}"#,
                "`comments[0].start_line` must be a positive integer",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "f", "line": 1, "side": "left", "body": "b"}]}"#,
                "`comments[0].side` must be \"LEFT\" or \"RIGHT\"",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "f", "line": 1}]}"#,
                "`comments[0].body` is required",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "f", "line": 1, "body": " "}]}"#,
                "`comments[0].body` must not be empty",
            ),
            (
                r#"{"body": "x", "comments": [{"path": "f", "line": 1, "body": "b", "lines": 2}]}"#,
                "`comments[0]`: unknown field `lines`",
            ),
            (
                r#"{"body": "x", "resolve_thread_ids": "PRRT_a"}"#,
                "`resolve_thread_ids` must be an array",
            ),
            (
                r#"{"body": "x", "resolve_thread_ids": ["PRRT_a", 7]}"#,
                "`resolve_thread_ids[1]` must be a string",
            ),
            (
                r#"{"body": "x", "resolve_thread_ids": [""]}"#,
                "`resolve_thread_ids[0]` must not be empty",
            ),
        ];
        for (text, wanted) in cases {
            rejected(text, wanted);
        }
    }
}
