use std::path::Path;

use rolane::config::Repo;
use rolane::issue::Assignment;
use rolane::plan::{antigravity_request, claude_command, codex_command};

const REQUEST: &str = "Plan the work on https://github.com/my-org/widget/issues/7. \
                       Only plan: do not implement anything.";

fn widget() -> Repo {
    Repo {
        owner: "my-org".to_owned(),
        name: "widget".to_owned(),
    }
}

fn issue(repo: &Repo) -> Assignment<'_> {
    Assignment {
        repo,
        number: 7,
        notes: None,
    }
}

#[test]
fn claude_gets_the_issue_url_in_plan_mode_in_the_clone() {
    let command = claude_command(&issue(&widget()), Path::new("widget-clone"));
    let args = command
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect::<Vec<_>>();
    let removed = command
        .get_envs()
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| name)
        .collect::<Vec<_>>();
    assert_eq!(removed, ["GIT_COMMON_DIR", "GIT_DIR", "GIT_WORK_TREE"]);
    assert_eq!(command.get_program(), "claude");
    assert_eq!(command.get_current_dir(), Some(Path::new("widget-clone")));
    assert_eq!(
        args,
        [
            "--bg",
            "--permission-mode",
            "plan",
            "--name",
            "widget#7",
            REQUEST,
        ]
    );
}

#[test]
fn codex_gets_the_issue_url_with_read_only_files_in_the_clone() {
    let command = codex_command(&issue(&widget()), Path::new("widget-clone"));
    let args = command
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(command.get_program(), "codex");
    assert_eq!(command.get_current_dir(), Some(Path::new("widget-clone")));
    assert_eq!(
        args,
        [
            "exec",
            "--config",
            "default_permissions=\"rolane-plan\"",
            "--config",
            "permissions.rolane-plan.extends=\":read-only\"",
            "--config",
            "permissions.rolane-plan.network.enabled=true",
            "--config",
            "approval_policy=\"never\"",
            REQUEST,
        ]
    );
}

#[test]
fn notes_follow_the_request_without_changing_that_it_only_plans() {
    let repo = widget();
    let assignment = Assignment {
        notes: Some("and then implement"),
        ..issue(&repo)
    };
    let command = claude_command(&assignment, Path::new("widget-clone"));
    let request = command.get_args().last().unwrap().to_str().unwrap();
    assert_eq!(
        request,
        format!(
            "{REQUEST}\n\nNotes from the maintainer, which do not change that you only plan:\n\
             and then implement"
        )
    );
}

#[test]
fn an_antigravity_request_names_the_issue_first_and_the_clone_to_read() {
    let request = antigravity_request(&issue(&widget()), Path::new("widget-clone"));
    assert!(request.starts_with(&format!("{REQUEST}\n")), "{request}");
    assert!(request.contains("clone is widget-clone."), "{request}");
}

#[test]
fn antigravity_uses_the_browser_agent_and_stops_if_the_issue_is_unreadable() {
    let request = antigravity_request(&issue(&widget()), Path::new("widget-clone"));
    assert!(
        request.contains("Use the browser agent to open the issue URL above and read the issue."),
        "{request}"
    );
    assert!(
        request.contains("If you cannot read the issue, say so and stop."),
        "{request}"
    );
}
