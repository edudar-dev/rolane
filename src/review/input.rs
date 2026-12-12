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
