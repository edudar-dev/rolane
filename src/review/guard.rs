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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logins_match_ignoring_case_and_the_bot_suffix() {
        assert!(same_login("myname-reviewer[bot]", "myname-reviewer"));
        assert!(same_login("MyName-Reviewer", "myname-reviewer[bot]"));
        assert!(same_login("octocat", "octocat"));
        assert!(!same_login("octocat", "octocat2"));
        assert!(!same_login("", ""));
    }

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn head_matches_in_full_or_by_abbreviation() {
        for given in [
            HEAD,
            "0123456",
            "0123456789ab",
            &HEAD.to_uppercase(),
            " 0123456 ",
        ] {
            assert_eq!(check_head(given, HEAD), Ok(()), "{given:?}");
        }
    }

    #[test]
    fn moved_head_names_both_short_shas() {
        let other = "fedcba9876543210fedcba9876543210fedcba98";
        let error = check_head(other, HEAD).unwrap_err();
        assert!(
            error.contains("fedcba9") && error.contains("0123456"),
            "{error}"
        );
        assert!(error.contains("moved"), "{error}");
    }

    #[test]
    fn unusable_heads_are_errors() {
        for given in [
            "",
            "012345",
            "0123456z",
            "main",
            "0123456789abcdef0123456789abcdef012345678",
        ] {
            assert!(check_head(given, HEAD).is_err(), "{given:?}");
        }
    }

    fn thread(id: &str, opened_by: Option<&str>) -> ReviewThread {
        ReviewThread {
            thread_id: id.into(),
            path: "src/lib.rs".into(),
            line: Some(3),
            original_line: Some(3),
            is_outdated: false,
            author: Some("someone-else".into()),
            opened_by: opened_by.map(Into::into),
            comment_url: "https://example.test/c".into(),
            comment_body: "Please rename.".into(),
        }
    }

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    const ACTOR: &str = "myname-reviewer[bot]";

    #[test]
    fn own_unresolved_threads_block_approval_and_are_listed() {
        let threads = [
            thread("PRRT_mine", Some("myname-reviewer")),
            thread("PRRT_theirs", Some("octocat")),
        ];
        let error = guard_approval(&threads, ACTOR, &[], UnresolvedPolicy::Block).unwrap_err();
        assert!(
            error.contains("PRRT_mine") && error.contains("src/lib.rs:3"),
            "{error}"
        );
        assert!(!error.contains("PRRT_theirs"), "{error}");
        assert!(error.contains("--allow-unresolved"), "{error}");
    }

    #[test]
    fn approval_passes_when_own_threads_are_being_resolved_or_allowed() {
        let threads = [thread("PRRT_mine", Some("myname-reviewer"))];
        let resolving = ids(&["PRRT_mine"]);
        assert_eq!(
            guard_approval(&threads, ACTOR, &resolving, UnresolvedPolicy::Block),
            Ok(())
        );
        assert_eq!(
            guard_approval(&threads, ACTOR, &[], UnresolvedPolicy::Allow),
            Ok(())
        );
        assert_eq!(
            guard_approval(&[], ACTOR, &[], UnresolvedPolicy::Block),
            Ok(())
        );
    }

    #[test]
    fn threads_of_other_authors_never_block() {
        let threads = [thread("PRRT_a", Some("octocat")), thread("PRRT_b", None)];
        assert_eq!(
            guard_approval(&threads, ACTOR, &[], UnresolvedPolicy::Block),
            Ok(())
        );
    }

    #[test]
    fn only_current_unresolved_threads_can_be_resolved() {
        let threads = [thread("PRRT_a", None), thread("PRRT_b", None)];
        let wanted = ids(&["PRRT_b", "PRRT_a", "PRRT_b"]);
        assert_eq!(
            resolvable_ids(&threads, &wanted),
            Ok(ids(&["PRRT_b", "PRRT_a"]))
        );
        let error = resolvable_ids(&threads, &ids(&["PRRT_a", "PRRT_gone"])).unwrap_err();
        assert!(
            error.contains("PRRT_gone") && !error.contains("PRRT_a"),
            "{error}"
        );
    }

    #[test]
    fn own_pull_requests_cannot_be_approved_or_blocked() {
        for requested in [ReviewEvent::Approve, ReviewEvent::RequestChanges] {
            let (event, notice) =
                effective_event(requested, ActingAs::RoleBot, "Octocat", "octocat");
            assert_eq!(event, ReviewEvent::Comment);
            assert!(notice.unwrap().contains("own pull request"));
        }
        let (event, notice) =
            effective_event(ReviewEvent::Comment, ActingAs::Person, "octocat", "octocat");
        assert_eq!((event, notice), (ReviewEvent::Comment, None));
    }

    #[test]
    fn other_authors_pull_requests_keep_the_requested_event() {
        let (event, notice) =
            effective_event(ReviewEvent::Approve, ActingAs::RoleBot, "hubot", ACTOR);
        assert_eq!((event, notice), (ReviewEvent::Approve, None));
    }

    const DIFF: &str = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,3 @@\n a\n+b\n c\n";

    fn comment(line: u32) -> Comment {
        Comment {
            path: "f".into(),
            side: crate::diff::Side::Right,
            start_line: None,
            line,
            body: "note".into(),
        }
    }

    fn compose(event: ReviewEvent, body: &str, lines: &[u32]) -> Result<SplitReview, String> {
        let diff = Diff::parse(DIFF).unwrap();
        compose_review(
            &diff,
            event,
            body,
            lines.iter().copied().map(comment).collect(),
            None,
        )
    }

    #[test]
    fn composing_counts_inline_and_folded_comments() {
        let review = compose(ReviewEvent::Comment, "Summary.", &[2, 9]).unwrap();
        assert_eq!((review.inline.len(), review.folded_count), (1, 1));
        assert!(review.body.starts_with("Summary.") && review.body.contains("`f:9`"));
    }

    #[test]
    fn only_approval_may_be_empty() {
        assert!(compose(ReviewEvent::Approve, "", &[]).is_ok());
        for event in [ReviewEvent::RequestChanges, ReviewEvent::Comment] {
            let error = compose(event, " \n", &[]).unwrap_err();
            assert!(error.contains(super::super::event_name(event)), "{error}");
        }
    }

    #[test]
    fn inline_comments_or_folded_text_make_an_empty_body_acceptable() {
        assert!(compose(ReviewEvent::RequestChanges, "", &[2]).is_ok());
        let folded = compose(ReviewEvent::Comment, "", &[9]).unwrap();
        assert_eq!(folded.inline.len(), 0);
        assert!(folded.body.contains("`f:9`"));
    }
}
