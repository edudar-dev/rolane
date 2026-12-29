use std::path::Path;

use rolane::config::Repo;
use rolane::plan::{claude_command, codex_command};

const REQUEST: &str = "Plan the work on https://github.com/my-org/widget/issues/7. \
                       Only plan: do not implement anything.";

fn widget() -> Repo {
    Repo {
        owner: "my-org".to_owned(),
        name: "widget".to_owned(),
    }
}

#[test]
fn claude_gets_the_issue_url_in_plan_mode_in_the_clone() {
    let command = claude_command(&widget(), 7, Path::new("widget-clone"));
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
    let command = codex_command(&widget(), 7, Path::new("widget-clone"));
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
