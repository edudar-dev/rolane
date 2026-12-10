//! Output formatting (D10): labeled plain text and JSON. Pure, so tests need no I/O.

use std::fmt;
use std::path::Path;

use serde::Serialize;

use crate::config::Role;
use crate::diff::{Comment, Side};
use crate::forge::{PostedReply, ReviewThread};
use crate::review::{Plan, Submission, event_name};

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
pub(crate) fn thread_location(thread: &ReviewThread) -> String {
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
            thread_location(thread),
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

/// What `init` did, for the person who ran it. The key is not part of it (D6).
pub(crate) fn init_text(role_name: &str, role: &Role, config_path: &Path) -> String {
    let Role {
        app_id,
        slug,
        bot_user_id,
        ..
    } = role;
    format!(
        "role: {role_name}\napp_id: {app_id}\nslug: {slug}\nbot_user_id: {bot_user_id}\n\
         config: {}\nkeyring: service rolane, account {role_name}\n",
        config_path.display()
    )
}

pub(crate) fn reply_json(thread_id: &str, reply: &PostedReply) -> Result<String, String> {
    let PostedReply { comment_id, url } = reply;
    to_json(&serde_json::json!({ "thread_id": thread_id, "comment_id": comment_id, "url": url }))
}

/// The event, with what was asked for when a downgrade changed it (D11).
fn event_line(plan: &Plan) -> String {
    let event = event_name(plan.event);
    if plan.event == plan.requested_event {
        return format!("event: {event}\n");
    }
    format!(
        "event: {event} (requested {})\n",
        event_name(plan.requested_event)
    )
}

fn notice_lines(plan: &Plan) -> String {
    plan.notices
        .iter()
        .map(|notice| format!("notice: {notice}\n"))
        .collect()
}

fn indented(text: &str) -> String {
    text.trim_end().replace('\n', "\n  ")
}

fn comment_location(comment: &Comment) -> String {
    let Comment { path, line, .. } = comment;
    let lines = match comment.start_line {
        Some(start) => format!("{start}-{line}"),
        None => line.to_string(),
    };
    let version = match comment.side {
        Side::Left => " (old file)",
        Side::Right => "",
    };
    format!("{path}:{lines}{version}")
}

/// Empty unless threads were left open, so other output is as it always was.
fn left_to_resolve_line(plan: &Plan) -> String {
    if plan.left_to_resolve.is_empty() {
        return String::new();
    }
    format!("left_to_resolve: {}\n", plan.left_to_resolve.join(" "))
}

/// What was posted, or with a dry run what would be. A multi-line body continues on
/// indented lines, so no line inside it starts with a label.
pub(crate) fn submission_text(submission: &Submission) -> String {
    match submission {
        Submission::Posted { plan, review_url } => format!(
            "review_url: {review_url}\n{}{}inline: {}\nfolded: {}\nresolved: {}\n{}",
            event_line(plan),
            notice_lines(plan),
            plan.inline.len(),
            plan.folded_count,
            plan.resolve_thread_ids.len(),
            left_to_resolve_line(plan)
        ),
        Submission::Planned(plan) => {
            let ids = plan.resolve_thread_ids.join(" ");
            let mut text = format!(
                "dry_run: true\npr: {}\nhead: {}\n{}{}inline: {}\nfolded: {}\nwould_resolve: {}\n",
                plan.pr,
                plan.head_sha,
                event_line(plan),
                notice_lines(plan),
                plan.inline.len(),
                plan.folded_count,
                if ids.is_empty() { "none" } else { &ids }
            );
            text.push_str(&left_to_resolve_line(plan));
            for comment in &plan.inline {
                let location = comment_location(comment);
                text.push_str(&format!(
                    "comment: {location}\n  {}\n",
                    indented(&comment.body)
                ));
            }
            let body = if plan.body.trim().is_empty() {
                "(empty)"
            } else {
                &plan.body
            };
            text.push_str(&format!("body: {}\n", indented(body)));
            text
        }
    }
}

pub(crate) fn submission_json(submission: &Submission) -> Result<String, String> {
    let (plan, review_url) = match submission {
        Submission::Posted { plan, review_url } => (plan, Some(review_url)),
        Submission::Planned(plan) => (plan, None),
    };
    let mut value = serde_json::json!({
        "pr": plan.pr,
        "head": plan.head_sha,
        "event": event_name(plan.event),
        "requested_event": event_name(plan.requested_event),
        "downgraded": plan.event != plan.requested_event,
        "inline": plan.inline.len(),
        "folded": plan.folded_count,
        "notices": plan.notices,
        "left_to_resolve": plan.left_to_resolve,
    });
    let fields = value.as_object_mut().ok_or("cannot encode JSON")?;
    match review_url {
        Some(url) => {
            fields.insert("review_url".into(), url.as_str().into());
            fields.insert("resolved".into(), plan.resolve_thread_ids.clone().into());
        }
        None => {
            let comments: Vec<_> = plan.inline.iter().map(comment_json).collect();
            fields.insert("dry_run".into(), true.into());
            fields.insert("body".into(), plan.body.as_str().into());
            fields.insert("comments".into(), comments.into());
            fields.insert(
                "would_resolve".into(),
                plan.resolve_thread_ids.clone().into(),
            );
        }
    }
    to_json(&value)
}

fn comment_json(comment: &Comment) -> serde_json::Value {
    serde_json::json!({
        "path": comment.path,
        "side": match comment.side { Side::Left => "LEFT", Side::Right => "RIGHT" },
        "start_line": comment.start_line,
        "line": comment.line,
        "body": comment.body,
    })
}

fn to_json(value: &serde_json::Value) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| format!("cannot encode JSON: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::ReviewEvent;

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
            thread_location(&ReviewThread {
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
    fn init_output_names_the_role_and_where_the_key_is_but_holds_no_key() {
        let role = Role {
            provider: crate::config::Provider::Github,
            app_id: 123456,
            slug: "myname-reviewer".into(),
            bot_user_id: 987654321,
        };
        assert_eq!(
            init_text(
                "reviewer",
                &role,
                Path::new("/home/me/.config/rolane/config.toml")
            ),
            "role: reviewer\napp_id: 123456\nslug: myname-reviewer\nbot_user_id: 987654321\n\
             config: /home/me/.config/rolane/config.toml\n\
             keyring: service rolane, account reviewer\n"
        );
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

    fn plan() -> Plan {
        Plan {
            pr: 7,
            head_sha: "0123456789abcdef0123456789abcdef01234567".into(),
            requested_event: ReviewEvent::Approve,
            event: ReviewEvent::Approve,
            body: "Summary.\n\n`f:40`\n\nnote".into(),
            inline: vec![
                Comment {
                    path: "f".into(),
                    side: Side::Right,
                    start_line: None,
                    line: 2,
                    body: "P3: nit.".into(),
                },
                Comment {
                    path: "g".into(),
                    side: Side::Left,
                    start_line: Some(4),
                    line: 6,
                    body: "Why?".into(),
                },
            ],
            folded_count: 1,
            resolve_thread_ids: vec!["PRRT_a".into(), "PRRT_b".into()],
            left_to_resolve: Vec::new(),
            notices: Vec::new(),
        }
    }

    fn posted(plan: Plan) -> Submission {
        Submission::Posted {
            plan,
            review_url: "https://example.test/pull/7#pullrequestreview-1".into(),
        }
    }

    fn json(submission: &Submission) -> serde_json::Value {
        serde_json::from_str(&submission_json(submission).unwrap()).unwrap()
    }

    #[test]
    fn posted_review_text_gives_the_url_and_the_counts() {
        assert_eq!(
            submission_text(&posted(plan())),
            "review_url: https://example.test/pull/7#pullrequestreview-1\nevent: APPROVE\n\
             inline: 2\nfolded: 1\nresolved: 2\n"
        );
    }

    #[test]
    fn a_downgrade_is_visible_in_text_and_json() {
        let downgraded = Plan {
            event: ReviewEvent::Comment,
            notices: vec!["this is bot's own pull request".into()],
            ..plan()
        };
        let text = submission_text(&posted(downgraded.clone()));
        assert!(
            text.contains("event: COMMENT (requested APPROVE)\n"),
            "{text}"
        );
        assert!(
            text.contains("notice: this is bot's own pull request\n"),
            "{text}"
        );
        let value = json(&posted(downgraded));
        assert_eq!(value["event"], "COMMENT");
        assert_eq!(value["requested_event"], "APPROVE");
        assert_eq!(value["downgraded"], true);
        assert_eq!(value["notices"][0], "this is bot's own pull request");
        assert_eq!(json(&posted(plan()))["downgraded"], false);
    }

    #[test]
    fn posted_review_json_carries_the_same_facts() {
        let value = json(&posted(plan()));
        assert_eq!(
            value["review_url"],
            "https://example.test/pull/7#pullrequestreview-1"
        );
        assert_eq!(
            (&value["inline"], &value["folded"], &value["resolved"]),
            (
                &serde_json::json!(2),
                &serde_json::json!(1),
                &serde_json::json!(["PRRT_a", "PRRT_b"])
            )
        );
        assert!(value.get("dry_run").is_none());
    }

    #[test]
    fn dry_run_text_shows_everything_that_would_be_posted() {
        let text = submission_text(&Submission::Planned(plan()));
        assert_eq!(
            text,
            "dry_run: true\npr: 7\nhead: 0123456789abcdef0123456789abcdef01234567\n\
             event: APPROVE\ninline: 2\nfolded: 1\nwould_resolve: PRRT_a PRRT_b\n\
             comment: f:2\n  P3: nit.\n\
             comment: g:4-6 (old file)\n  Why?\n\
             body: Summary.\n  \n  `f:40`\n  \n  note\n"
        );
    }

    fn left_open() -> Plan {
        Plan {
            resolve_thread_ids: Vec::new(),
            left_to_resolve: vec!["PRRT_a".into(), "PRRT_b".into()],
            ..plan()
        }
    }

    #[test]
    fn threads_left_to_the_maintainer_are_labeled_in_text() {
        let text = submission_text(&posted(left_open()));
        assert!(
            text.ends_with("resolved: 0\nleft_to_resolve: PRRT_a PRRT_b\n"),
            "{text}"
        );
        let text = submission_text(&Submission::Planned(left_open()));
        assert!(
            text.contains("would_resolve: none\nleft_to_resolve: PRRT_a PRRT_b\n"),
            "{text}"
        );
    }

    #[test]
    fn threads_left_to_the_maintainer_are_a_json_field() {
        let ids = serde_json::json!(["PRRT_a", "PRRT_b"]);
        let value = json(&posted(left_open()));
        assert_eq!(value["left_to_resolve"], ids);
        assert_eq!(value["resolved"], serde_json::json!([]));
        let value = json(&Submission::Planned(left_open()));
        assert_eq!(value["left_to_resolve"], ids);
        assert_eq!(value["would_resolve"], serde_json::json!([]));
        assert_eq!(
            json(&posted(plan()))["left_to_resolve"],
            serde_json::json!([])
        );
    }

    #[test]
    fn dry_run_json_carries_the_review_content() {
        let value = json(&Submission::Planned(plan()));
        assert_eq!(value["dry_run"], true);
        assert_eq!(value["body"], "Summary.\n\n`f:40`\n\nnote");
        assert_eq!(
            value["would_resolve"],
            serde_json::json!(["PRRT_a", "PRRT_b"])
        );
        assert_eq!(
            value["comments"][1],
            serde_json::json!({
                "path": "g", "side": "LEFT", "start_line": 4, "line": 6, "body": "Why?"
            })
        );
        assert_eq!(value["comments"][0]["start_line"], serde_json::Value::Null);
        assert!(value.get("review_url").is_none());
    }
}
