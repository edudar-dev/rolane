//! Starting the sessions that comments ask for, on this computer.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use super::command::Task;
use super::watcher::{SessionRequest, Sessions, StartError};
use crate::antigravity::handover;
use crate::cli::Harness;
use crate::config::{Repo, origin_of, start_error};
use crate::implement::Implementer;
use crate::issue::Assignment;
use crate::{clones, implement, plan, session_log};

/// The programs the watcher starts: the edge behind which processes run.
pub trait Programs {
    /// Runs a program that hands the session over and returns.
    fn run(&mut self, command: Command) -> Result<(), String>;
    /// Starts a program that goes on by itself.
    fn spawn(&mut self, command: Command) -> Result<(), String>;
    /// What `claude agents --json` prints, or `None` without Claude Code.
    fn claude_agents(&mut self) -> Result<Option<String>, String>;
    /// Checks that Claude Code is logged in before starting a session.
    fn check_claude_login(&mut self) -> Result<(), String>;
}

pub struct LocalSessions<P> {
    home: PathBuf,
    /// The folders that hold the clones.
    roots: Vec<PathBuf>,
    programs: P,
}

impl<P: Programs> LocalSessions<P> {
    pub fn new(home: PathBuf, roots: Vec<PathBuf>, programs: P) -> Self {
        Self {
            home,
            roots,
            programs,
        }
    }
}

impl<P: Programs> LocalSessions<P> {
    /// A Codex plan writes to a log of its own, so that several never share one.
    fn codex_plan(&self, request: &SessionRequest, folder: &Path) -> Result<Command, StartError> {
        let Repo { owner, name } = request.repo;
        let path = self
            .home
            .join(".local/state/rolane/plan")
            .join(owner.to_ascii_lowercase())
            .join(name.to_ascii_lowercase())
            .join(format!("{}-{}.log", request.issue, request.comment));
        let log = session_log::claim(&path)
            .map_err(StartError::Failed)?
            .ok_or_else(|| StartError::Busy(format!("already writing to {}", path.display())))?;
        let mut command = plan::codex_command(&assignment(request), folder);
        session_log::write_into(&mut command, log).map_err(StartError::Failed)?;
        Ok(command)
    }

    fn spawn(&mut self, command: Command) -> Result<(), StartError> {
        self.programs.spawn(command).map_err(StartError::Failed)
    }

    fn run(&mut self, command: Command) -> Result<(), StartError> {
        self.programs.run(command).map_err(StartError::Failed)
    }
}

fn assignment<'a>(request: &SessionRequest<'a>) -> Assignment<'a> {
    Assignment {
        repo: request.repo,
        number: request.issue,
        notes: request.command.notes.as_deref(),
    }
}

impl<P: Programs> Sessions for LocalSessions<P> {
    fn start(&mut self, request: &SessionRequest) -> Result<Option<String>, StartError> {
        let folder =
            clones::find_clone(request.repo, &self.roots, origin_of).map_err(StartError::Failed)?;
        let issue = assignment(request);
        match (request.command.task, request.command.harness) {
            (Task::Plan, Harness::Claude) => {
                self.programs
                    .check_claude_login()
                    .map_err(StartError::Failed)?;
                self.run(plan::claude_command(&issue, &folder))
            }
            (Task::Plan, Harness::Codex) => {
                let command = self.codex_plan(request, &folder)?;
                self.spawn(command)
            }
            // Queued for the sidecar, so no program starts here.
            (Task::Plan, Harness::Agy) => {
                return handover::queue_plan(&self.home, &issue, &folder)
                    .map_err(StartError::Failed);
            }
            (Task::Implement, harness) => {
                let implementer = Implementer::try_from(harness)
                    .map_err(|why| StartError::Failed(why.to_owned()))?;
                if matches!(implementer, Implementer::Claude) {
                    self.programs
                        .check_claude_login()
                        .map_err(StartError::Failed)?;
                }
                let programs = &mut self.programs;
                // Held until the session is started.
                let log = implement::claim_issue(&self.home, request.repo, request.issue, || {
                    programs.claude_agents()
                })?;
                match implementer {
                    Implementer::Claude => self.run(implement::claude_command(&issue, &folder)),
                    Implementer::Codex => {
                        let command = implement::codex_command(&issue, &folder, log)
                            .map_err(StartError::Failed)?;
                        self.spawn(command)
                    }
                }
            }
        }
        .map(|()| None)
    }
}

impl From<implement::Refusal> for StartError {
    fn from(refusal: implement::Refusal) -> Self {
        match refusal {
            implement::Refusal::Busy(why) => Self::Busy(why),
            implement::Refusal::Failed(why) => Self::Failed(why),
        }
    }
}

/// The real programs.
#[derive(Default)]
pub struct SystemPrograms {
    /// Kept so that the ended ones can be collected.
    children: Vec<Child>,
    output: Option<ProgramOutput>,
}

/// A file for what programs print where no terminal shows it.
pub struct ProgramOutput {
    pub file: File,
    /// Named when a program fails.
    pub path: PathBuf,
}

impl SystemPrograms {
    /// Programs that would print to the terminal print to `output` instead.
    pub fn writing_to(output: ProgramOutput) -> Self {
        Self {
            children: Vec::new(),
            output: Some(output),
        }
    }
}

impl Programs for SystemPrograms {
    fn run(&mut self, mut command: Command) -> Result<(), String> {
        if let Some(output) = &self.output {
            let shared =
                || Ok::<_, std::io::Error>((output.file.try_clone()?, output.file.try_clone()?));
            let (printed, errors) =
                shared().map_err(|error| format!("cannot share the watcher's log: {error}"))?;
            command.stdout(printed).stderr(errors);
        }
        // The program must not read what is typed at the watcher's terminal.
        let status = command
            .stdin(Stdio::null())
            .status()
            .map_err(|error| start_error(&command, &error))?;
        if status.success() {
            Ok(())
        } else {
            let program = command.get_program().display();
            let said = self.output.as_ref().map_or(String::new(), |output| {
                format!("; {} says why", output.path.display())
            });
            Err(format!("`{program}` failed: {status}{said}"))
        }
    }

    fn spawn(&mut self, mut command: Command) -> Result<(), String> {
        self.children
            .retain_mut(|child| matches!(child.try_wait(), Ok(None)));
        let child = command
            .spawn()
            .map_err(|error| start_error(&command, &error))?;
        self.children.push(child);
        Ok(())
    }

    fn claude_agents(&mut self) -> Result<Option<String>, String> {
        implement::claude_agents()
    }

    fn check_claude_login(&mut self) -> Result<(), String> {
        crate::claude::check_login()
    }
}
