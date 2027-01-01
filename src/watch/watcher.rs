//! One look at the repositories: which new comments are commands.

use std::path::Path;
use std::time::Duration;

use super::command::{CommentCommand, Reading, Task, read_comment};
use super::inbox::{Failure, Inbox, Polled};
use super::seen::Seen;
use crate::cli::Harness;
use crate::config::Repo;
use crate::forge::comments::IssueComment;

/// GitHub asked for a pause, of this long when it says. Nothing more is asked of it until
/// then, since asking on can lengthen the limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pause(pub Option<Duration>);

pub struct Watcher<I> {
    inbox: I,
    /// Only this login's comments count.
    maintainer: String,
    seen: Seen,
}

impl<I: Inbox> Watcher<I> {
    /// Carries on from the record of handled comments in `record`.
    pub fn new(inbox: I, maintainer: &str, record: &Path) -> Result<Self, String> {
        Ok(Self {
            inbox,
            maintainer: maintainer.to_owned(),
            seen: Seen::load(record)?,
        })
    }

    /// One look at the repositories, reporting what it would start. It stops as soon as
    /// GitHub asks for a pause, and returns that. An error ends the watch.
    pub fn look(
        &mut self,
        repos: &[Repo],
        report: &mut dyn FnMut(&str),
    ) -> Result<Option<Pause>, String> {
        let name = self.inbox.bot_name();
        let bot = match check(name, "cannot watch", report)? {
            Answer::Value(bot) => bot,
            Answer::Failed => return Ok(None),
            Answer::Limited(pause) => return Ok(Some(pause)),
        };
        for repo in repos {
            if let Some(pause) = self.look_at(repo, &bot, report)? {
                return Ok(Some(pause));
            }
        }
        Ok(None)
    }

    fn look_at(
        &mut self,
        repo: &Repo,
        bot: &str,
        report: &mut dyn FnMut(&str),
    ) -> Result<Option<Pause>, String> {
        let since = self.seen.since(repo).map(str::to_owned);
        let polled = self.inbox.comments(repo, since.as_deref());
        let name = format!("{}/{}", repo.owner, repo.name);
        let found = match check(polled, &name, report)? {
            Answer::Value(Polled::Comments(found)) => found,
            Answer::Value(_) | Answer::Failed => return Ok(None),
            Answer::Limited(pause) => return Ok(Some(pause)),
        };
        if since.is_none() {
            self.seen.begin(repo, &found);
            report(&format!("{name}: watching for new comments"));
            return Ok(None);
        }
        for comment in self.seen.unhandled(repo, found) {
            self.seen.record(repo, &comment);
            self.handle(repo, bot, &comment, report);
        }
        Ok(None)
    }

    fn handle(&self, repo: &Repo, bot: &str, comment: &IssueComment, report: &mut dyn FnMut(&str)) {
        let theirs = comment.by_person && comment.author.eq_ignore_ascii_case(&self.maintainer);
        if comment.on_pull_request || !theirs {
            return;
        }
        if let Reading::Command(command) = read_comment(&comment.body, bot) {
            let issue = format!("{}/{}#{}", repo.owner, repo.name, comment.issue);
            let (verb, harness) = wording(&command);
            report(&format!("{issue}: would {verb} with {harness}"));
        }
    }
}

/// What came of asking GitHub, once a failure has been reported.
enum Answer<T> {
    Value(T),
    Failed,
    Limited(Pause),
}

/// Reports a failure. Refused credentials end the watch.
fn check<T>(
    result: Result<T, Failure>,
    context: &str,
    report: &mut dyn FnMut(&str),
) -> Result<Answer<T>, String> {
    match result {
        Ok(value) => Ok(Answer::Value(value)),
        Err(Failure::Unauthorized(why)) => Err(format!(
            "GitHub refuses the implementer app's credentials: {why}"
        )),
        Err(Failure::Limited(wait)) => {
            report(&format!("{context}: GitHub asks for a pause"));
            Ok(Answer::Limited(Pause(wait)))
        }
        Err(Failure::Other(why)) => {
            report(&format!("{context}: {why}"));
            Ok(Answer::Failed)
        }
    }
}

/// What the session does and the harness' name.
fn wording(command: &CommentCommand) -> (&'static str, &'static str) {
    let verb = match command.task {
        Task::Plan => "plan",
        Task::Implement => "implement",
    };
    let harness = match command.harness {
        Harness::Claude => "Claude Code",
        Harness::Codex => "Codex",
    };
    (verb, harness)
}
