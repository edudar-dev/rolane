use super::fake::{Call, FakePullRequest, HEAD};
use super::input::ReviewInput;
use super::submit::{Mode, Plan, Request, Submission, prepare_plan, submit_review};
use super::{ThreadResolution, UnresolvedPolicy};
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
