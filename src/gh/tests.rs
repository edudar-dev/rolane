use std::ffi::{OsStr, OsString};
use std::process::Command;

use super::gh::command;
use crate::config::Repo;
use crate::forge::{Access, Token};

const FAKE_TOKEN: &str = "not-a-real-token";

fn args(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

fn installed() -> Access {
    Access::Installed(Token::new(FAKE_TOKEN.into()), None)
}

fn envs(command: &Command) -> Vec<(&OsStr, Option<&OsStr>)> {
    command.get_envs().collect()
}

fn env<'a>(command: &'a Command, name: &str) -> Option<Option<&'a OsStr>> {
    command
        .get_envs()
        .find_map(|(key, value)| (key == name).then_some(value))
}

#[test]
fn runs_gh_with_the_arguments_unchanged() {
    let given = args(&["pr", "create", "--title", "-x", "--help"]);
    let command = command(&installed(), &widget(), &given);
    assert_eq!(command.get_program(), "gh");
    assert_eq!(command.get_args().collect::<Vec<_>>(), given);
}

#[test]
fn installed_role_gets_its_token_in_the_child_environment_only() {
    let command = command(&installed(), &widget(), &args(&["pr", "list"]));
    assert_eq!(
        env(&command, "GH_TOKEN"),
        Some(Some(OsStr::new(FAKE_TOKEN)))
    );
    assert_eq!(
        env(&command, "GH_HOST"),
        Some(Some(OsStr::new("github.com")))
    );
    assert!(command.get_args().all(|arg| arg != FAKE_TOKEN));
}

#[test]
fn installed_role_clears_other_credentials_gh_would_use() {
    let command = command(&installed(), &widget(), &[]);
    for variable in [
        "GITHUB_TOKEN",
        "GH_ENTERPRISE_TOKEN",
        "GITHUB_ENTERPRISE_TOKEN",
    ] {
        assert_eq!(env(&command, variable), Some(None), "{variable}");
    }
}

#[test]
fn uninstalled_role_changes_only_the_repository() {
    let command = command(&Access::NotInstalled, &widget(), &args(&["pr", "list"]));
    assert_eq!(
        envs(&command),
        [(OsStr::new("GH_REPO"), Some(OsStr::new("my-org/widget")))]
    );
}

#[test]
fn both_accesses_pin_the_repository_over_an_inherited_one() {
    for access in [installed(), Access::NotInstalled] {
        let command = command(&access, &widget(), &[]);
        let pinned = Some(Some(OsStr::new("my-org/widget")));
        assert_eq!(env(&command, "GH_REPO"), pinned);
    }
}
