//! Submitting a review: check it, plan it, post it, then resolve threads (D8-D11).

use super::guard::{
    UnresolvedPolicy, check_head, compose_review, effective_event, guard_approval, resolvable_ids,
};
use super::handover;
use super::input::ReviewInput;
use super::{PostError, PullRequestReviews, ReviewPost, ThreadResolution};
use crate::cli::ReviewEvent;
use crate::diff::{Comment, Diff};

/// Whether anything is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Post,
    /// Reads only, and reports what `Post` would do.
    DryRun,
}

pub(crate) struct Request {
    pub(crate) pr: u64,
    /// The commit the review was written against, as the caller gave it.
    pub(crate) head: String,
    pub(crate) event: ReviewEvent,
    pub(crate) unresolved: UnresolvedPolicy,
    pub(crate) mode: Mode,
    pub(crate) input: ReviewInput,
}

/// Everything that would be posted, after the guardrails and the folding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) pr: u64,
    /// The full head SHA the review is attached to.
    pub(crate) head_sha: String,
    pub(crate) requested_event: ReviewEvent,
    /// What is posted; differs from the requested one after a downgrade (D11).
    pub(crate) event: ReviewEvent,
    pub(crate) body: String,
    pub(crate) inline: Vec<Comment>,
    pub(crate) folded_count: usize,
    /// Resolved only after the review is posted (D8).
    pub(crate) resolve_thread_ids: Vec<String>,
    /// Verified threads that the review asks the maintainer to resolve instead (D8).
    pub(crate) left_to_resolve: Vec<String>,
    pub(crate) notices: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Submission {
    Planned(Plan),
    /// The review is posted and every thread in the plan is resolved.
    Posted {
        plan: Plan,
        review_url: String,
    },
}

impl Submission {
    pub(crate) fn plan(&self) -> &Plan {
        match self {
            Self::Planned(plan) | Self::Posted { plan, .. } => plan,
        }
    }
}

/// Checks the request against the pull request as it is now and works out exactly what
/// to post. Reads only.
pub(crate) fn prepare_plan(
    api: &impl PullRequestReviews,
    request: &Request,
) -> Result<Plan, String> {
    let Request {
        pr,
        head,
        event: requested_event,
        unresolved,
        input,
        ..
    } = request;
    let pull = api.pull_request(*pr)?;
    check_head(head, &pull.head_sha)?;

    let actor = api.acting_login();
    let needs_threads =
        *requested_event == ReviewEvent::Approve || !input.resolve_thread_ids.is_empty();
    let threads = if needs_threads {
        api.unresolved_threads(*pr)?
    } else {
        Vec::new()
    };
    let verified = resolvable_ids(&threads, &input.resolve_thread_ids)?;
    // The guardrail judges the verdict that was asked for, not the downgraded one.
    if *requested_event == ReviewEvent::Approve {
        guard_approval(&threads, actor, &verified, *unresolved)?;
    }
    let (resolve_thread_ids, left_to_resolve) = match api.thread_resolution() {
        ThreadResolution::Resolves => (verified, Vec::new()),
        ThreadResolution::LeftToMaintainer => (Vec::new(), verified),
    };
    let note =
        (!left_to_resolve.is_empty()).then(|| handover::review_note(&threads, &left_to_resolve));
    let (event, notice) =
        effective_event(*requested_event, api.acting_as(), &pull.author_login, actor);

    let diff = Diff::parse(&api.diff(*pr)?)
        .map_err(|error| format!("cannot use the pull request diff: {error}"))?;
    // A downgraded review can fail a rule the requested one would pass, so say why it
    // was downgraded: notices are otherwise printed only for a plan.
    let comments = input.comments.clone();
    let review =
        compose_review(&diff, event, &input.body, comments, note.as_deref()).map_err(|error| {
            match &notice {
                Some(notice) => format!("{notice}; {error}"),
                None => error,
            }
        })?;
    let mut notices: Vec<String> = notice.into_iter().collect();
    if !left_to_resolve.is_empty() {
        notices.push(handover::notice(left_to_resolve.len()));
    }
    Ok(Plan {
        pr: *pr,
        head_sha: pull.head_sha,
        requested_event: *requested_event,
        event,
        body: review.body,
        inline: review.inline,
        folded_count: review.folded_count,
        resolve_thread_ids,
        left_to_resolve,
        notices,
    })
}

/// Posts the review and only afterwards resolves threads (D8). `Mode::DryRun` stops
/// before the first write.
pub(crate) fn submit_review(
    api: &impl PullRequestReviews,
    request: Request,
) -> Result<Submission, String> {
    let plan = prepare_plan(api, &request)?;
    if request.mode == Mode::DryRun {
        return Ok(Submission::Planned(plan));
    }
    let post = ReviewPost {
        event: plan.event,
        commit_sha: &plan.head_sha,
        body: &plan.body,
        comments: &plan.inline,
    };
    let review_url = api
        .post_review(plan.pr, &post)
        .map_err(|error| match error {
            PostError::Refused(message) => {
                format!("the review was not posted and no thread was resolved: {message}")
            }
            PostError::Unknown(message) => format!(
                "the review may have been posted; check the pull request before retrying. \
             No thread was resolved: {message}"
            ),
        })?;
    resolve_all(api, &plan.resolve_thread_ids, &review_url)?;
    Ok(Submission::Posted { plan, review_url })
}

/// Resolves every thread even when one fails, so the error can name them all.
fn resolve_all(
    api: &impl PullRequestReviews,
    thread_ids: &[String],
    review_url: &str,
) -> Result<(), String> {
    let failures: Vec<String> = thread_ids
        .iter()
        .filter_map(|id| {
            api.resolve_thread(id)
                .err()
                .map(|error| format!("{id}: {error}"))
        })
        .collect();
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!(
        "the review WAS posted ({review_url}), but {} of {} threads could not be resolved:\n  {}",
        failures.len(),
        thread_ids.len(),
        failures.join("\n  ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::Side;
    use crate::forge::ReviewThread;
    use crate::review::fake::{Call, FakePullRequest, HEAD};
    use crate::review::{ActingAs, ThreadResolution};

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

    #[test]
    fn a_persons_login_never_gives_a_verdict() {
        for requested in [ReviewEvent::Approve, ReviewEvent::RequestChanges] {
            let mut api = FakePullRequest::new();
            api.login = "hubot".into();
            api.acting_as = ActingAs::Person;

            submit_review(&api, request(requested)).expect("posted");

            let Some(Call::Post { event, .. }) = api.writes().first().cloned() else {
                panic!("no review was posted");
            };
            assert_eq!(event, ReviewEvent::Comment, "{requested:?}");
        }
    }

    #[test]
    fn the_notice_says_why_a_persons_verdict_became_a_comment() {
        let mut api = FakePullRequest::new();
        api.acting_as = ActingAs::Person;
        let plan = planned(&api, request(ReviewEvent::Approve));
        assert!(
            plan.notices[0].contains("under your own login"),
            "{:?}",
            plan.notices
        );
    }

    #[test]
    fn an_empty_approval_that_was_downgraded_says_why_it_cannot_be_posted() {
        let mut api = FakePullRequest::new();
        api.acting_as = ActingAs::Person;
        let mut approval = request(ReviewEvent::Approve);
        approval.input.body.clear();

        let error = submit_review(&api, approval).unwrap_err();

        assert!(error.contains("APPROVE is posted as a COMMENT"), "{error}");
        assert!(error.contains("needs a non-empty body"), "{error}");
        assert_eq!(api.writes(), []);
    }

    fn planned(api: &FakePullRequest, request: Request) -> Plan {
        prepare_plan(api, &request).expect("a plan")
    }

    fn refused(api: &FakePullRequest, request: Request) -> String {
        prepare_plan(api, &request).expect_err("a refusal")
    }

    #[test]
    fn the_plan_attaches_the_review_to_the_full_head_sha() {
        let api = FakePullRequest::new();
        let mut request = request(ReviewEvent::Comment);
        request.head = HEAD[..9].into();
        request.input.comments = vec![comment(2)];
        let plan = planned(&api, request);
        assert_eq!(plan.head_sha, HEAD);
        assert_eq!(
            (plan.event, plan.inline.len(), plan.folded_count),
            (ReviewEvent::Comment, 1, 0)
        );
    }

    #[test]
    fn a_moved_head_fails_before_anything_else_is_read() {
        let api = FakePullRequest::new();
        let mut request = request(ReviewEvent::Comment);
        request.head = "fedcba9876543210".into();
        assert!(refused(&api, request).contains("moved"));
        assert_eq!(api.calls(), [Call::PullRequest]);
    }

    #[test]
    fn approval_is_refused_while_own_threads_stay_open() {
        let error = refused(&with_own_thread(), request(ReviewEvent::Approve));
        assert!(
            error.contains("PRRT_mine") && !error.contains("PRRT_theirs"),
            "{error}"
        );
    }

    #[test]
    fn approval_passes_when_the_review_resolves_the_threads_and_adds_new_comments() {
        let mut request = resolving(&["PRRT_mine"], request(ReviewEvent::Approve));
        request.input.comments = vec![comment(3)];
        let plan = planned(&with_own_thread(), request);
        assert_eq!((plan.event, plan.inline.len()), (ReviewEvent::Approve, 1));
        assert_eq!(plan.resolve_thread_ids, ["PRRT_mine"]);
    }

    #[test]
    fn only_approval_is_guarded() {
        for event in [ReviewEvent::RequestChanges, ReviewEvent::Comment] {
            let api = with_own_thread();
            assert_eq!(planned(&api, request(event)).event, event);
            assert!(!api.calls().contains(&Call::Threads));
        }
    }

    #[test]
    fn resolving_a_thread_that_is_not_open_is_an_error() {
        let request = resolving(&["PRRT_gone"], request(ReviewEvent::Comment));
        assert!(refused(&with_own_thread(), request).contains("PRRT_gone"));
    }

    #[test]
    fn own_pull_requests_get_a_comment_review_with_their_inline_comments() {
        let mut api = FakePullRequest::new();
        api.pull_request.author_login = "myname-reviewer[bot]".into();
        let mut request = request(ReviewEvent::RequestChanges);
        request.input.comments = vec![comment(2)];
        let plan = planned(&api, request);
        assert_eq!(plan.requested_event, ReviewEvent::RequestChanges);
        assert_eq!((plan.event, plan.inline.len()), (ReviewEvent::Comment, 1));
        assert_eq!(plan.notices.len(), 1);
    }

    #[test]
    fn the_guardrail_judges_the_requested_event_before_any_downgrade() {
        let mut api = with_own_thread();
        api.pull_request.author_login = "myname-reviewer".into();
        assert!(refused(&api, request(ReviewEvent::Approve)).contains("PRRT_mine"));
    }

    #[test]
    fn comments_outside_the_diff_are_folded_into_the_body() {
        let mut request = request(ReviewEvent::RequestChanges);
        request.input.comments = vec![comment(2), comment(40)];
        let plan = planned(&FakePullRequest::new(), request);
        assert_eq!((plan.inline.len(), plan.folded_count), (1, 1));
        assert!(plan.body.starts_with("Summary.") && plan.body.contains("`f:40`"));
    }

    #[test]
    fn an_unreadable_diff_is_an_error() {
        let mut api = FakePullRequest::new();
        api.diff = "not a diff".into();
        assert!(refused(&api, request(ReviewEvent::Comment)).contains("diff"));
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
}
