//! The rules a review must satisfy before it is posted (D8, D11). Pure: no I/O.

use super::ActingAs;
use crate::cli::ReviewEvent;
use crate::diff::{Comment, Diff, SplitReview, split_review};
use crate::forge::ReviewThread;

/// Whether `APPROVE` may leave this role's own threads unresolved (D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnresolvedPolicy {
    Block,
    Allow,
}

/// Fewest hex digits of a commit SHA accepted as an abbreviation.
const MIN_ABBREVIATION: usize = 7;

/// GitHub logins ignore case, and the GraphQL API names an app's bot `slug` where REST
/// says `slug[bot]`, so both spellings are one identity.
pub(crate) fn same_login(left: &str, right: &str) -> bool {
    let bare = |login: &str| {
        let login = login.trim();
        login
            .strip_suffix("[bot]")
            .unwrap_or(login)
            .to_ascii_lowercase()
    };
    let left = bare(left);
    !left.is_empty() && left == bare(right)
}

fn short(sha: &str) -> &str {
    sha.get(..MIN_ABBREVIATION).unwrap_or(sha)
}

/// Fails unless `given` is the pull request's head: the full SHA, or an abbreviation of
/// at least [`MIN_ABBREVIATION`] hex digits.
pub(crate) fn check_head(given: &str, actual: &str) -> Result<(), String> {
    let given = given.trim().to_ascii_lowercase();
    if given.len() < MIN_ABBREVIATION || !given.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!(
            "--head must be a commit SHA of at least {MIN_ABBREVIATION} hex digits"
        ));
    }
    if actual.to_ascii_lowercase().starts_with(&given) {
        return Ok(());
    }
    Err(format!(
        "the pull request head moved: the review is for {}, the head is now {}; \
         review the new commits and submit again",
        short(&given),
        short(&actual.to_ascii_lowercase())
    ))
}

fn location(thread: &ReviewThread) -> String {
    match thread.line {
        Some(line) => format!("{}:{line}", thread.path),
        None => thread.path.clone(),
    }
}

/// `APPROVE` fails while the acting role has threads of its own that this review
/// neither resolves nor is allowed to leave open (D8). Other authors' threads and new
/// comments in the review itself are not the guardrail's business.
pub(crate) fn guard_approval(
    threads: &[ReviewThread],
    actor: &str,
    resolving: &[String],
    policy: UnresolvedPolicy,
) -> Result<(), String> {
    if policy == UnresolvedPolicy::Allow {
        return Ok(());
    }
    let blocking: Vec<String> = threads
        .iter()
        .filter(|thread| {
            let own = thread
                .opened_by
                .as_deref()
                .is_some_and(|login| same_login(login, actor));
            own && !resolving.contains(&thread.thread_id)
        })
        .map(|thread| format!("  thread_id: {}  {}", thread.thread_id, location(thread)))
        .collect();
    if blocking.is_empty() {
        return Ok(());
    }
    Err(format!(
        "APPROVE refused: {actor} still has unresolved threads on this pull request:\n{}\n\
         verify the fixes and list them in resolve_thread_ids, or pass --allow-unresolved",
        blocking.join("\n")
    ))
}

/// The distinct IDs to resolve, in the order given. An ID that is not an unresolved
/// thread of this pull request is an error rather than something to skip quietly.
pub(crate) fn resolvable_ids(
    threads: &[ReviewThread],
    ids: &[String],
) -> Result<Vec<String>, String> {
    let mut distinct: Vec<String> = Vec::new();
    let mut unknown: Vec<&str> = Vec::new();
    for id in ids {
        if !threads.iter().any(|thread| &thread.thread_id == id) {
            unknown.push(id);
        } else if !distinct.contains(id) {
            distinct.push(id.clone());
        }
    }
    if unknown.is_empty() {
        return Ok(distinct);
    }
    Err(format!(
        "resolve_thread_ids has no matching unresolved thread on this pull request: {}",
        unknown.join(", ")
    ))
}

/// The verdict that is posted, with a notice when it is not the one asked for (D11). A
/// person's login never gives one: an agent must not approve or block in their name.
/// GitHub also refuses a verdict on one's own pull request.
pub(crate) fn effective_event(
    requested: ReviewEvent,
    acting_as: ActingAs,
    pr_author: &str,
    actor: &str,
) -> (ReviewEvent, Option<String>) {
    if requested == ReviewEvent::Comment {
        return (requested, None);
    }
    let verdict = super::event_name(requested);
    let notice = if acting_as == ActingAs::Person {
        format!(
            "the app is not installed here, so {verdict} is posted as a COMMENT review \
             under your own login"
        )
    } else if same_login(pr_author, actor) {
        format!("this is {actor}'s own pull request, so {verdict} is posted as a COMMENT review")
    } else {
        return (requested, None);
    };
    (ReviewEvent::Comment, Some(notice))
}

/// Splits the comments into inline and folded (D9), ends the body with rolane's own
/// `note` if there is one, and checks that GitHub will take the result: only `APPROVE`
/// may be empty.
pub(crate) fn compose_review(
    diff: &Diff,
    event: ReviewEvent,
    body: &str,
    comments: Vec<Comment>,
    note: Option<&str>,
) -> Result<SplitReview, String> {
    let mut review = split_review(diff, body, comments);
    if let Some(note) = note {
        review.body.truncate(review.body.trim_end().len());
        if !review.body.is_empty() {
            review.body.push_str("\n\n");
        }
        review.body.push_str(note);
    }
    if event != ReviewEvent::Approve && review.body.trim().is_empty() && review.inline.is_empty() {
        return Err(format!(
            "a {} review needs a non-empty body or at least one comment",
            super::event_name(event)
        ));
    }
    Ok(review)
}
