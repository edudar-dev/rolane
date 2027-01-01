//! How a person names a GitHub issue, and how one is handed to a harness.

use crate::config::{Repo, origin::resolve_repo};

/// An issue handed to a harness, with what the person added to the request.
#[derive(Debug, Clone, Copy)]
pub struct Assignment<'a> {
    pub repo: &'a Repo,
    pub number: u64,
    pub notes: Option<&'a str>,
}

impl Assignment<'_> {
    pub fn url(&self) -> String {
        let Repo { owner, name } = self.repo;
        format!("{ISSUE_HOST}{owner}/{name}/issues/{}", self.number)
    }

    /// `request`, followed by the notes under `heading` when there are any.
    pub fn with_notes(&self, request: String, heading: &str) -> String {
        match self.notes {
            Some(notes) => format!("{request}\n\n{heading}:\n{notes}"),
            None => request,
        }
    }
}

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
