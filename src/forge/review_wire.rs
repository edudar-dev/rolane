//! The REST calls of a review: what to send and what the answers mean. Pure: no I/O.
//! The installation backend and the `gh` backend share it, so both send the same bytes.

use serde::Deserialize;
use serde_json::json;

use super::answers::{body, refusal};
use super::http::Response;
use crate::config::Repo;
use crate::diff::{Comment, Side};
use crate::review::{PostError, PullRequest, ReviewPost, event_name};

/// Path of the pull request, without a leading slash.
pub(super) fn pull_path(repo: &Repo, pr: u64) -> String {
    let Repo { owner, name } = repo;
    format!("repos/{owner}/{name}/pulls/{pr}")
}

pub(super) fn reviews_path(repo: &Repo, pr: u64) -> String {
    format!("{}/reviews", pull_path(repo, pr))
}

pub(super) fn pull_request(response: &Response) -> Result<PullRequest, String> {
    #[derive(Deserialize)]
    struct Pull {
        head: Head,
        user: User,
    }
    #[derive(Deserialize)]
    struct Head {
        sha: String,
    }
    #[derive(Deserialize)]
    struct User {
        login: String,
    }
    if response.status != 200 {
        return Err(refusal(response));
    }
    let Pull { head, user } = body(response)?;
    Ok(PullRequest {
        head_sha: head.sha,
        author_login: user.login,
    })
}

/// The unified diff, which GitHub sends as the whole body.
pub(super) fn diff_text(response: &Response) -> Result<String, String> {
    if response.status != 200 {
        return Err(refusal(response));
    }
    Ok(response.body.clone())
}

/// The JSON body of `POST /pulls/{n}/reviews`. An empty body and an empty comment list
/// are left out, which GitHub accepts only for the cases `compose_review` allows.
pub(super) fn review_request(review: &ReviewPost<'_>) -> String {
    let mut request = json!({
        "commit_id": review.commit_sha,
        "event": event_name(review.event),
    });
    if !review.body.is_empty() {
        request["body"] = review.body.into();
    }
    if !review.comments.is_empty() {
        request["comments"] = review.comments.iter().map(comment).collect();
    }
    request.to_string()
}

fn comment(comment: &Comment) -> serde_json::Value {
    let side = match comment.side {
        Side::Left => "LEFT",
        Side::Right => "RIGHT",
    };
    let mut value = json!({
        "path": comment.path,
        "line": comment.line,
        "side": side,
        "body": comment.body,
    });
    if let Some(start) = comment.start_line {
        value["start_line"] = start.into();
        value["start_side"] = side.into();
    }
    value
}

/// The URL of the posted review. A client error means nothing was posted; any other
/// failure, and a `200` without a URL, leaves the review's existence unknown.
pub(super) fn posted_review(response: &Response) -> Result<String, PostError> {
    #[derive(Deserialize)]
    struct Review {
        html_url: String,
    }
    match response.status {
        200 => body::<Review>(response)
            .map(|review| review.html_url)
            .map_err(PostError::Unknown),
        400..=499 => Err(PostError::Refused(refusal(response))),
        _ => Err(PostError::Unknown(refusal(response))),
    }
}
