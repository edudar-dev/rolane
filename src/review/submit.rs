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
