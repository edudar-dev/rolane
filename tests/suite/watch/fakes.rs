//! In-memory edges for the watcher: an inbox with scripted comments, and sessions that
//! are only noted. Both write what they are asked to one shared journal.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use rolane::config::Repo;
use rolane::forge::comments::IssueComment;
use rolane::watch::inbox::{Failure, Inbox, Polled};
use rolane::watch::watcher::{SessionRequest, Sessions, StartError};

#[derive(Default)]
pub(crate) struct Script {
    pub(crate) polls: RefCell<VecDeque<Result<Polled, Failure>>>,
    /// What the next reactions, replies and starts fail with.
    pub(crate) react_failures: RefCell<VecDeque<Failure>>,
    pub(crate) reply_failures: RefCell<VecDeque<Failure>>,
    pub(crate) start_failures: RefCell<VecDeque<StartError>>,
    /// What the next started sessions wait for.
    pub(crate) waits: RefCell<VecDeque<String>>,
    /// What the next requests for the bot's name fail with.
    pub(crate) name_failures: RefCell<VecDeque<Failure>>,
    /// The starting time of each request for comments.
    pub(crate) sinces: RefCell<Vec<Option<String>>>,
    journal: RefCell<Vec<String>>,
}

impl Script {
    pub(crate) fn note(&self, line: String) {
        self.journal.borrow_mut().push(line);
    }

    /// What was asked of GitHub and the harnesses, which is then forgotten.
    pub(crate) fn journal(&self) -> Vec<String> {
        self.journal.take()
    }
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

    fn react(&mut self, _repo: &Repo, comment: u64) -> Result<(), Failure> {
        self.0.note(format!("react {comment}"));
        let failure = self.0.react_failures.borrow_mut().pop_front();
        failure.map_or(Ok(()), Err)
    }

    fn reply(&mut self, _repo: &Repo, issue: u64, body: &str) -> Result<(), Failure> {
        self.0.note(format!("reply #{issue}: {body}"));
        let failure = self.0.reply_failures.borrow_mut().pop_front();
        failure.map_or(Ok(()), Err)
    }
}

impl Sessions for Fake {
    fn start(&mut self, request: &SessionRequest) -> Result<Option<String>, StartError> {
        let SessionRequest {
            issue,
            comment,
            command,
            ..
        } = request;
        let (task, harness) = (command.task, command.harness);
        self.0.note(format!(
            "start #{issue} {task:?} {harness:?} from {comment}"
        ));
        let failure = self.0.start_failures.borrow_mut().pop_front();
        failure.map_or_else(|| Ok(self.0.waits.borrow_mut().pop_front()), Err)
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
