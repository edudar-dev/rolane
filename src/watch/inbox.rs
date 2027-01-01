//! The watcher's view of GitHub: new comments in a repository, and answering them.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use crate::config::{Repo, Role};
use crate::forge::comments::{
    IssueComment, PAGE_SIZE, app_name, comment_posted, comments_page, comments_path,
    new_comment_path, new_comment_request, reaction_added, reaction_path, reaction_request,
};
use crate::forge::github::Github;
use crate::forge::http::{Http, Method, Response};
use crate::forge::limits::{Meter, Noted, Trouble};
use crate::forge::{Access, Forge, Token};
use crate::secrets::SecretStore;

/// How long an installation token, the lack of an installation and the app's name are
/// kept. GitHub's tokens last an hour.
const KEPT: Duration = Duration::from_secs(50 * 60);
const NOT_MODIFIED: u16 = 304;

/// What one look at a repository found.
#[derive(Debug, PartialEq, Eq)]
pub enum Polled {
    NotInstalled,
    /// Nothing new since the last look.
    Unchanged,
    /// Newest first.
    Comments(Vec<IssueComment>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The app's credentials are refused, so watching cannot go on.
    Unauthorized(String),
    /// GitHub asks for a pause, of this long when it says.
    Limited(Option<Duration>),
    /// Anything else: this repository, this time.
    Other(String),
}

pub trait Inbox {
    /// The name the bot is mentioned by, without the `@`.
    fn bot_name(&mut self) -> Result<String, Failure>;
    /// The comments updated since `since`, or just the newest ones without it.
    fn comments(&mut self, repo: &Repo, since: Option<&str>) -> Result<Polled, Failure>;
    /// Marks a comment as taken.
    fn react(&mut self, repo: &Repo, comment: u64) -> Result<(), Failure>;
    fn reply(&mut self, repo: &Repo, issue: u64, body: &str) -> Result<(), Failure>;
}

pub struct GithubInbox<H> {
    github: Github<Meter<H>>,
    noted: Noted,
    now: fn() -> SystemTime,
    name: Option<(SystemTime, String)>,
    /// By repository: its token, or `None` without the app.
    tokens: BTreeMap<String, (SystemTime, Option<Rc<Token>>)>,
    /// By repository: the last listing asked for and its entity tag.
    tags: BTreeMap<String, (String, String)>,
}

impl<H: Http> GithubInbox<H> {
    pub fn new(
        role_name: &str,
        role: &Role,
        keys: &impl SecretStore,
        http: H,
        now: fn() -> SystemTime,
    ) -> Result<Self, String> {
        let meter = Meter::new(http, now);
        let noted = meter.noted();
        let github = Github::new(role_name, role, keys, meter, now)?;
        Ok(Self {
            github,
            noted,
            now,
            name: None,
            tokens: BTreeMap::new(),
            tags: BTreeMap::new(),
        })
    }

    /// A clock that went back also counts as old.
    fn is_old(&self, made: SystemTime) -> bool {
        (self.now)()
            .duration_since(made)
            .map_or(true, |age| age >= KEPT)
    }

    /// What went wrong, told apart by what GitHub's answers showed.
    fn failure(&self, error: String) -> Failure {
        match self.noted.take() {
            Some(Trouble::Unauthorized) => Failure::Unauthorized(error),
            Some(Trouble::Limited(wait)) => Failure::Limited(wait),
            None => Failure::Other(error),
        }
    }

    fn token(&mut self, repo: &Repo) -> Result<Option<Rc<Token>>, Failure> {
        let key = key(repo);
        if let Some((made, token)) = self.tokens.get(&key)
            && !self.is_old(*made)
        {
            return Ok(token.clone());
        }
        self.noted.set(None);
        let access = self.github.access(repo);
        let token = match access.map_err(|error| self.failure(error))? {
            Access::Installed(token, _) => Some(Rc::new(token)),
            Access::NotInstalled => None,
        };
        self.tokens.insert(key, ((self.now)(), token.clone()));
        Ok(token)
    }

    /// One request with the repository's token, or `None` without the app. A refused
    /// token is replaced once, since reinstalling the app revokes the old one.
    fn send(
        &mut self,
        repo: &Repo,
        method: &Method,
        path: &str,
    ) -> Result<Option<Response>, Failure> {
        let mut replaced = false;
        loop {
            let Some(token) = self.token(repo)? else {
                return Ok(None);
            };
            self.noted.set(None);
            let response = self.github.send(&token, method.clone(), path);
            let response = response.map_err(|error| self.failure(error))?;
            if self.noted.get() != Some(Trouble::Unauthorized) || replaced {
                return Ok(Some(response));
            }
            self.tokens.remove(&key(repo));
            replaced = true;
        }
    }

    fn post(
        &mut self,
        repo: &Repo,
        path: &str,
        body: String,
        read: fn(&Response) -> Result<(), String>,
    ) -> Result<(), Failure> {
        let response = self.send(repo, &Method::Post(body), path)?;
        let response = response
            .ok_or_else(|| Failure::Other("the app is no longer installed there".to_owned()))?;
        read(&response).map_err(|error| {
            let failure = self.failure(error);
            // The watcher stops here, so what is left has to be listed in full again.
            if matches!(failure, Failure::Limited(_)) {
                self.tags.remove(&key(repo));
            }
            failure
        })
    }
}

/// GitHub ignores case in names.
fn key(repo: &Repo) -> String {
    format!("{}/{}", repo.owner, repo.name).to_ascii_lowercase()
}

impl<H: Http> Inbox for GithubInbox<H> {
    fn bot_name(&mut self) -> Result<String, Failure> {
        if let Some((made, name)) = &self.name
            && !self.is_old(*made)
        {
            return Ok(name.clone());
        }
        self.noted.set(None);
        let name = self.github.describe_app();
        let name = name
            .and_then(|response| app_name(&response))
            .map_err(|error| self.failure(format!("cannot read the app's name: {error}")))?;
        self.name = Some(((self.now)(), name.clone()));
        Ok(name)
    }

    fn comments(&mut self, repo: &Repo, since: Option<&str>) -> Result<Polled, Failure> {
        let mut found = Vec::new();
        let mut tag = None;
        for page in 1.. {
            let path = comments_path(repo, since, page);
            let known = self.tags.get(&key(repo)).filter(|(of, _)| *of == path);
            let method = match known {
                Some((_, tag)) => Method::GetIfChanged(tag.clone()),
                None => Method::Get,
            };
            let Some(response) = self.send(repo, &method, &path)? else {
                return Ok(Polled::NotInstalled);
            };
            if response.status == NOT_MODIFIED {
                return Ok(Polled::Unchanged);
            }
            let comments = comments_page(&response).map_err(|error| self.failure(error))?;
            if page == 1 {
                tag = response.headers.etag.map(|tag| (path, tag));
            }
            let reaches_back = |since: &str| {
                let oldest = comments.last();
                oldest.is_some_and(|comment| comment.created_at.as_str() >= since)
            };
            let more = comments.len() == PAGE_SIZE && since.is_some_and(reaches_back);
            found.extend(comments);
            if !more {
                break;
            }
        }
        // Kept only now, so a failed later page is asked for again.
        match tag {
            Some(tag) => self.tags.insert(key(repo), tag),
            None => self.tags.remove(&key(repo)),
        };
        Ok(Polled::Comments(found))
    }

    fn react(&mut self, repo: &Repo, comment: u64) -> Result<(), Failure> {
        let path = reaction_path(repo, comment);
        self.post(repo, &path, reaction_request(), reaction_added)
    }

    fn reply(&mut self, repo: &Repo, issue: u64, body: &str) -> Result<(), Failure> {
        let path = new_comment_path(repo, issue);
        self.post(repo, &path, new_comment_request(body), comment_posted)
    }
}
