use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::support::temp_dir::TempDir;
use rolane::config::Repo;
use rolane::session_log::{claim, log_path};

#[test]
fn issues_have_a_log_each_whatever_the_case_of_the_repository() {
    let repo = Repo {
        owner: "My-Org".to_owned(),
        name: "Widget".to_owned(),
    };
    let expected = Path::new("home/.local/state/rolane/implement/my-org/widget/7.log");
    assert_eq!(log_path(Path::new("home"), &repo, 7), expected);
}

#[test]
fn a_log_has_one_holder_at_a_time() {
    let folder = TempDir::new();
    let path = folder.0.join("new/7.log");
    let held = claim(&path).expect("opens the log");
    assert!(held.is_some());
    assert!(claim(&path).expect("checks the log").is_none());
    drop(held);
    assert!(claim(&path).expect("reopens the log").is_some());
}

#[test]
fn a_new_session_keeps_the_earlier_output() {
    let folder = TempDir::new();
    let path = folder.0.join("7.log");
    for line in ["first\n", "second\n"] {
        let mut log = claim(&path).expect("opens the log").expect("is free");
        log.write_all(line.as_bytes()).expect("writes the log");
    }
    let text = std::fs::read_to_string(&path).expect("reads the log");
    assert_eq!(text, "first\nsecond\n");
}

#[test]
fn a_process_holds_the_log_it_writes_to_until_it_exits() {
    let folder = TempDir::new();
    let path = folder.0.join("7.log");
    let log = claim(&path).expect("opens the log").expect("is free");
    // It runs until its input ends.
    let mut command = Command::new("git");
    command
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(log);
    let mut session = command.spawn().expect("runs git");
    drop(command);
    let while_running = claim(&path);
    drop(session.stdin.take());
    session.wait().expect("waits for git");
    assert!(while_running.expect("checks the log").is_none());
    assert!(claim(&path).expect("reopens the log").is_some());
    let text = std::fs::read_to_string(&path).expect("reads the log");
    assert!(!text.is_empty());
}
