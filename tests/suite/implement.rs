use std::path::Path;
use std::process::Command;

use crate::support::temp_dir::TempDir;
use rolane::cli::Harness;
use rolane::config::Repo;
use rolane::implement::{
    Implementer, Refusal, claim_issue, claude_command, codex_command, unfinished_claude_session,
};
use rolane::issue::Assignment;
use rolane::session_log::claim;

const REQUEST: &str = "Implement https://github.com/my-org/widget/issues/7. Work in this \
                       worktree, on the issue's own branch from the latest default branch, and \
                       finish with an open pull request. Do not merge it. If something blocks \
                       you, stop and say what you need.";

fn widget() -> Repo {
    Repo {
        owner: "my-org".to_owned(),
        name: "widget".to_owned(),
    }
}

fn args(command: &Command) -> Vec<&str> {
    let args = command.get_args();
    args.map(|arg| arg.to_str().unwrap()).collect()
}

fn issue(repo: &Repo) -> Assignment<'_> {
    Assignment {
        repo,
        number: 7,
        notes: None,
    }
}

#[test]
fn notes_follow_the_request() {
    let repo = widget();
    let assignment = Assignment {
        notes: Some("keep it small"),
        ..issue(&repo)
    };
    let command = claude_command(&assignment, Path::new("widget-clone"));
    let request = command.get_args().last().unwrap().to_str().unwrap();
    assert_eq!(
        request,
        format!("{REQUEST}\n\nNotes from the maintainer:\nkeep it small")
    );
}

#[test]
fn claude_works_in_its_own_worktree_with_automatic_approval() {
    let command = claude_command(&issue(&widget()), Path::new("widget-clone"));
    assert_eq!(command.get_program(), "claude");
    assert_eq!(command.get_current_dir(), Some(Path::new("widget-clone")));
    assert_eq!(
        args(&command),
        [
            "--bg",
            "--worktree",
            "rolane-issue-7",
            "--permission-mode",
            "auto",
            "--name",
            "implement my-org/widget#7",
            REQUEST,
        ]
    );
}

#[test]
fn codex_works_in_its_own_worktree_with_automatic_approval() {
    let folder = TempDir::new();
    let log = claim(&folder.0.join("7.log")).unwrap().unwrap();
    let command = codex_command(&issue(&widget()), Path::new("widget-clone"), log).unwrap();
    assert_eq!(command.get_program(), "codex");
    assert_eq!(command.get_current_dir(), Some(Path::new("widget-clone")));
    assert_eq!(
        args(&command),
        ["exec", "--worktree", "--approve-for-me", REQUEST]
    );
}

/// One entry of `claude agents --json`.
fn agent(name: &str, state: &str) -> String {
    format!(r#"[{{"id": "0a1b2c3d", "name": "{name}", "kind": "background", "state": "{state}"}}]"#)
}

#[test]
fn a_claude_session_that_works_or_waits_is_unfinished() {
    for state in ["working", "blocked"] {
        let agents = agent("implement my-org/widget#7", state);
        let found = unfinished_claude_session(&agents, &widget(), 7);
        assert_eq!(found, Ok(Some("0a1b2c3d".to_owned())), "{state}");
    }
}

#[test]
fn a_claude_session_is_recognised_whatever_the_case_of_the_repository() {
    let agents = agent("implement My-Org/Widget#7", "working");
    let found = unfinished_claude_session(&agents, &widget(), 7);
    assert_eq!(found, Ok(Some("0a1b2c3d".to_owned())));
}

#[test]
fn a_terminal_session_does_not_hide_the_background_session_of_the_same_name() {
    let agents = r#"[
        {"name": "implement my-org/widget#7", "kind": "interactive", "status": "idle"},
        {"id": "0a1b2c3d", "name": "implement my-org/widget#7", "state": "working"}
    ]"#;
    let found = unfinished_claude_session(agents, &widget(), 7);
    assert_eq!(found, Ok(Some("0a1b2c3d".to_owned())));
}

#[test]
fn a_finished_claude_session_does_not_count() {
    let agents = agent("implement my-org/widget#7", "done");
    assert_eq!(unfinished_claude_session(&agents, &widget(), 7), Ok(None));
}

#[test]
fn claude_sessions_for_anything_else_do_not_count() {
    let other_issue = agent("implement my-org/widget#70", "working");
    let plan = agent("widget#7", "blocked");
    let interactive = r#"[{"pid": 1, "kind": "interactive", "status": "busy"}]"#;
    for agents in [other_issue.as_str(), &plan, interactive, "[]"] {
        let found = unfinished_claude_session(agents, &widget(), 7);
        assert_eq!(found, Ok(None), "{agents}");
    }
}

#[test]
fn an_unreadable_claude_session_list_is_an_error() {
    let error = unfinished_claude_session("no sessions", &widget(), 7).unwrap_err();
    assert!(error.contains("claude agents --json"), "{error}");
}

#[test]
fn an_issue_is_claimed_for_one_implementing_session() {
    let home = TempDir::new();
    let none = || Ok(None);
    let held = claim_issue(&home.0, &widget(), 7, none).unwrap();
    let second = claim_issue(&home.0, &widget(), 7, none).unwrap_err();
    assert!(
        matches!(&second, Refusal::Busy(why) if why.contains("7.log")),
        "{second:?}"
    );
    drop(held);
    assert!(claim_issue(&home.0, &widget(), 7, none).is_ok());
}

#[test]
fn an_unfinished_claude_session_keeps_the_issue() {
    let home = TempDir::new();
    let agents = || Ok(Some(agent("implement my-org/widget#7", "blocked")));
    let refusal = claim_issue(&home.0, &widget(), 7, agents).unwrap_err();
    assert!(
        matches!(&refusal, Refusal::Busy(why) if why.contains("claude attach 0a1b2c3d")),
        "{refusal:?}"
    );
}

#[test]
fn a_session_list_that_cannot_be_read_claims_nothing() {
    let home = TempDir::new();
    let broken = || Err("cannot start `claude`".to_owned());
    let refusal = claim_issue(&home.0, &widget(), 7, broken).unwrap_err();
    assert!(matches!(refusal, Refusal::Failed(_)), "{refusal:?}");
}

#[test]
fn antigravity_cannot_implement() {
    let refused = Implementer::try_from(Harness::Agy).unwrap_err();
    assert!(refused.contains("does not work with agy"), "{refused}");
    assert_eq!(
        Implementer::try_from(Harness::Codex),
        Ok(Implementer::Codex)
    );
}
