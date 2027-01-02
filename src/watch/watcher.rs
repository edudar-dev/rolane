//! One look at the repositories: which new comments are commands, and what follows.

use std::path::PathBuf;
use std::time::Duration;

use super::command::{CommentCommand, Reading, Task, read_comment};
use super::inbox::{Failure, Inbox, Polled};
use super::seen::Seen;
use crate::cli::Harness;
use crate::config::Repo;
use crate::forge::comments::IssueComment;
use crate::implement::Implementer;

const BUSY: &str = "A session already works on this issue, so I started nothing.";
const NOT_STARTED: &str =
    "I could not start the session. The terminal or the log of `rolane watch` says why.";

/// A line for the person at the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report<'a> {
    Progress(&'a str),
    /// Something went wrong, which `rolane status` keeps showing.
    Problem(&'a str),
}

impl<'a> Report<'a> {
    pub fn text(self) -> &'a str {
        match self {
            Self::Progress(text) | Self::Problem(text) => text,
        }
    }
}

/// Starts harness sessions: the watcher's other edge besides the inbox.
pub trait Sessions {
    /// Starts or queues a session. Returns what it waits for, if anything, for the person
    /// at the computer.
    fn start(&mut self, request: &SessionRequest) -> Result<Option<String>, StartError>;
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

/// GitHub asked for a pause, of this long when it says. Nothing more is asked of it until
/// then, since asking on can lengthen the limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pause(pub Option<Duration>);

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

    /// One look at the repositories, and what follows. It stops as soon as
    /// GitHub asks for a pause, and returns that. An error ends the watch.
    pub fn look(
        &mut self,
        repos: &[Repo],
        report: &mut dyn FnMut(Report),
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
        report: &mut dyn FnMut(Report),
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
            report(Report::Progress(&format!(
                "{name}: watching for new comments"
            )));
            self.save()?;
            return Ok(None);
        }
        for comment in self.seen.unhandled(repo, found) {
            // Saved before anything is done, so a restart never does it twice.
            self.seen.record(repo, &comment);
            self.save()?;
            let pause = self.handle(repo, bot, &comment, report)?;
            // The comments after this one are listed again at the next look.
            if pause.is_some() {
                return Ok(pause);
            }
        }
        Ok(None)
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
        report: &mut dyn FnMut(Report),
    ) -> Result<Option<Pause>, String> {
        let maintainer = &self.watching.maintainer;
        if comment.on_pull_request || !comment.author.eq_ignore_ascii_case(maintainer) {
            return Ok(None);
        }
        let reading = read_comment(&comment.body, bot);
        let issue = format!("{}/{}#{}", repo.owner, repo.name, comment.issue);
        if !comment.by_person {
            if reading != Reading::NotAddressed {
                report(Report::Progress(&format!(
                    "{issue}: ignored a comment an app wrote in your name"
                )));
            }
            return Ok(None);
        }
        match reading {
            Reading::NotAddressed => Ok(None),
            Reading::Unclear => {
                if self.watching.mode == Mode::DryRun {
                    report(Report::Progress(&format!(
                        "{issue}: would reply with the accepted forms"
                    )));
                    return Ok(None);
                }
                report(Report::Progress(&format!(
                    "{issue}: replying with the accepted forms"
                )));
                self.reply(repo, comment.issue, &accepted_forms(bot), report)
            }
            Reading::Command(command) => {
                if command.task == Task::Implement
                    && let Err(why) = Implementer::try_from(command.harness)
                {
                    return self.refuse(repo, comment.issue, why, report);
                }
                let (verb, doing, harness) = wording(&command);
                if self.watching.mode == Mode::DryRun {
                    report(Report::Progress(&format!(
                        "{issue}: would {verb} with {harness}"
                    )));
                    return Ok(None);
                }
                report(Report::Progress(&format!(
                    "{issue}: {doing} with {harness}"
                )));
                let reacted = self.inbox.react(repo, comment.id);
                let pause = check(reacted, &issue, report)?.pause();
                let request = SessionRequest {
                    repo,
                    issue: comment.issue,
                    comment: comment.id,
                    command: &command,
                };
                let answer = match self.sessions.start(&request) {
                    Ok(waits) => {
                        if let Some(why) = &waits {
                            report(Report::Progress(&format!("{issue}: {why}")));
                        }
                        started(&command, waits.is_some())
                    }
                    Err(StartError::Busy(why)) => {
                        report(Report::Progress(&format!("{issue}: {why}")));
                        BUSY.to_owned()
                    }
                    Err(StartError::Failed(why)) => {
                        report(Report::Problem(&format!("{issue}: cannot start: {why}")));
                        NOT_STARTED.to_owned()
                    }
                };
                let replied = self.reply(repo, comment.issue, &answer, report)?;
                Ok(replied.or(pause))
            }
        }
    }

    /// Says on the issue why a command that was understood starts nothing.
    fn refuse(
        &mut self,
        repo: &Repo,
        issue: u64,
        why: &str,
        report: &mut dyn FnMut(Report),
    ) -> Result<Option<Pause>, String> {
        let name = format!("{}/{}#{issue}", repo.owner, repo.name);
        if self.watching.mode == Mode::DryRun {
            report(Report::Progress(&format!("{name}: would refuse: {why}")));
            return Ok(None);
        }
        report(Report::Progress(&format!("{name}: refused: {why}")));
        self.reply(repo, issue, &format!("I started nothing: {why}."), report)
    }

    fn reply(
        &mut self,
        repo: &Repo,
        issue: u64,
        text: &str,
        report: &mut dyn FnMut(Report),
    ) -> Result<Option<Pause>, String> {
        let replied = self.inbox.reply(repo, issue, text);
        let context = format!("{}/{}#{issue}: cannot reply", repo.owner, repo.name);
        Ok(check(replied, &context, report)?.pause())
    }
}

/// What came of asking GitHub, once a failure has been reported.
enum Answer<T> {
    Value(T),
    Failed,
    Limited(Pause),
}

impl<T> Answer<T> {
    fn pause(&self) -> Option<Pause> {
        match self {
            Self::Limited(pause) => Some(*pause),
            Self::Value(_) | Self::Failed => None,
        }
    }
}

/// Reports a failure. Refused credentials end the watch.
fn check<T>(
    result: Result<T, Failure>,
    context: &str,
    report: &mut dyn FnMut(Report),
) -> Result<Answer<T>, String> {
    match result {
        Ok(value) => Ok(Answer::Value(value)),
        Err(Failure::Unauthorized(why)) => Err(format!(
            "GitHub refuses the implementer app's credentials: {why}"
        )),
        Err(Failure::Limited(wait)) => {
            report(Report::Problem(&format!(
                "{context}: GitHub asks for a pause"
            )));
            Ok(Answer::Limited(Pause(wait)))
        }
        Err(Failure::Other(why)) => {
            report(Report::Problem(&format!("{context}: {why}")));
            Ok(Answer::Failed)
        }
    }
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
        Harness::Agy => "Antigravity",
    };
    (verb, doing, harness)
}

/// The reply once a session has started or been queued: what was understood, without the
/// notes' text or any local reason for a wait.
fn started(command: &CommentCommand, waits: bool) -> String {
    let (_, doing, harness) = wording(command);
    let said = match command.harness {
        // The sidecar creates the conversation, so all that has happened is the queuing.
        Harness::Agy if waits => "Queued a plan for Antigravity. It starts once the rolane \
                                  sidecar is set up and running; the terminal or the log of \
                                  `rolane watch` says what it waits for."
            .to_owned(),
        Harness::Agy => "Queued a plan for Antigravity.".to_owned(),
        Harness::Claude | Harness::Codex => format!("{doing} with {harness}."),
    };
    match command.notes {
        Some(_) => format!("{said} Your notes go with the request."),
        None => said,
    }
}

/// The reply to a comment that addresses the bot but is not one command. The mention is
/// in a code block, so it notifies no one.
fn accepted_forms(bot: &str) -> String {
    format!(
        "I started nothing. A comment holds one command, at its start:\n\n\
         ```\n@{bot} <plan|implement|fix> [it] with <claude|codex|agy> [notes]\n```\n\n\
         `rolane` works in place of `@{bot}`. `agy` only plans."
    )
}
