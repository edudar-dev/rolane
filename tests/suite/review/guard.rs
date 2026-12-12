use rolane::cli::ReviewEvent;
use rolane::diff::{Comment, Diff, SplitReview};
use rolane::forge::ReviewThread;
use rolane::review::ActingAs;
use rolane::review::guard::*;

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
        let (event, notice) = effective_event(requested, ActingAs::RoleBot, "Octocat", "octocat");
        assert_eq!(event, ReviewEvent::Comment);
        assert!(notice.unwrap().contains("own pull request"));
    }
    let (event, notice) =
        effective_event(ReviewEvent::Comment, ActingAs::Person, "octocat", "octocat");
    assert_eq!((event, notice), (ReviewEvent::Comment, None));
}

#[test]
fn other_authors_pull_requests_keep_the_requested_event() {
    let (event, notice) = effective_event(ReviewEvent::Approve, ActingAs::RoleBot, "hubot", ACTOR);
    assert_eq!((event, notice), (ReviewEvent::Approve, None));
}

const DIFF: &str = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,3 @@\n a\n+b\n c\n";

fn comment(line: u32) -> Comment {
    Comment {
        path: "f".into(),
        side: rolane::diff::Side::Right,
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
        assert!(error.contains(rolane::review::event_name(event)), "{error}");
    }
}

#[test]
fn inline_comments_or_folded_text_make_an_empty_body_acceptable() {
    assert!(compose(ReviewEvent::RequestChanges, "", &[2]).is_ok());
    let folded = compose(ReviewEvent::Comment, "", &[9]).unwrap();
    assert_eq!(folded.inline.len(), 0);
    assert!(folded.body.contains("`f:9`"));
}
