use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;

use crate::support::temp_dir::TempDir;
use rolane::antigravity::queue::Queue;
use rolane::cli::Harness;
use rolane::config::{Repo, clone_command};
use rolane::watch::command::{CommentCommand, Task};
use rolane::watch::sessions::{LocalSessions, ProgramOutput, Programs, SystemPrograms};
use rolane::watch::watcher::{SessionRequest, Sessions, StartError};

/// What was started, and what the next programs do. Started commands are kept, so the
/// logs they write to stay held, as by a running program.
#[derive(Default)]
struct Started {
    commands: RefCell<Vec<Command>>,
    agents: RefCell<String>,
    broken: RefCell<bool>,
    login_error: RefCell<Option<String>>,
}

#[derive(Clone, Default)]
struct FakePrograms(Rc<Started>);

impl Programs for FakePrograms {
    fn run(&mut self, command: Command) -> Result<(), String> {
        if *self.0.broken.borrow() {
            return Err("cannot start `claude`".into());
        }
        self.0.commands.borrow_mut().push(command);
        Ok(())
    }

    fn spawn(&mut self, command: Command) -> Result<(), String> {
        self.run(command)
    }

    fn claude_agents(&mut self) -> Result<Option<String>, String> {
        Ok(Some(self.0.agents.borrow().clone()).filter(|list| !list.is_empty()))
    }

    fn check_claude_login(&mut self) -> Result<(), String> {
        match self.0.login_error.borrow().as_ref() {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

/// A home folder with a clone of the repository in `code`.
struct Fixture {
    sessions: LocalSessions<FakePrograms>,
    programs: FakePrograms,
    home: TempDir,
}

fn fixture() -> Fixture {
    let home = TempDir::new();
    let clone = home.0.join("code").join("widget");
    std::fs::create_dir_all(&clone).unwrap();
    let url = "https://github.com/my-org/widget";
    for args in [&["init", "--quiet"][..], &["remote", "add", "origin", url]] {
        let git = clone_command("git", &clone).args(args).status();
        assert!(git.unwrap().success());
    }
    let programs = FakePrograms::default();
    let roots = vec![home.0.join("code")];
    let sessions = LocalSessions::new(home.0.clone(), roots, programs.clone());
    Fixture {
        sessions,
        programs,
        home,
    }
}

impl Fixture {
    fn start(
        &mut self,
        task: Task,
        harness: Harness,
        comment: u64,
    ) -> Result<Option<String>, StartError> {
        let command = CommentCommand {
            task,
            harness,
            notes: Some("keep it small".into()),
        };
        self.sessions.start(&SessionRequest {
            repo: &widget(),
            issue: 7,
            comment,
            command: &command,
        })
    }

    /// The program, its first argument and its request, for each one started.
    fn started(&self) -> Vec<(String, String, String)> {
        let commands = self.programs.0.commands.borrow();
        let text = |arg: Option<&std::ffi::OsStr>| arg.unwrap().to_str().unwrap().to_owned();
        commands
            .iter()
            .map(|command| {
                let program = text(Some(command.get_program()));
                let first = text(command.get_args().next());
                (program, first, text(command.get_args().last()))
            })
            .collect()
    }

    fn log(&self, path: &str) -> PathBuf {
        self.home.0.join(".local/state/rolane").join(path)
    }
}

#[test]
fn claude_plans_in_the_clone_with_the_notes() {
    let mut fixture = fixture();
    fixture.start(Task::Plan, Harness::Claude, 11).unwrap();
    let (program, first, request) = fixture.started().remove(0);
    assert_eq!((program.as_str(), first.as_str()), ("claude", "--bg"));
    assert!(request.starts_with("Plan the work on"), "{request}");
    assert!(request.ends_with("keep it small"), "{request}");
    let clone = fixture.home.0.join("code").join("widget");
    let commands = fixture.programs.0.commands.borrow();
    assert_eq!(commands[0].get_current_dir(), Some(clone.as_path()));
}

#[test]
fn codex_plans_apart_from_the_terminal_with_a_log_for_the_comment() {
    let mut fixture = fixture();
    fixture.start(Task::Plan, Harness::Codex, 11).unwrap();
    let (program, first, request) = fixture.started().remove(0);
    assert_eq!((program.as_str(), first.as_str()), ("codex", "exec"));
    assert!(request.starts_with("Plan the work on"), "{request}");
    assert!(fixture.log("plan/my-org/widget/7-11.log").is_file());
}

#[test]
fn implementing_takes_the_issue_for_one_session() {
    let mut fixture = fixture();
    fixture.start(Task::Implement, Harness::Codex, 11).unwrap();
    let (program, _, request) = fixture.started().remove(0);
    assert_eq!(program, "codex");
    assert!(request.starts_with("Implement "), "{request}");
    let second = fixture.start(Task::Implement, Harness::Claude, 12);
    assert!(matches!(second, Err(StartError::Busy(_))), "{second:?}");
    assert_eq!(fixture.started().len(), 1);
}

#[test]
fn an_unfinished_claude_session_keeps_the_issue() {
    let mut fixture = fixture();
    *fixture.programs.0.agents.borrow_mut() =
        r#"[{"id": "0a1b2c3d", "name": "implement my-org/widget#7", "state": "working"}]"#.into();
    let refused = fixture.start(Task::Implement, Harness::Claude, 11);
    assert!(matches!(refused, Err(StartError::Busy(_))), "{refused:?}");
    assert!(fixture.started().is_empty());
}

#[test]
fn claude_does_not_start_when_not_logged_in() {
    for task in [Task::Plan, Task::Implement] {
        let mut fixture = fixture();
        *fixture.programs.0.login_error.borrow_mut() = Some("not logged in".into());
        let refused = fixture.start(task, Harness::Claude, 11);
        assert!(
            matches!(&refused, Err(StartError::Failed(why)) if why.contains("not logged in")),
            "{task:?}: {refused:?}"
        );
        assert!(fixture.started().is_empty(), "{task:?}");
        assert!(
            !fixture.log("implement/my-org/widget/7.log").exists(),
            "{task:?}"
        );
    }
}

#[test]
fn codex_starts_even_when_claude_is_not_logged_in() {
    for task in [Task::Plan, Task::Implement] {
        let mut fixture = fixture();
        *fixture.programs.0.login_error.borrow_mut() = Some("not logged in".into());
        fixture.start(task, Harness::Codex, 11).unwrap();
        assert_eq!(fixture.started().len(), 1, "{task:?}");
    }
}

#[test]
fn no_clone_or_no_program_is_a_failed_start() {
    let mut fixture = fixture();
    *fixture.programs.0.broken.borrow_mut() = true;
    let missing = fixture.start(Task::Plan, Harness::Claude, 11);
    assert!(matches!(missing, Err(StartError::Failed(_))), "{missing:?}");
    std::fs::remove_dir_all(fixture.home.0.join("code").join("widget")).unwrap();
    let nowhere = fixture.start(Task::Plan, Harness::Codex, 12);
    assert!(
        matches!(&nowhere, Err(StartError::Failed(why)) if why.contains("no clone")),
        "{nowhere:?}"
    );
}

#[test]
fn a_plan_with_agy_is_queued_for_the_sidecar_and_starts_no_program() {
    let mut fixture = fixture();
    let waits = fixture.start(Task::Plan, Harness::Agy, 11).unwrap();
    assert!(waits.is_some_and(|why| why.contains("sidecar")));
    let queued = Queue::new(&fixture.home.0).waiting().unwrap();
    assert_eq!(queued.len(), 1);
    let refused = fixture.start(Task::Implement, Harness::Agy, 12);
    assert!(matches!(refused, Err(StartError::Failed(_))), "{refused:?}");
    assert!(fixture.started().is_empty());
}

/// `git` stands in for a harness: it prints and, asked for nonsense, fails.
#[test]
fn what_programs_print_goes_to_the_given_file() {
    let folder = TempDir::new();
    let path = folder.0.join("out.log");
    let file = std::fs::File::options()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap();
    let mut programs = SystemPrograms::writing_to(ProgramOutput {
        file,
        path: path.clone(),
    });
    let git = |argument: &str| {
        let mut command = Command::new("git");
        command.arg(argument);
        command
    };
    programs.run(git("--version")).unwrap();
    let error = programs.run(git("no-such-command")).unwrap_err();
    assert!(error.contains(&path.display().to_string()), "{error}");
    let printed = std::fs::read_to_string(&path).unwrap();
    assert!(printed.starts_with("git version"), "{printed}");
    assert!(printed.contains("no-such-command"), "{printed}");
}
