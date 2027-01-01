//! An in-memory inbox for the watcher, with scripted comments.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use rolane::config::Repo;
use rolane::forge::comments::IssueComment;
use rolane::watch::inbox::{Failure, Inbox, Polled};

#[derive(Default)]
pub(crate) struct Script {
    pub(crate) polls: RefCell<VecDeque<Result<Polled, Failure>>>,
    /// What the next requests for the bot's name fail with.
    pub(crate) name_failures: RefCell<VecDeque<Failure>>,
    /// The starting time of each request for comments.
    pub(crate) sinces: RefCell<Vec<Option<String>>>,
}

#[derive(Clone, Default)]
pub(crate) struct Fake(pub(crate) Rc<Script>);

impl Inbox for Fake {
    fn bot_name(&mut self) -> Result<String, Failure> {
        let failure = self.0.name_failures.borrow_mut().pop_front();
        failure.map_or_else(|| Ok("myname-implementer".into()), Err)
    }

    fn comments(&mut self, _repo: &Repo, since: Option<&str>) -> Result<Polled, Failure> {
        self.0.sinces.borrow_mut().push(since.map(str::to_owned));
        let next = self.0.polls.borrow_mut().pop_front();
        next.unwrap_or(Ok(Polled::Unchanged))
    }

    fn react(&mut self, _repo: &Repo, _comment: u64) -> Result<(), Failure> {
        Ok(())
    }

    fn reply(&mut self, _repo: &Repo, _issue: u64, _body: &str) -> Result<(), Failure> {
        Ok(())
    }
}

/// A comment by `octocat` on issue 7, written `minute` minutes into the day.
pub(crate) fn comment(id: u64, minute: u64, body: &str) -> IssueComment {
    IssueComment {
        id,
        issue: 7,
        on_pull_request: false,
        author: "octocat".into(),
        by_person: true,
        body: body.into(),
        created_at: format!("2026-01-01T00:{minute:02}:00Z"),
    }
}
