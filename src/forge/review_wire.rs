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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::ReviewEvent;

    fn response(status: u16, body: &str) -> Response {
        Response {
            status,
            body: body.to_owned(),
        }
    }

    fn comment(side: Side, start_line: Option<u32>, line: u32) -> Comment {
        Comment {
            path: "src/lib.rs".into(),
            side,
            start_line,
            line,
            body: "P2: rename.".into(),
        }
    }

    #[test]
    fn paths_name_the_repository_and_pull_request() {
        let repo = Repo {
            owner: "my-org".into(),
            name: "widget".into(),
        };
        assert_eq!(pull_path(&repo, 7), "repos/my-org/widget/pulls/7");
        assert_eq!(
            reviews_path(&repo, 7),
            "repos/my-org/widget/pulls/7/reviews"
        );
    }

    #[test]
    fn pull_request_gives_head_and_author() {
        let body =
            r#"{"number": 7, "head": {"sha": "abc123", "ref": "x"}, "user": {"login": "octocat"}}"#;
        let pull = pull_request(&response(200, body)).unwrap();
        assert_eq!(
            pull,
            PullRequest {
                head_sha: "abc123".into(),
                author_login: "octocat".into()
            }
        );
    }

    #[test]
    fn unusable_pull_answers_are_errors() {
        for (status, body) in [
            (404, r#"{"message": "Not Found"}"#),
            (200, "<html>"),
            (200, r#"{"head": {"sha": "a"}}"#),
            (200, r#"{"head": {"sha": "a"}, "user": null}"#),
        ] {
            assert!(
                pull_request(&response(status, body)).is_err(),
                "{status} {body}"
            );
        }
    }

    #[test]
    fn diff_is_the_body_of_a_200() {
        assert_eq!(
            diff_text(&response(200, "diff --git a/f b/f\n")).unwrap(),
            "diff --git a/f b/f\n"
        );
        assert!(
            diff_text(&response(406, r#"{"message": "diff too large"}"#))
                .unwrap_err()
                .contains("406")
        );
    }

    #[test]
    fn review_request_carries_commit_event_body_and_comments() {
        let comments = [
            comment(Side::Right, None, 12),
            comment(Side::Left, Some(7), 9),
        ];
        let review = ReviewPost {
            event: ReviewEvent::RequestChanges,
            commit_sha: "abc123",
            body: "Summary.",
            comments: &comments,
        };
        let value: serde_json::Value = serde_json::from_str(&review_request(&review)).unwrap();
        assert_eq!(
            value,
            json!({
                "commit_id": "abc123",
                "event": "REQUEST_CHANGES",
                "body": "Summary.",
                "comments": [
                    {"path": "src/lib.rs", "line": 12, "side": "RIGHT", "body": "P2: rename."},
                    {"path": "src/lib.rs", "line": 9, "side": "LEFT", "body": "P2: rename.",
                     "start_line": 7, "start_side": "LEFT"},
                ],
            })
        );
    }

    #[test]
    fn an_empty_approval_sends_neither_body_nor_comments() {
        let review = ReviewPost {
            event: ReviewEvent::Approve,
            commit_sha: "abc123",
            body: "",
            comments: &[],
        };
        let value: serde_json::Value = serde_json::from_str(&review_request(&review)).unwrap();
        assert_eq!(value, json!({"commit_id": "abc123", "event": "APPROVE"}));
    }

    #[test]
    fn posted_review_gives_its_url() {
        let ok = response(200, r#"{"id": 1, "html_url": "https://example.test/r/1"}"#);
        assert_eq!(posted_review(&ok).unwrap(), "https://example.test/r/1");
    }

    #[test]
    fn only_a_client_error_proves_the_review_was_not_posted() {
        let refused = posted_review(&response(422, r#"{"message": "Unprocessable"}"#));
        assert!(matches!(refused, Err(PostError::Refused(message)) if message.contains("422")));
        for (status, body) in [
            (200, "{}"),
            (201, "{}"),
            (502, ""),
            (504, "<html>"),
            (301, ""),
        ] {
            let outcome = posted_review(&response(status, body));
            assert!(
                matches!(outcome, Err(PostError::Unknown(_))),
                "{status}: {outcome:?}"
            );
        }
    }
}
