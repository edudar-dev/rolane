use std::path::Path;

use rolane::config::Repo;
use rolane::plan::claude_command;

#[test]
fn claude_gets_the_issue_url_in_plan_mode_in_the_clone() {
    let repo = Repo {
        owner: "my-org".to_owned(),
        name: "widget".to_owned(),
    };
    let command = claude_command(&repo, 7, Path::new("widget-clone"));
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
            "Plan the work on https://github.com/my-org/widget/issues/7. \
             Only plan: do not implement anything.",
        ]
    );
}
