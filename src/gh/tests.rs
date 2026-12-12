use std::ffi::{OsStr, OsString};
use std::process::Command;

use super::gh::{check_args, command, refuse_repo_flag};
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

#[test]
fn repository_flags_are_refused_before_a_double_dash() {
    for flags in [
        &["pr", "list", "-R", "a/b"][..],
        &["pr", "list", "--repo", "a/b"],
        &["pr", "list", "--repo=a/b"],
        &["pr", "list", "-Ra/b"],
        &["-R"],
    ] {
        let error = refuse_repo_flag(&args(flags)).unwrap_err();
        assert!(error.contains("origin"), "{flags:?}: {error}");
    }
}

#[test]
fn listed_commands_are_allowed() {
    for allowed in [
        &["pr", "view", "--web"][..],
        &["pr", "create", "--title", "t"],
        &["issue", "list"],
        &[
            "api",
            "repos/{owner}/{repo}/pulls",
            "-f",
            "body=see https://example.test/x",
        ],
        &[
            "api",
            "graphql",
            "-f",
            "query=q",
            "-H",
            "Accept: application/json",
        ],
        &["api", "repos/a/b", "--input", "-"],
        &["run", "list"],
        &["workflow", "run", "ci.yml"],
        &["release", "download"],
        &["repo", "view"],
        &["repo", "view", "--json", "name"],
        &["--help"],
        &["-h"],
        &["--version"],
    ] {
        assert_eq!(check_args(&args(allowed)), Ok(()), "{allowed:?}");
    }
}

#[test]
fn unlisted_commands_are_refused_with_the_allowed_list() {
    for refused in [
        &["auth", "token"][..],
        &["auth", "status", "--show-token"],
        &["alias", "set", "--shell", "x", "y"],
        &["repo", "set-default"],
        &["repo", "clone", "a/b"],
        &["repo"],
        &["extension", "install", "a/b"],
        &["some-extension"],
        &["config", "set"],
        &["help"],
        &["--help", "pr"],
        &["--version", "x"],
        &["--hostname", "x"],
        &[],
    ] {
        let error = check_args(&args(refused)).unwrap_err();
        assert!(error.contains("pr, issue, api"), "{refused:?}: {error}");
    }
}

#[test]
fn api_may_not_leave_github_or_replace_the_authorization() {
    for refused in [
        &["api", "--hostname", "ghe.example", "x"][..],
        &["api", "--hostname=ghe.example", "x"],
        &["api", "https://other.example/x"],
        &["api", "HTTP://other.example/x"],
        &["api", "--", "https://other.example/x"],
        &["api", "x", "-H", "Authorization: token y"],
        &["api", "x", "--header", "authorization: token y"],
        &["api", "x", "--header=Host: other.example"],
        &["api", "x", "-HAuthorization: y"],
    ] {
        assert!(check_args(&args(refused)).is_err(), "{refused:?}");
    }
}

#[test]
fn clustered_short_flags_cannot_hide_the_repository_or_header_flags() {
    for cluster in ["-sR", "-fR", "-vR", "-wRa/b", "-Rx"] {
        let error = refuse_repo_flag(&args(&["pr", "merge", cluster, "a/b"])).unwrap_err();
        assert!(error.contains("origin"), "{cluster}: {error}");
    }
    for cluster in ["-iH", "-fH", "-iHAuthorization: x"] {
        let refused = check_args(&args(&["api", "x", cluster, "y"]));
        assert!(refused.is_err(), "{cluster}");
    }
}

#[test]
fn other_short_flags_and_values_after_a_double_dash_are_allowed() {
    for allowed in [
        &["pr", "list", "-r"][..],
        &["pr", "list", "-f", "x"],
        &["pr", "create", "--", "-R"],
        &["pr", "create", "--title", "plain"],
    ] {
        assert_eq!(refuse_repo_flag(&args(allowed)), Ok(()), "{allowed:?}");
    }
    for allowed in [
        &["api", "x", "-f", "a=b"][..],
        &["api", "x", "-i"],
        &["api", "x", "-H", "Accept: y"],
    ] {
        assert_eq!(check_args(&args(allowed)), Ok(()), "{allowed:?}");
    }
}
