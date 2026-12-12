use rolane::diff::{Comment, Side};
use rolane::review::input::{ReviewInput, parse_input};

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
