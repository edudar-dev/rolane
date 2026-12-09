//! Output formatting (D10): labeled plain text and JSON. Pure, so tests need no I/O.

use std::fmt;

use serde::Serialize;

use crate::forge::{PostedReply, ReviewThread};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Outcome {
    Ok,
    Error,
    Skipped,
}

/// One checked fact, as a status word plus what to tell the reader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Check {
    status: Outcome,
    detail: String,
}

impl Check {
    pub(crate) fn ok(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Ok, detail)
    }

    pub(crate) fn error(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Error, detail)
    }

    pub(crate) fn skipped(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Skipped, detail)
    }

    fn new(status: Outcome, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self { status, detail }
    }

    fn is_error(&self) -> bool {
        self.status == Outcome::Error
    }
}

impl fmt::Display for Check {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let detail = &self.detail;
        match self.status {
            Outcome::Ok => write!(formatter, "{detail}"),
            Outcome::Error => write!(formatter, "error: {detail}"),
            Outcome::Skipped => write!(formatter, "skipped: {detail}"),
        }
    }
}

/// What `status` found for one role. None of these ever holds a key or a token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct RoleStatus {
    pub(crate) role: String,
    pub(crate) config: Check,
    pub(crate) keyring: Check,
    pub(crate) installation: Check,
    pub(crate) token: Check,
}

impl RoleStatus {
    fn has_error(&self) -> bool {
        [&self.config, &self.keyring, &self.installation, &self.token]
            .into_iter()
            .any(Check::is_error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StatusReport {
    pub(crate) repository: Check,
    pub(crate) roles: Vec<RoleStatus>,
}

impl StatusReport {
    pub(crate) fn has_errors(&self) -> bool {
        self.roles.iter().any(RoleStatus::has_error)
    }
}

pub(crate) fn status_text(report: &StatusReport) -> String {
    let mut text = format!("repository: {}\n", report.repository);
    for status in &report.roles {
        let RoleStatus {
            role,
            config,
            keyring,
            installation,
            token,
        } = status;
        text.push_str(&format!(
            "\nrole: {role}\n  config: {config}\n  keyring: {keyring}\n  \
             installation: {installation}\n  token: {token}\n"
        ));
    }
    text
}

pub(crate) fn status_json(report: &StatusReport) -> Result<String, String> {
    serde_json::to_string(report).map_err(|error| format!("cannot encode JSON: {error}"))
}

/// Where a thread sits. An outdated thread has no current line, so it says so instead of
/// naming a line the file no longer has.
fn location(thread: &ReviewThread) -> String {
    let path = &thread.path;
    let outdated = thread.is_outdated;
    match (thread.line, thread.original_line) {
        (Some(line), _) if outdated => format!("{path}:{line} (outdated)"),
        (Some(line), _) => format!("{path}:{line}"),
        (None, Some(original)) if outdated => {
            format!("{path} (outdated, originally line {original})")
        }
        (None, _) if outdated => format!("{path} (outdated)"),
        (None, _) => path.clone(),
    }
}

/// One block per thread, `thread_id:` first. A multi-line comment continues on indented
/// lines, so a block never contains a line that starts with another label.
pub(crate) fn threads_text(threads: &[ReviewThread]) -> String {
    if threads.is_empty() {
        return "unresolved_threads: 0\n".to_owned();
    }
    let blocks = threads.iter().map(|thread| {
        let author = thread.author.as_deref().unwrap_or("(deleted user)");
        let comment = thread.comment_body.trim_end().replace('\n', "\n  ");
        format!(
            "thread_id: {}\nlocation: {}\nauthor: {author}\nurl: {}\ncomment: {comment}\n",
            thread.thread_id,
            location(thread),
            thread.comment_url,
        )
    });
    blocks.collect::<Vec<_>>().join("\n")
}

pub(crate) fn threads_json(threads: &[ReviewThread]) -> Result<String, String> {
    #[derive(Serialize)]
    struct Thread<'a> {
        thread_id: &'a str,
        path: &'a str,
        line: Option<u64>,
        original_line: Option<u64>,
        outdated: bool,
        author: Option<&'a str>,
        url: &'a str,
        comment: &'a str,
    }
    let threads = threads
        .iter()
        .map(|thread| Thread {
            thread_id: &thread.thread_id,
            path: &thread.path,
            line: thread.line,
            original_line: thread.original_line,
            outdated: thread.is_outdated,
            author: thread.author.as_deref(),
            url: &thread.comment_url,
            comment: &thread.comment_body,
        })
        .collect::<Vec<_>>();
    to_json(&serde_json::json!({ "threads": threads }))
}

pub(crate) fn reply_text(thread_id: &str, reply: &PostedReply) -> String {
    let PostedReply { comment_id, url } = reply;
    format!("thread_id: {thread_id}\ncomment_id: {comment_id}\nurl: {url}\n")
}

pub(crate) fn reply_json(thread_id: &str, reply: &PostedReply) -> Result<String, String> {
    let PostedReply { comment_id, url } = reply;
    to_json(&serde_json::json!({ "thread_id": thread_id, "comment_id": comment_id, "url": url }))
}

fn to_json(value: &serde_json::Value) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| format!("cannot encode JSON: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy() -> RoleStatus {
        RoleStatus {
            role: "reviewer".into(),
            config: Check::ok("ok"),
            keyring: Check::ok("key found"),
            installation: Check::ok("found"),
            token: Check::ok("minted"),
        }
    }

    fn fallback() -> RoleStatus {
        RoleStatus {
            role: "implementer".into(),
            installation: Check::ok("not installed; gh uses normal authentication"),
            token: Check::skipped("not installed"),
            ..healthy()
        }
    }

    fn report(roles: Vec<RoleStatus>) -> StatusReport {
        StatusReport {
            repository: Check::ok("my-org/widget"),
            roles,
        }
    }

    #[test]
    fn plain_text_has_one_labeled_line_per_fact() {
        let text = status_text(&report(vec![healthy(), fallback()]));
        assert_eq!(
            text,
            "repository: my-org/widget\n\
             \n\
             role: reviewer\n  config: ok\n  keyring: key found\n  installation: found\n  \
             token: minted\n\
             \n\
             role: implementer\n  config: ok\n  keyring: key found\n  \
             installation: not installed; gh uses normal authentication\n  \
             token: skipped: not installed\n"
        );
    }

    #[test]
    fn plain_text_marks_errors_and_skips() {
        let failed = RoleStatus {
            keyring: Check::error("no private key"),
            installation: Check::skipped("no key"),
            token: Check::skipped("no key"),
            ..healthy()
        };
        let mut report = report(vec![failed]);
        report.repository = Check::skipped("pass --repo");
        let text = status_text(&report);
        assert!(
            text.contains("repository: skipped: pass --repo\n"),
            "{text}"
        );
        assert!(
            text.contains("  keyring: error: no private key\n"),
            "{text}"
        );
    }

    #[test]
    fn json_carries_the_same_facts() {
        let json = status_json(&report(vec![fallback()])).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let expected = serde_json::json!({
            "repository": { "status": "ok", "detail": "my-org/widget" },
            "roles": [{
                "role": "implementer",
                "config": { "status": "ok", "detail": "ok" },
                "keyring": { "status": "ok", "detail": "key found" },
                "installation": {
                    "status": "ok",
                    "detail": "not installed; gh uses normal authentication"
                },
                "token": { "status": "skipped", "detail": "not installed" },
            }],
        });
        assert_eq!(value, expected);
    }

    #[test]
    fn only_an_error_check_makes_the_report_fail() {
        assert!(!report(vec![healthy(), fallback()]).has_errors());
        let broken = RoleStatus {
            config: Check::error("unsupported provider"),
            ..healthy()
        };
        assert!(report(vec![healthy(), broken]).has_errors());
        let mut skipped_repo = report(vec![healthy()]);
        skipped_repo.repository = Check::skipped("no origin");
        assert!(!skipped_repo.has_errors());
    }

    fn thread() -> ReviewThread {
        ReviewThread {
            thread_id: "PRRT_example1".into(),
            path: "src/lib.rs".into(),
            line: Some(12),
            original_line: Some(12),
            is_outdated: false,
            author: Some("octocat".into()),
            opened_by: Some("octocat".into()),
            comment_url: "https://example.test/pull/1#discussion_r1".into(),
            comment_body: "Please rename this.\n\nIt shadows the module.\n".into(),
        }
    }

    fn outdated() -> ReviewThread {
        ReviewThread {
            thread_id: "PRRT_example2".into(),
            line: None,
            original_line: Some(40),
            is_outdated: true,
            author: None,
            comment_body: "Gone now?".into(),
            ..thread()
        }
    }

    #[test]
    fn threads_text_has_labeled_blocks_starting_with_the_id() {
        assert_eq!(
            threads_text(&[thread(), outdated()]),
            "thread_id: PRRT_example1\nlocation: src/lib.rs:12\nauthor: octocat\n\
             url: https://example.test/pull/1#discussion_r1\n\
             comment: Please rename this.\n  \n  It shadows the module.\n\
             \n\
             thread_id: PRRT_example2\n\
             location: src/lib.rs (outdated, originally line 40)\n\
             author: (deleted user)\n\
             url: https://example.test/pull/1#discussion_r1\ncomment: Gone now?\n"
        );
    }

    #[test]
    fn locations_never_invent_a_line() {
        let located = |line, original_line, is_outdated| {
            location(&ReviewThread {
                line,
                original_line,
                is_outdated,
                ..thread()
            })
        };
        assert_eq!(located(Some(3), Some(3), false), "src/lib.rs:3");
        assert_eq!(located(Some(3), Some(1), true), "src/lib.rs:3 (outdated)");
        assert_eq!(located(None, None, true), "src/lib.rs (outdated)");
        assert_eq!(located(None, None, false), "src/lib.rs");
    }

    #[test]
    fn no_threads_says_so() {
        assert_eq!(threads_text(&[]), "unresolved_threads: 0\n");
        assert_eq!(threads_json(&[]).unwrap(), r#"{"threads":[]}"#);
    }

    #[test]
    fn threads_json_carries_the_same_facts() {
        let value: serde_json::Value =
            serde_json::from_str(&threads_json(&[thread(), outdated()]).unwrap()).unwrap();
        assert_eq!(
            value["threads"][0],
            serde_json::json!({
                "thread_id": "PRRT_example1", "path": "src/lib.rs", "line": 12,
                "original_line": 12, "outdated": false, "author": "octocat",
                "url": "https://example.test/pull/1#discussion_r1",
                "comment": "Please rename this.\n\nIt shadows the module.\n",
            })
        );
        let second = &value["threads"][1];
        assert_eq!(second["line"], serde_json::Value::Null);
        assert_eq!(second["author"], serde_json::Value::Null);
        assert_eq!(second["outdated"], true);
    }

    #[test]
    fn reply_output_names_thread_and_comment() {
        let reply = PostedReply {
            comment_id: "PRRC_example".into(),
            url: "https://example.test/pull/1#discussion_r2".into(),
        };
        assert_eq!(
            reply_text("PRRT_example1", &reply),
            "thread_id: PRRT_example1\ncomment_id: PRRC_example\n\
             url: https://example.test/pull/1#discussion_r2\n"
        );
        let value: serde_json::Value =
            serde_json::from_str(&reply_json("PRRT_example1", &reply).unwrap()).unwrap();
        assert_eq!(value["thread_id"], "PRRT_example1");
        assert_eq!(value["comment_id"], "PRRC_example");
        assert_eq!(value["url"], "https://example.test/pull/1#discussion_r2");
    }
}
