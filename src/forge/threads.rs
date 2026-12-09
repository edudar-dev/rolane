//! Review threads over GitHub's GraphQL API: the requests to send and what the answers
//! mean. Pure: no I/O.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use super::answers::{body, refusal};
use super::http::Response;
use crate::config::Repo;

/// GitHub's largest page for a connection.
const PAGE_SIZE: u32 = 100;

const THREADS_QUERY: &str = "query($owner: String!, $name: String!, $number: Int!, \
    $after: String, $pageSize: Int!) { repository(owner: $owner, name: $name) { \
    pullRequest(number: $number) { reviewThreads(first: $pageSize, after: $after) { \
    pageInfo { hasNextPage endCursor } nodes { id isResolved isOutdated path line \
    originalLine comments(last: 1) { nodes { url body author { login } } } \
    opening: comments(first: 1) { nodes { author { login } } } } } } } }";

const REPLY_MUTATION: &str = "mutation($thread: ID!, $body: String!) { \
    addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, \
    body: $body}) { comment { id url } } }";

const RESOLVE_MUTATION: &str = "mutation($thread: ID!) { \
    resolveReviewThread(input: {threadId: $thread}) { thread { id isResolved } } }";

/// An open review thread: its latest comment, and who opened it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReviewThread {
    /// The GraphQL node ID, which `reply` takes.
    pub(crate) thread_id: String,
    pub(crate) path: String,
    /// `None` when the thread no longer maps onto the current diff, or covers a file.
    pub(crate) line: Option<u64>,
    pub(crate) original_line: Option<u64>,
    pub(crate) is_outdated: bool,
    /// The author of the latest comment; `None` when the account is gone.
    pub(crate) author: Option<String>,
    /// The author of the first comment, who owns the thread (D8); `None` when the
    /// account is gone.
    pub(crate) opened_by: Option<String>,
    pub(crate) comment_url: String,
    pub(crate) comment_body: String,
}

/// The comment a reply created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PostedReply {
    pub(crate) comment_id: String,
    pub(crate) url: String,
}

/// One page of unresolved threads.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ThreadsPage {
    pub(super) threads: Vec<ReviewThread>,
    /// The cursor of the next page, if there is one.
    pub(super) next_cursor: Option<String>,
}

pub(super) fn threads_request(repo: &Repo, pr: u64, cursor: Option<&str>) -> String {
    let Repo { owner, name } = repo;
    json!({
        "query": THREADS_QUERY,
        "variables": {
            "owner": owner, "name": name, "number": pr,
            "after": cursor, "pageSize": PAGE_SIZE,
        },
    })
    .to_string()
}

pub(super) fn reply_request(thread_id: &str, body: &str) -> String {
    json!({ "query": REPLY_MUTATION, "variables": { "thread": thread_id, "body": body } })
        .to_string()
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the review backends, added next")
)]
pub(super) fn resolve_request(thread_id: &str) -> String {
    json!({ "query": RESOLVE_MUTATION, "variables": { "thread": thread_id } }).to_string()
}

/// Every unresolved thread of the pull request, fetching pages with `send`, which takes
/// a request body and returns the response.
pub(super) fn all_unresolved_threads(
    repo: &Repo,
    pr: u64,
    mut send: impl FnMut(String) -> Result<Response, String>,
) -> Result<Vec<ReviewThread>, String> {
    let Repo { owner, name } = repo;
    let mut threads = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let page = send(threads_request(repo, pr, cursor.as_deref()))
            .and_then(|response| threads_page(&response))
            .map_err(|error| {
                format!("cannot list the review threads of {owner}/{name}#{pr}: {error}")
            })?;
        threads.extend(page.threads);
        match page.next_cursor {
            None => return Ok(threads),
            // A cursor that does not advance would loop forever.
            Some(next) if cursor.as_deref() == Some(&next) => {
                return Err("GitHub repeated a page cursor".to_owned());
            }
            Some(next) => cursor = Some(next),
        }
    }
}

/// The unresolved threads of a page. Any GraphQL error fails the whole page, even when
/// the answer also carries data.
pub(super) fn threads_page(response: &Response) -> Result<ThreadsPage, String> {
    #[derive(Deserialize)]
    struct Data {
        repository: Option<Repository>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Repository {
        pull_request: Option<PullRequest>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct PullRequest {
        review_threads: Threads,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Threads {
        page_info: PageInfo,
        nodes: Vec<Node>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct PageInfo {
        has_next_page: bool,
        end_cursor: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Node {
        id: String,
        is_resolved: bool,
        is_outdated: bool,
        path: String,
        line: Option<u64>,
        original_line: Option<u64>,
        comments: Comments,
        opening: Opening,
    }
    #[derive(Deserialize)]
    struct Opening {
        nodes: Vec<OpeningComment>,
    }
    #[derive(Deserialize)]
    struct OpeningComment {
        author: Option<Author>,
    }
    #[derive(Deserialize)]
    struct Comments {
        nodes: Vec<Comment>,
    }
    #[derive(Deserialize)]
    struct Comment {
        url: String,
        body: String,
        author: Option<Author>,
    }
    #[derive(Deserialize)]
    struct Author {
        login: String,
    }

    let data: Data = graphql_data(response)?;
    let threads = data
        .repository
        .and_then(|repository| repository.pull_request)
        .ok_or("the pull request was not found")?
        .review_threads;
    let next_cursor = match (
        threads.page_info.has_next_page,
        threads.page_info.end_cursor,
    ) {
        (false, _) => None,
        (true, Some(cursor)) => Some(cursor),
        (true, None) => return Err("GitHub announced another page without a cursor".to_owned()),
    };
    let mut open = Vec::new();
    for node in threads.nodes.into_iter().filter(|node| !node.is_resolved) {
        let comment = node
            .comments
            .nodes
            .into_iter()
            .next_back()
            .ok_or("GitHub returned a thread without comments")?;
        let opening = node
            .opening
            .nodes
            .into_iter()
            .next()
            .ok_or("GitHub returned a thread without comments")?;
        open.push(ReviewThread {
            thread_id: node.id,
            path: node.path,
            line: node.line,
            original_line: node.original_line,
            is_outdated: node.is_outdated,
            author: comment.author.map(|author| author.login),
            opened_by: opening.author.map(|author| author.login),
            comment_url: comment.url,
            comment_body: comment.body,
        });
    }
    Ok(ThreadsPage {
        threads: open,
        next_cursor,
    })
}

pub(super) fn posted_reply(response: &Response) -> Result<PostedReply, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Data {
        add_pull_request_review_thread_reply: Option<Payload>,
    }
    #[derive(Deserialize)]
    struct Payload {
        comment: Option<Comment>,
    }
    #[derive(Deserialize)]
    struct Comment {
        id: String,
        url: String,
    }

    let data: Data = graphql_data(response)?;
    let comment = data
        .add_pull_request_review_thread_reply
        .and_then(|payload| payload.comment)
        .ok_or("GitHub did not return the new comment")?;
    Ok(PostedReply {
        comment_id: comment.id,
        url: comment.url,
    })
}

/// Succeeds only when GitHub confirms the thread is now resolved.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the review backends, added next")
)]
pub(super) fn thread_resolved(response: &Response) -> Result<(), String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Data {
        resolve_review_thread: Option<Payload>,
    }
    #[derive(Deserialize)]
    struct Payload {
        thread: Option<Thread>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Thread {
        is_resolved: bool,
    }
    let data: Data = graphql_data(response)?;
    match data
        .resolve_review_thread
        .and_then(|payload| payload.thread)
    {
        Some(Thread { is_resolved: true }) => Ok(()),
        Some(_) => Err("GitHub left the thread unresolved".to_owned()),
        None => Err("GitHub did not return the thread".to_owned()),
    }
}

/// The `data` of a GraphQL answer. GitHub answers `200` with an `errors` list for a
/// failed query, and may still send partial data, which is never used.
pub(super) fn graphql_data<T: DeserializeOwned>(response: &Response) -> Result<T, String> {
    #[derive(Deserialize)]
    struct Envelope<T> {
        data: Option<T>,
        #[serde(default)]
        errors: Vec<GraphqlError>,
    }
    #[derive(Deserialize)]
    struct GraphqlError {
        message: String,
    }
    if response.status != 200 {
        return Err(refusal(response));
    }
    let envelope: Envelope<T> = body(response)?;
    if let Some(first) = envelope.errors.first() {
        return Err(format!("GitHub reported an error: {}", first.message));
    }
    envelope
        .data
        .ok_or_else(|| "GitHub's answer had no data".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget() -> Repo {
        Repo {
            owner: "my-org".into(),
            name: "widget".into(),
        }
    }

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
        let deleted =
            node("T1", "false", "false", "1").replace(r#"{"login": "first-author"}"#, "null");
        let page = threads_page(&page(&[deleted], false, "null")).unwrap();
        assert_eq!(page.threads[0].opened_by, None);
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
}
