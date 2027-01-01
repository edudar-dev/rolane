use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use crate::support::antigravity::{PROJECT, turned_on, write};
use crate::support::temp_dir::TempDir;
use rolane::antigravity::queue::{Job, JobCommand, Queue};
use rolane::antigravity::setup::{DENY_RULES, read_grant};
use rolane::antigravity::sidecar::{Conversations, Sidecar};
use rolane::config::DetectedRepo;
use rolane::config::origin::resolve_repo;

/// The titles and prompts asked for, and what the next calls fail with.
#[derive(Clone, Default)]
struct FakeApp {
    asked: Rc<RefCell<Vec<(String, String)>>>,
    failures: Rc<RefCell<Vec<String>>>,
}

impl Conversations for FakeApp {
    fn create(&mut self, title: &str, prompt: &str) -> Result<String, String> {
        self.asked.borrow_mut().push((title.into(), prompt.into()));
        match self.failures.borrow_mut().pop() {
            Some(why) => Err(why),
            None => Ok(format!("conversation-{}", self.asked.borrow().len())),
        }
    }
}

fn widget_origin(_: &Path) -> Result<DetectedRepo, String> {
    resolve_repo(None, || Ok("https://github.com/my-org/widget".into()))
}

struct Fixture {
    home: TempDir,
    clone: PathBuf,
    app: FakeApp,
    said: Vec<String>,
}

/// A home with one clone, which the sidecar may read, and every deny rule.
fn fixture() -> Fixture {
    let home = TempDir::new();
    let clone = home.0.join("code").join("widget");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::create_dir_all(home.0.join(".config/rolane")).unwrap();
    let config = home.0.join(".config/rolane/config.toml");
    std::fs::write(config, "code_roots = [\"~/code\"]\n").unwrap();
    let fixture = Fixture {
        home,
        clone,
        app: FakeApp::default(),
        said: Vec::new(),
    };
    fixture.rules(&DENY_RULES);
    fixture
}

impl Fixture {
    fn rules(&self, deny: &[&str]) {
        let grant = read_grant(&self.clone).unwrap();
        turned_on(&self.home.0, &[&grant], deny);
    }

    fn queue(&self) -> Queue {
        Queue::new(&self.home.0)
    }

    fn job(&self, issue: u64) -> Job {
        Job {
            command: JobCommand::Plan,
            repo: "my-org/widget".into(),
            issue,
            folder: self.clone.clone(),
            notes: None,
        }
    }

    fn add(&self, job: &Job) {
        self.queue().add(job, SystemTime::now()).unwrap();
    }

    /// One look by a sidecar that has just started.
    fn look(&mut self) -> Result<(), String> {
        let mut sidecar = Sidecar::new(self.home.0.clone(), widget_origin, self.app.clone());
        let mut report = |line: &str| self.said.push(line.to_owned());
        sidecar.recover(&mut report)?;
        sidecar.look(&mut report)
    }

    fn titles(&self) -> Vec<String> {
        let asked = self.app.asked.borrow();
        asked.iter().map(|(title, _)| title.clone()).collect()
    }

    /// The reasons of the jobs set aside.
    fn set_aside(&self) -> String {
        let Ok(folder) = self.queue().folder().join("failed").read_dir() else {
            return String::new();
        };
        folder
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "error"))
            .map(|path| std::fs::read_to_string(path).unwrap())
            .collect()
    }
}

#[test]
fn two_jobs_give_two_conversations_and_none_is_done_twice() {
    let mut fixture = fixture();
    fixture.add(&fixture.job(7));
    let notes = Some("keep it small".into());
    fixture.add(&Job {
        notes,
        ..fixture.job(8)
    });
    fixture.look().unwrap();
    fixture.look().unwrap();
    let titles = ["Plan my-org/widget#7", "Plan my-org/widget#8"];
    assert_eq!(fixture.titles(), titles);
    let prompt = fixture.app.asked.borrow()[1].1.clone();
    assert!(prompt.contains("/my-org/widget/issues/8"), "{prompt}");
    let clone = fixture.clone.display().to_string();
    assert!(prompt.contains(&clone), "{prompt}");
    assert!(prompt.ends_with("keep it small"), "{prompt}");
    assert!(fixture.queue().taken().unwrap().is_empty());
    assert!(fixture.said.join("\n").contains("conversation-2"));
}

#[test]
fn jobs_wait_while_the_rules_are_missing_or_cannot_be_read() {
    let mut fixture = fixture();
    fixture.add(&fixture.job(7));
    let off = format!(r#"{{"sidecars": {{"rolane-plan": {{"projectId": "{PROJECT}"}}}}}}"#);
    for config in ["{}", "not JSON", &off] {
        write(&fixture.home.0, "config.json", config);
        assert!(fixture.look().is_err(), "{config}");
    }
    fixture.rules(&["command(*)", "mcp(*)"]);
    let held = fixture.look().unwrap_err();
    assert!(held.contains("write_file(*)"), "{held}");
    assert!(fixture.titles().is_empty());
    assert_eq!(fixture.queue().waiting().unwrap().len(), 1);
    fixture.rules(&DENY_RULES);
    fixture.look().unwrap();
    assert_eq!(fixture.titles().len(), 1);
}

#[test]
fn a_job_that_does_not_check_out_is_set_aside_and_blocks_no_other() {
    let mut fixture = fixture();
    let elsewhere = fixture.home.0.join("elsewhere");
    let folder = elsewhere.clone();
    let [no_clone, no_repo] = ["my-org/gadget", "not a repository"].map(str::to_owned);
    for job in [
        Job {
            folder,
            ..fixture.job(1)
        },
        Job {
            repo: no_clone,
            ..fixture.job(2)
        },
        Job {
            repo: no_repo,
            ..fixture.job(3)
        },
        fixture.job(0),
        fixture.job(7),
    ] {
        fixture.add(&job);
    }
    fixture.look().unwrap();
    assert_eq!(fixture.titles(), ["Plan my-org/widget#7"]);
    let why = fixture.set_aside();
    assert_eq!(why.lines().count(), 4, "{why}");
    assert!(why.contains(&elsewhere.display().to_string()), "{why}");
}

#[test]
fn a_clone_without_a_read_grant_says_how_to_get_one() {
    let mut fixture = fixture();
    turned_on(&fixture.home.0, &[], &DENY_RULES);
    fixture.add(&fixture.job(7));
    fixture.look().unwrap();
    assert!(fixture.titles().is_empty());
    let why = fixture.set_aside();
    assert!(why.contains("rolane sidecar install"), "{why}");
}

#[test]
fn a_conversation_that_cannot_be_created_is_not_tried_again() {
    let mut fixture = fixture();
    fixture.app.failures.borrow_mut().push("no server".into());
    fixture.add(&fixture.job(7));
    fixture.look().unwrap();
    fixture.look().unwrap();
    assert_eq!(fixture.titles().len(), 1);
    assert_eq!(fixture.set_aside(), "no server\n");
    assert!(fixture.said.join("\n").contains("no server"));
}

#[test]
fn a_job_taken_by_a_run_that_stopped_is_not_done_again() {
    let mut fixture = fixture();
    fixture.add(&fixture.job(7));
    let queue = fixture.queue();
    queue.take(&queue.waiting().unwrap()[0]).unwrap();
    fixture.look().unwrap();
    assert!(fixture.titles().is_empty());
    let why = fixture.set_aside();
    assert!(why.contains("may already exist"), "{why}");
    assert!(queue.taken().unwrap().is_empty());
}
