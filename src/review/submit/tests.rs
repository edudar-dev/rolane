use super::fake::{Call, FakePullRequest, HEAD};
use super::input::ReviewInput;
use super::submit::{Mode, Plan, Request, Submission, prepare_plan, submit_review};
use super::{PostError, ThreadResolution, UnresolvedPolicy};
use crate::cli::ReviewEvent;
use crate::diff::{Comment, Side};
use crate::forge::ReviewThread;

fn thread(id: &str, opened_by: &str) -> ReviewThread {
    ReviewThread {
        thread_id: id.into(),
        path: "f".into(),
        line: Some(2),
        original_line: Some(2),
        is_outdated: false,
        author: Some("someone".into()),
        opened_by: Some(opened_by.into()),
        comment_url: "https://example.test/c".into(),
        comment_body: "Please rename.".into(),
    }
}

fn comment(line: u32) -> Comment {
    Comment {
        path: "f".into(),
        side: Side::Right,
        start_line: None,
        line,
        body: "P3: nit.".into(),
    }
}

fn request(event: ReviewEvent) -> Request {
    Request {
        pr: 7,
        head: HEAD.into(),
        event,
        unresolved: UnresolvedPolicy::Block,
        mode: Mode::Post,
        input: ReviewInput {
            body: "Summary.".into(),
            comments: Vec::new(),
            resolve_thread_ids: Vec::new(),
        },
    }
}

fn resolving(ids: &[&str], mut request: Request) -> Request {
    request.input.resolve_thread_ids = ids.iter().map(|id| (*id).to_owned()).collect();
    request
}

fn with_own_thread() -> FakePullRequest {
    let mut api = FakePullRequest::new();
    api.threads = vec![
        thread("PRRT_mine", "myname-reviewer"),
        thread("PRRT_theirs", "hubot"),
    ];
    api
}

fn planned(api: &FakePullRequest, request: Request) -> Plan {
    prepare_plan(api, &request).expect("a plan")
}

fn refused(api: &FakePullRequest, request: Request) -> String {
    prepare_plan(api, &request).expect_err("a refusal")
}

fn read_only() -> FakePullRequest {
    let mut api = with_own_thread();
    api.resolution = ThreadResolution::LeftToMaintainer;
    api
}

const NOTE: &str = "Verified as fixed. This app may not resolve review threads, so please \
                    resolve:\n\n- `f:2` https://example.test/c";

#[test]
fn without_permission_the_threads_are_listed_in_the_review_and_left_open() {
    for event in [
        ReviewEvent::Approve,
        ReviewEvent::RequestChanges,
        ReviewEvent::Comment,
    ] {
        let api = read_only();
        let request = resolving(&["PRRT_mine"], request(event));
        let Ok(Submission::Posted { plan, .. }) = submit_review(&api, request) else {
            panic!("expected a posted review");
        };
        assert_eq!(plan.left_to_resolve, ["PRRT_mine"], "{event:?}");
        assert!(plan.resolve_thread_ids.is_empty(), "{event:?}");
        assert_eq!(plan.notices.len(), 1, "{event:?}");
        assert!(plan.notices[0].contains("Contents: Read and write"));
        let post = Call::Post {
            event,
            commit_sha: HEAD.into(),
            body: format!("Summary.\n\n{NOTE}"),
            inline: 0,
        };
        assert_eq!(api.writes(), [post], "{event:?}");
    }
}

#[test]
fn a_dry_run_without_permission_plans_the_same_review() {
    let mut dry = resolving(&["PRRT_mine"], request(ReviewEvent::Approve));
    dry.mode = Mode::DryRun;
    let api = read_only();
    let Ok(Submission::Planned(plan)) = submit_review(&api, dry) else {
        panic!("expected a plan");
    };
    assert_eq!(plan.body, format!("Summary.\n\n{NOTE}"));
    assert_eq!(plan.left_to_resolve, ["PRRT_mine"]);
    assert!(api.writes().is_empty());
}

#[test]
fn the_note_follows_folded_comments_and_can_be_the_whole_body() {
    let mut folded = resolving(&["PRRT_mine"], request(ReviewEvent::Comment));
    folded.input.comments = vec![comment(40)];
    let body = planned(&read_only(), folded).body;
    let (folded_at, note_at) = (body.find("`f:40`"), body.find(NOTE));
    assert!(folded_at.is_some() && folded_at < note_at, "{body}");

    let mut empty = resolving(&["PRRT_mine"], request(ReviewEvent::Comment));
    empty.input.body.clear();
    assert_eq!(planned(&read_only(), empty).body, NOTE);
}

#[test]
fn without_verified_threads_a_review_says_nothing_about_resolving() {
    let plan = planned(&read_only(), request(ReviewEvent::Comment));
    assert_eq!(plan.body, "Summary.");
    assert!(plan.left_to_resolve.is_empty() && plan.notices.is_empty());
}

#[test]
fn without_permission_approval_is_guarded_as_before() {
    let error = refused(&read_only(), request(ReviewEvent::Approve));
    assert!(error.contains("PRRT_mine"), "{error}");
}

const URL: &str = "https://example.test/pull/7#pullrequestreview-1";

#[test]
fn a_review_is_posted_then_its_threads_are_resolved() {
    let api = with_own_thread();
    let request = resolving(&["PRRT_mine"], request(ReviewEvent::Approve));
    let Ok(Submission::Posted { plan, review_url }) = submit_review(&api, request) else {
        panic!("expected a posted review");
    };
    assert_eq!(
        (review_url.as_str(), plan.resolve_thread_ids.len()),
        (URL, 1)
    );
    let post = Call::Post {
        event: ReviewEvent::Approve,
        commit_sha: HEAD.into(),
        body: "Summary.".into(),
        inline: 0,
    };
    assert_eq!(api.writes(), [post, Call::Resolve("PRRT_mine".into())]);
}

#[test]
fn a_dry_run_reads_and_plans_but_writes_nothing() {
    let api = with_own_thread();
    let mut request = resolving(&["PRRT_mine"], request(ReviewEvent::Approve));
    request.mode = Mode::DryRun;
    let Ok(Submission::Planned(plan)) = submit_review(&api, request) else {
        panic!("expected a plan");
    };
    assert_eq!(plan.resolve_thread_ids, ["PRRT_mine"]);
    assert!(api.writes().is_empty());
}

#[test]
fn a_failed_post_resolves_no_thread() {
    let mut api = with_own_thread();
    api.post_error = Some(PostError::Refused("GitHub answered 422".into()));
    let request = resolving(&["PRRT_mine"], request(ReviewEvent::Approve));
    let error = submit_review(&api, request).unwrap_err();
    assert!(
        error.contains("was not posted") && error.contains("422"),
        "{error}"
    );
    assert!(matches!(api.writes().as_slice(), [Call::Post { .. }]));
}

#[test]
fn an_unknown_post_outcome_says_the_review_may_exist_and_resolves_nothing() {
    let mut api = with_own_thread();
    api.post_error = Some(PostError::Unknown("request timed out".into()));
    let request = resolving(&["PRRT_mine"], request(ReviewEvent::Approve));
    let error = submit_review(&api, request).unwrap_err();
    assert!(
        error.contains("may have been posted")
            && error.contains("check the pull request")
            && error.contains("No thread was resolved")
            && error.contains("timed out"),
        "{error}"
    );
    assert!(!error.contains("was not posted"), "{error}");
    assert!(matches!(api.writes().as_slice(), [Call::Post { .. }]));
}

#[test]
fn a_failed_resolution_reports_the_posted_review_and_still_tries_the_rest() {
    let mut api = with_own_thread();
    api.threads.push(thread("PRRT_other", "myname-reviewer"));
    api.failing_thread_ids = vec!["PRRT_mine".into()];
    let request = resolving(&["PRRT_mine", "PRRT_other"], request(ReviewEvent::Approve));
    let error = submit_review(&api, request).unwrap_err();
    assert!(
        error.contains("WAS posted") && error.contains(URL),
        "{error}"
    );
    assert!(
        error.contains("PRRT_mine") && !error.contains("PRRT_other"),
        "{error}"
    );
    let resolved = [
        Call::Resolve("PRRT_mine".into()),
        Call::Resolve("PRRT_other".into()),
    ];
    assert_eq!(api.writes()[1..], resolved);
}
