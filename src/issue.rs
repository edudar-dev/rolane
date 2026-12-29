//! A GitHub issue: how a person names one, and its text as read with their `gh` login.

use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};

use crate::config::{Repo, origin::resolve_repo};
use crate::forge::GhApi;

/// An issue as named on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueReference {
    /// An `https://github.com/<owner>/<name>/issues/<number>` address.
    Url(Repo, u64),
    /// A number in the repository of the current directory.
    Number(u64),
}

const ISSUE_HOST: &str = "https://github.com/";

impl IssueReference {
    pub fn parse(text: &str) -> Result<Self, String> {
        let number = text.strip_prefix('#').unwrap_or(text);
        parse_number(number)
            .map(Self::Number)
            .or_else(|| parse_url(text))
            .ok_or_else(|| {
                format!(
                    "`{text}` is not an issue; pass a number or an issue URL such as \
                     {ISSUE_HOST}owner/repo/issues/7"
                )
            })
    }
}

/// Digits only, because `u64` also parses a leading `+`.
fn parse_number(text: &str) -> Option<u64> {
    let is_number = text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|number| is_number && *number != 0)
}

fn parse_url(url: &str) -> Option<IssueReference> {
    let address = url.split(['?', '#']).next()?;
    let path = address.strip_prefix(ISSUE_HOST)?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let (repo, number) = path.split_once("/issues/")?;
    // `--repo` takes the same `owner/repo` text and checks its characters.
    let repo = resolve_repo(Some(repo), || Err(String::new())).ok()?;
    let repo = repo.for_github().ok()?;
    parse_number(number).map(|number| IssueReference::Url(repo, number))
}

/// Text someone wrote on an issue. GitHub leaves the author out for deleted accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub author: Option<String>,
    pub body: String,
}

/// An issue with its comments, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub repo: Repo,
    pub number: u64,
    pub title: String,
    pub description: Post,
    pub comments: Vec<Post>,
}

#[derive(Deserialize)]
struct User {
    login: String,
}

#[derive(Deserialize)]
struct IssueAnswer {
    title: String,
    #[serde(flatten)]
    description: PostAnswer,
    pull_request: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct PostAnswer {
    user: Option<User>,
    body: Option<String>,
}

impl From<PostAnswer> for Post {
    fn from(answer: PostAnswer) -> Self {
        Self {
            author: answer.user.map(|user| user.login),
            // GitHub answers `null` for an empty description.
            body: answer.body.unwrap_or_default(),
        }
    }
}

/// Reads the issue and every page of its comments. A pull request, which GitHub also
/// serves as an issue, is refused.
pub fn read_issue(gh: &impl GhApi, repo: Repo, number: u64) -> Result<Issue, String> {
    let Repo { owner, name } = &repo;
    let failed = |error: String| format!("cannot read issue {owner}/{name}#{number}: {error}");
    let path = format!("repos/{owner}/{name}/issues/{number}");
    let answer: IssueAnswer = gh
        .api(&[&path], None)
        .and_then(|text| parsed(&text))
        .map_err(failed)?;
    if answer.pull_request.is_some() {
        return Err(format!(
            "{owner}/{name}#{number} is a pull request, not an issue"
        ));
    }
    let comments_path = format!("{path}/comments?per_page=100");
    // `--slurp` wraps the pages in one array; without it they are separate documents.
    let pages: Vec<Vec<PostAnswer>> = gh
        .api(&["--paginate", "--slurp", &comments_path], None)
        .and_then(|text| parsed(&text))
        .map_err(failed)?;
    Ok(Issue {
        number,
        title: answer.title,
        description: answer.description.into(),
        comments: pages.into_iter().flatten().map(Post::from).collect(),
        repo,
    })
}

fn parsed<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| format!("unexpected answer from GitHub: {error}"))
}
