//! Issue comments, reactions and the app's name over GitHub's REST API: the requests to
//! send and what the answers mean. Pure: no I/O.

use serde::Deserialize;
use serde_json::json;

use super::answers::{body, refusal};
use super::http::Response;
use crate::config::Repo;

/// GitHub's largest page for a list.
pub const PAGE_SIZE: usize = 100;

/// A comment on an issue or on a pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueComment {
    pub id: u64,
    pub issue: u64,
    pub on_pull_request: bool,
    /// Empty when the account is gone.
    pub author: String,
    /// Written by a person themselves: not by a bot, nor by an app in their name.
    pub by_person: bool,
    pub body: String,
    /// ISO 8601 in UTC, so text order is time order.
    pub created_at: String,
}

/// The repository's comments updated since `since`, newest first.
pub fn comments_path(repo: &Repo, since: Option<&str>, page: u32) -> String {
    let Repo { owner, name } = repo;
    let path = format!(
        "repos/{owner}/{name}/issues/comments?sort=created&direction=desc\
         &per_page={PAGE_SIZE}&page={page}"
    );
    match since {
        Some(since) => format!("{path}&since={since}"),
        None => path,
    }
}

pub fn comments_page(response: &Response) -> Result<Vec<IssueComment>, String> {
    #[derive(Deserialize)]
    struct Comment {
        id: u64,
        body: Option<String>,
        created_at: String,
        html_url: String,
        issue_url: String,
        user: Option<User>,
        performed_via_github_app: Option<serde_json::Value>,
    }
    #[derive(Deserialize)]
    struct User {
        login: String,
        #[serde(rename = "type")]
        kind: String,
    }
    expect(response, &[200])?;
    let comments: Vec<Comment> = body(response)?;
    let read = |comment: Comment| {
        let issue = comment.issue_url.rsplit('/').next();
        let issue: Option<u64> = issue.and_then(|number| number.parse().ok());
        let issue = issue.ok_or("GitHub returned a comment without its issue number")?;
        let is_person = comment
            .user
            .as_ref()
            .is_some_and(|user| user.kind == "User");
        Ok(IssueComment {
            id: comment.id,
            issue,
            // With its number, since a repository can itself be named `pull`.
            on_pull_request: comment.html_url.contains(&format!("/pull/{issue}#")),
            by_person: is_person && comment.performed_via_github_app.is_none(),
            author: comment.user.map(|user| user.login).unwrap_or_default(),
            body: comment.body.unwrap_or_default(),
            created_at: comment.created_at,
        })
    };
    comments.into_iter().map(read).collect()
}

fn expect(response: &Response, statuses: &[u16]) -> Result<(), String> {
    if statuses.contains(&response.status) {
        Ok(())
    } else {
        Err(refusal(response))
    }
}

pub fn reaction_path(repo: &Repo, comment: u64) -> String {
    let Repo { owner, name } = repo;
    format!("repos/{owner}/{name}/issues/comments/{comment}/reactions")
}

/// The reaction that says a comment was taken.
pub fn reaction_request() -> String {
    json!({ "content": "eyes" }).to_string()
}

/// `201` when added, `200` when it was there already.
pub fn reaction_added(response: &Response) -> Result<(), String> {
    expect(response, &[200, 201])
}

pub fn new_comment_path(repo: &Repo, issue: u64) -> String {
    let Repo { owner, name } = repo;
    format!("repos/{owner}/{name}/issues/{issue}/comments")
}

pub fn new_comment_request(body: &str) -> String {
    json!({ "body": body }).to_string()
}

pub fn comment_posted(response: &Response) -> Result<(), String> {
    expect(response, &[201])
}

/// The name the app goes by now, from `GET /app`.
pub fn app_name(response: &Response) -> Result<String, String> {
    #[derive(Deserialize)]
    struct App {
        slug: String,
    }
    expect(response, &[200])?;
    let App { slug } = body(response)?;
    if slug.trim().is_empty() {
        return Err("GitHub returned an empty app slug".to_owned());
    }
    Ok(slug)
}
