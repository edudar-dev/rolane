use std::path::Path;

use crate::support::antigravity::{turned_on, write};
use crate::support::temp_dir::TempDir;
use rolane::antigravity::handover::queue_plan;
use rolane::antigravity::install::{Launch, install};
use rolane::antigravity::queue::Queue;
use rolane::antigravity::setup::DENY_RULES;
use rolane::config::Repo;
use rolane::issue::Assignment;
use rolane::session_log;

const CLONE: &str = "/code/widget";
const GRANT: &str = "read_file(/code/widget)";
const LAUNCH: Launch = Launch {
    program: "/opt/rolane",
    search_path: "/usr/bin",
};

fn queue(home: &TempDir) -> Result<Option<String>, String> {
    let repo = Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    };
    let issue = Assignment {
        repo: &repo,
        number: 7,
        notes: Some("keep it small"),
    };
    queue_plan(&home.0, &issue, Path::new(CLONE))
}

fn waiting(home: &TempDir) -> usize {
    Queue::new(&home.0).waiting().unwrap().len()
}

#[test]
fn a_job_says_what_it_waits_for_until_the_sidecar_runs() {
    let home = TempDir::new();
    let waits = || queue(&home).unwrap().unwrap();
    let missing = waits();
    assert!(missing.contains("rolane sidecar install"), "{missing}");
    assert!(missing.contains("command(*)"), "{missing}");
    install(&home.0, LAUNCH, &[]).unwrap();
    let never_on = waits();
    assert!(never_on.contains("turn on"), "{never_on}");
    assert!(never_on.contains("command(*)"), "{never_on}");
    turned_on(&home.0, &[GRANT], &DENY_RULES);
    let closed = waits();
    assert!(closed.contains("app is closed"), "{closed}");
    let lock = session_log::claim(&Queue::new(&home.0).lock_path()).unwrap();
    assert_eq!(queue(&home), Ok(None));
    drop(lock);
    assert_eq!(waiting(&home), 4);
}

#[test]
fn the_queued_job_carries_the_command_the_issue_the_clone_and_the_notes() {
    let home = TempDir::new();
    queue(&home).unwrap();
    let jobs = Queue::new(&home.0);
    let ticket = jobs.waiting().unwrap().remove(0);
    jobs.take(&ticket).unwrap();
    let job = jobs.read(&ticket).unwrap();
    assert_eq!((job.repo.as_str(), job.issue), ("my-org/widget", 7));
    assert_eq!(job.folder, Path::new(CLONE));
    assert_eq!(job.notes.as_deref(), Some("keep it small"));
}

#[test]
fn nothing_is_queued_while_the_project_is_not_as_it_must_be() {
    let home = TempDir::new();
    turned_on(&home.0, &[GRANT], &["command(*)"]);
    let missing = queue(&home).unwrap_err();
    assert!(missing.contains("write_file(*), mcp(*)"), "{missing}");
    turned_on(&home.0, &[], &DENY_RULES);
    let unread = queue(&home).unwrap_err();
    assert!(unread.contains("rolane sidecar install"), "{unread}");
    write(&home.0, "config.json", "not JSON");
    assert!(queue(&home).is_err());
    assert_eq!(waiting(&home), 0);
}

#[test]
fn nothing_is_queued_when_the_sidecars_lock_cannot_be_looked_at() {
    let home = TempDir::new();
    // A folder where the lock is cannot be opened as a file.
    std::fs::create_dir_all(Queue::new(&home.0).lock_path()).unwrap();
    assert!(queue(&home).is_err());
    // A queued job would become a second conversation when asked again.
    assert_eq!(waiting(&home), 0);
}
