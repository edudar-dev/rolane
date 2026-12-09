//! Submitting a review: check it, plan it, post it, then resolve threads (D8-D11).

use super::PullRequestReviews;
use super::guard::{
    UnresolvedPolicy, check_head, compose_review, effective_event, guard_approval, resolvable_ids,
};
use super::input::ReviewInput;
use crate::cli::ReviewEvent;
use crate::diff::{Comment, Diff};

pub(crate) struct Request {
    pub(crate) pr: u64,
    /// The commit the review was written against, as the caller gave it.
    pub(crate) head: String,
    pub(crate) event: ReviewEvent,
    pub(crate) unresolved: UnresolvedPolicy,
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
    pub(crate) notices: Vec<String>,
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
    let resolve_thread_ids = resolvable_ids(&threads, &input.resolve_thread_ids)?;
    // The guardrail judges the verdict that was asked for, not the downgraded one.
    if *requested_event == ReviewEvent::Approve {
        guard_approval(&threads, actor, &resolve_thread_ids, *unresolved)?;
    }
    let (event, notice) = effective_event(*requested_event, &pull.author_login, actor);

    let diff = Diff::parse(&api.diff(*pr)?)
        .map_err(|error| format!("cannot use the pull request diff: {error}"))?;
    let review = compose_review(&diff, event, &input.body, input.comments.clone())?;
    Ok(Plan {
        pr: *pr,
        head_sha: pull.head_sha,
        requested_event: *requested_event,
        event,
        body: review.body,
        inline: review.inline,
        folded_count: review.folded_count,
        resolve_thread_ids,
        notices: notice.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::Side;
    use crate::forge::ReviewThread;
    use crate::review::fake::{Call, FakePullRequest, HEAD};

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
}
