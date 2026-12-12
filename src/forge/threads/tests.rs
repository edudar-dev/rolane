use super::http::Response;
use super::threads::{ReviewThread, threads_page};

fn response(status: u16, body: &str) -> Response {
    Response {
        status,
        body: body.to_owned(),
    }
}

/// One thread node; `resolved` and `outdated` are JSON booleans, `line` a JSON number
/// or `null`.
fn node(id: &str, resolved: &str, outdated: &str, line: &str) -> String {
    format!(
        r#"{{"id": "{id}", "isResolved": {resolved}, "isOutdated": {outdated},
        "path": "src/lib.rs", "line": {line}, "originalLine": 7,
        "comments": {{"nodes": [{{"url": "https://example.test/{id}",
        "body": "Please rename this.", "author": {{"login": "octocat"}}}}]}},
        "opening": {{"nodes": [{{"author": {{"login": "first-author"}}}}]}}}}"#
    )
}

fn page(nodes: &[String], has_next: bool, cursor: &str) -> Response {
    let data = format!(
        r#"{{"data": {{"repository": {{"pullRequest": {{"reviewThreads": {{
        "pageInfo": {{"hasNextPage": {has_next}, "endCursor": {cursor}}},
        "nodes": [{}]}}}}}}}}}}"#,
        nodes.join(",")
    );
    response(200, &data)
}

#[test]
fn keeps_only_unresolved_threads_with_their_latest_comment() {
    let nodes = [
        node("T1", "false", "false", "12"),
        node("T2", "true", "false", "13"),
    ];
    let page = threads_page(&page(&nodes, false, "null")).unwrap();
    assert_eq!(page.next_cursor, None);
    assert_eq!(
        page.threads,
        [ReviewThread {
            thread_id: "T1".into(),
            path: "src/lib.rs".into(),
            line: Some(12),
            original_line: Some(7),
            is_outdated: false,
            author: Some("octocat".into()),
            opened_by: Some("first-author".into()),
            comment_url: "https://example.test/T1".into(),
            comment_body: "Please rename this.".into(),
        }]
    );
}

#[test]
fn outdated_thread_has_no_current_line() {
    let page = threads_page(&page(&[node("T1", "false", "true", "null")], false, "null"));
    let thread = &page.unwrap().threads[0];
    assert_eq!((thread.line, thread.original_line), (None, Some(7)));
    assert!(thread.is_outdated);
}

#[test]
fn deleted_author_is_none() {
    let deleted = node("T1", "false", "false", "1").replace(r#"{"login": "octocat"}"#, "null");
    let page = threads_page(&page(&[deleted], false, "null")).unwrap();
    assert_eq!(page.threads[0].author, None);
    assert_eq!(page.threads[0].opened_by.as_deref(), Some("first-author"));
}

#[test]
fn thread_owner_is_the_first_comment_not_the_latest() {
    let reopened = node("T1", "false", "false", "1")
        .replace(r#"{"login": "first-author"}"#, r#"{"login": "owner-bot"}"#);
    let page = threads_page(&page(&[reopened], false, "null")).unwrap();
    let thread = &page.threads[0];
    assert_eq!(thread.opened_by.as_deref(), Some("owner-bot"));
    assert_eq!(thread.author.as_deref(), Some("octocat"));
}

#[test]
fn deleted_opening_author_is_none() {
    let deleted = node("T1", "false", "false", "1").replace(r#"{"login": "first-author"}"#, "null");
    let page = threads_page(&page(&[deleted], false, "null")).unwrap();
    assert_eq!(page.threads[0].opened_by, None);
}
