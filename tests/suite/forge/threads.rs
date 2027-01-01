use rolane::config::Repo;
use rolane::forge::http::Response;
use rolane::forge::threads::*;

fn response(status: u16, body: &str) -> Response {
    Response {
        status,
        body: body.to_owned(),
        headers: Default::default(),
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

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

#[test]
fn announced_next_page_gives_its_cursor() {
    let page = threads_page(&page(&[], true, r#""abc""#)).unwrap();
    assert_eq!(page.next_cursor.as_deref(), Some("abc"));
    assert!(threads_page(&page_without_cursor()).is_err());
}

fn page_without_cursor() -> Response {
    page(&[], true, "null")
}

#[test]
fn graphql_errors_fail_even_with_data() {
    let with_data = page(&[node("T1", "false", "false", "1")], false, "null")
        .body
        .replacen('{', r#"{"errors": [{"message": "boom"}],"#, 1);
    for body in [
        r#"{"data": null, "errors": [{"message": "Could not resolve"}]}"#,
        with_data.as_str(),
    ] {
        let error = threads_page(&response(200, body)).unwrap_err();
        assert!(error.starts_with("GitHub reported an error: "), "{error}");
    }
}

#[test]
fn unusable_answers_are_errors_without_echoing_the_body() {
    for (status, body) in [
        (401, r#"{"message": "Bad credentials"}"#),
        (200, "<html>not-a-real-token"),
        (200, r#"{"data": {"repository": null}}"#),
        (200, r#"{"data": {"repository": {"pullRequest": null}}}"#),
        (200, r#"{"data": null}"#),
    ] {
        let error = threads_page(&response(status, body)).unwrap_err();
        assert!(!error.contains("not-a-real-token"), "{error}");
    }
}

#[test]
fn thread_without_comments_is_an_error() {
    let empty = node("T1", "false", "false", "1").replace(r#"[{"url""#, r#"[], "x": [{"url""#);
    let body = page(&[empty], false, "null");
    assert!(threads_page(&body).is_err());
}

#[test]
fn requests_carry_their_variables() {
    let request: serde_json::Value =
        serde_json::from_str(&threads_request(&widget(), 15, Some("abc"))).unwrap();
    let variables = &request["variables"];
    assert_eq!(variables["owner"], "my-org");
    assert_eq!(variables["name"], "widget");
    assert_eq!(variables["number"], 15);
    assert_eq!(variables["after"], "abc");
    let first: serde_json::Value =
        serde_json::from_str(&threads_request(&widget(), 15, None)).unwrap();
    assert!(first["variables"]["after"].is_null());

    let reply: serde_json::Value =
        serde_json::from_str(&reply_request("T1", "Fixed in abc1234.")).unwrap();
    assert_eq!(reply["variables"]["thread"], "T1");
    assert_eq!(reply["variables"]["body"], "Fixed in abc1234.");
    assert!(
        reply["query"]
            .as_str()
            .unwrap()
            .contains("addPullRequestReviewThreadReply")
    );
}

#[test]
fn reply_gives_the_new_comment() {
    let body = r#"{"data": {"addPullRequestReviewThreadReply":
        {"comment": {"id": "C1", "url": "https://example.test/C1"}}}}"#;
    let reply = posted_reply(&response(200, body)).unwrap();
    assert_eq!(
        reply,
        PostedReply {
            comment_id: "C1".into(),
            url: "https://example.test/C1".into()
        }
    );
}

#[test]
fn failed_reply_is_an_error() {
    for body in [
        r#"{"data": {"addPullRequestReviewThreadReply": null}, "errors": [{"message": "no such thread"}]}"#,
        r#"{"data": {"addPullRequestReviewThreadReply": {"comment": null}}}"#,
        r#"{"data": {"addPullRequestReviewThreadReply":
            {"comment": {"id": "C1", "url": "u"}}}, "errors": [{"message": "late"}]}"#,
    ] {
        assert!(posted_reply(&response(200, body)).is_err(), "{body}");
    }
    assert!(posted_reply(&response(403, "")).is_err());
}

#[test]
fn resolve_request_carries_the_thread() {
    let request: serde_json::Value = serde_json::from_str(&resolve_request("T1")).unwrap();
    assert_eq!(request["variables"]["thread"], "T1");
    assert!(
        request["query"]
            .as_str()
            .unwrap()
            .contains("resolveReviewThread")
    );
}

#[test]
fn only_a_confirmed_resolution_succeeds() {
    let answer = |inner: &str| {
        response(
            200,
            &format!(r#"{{"data": {{"resolveReviewThread": {inner}}}}}"#),
        )
    };
    assert_eq!(
        thread_resolved(&answer(r#"{"thread": {"id": "T1", "isResolved": true}}"#)),
        Ok(())
    );
    for inner in [
        r#"{"thread": {"id": "T1", "isResolved": false}}"#,
        r#"{"thread": null}"#,
        "null",
    ] {
        assert!(thread_resolved(&answer(inner)).is_err(), "{inner}");
    }
    assert!(thread_resolved(&response(200, r#"{"errors": [{"message": "no"}]}"#)).is_err());
    assert!(thread_resolved(&response(403, "")).is_err());
}
