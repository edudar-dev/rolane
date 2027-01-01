//! One look at the repositories: which new comments are commands, and what follows.

use std::path::PathBuf;

use super::command::{CommentCommand, Reading, Task, read_comment};
use super::inbox::{Failure, Inbox, Polled};
use super::seen::Seen;
use crate::cli::Harness;
use crate::config::Repo;
use crate::forge::comments::IssueComment;

const BUSY: &str = "A session already works on this issue, so I started nothing.";
const NOT_STARTED: &str =
    "I could not start the session. The terminal that runs `rolane watch` says why.";

/// Starts harness sessions: the watcher's other edge besides the inbox.
pub trait Sessions {
    fn start(&mut self, request: &SessionRequest) -> Result<(), StartError>;
}

/// A command to start, as read from one comment.
#[derive(Debug)]
pub struct SessionRequest<'a> {
    pub repo: &'a Repo,
    pub issue: u64,
    pub comment: u64,
    pub command: &'a CommentCommand,
}

/// Why no session started. The text is for the person at the computer, not for GitHub.
#[derive(Debug)]
pub enum StartError {
    /// A session already works on the issue.
    Busy(String),
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Act,
    /// Reports what it would do, and changes nothing on GitHub or on disk.
    DryRun,
}

/// Whose commands count, and where the record of handled comments is.
#[derive(Debug)]
pub struct Watching {
    pub maintainer: String,
    pub record: PathBuf,
    pub mode: Mode,
}

pub struct Watcher<I, S> {
    inbox: I,
    sessions: S,
    watching: Watching,
    seen: Seen,
}

impl<I: Inbox, S: Sessions> Watcher<I, S> {
    pub fn new(inbox: I, sessions: S, watching: Watching) -> Result<Self, String> {
        let seen = Seen::load(&watching.record)?;
        Ok(Self {
            inbox,
            sessions,
            watching,
            seen,
        })
    }

    /// One look at every repository. An error ends the watch.
    pub fn look(&mut self, repos: &[Repo], report: &mut dyn FnMut(&str)) -> Result<(), String> {
        let name = self.inbox.bot_name();
        let Some(bot) = check(name, "cannot watch", report)? else {
            return Ok(());
        };
        for repo in repos {
            self.look_at(repo, &bot, report)?;
        }
        Ok(())
    }

    fn look_at(
        &mut self,
        repo: &Repo,
        bot: &str,
        report: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        let since = self.seen.since(repo).map(str::to_owned);
        let polled = self.inbox.comments(repo, since.as_deref());
        let name = format!("{}/{}", repo.owner, repo.name);
        let Some(Polled::Comments(found)) = check(polled, &name, report)? else {
            return Ok(());
        };
        if since.is_none() {
            self.seen.begin(repo, &found);
            report(&format!("{name}: watching for new comments"));
            return self.save();
        }
        for comment in self.seen.unhandled(repo, found) {
            // Saved before anything is done, so a restart never does it twice.
            self.seen.record(repo, &comment);
            self.save()?;
            self.handle(repo, bot, &comment, report)?;
        }
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        match self.watching.mode {
            Mode::Act => self.seen.save(&self.watching.record),
            Mode::DryRun => Ok(()),
        }
    }

    fn handle(
        &mut self,
        repo: &Repo,
        bot: &str,
        comment: &IssueComment,
        report: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        let maintainer = &self.watching.maintainer;
        if comment.on_pull_request || !comment.author.eq_ignore_ascii_case(maintainer) {
            return Ok(());
        }
        let reading = read_comment(&comment.body, bot);
        let issue = format!("{}/{}#{}", repo.owner, repo.name, comment.issue);
        if !comment.by_person {
            if reading != Reading::NotAddressed {
                report(&format!(
                    "{issue}: ignored a comment an app wrote in your name"
                ));
            }
            return Ok(());
        }
        match reading {
            Reading::NotAddressed => Ok(()),
            Reading::Unclear => {
                if self.watching.mode == Mode::DryRun {
                    report(&format!("{issue}: would reply with the accepted forms"));
                    return Ok(());
                }
                report(&format!("{issue}: replying with the accepted forms"));
                self.reply(repo, comment.issue, &accepted_forms(bot), report)
            }
            Reading::Command(command) => {
                let (verb, doing, harness) = wording(&command);
                if self.watching.mode == Mode::DryRun {
                    report(&format!("{issue}: would {verb} with {harness}"));
                    return Ok(());
                }
                report(&format!("{issue}: {doing} with {harness}"));
                let reacted = self.inbox.react(repo, comment.id);
                check(reacted, &issue, report)?;
                let request = SessionRequest {
                    repo,
                    issue: comment.issue,
                    comment: comment.id,
                    command: &command,
                };
                let answer = match self.sessions.start(&request) {
                    Ok(()) => started(&command),
                    Err(StartError::Busy(why)) => {
                        report(&format!("{issue}: {why}"));
                        BUSY.to_owned()
                    }
                    Err(StartError::Failed(why)) => {
                        report(&format!("{issue}: cannot start: {why}"));
                        NOT_STARTED.to_owned()
                    }
                };
                self.reply(repo, comment.issue, &answer, report)
            }
        }
    }

    fn reply(
        &mut self,
        repo: &Repo,
        issue: u64,
        text: &str,
        report: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        let replied = self.inbox.reply(repo, issue, text);
        let context = format!("{}/{}#{issue}: cannot reply", repo.owner, repo.name);
        check(replied, &context, report).map(drop)
    }
}

/// The value, or `None` after reporting a failure. Refused credentials end the watch.
fn check<T>(
    result: Result<T, Failure>,
    context: &str,
    report: &mut dyn FnMut(&str),
) -> Result<Option<T>, String> {
    match result {
        Ok(value) => return Ok(Some(value)),
        Err(Failure::Unauthorized(why)) => {
            return Err(format!(
                "GitHub refuses the implementer app's credentials: {why}"
            ));
        }
        Err(Failure::Limited(_)) => report(&format!("{context}: GitHub asks for a pause")),
        Err(Failure::Other(why)) => report(&format!("{context}: {why}")),
    }
    Ok(None)
}

/// What the session does, as a verb and as its `-ing` form, and the harness' name.
fn wording(command: &CommentCommand) -> (&'static str, &'static str, &'static str) {
    let (verb, doing) = match command.task {
        Task::Plan => ("plan", "Planning"),
        Task::Implement => ("implement", "Implementing"),
    };
    let harness = match command.harness {
        Harness::Claude => "Claude Code",
        Harness::Codex => "Codex",
    };
    (verb, doing, harness)
}

/// The reply once a session has started: what was understood, without the notes' text.
fn started(command: &CommentCommand) -> String {
    let (_, doing, harness) = wording(command);
    let notes = match command.notes {
        Some(_) => " Your notes go with the request.",
        None => "",
    };
    format!("{doing} with {harness}.{notes}")
}

/// The reply to a comment that addresses the bot but is not one command. The mention is
/// in a code block, so it notifies no one.
fn accepted_forms(bot: &str) -> String {
    format!(
        "I started nothing. A comment holds one command, at its start:\n\n\
         ```\n@{bot} <plan|implement|fix> [it] with <claude|codex> [notes]\n```\n\n\
         `rolane` works in place of `@{bot}`."
    )
}
