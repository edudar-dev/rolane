//! Output formatting (D10): labeled plain text and JSON. Pure, so tests need no I/O.

use std::fmt;
use std::path::Path;

use serde::Serialize;

use crate::antigravity::setup::{DENY_RULES, SIDECAR_ID};
use crate::config::{Repo, Role};
use crate::diff::{Comment, Side};
use crate::forge::{PostedReply, ReviewThread};
use crate::issue::Assignment;
use crate::review::{Plan, Submission, event_name};
use crate::watch::install::Removal;
use crate::watch::record::Problem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ok,
    Error,
    Skipped,
}

/// One checked fact, as a status word plus what to tell the reader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    status: Outcome,
    detail: String,
}

impl Check {
    pub fn ok(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Ok, detail)
    }

    pub fn error(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Error, detail)
    }

    pub fn skipped(detail: impl Into<String>) -> Self {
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
pub struct RoleStatus {
    pub role: String,
    pub config: Check,
    pub keyring: Check,
    pub installation: Check,
    pub token: Check,
}

impl RoleStatus {
    fn has_error(&self) -> bool {
        [&self.config, &self.keyring, &self.installation, &self.token]
            .into_iter()
            .any(Check::is_error)
    }
}

/// What `status` found of `watch` on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WatcherStatus {
    pub state: Check,
    pub last_error: Option<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatusReport {
    pub repository: Check,
    pub roles: Vec<RoleStatus>,
    pub watcher: WatcherStatus,
}

impl StatusReport {
    pub fn has_errors(&self) -> bool {
        self.roles.iter().any(RoleStatus::has_error)
    }
}

pub fn status_text(report: &StatusReport) -> String {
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
    text.push_str(&watcher_text(&report.watcher));
    text
}

fn watcher_text(watcher: &WatcherStatus) -> String {
    let WatcherStatus { state, last_error } = watcher;
    let last_error = match last_error {
        Some(Problem { at, text }) => format!("{at} {}", indented(text)),
        None => "none".to_owned(),
    };
    format!("\nwatcher: {state}\n  last_error: {last_error}\n")
}

/// What `watch install` did.
pub fn install_text(agent: &Path, program: &Path, log: &Path) -> String {
    format!(
        "service: installed\nagent: {}\nprogram: {}\nlog: {}\nnotice: if macOS asks whether \
         rolane may use its key, choose Always Allow. `rolane status` says whether the watcher \
         runs.\n",
        agent.display(),
        program.display(),
        log.display()
    )
}

/// What `watch uninstall` did.
pub fn removal_text(removal: &Removal) -> String {
    match removal {
        Removal::NotInstalled => "service: not installed\n",
        Removal::Removed => "service: removed\n",
        Removal::RemovedWhileWatching => {
            "service: removed\nnotice: a `rolane watch` started by hand still runs, so its \
             record is kept\n"
        }
    }
    .to_owned()
}

/// What `sidecar install` wrote, what it asks for, and what the maintainer does next.
pub fn sidecar_install_text(file: &Path, grants: &[String]) -> String {
    let grants = grants.iter().map(|grant| format!("  {grant}\n"));
    format!(
        "sidecar: installed\nfile: {}\npermissions of its conversations:\n{}next:\n  1. Turn on \
         `rolane plan` on the Automations page of the Antigravity app.\n  2. In the settings of \
         the `{SIDECAR_ID}` project there, add the deny rules {}.\nnotice: after adding a \
         clone, install again, then turn the sidecar off and on.\n",
        file.display(),
        grants.collect::<String>(),
        DENY_RULES.join(", ")
    )
}

/// That a plan is queued for the sidecar, and where it shows up or what it waits for.
pub fn queued_text(issue: &Assignment, waits: Option<&str>) -> String {
    let Repo { owner, name } = issue.repo;
    let next = match waits {
        Some(why) => why.to_owned(),
        None => format!("The conversation appears in the app under the `{SIDECAR_ID}` project"),
    };
    format!(
        "Queued a plan of {owner}/{name}#{} for Antigravity.\n{next}.\n",
        issue.number
    )
}

/// What `sidecar uninstall` did.
pub fn sidecar_removal_text(removed: bool, waiting: usize, queue: &Path) -> String {
    let mut text = match removed {
        true => format!("sidecar: removed\nnotice: the app keeps the `{SIDECAR_ID}` project\n"),
        false => "sidecar: not installed\n".to_owned(),
    };
    if waiting > 0 {
        text.push_str(&format!(
            "notice: jobs still waiting in {}: {waiting}\n",
            queue.display()
        ));
    }
    text
}

pub fn status_json(report: &StatusReport) -> Result<String, String> {
    serde_json::to_string(report).map_err(|error| format!("cannot encode JSON: {error}"))
}

/// Where a thread sits. An outdated thread has no current line, so it says so instead of
/// naming a line the file no longer has.
pub fn thread_location(thread: &ReviewThread) -> String {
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
pub fn threads_text(threads: &[ReviewThread]) -> String {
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

pub fn threads_json(threads: &[ReviewThread]) -> Result<String, String> {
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

pub fn reply_text(thread_id: &str, reply: &PostedReply) -> String {
    let PostedReply { comment_id, url } = reply;
    format!("thread_id: {thread_id}\ncomment_id: {comment_id}\nurl: {url}\n")
}

/// What `init` did, for the person who ran it. The key is not part of it (D6).
pub fn init_text(role_name: &str, role: &Role, config_path: &Path) -> String {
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

pub fn reply_json(thread_id: &str, reply: &PostedReply) -> Result<String, String> {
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
pub fn submission_text(submission: &Submission) -> String {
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

pub fn submission_json(submission: &Submission) -> Result<String, String> {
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
