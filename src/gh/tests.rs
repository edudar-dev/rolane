use std::ffi::{OsStr, OsString};
use std::process::Command;

use super::gh::{check_against_repo, check_args, command, refuse_foreign_urls, refuse_repo_flag};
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

#[test]
fn only_the_pinned_repository_may_be_named_by_url() {
    for allowed in [
        "https://github.com/my-org/widget",
        "https://github.com/my-org/widget/",
        "https://github.com/my-org/widget/pull/5",
        "https://github.com/My-Org/WIDGET/issues/1",
    ] {
        let given = args(&["pr", "view", allowed]);
        assert_eq!(refuse_foreign_urls(&widget(), &given), Ok(()), "{allowed}");
    }
    for refused in [
        "https://github.com/my-org/upstream/pull/5",
        "https://github.com/other/widget/pull/5",
        "https://github.com/my-org",
        "https://github.com/my-org/widget-two",
        "https://github.com/my-org/widget/../../x/y/pull/1",
        "http://github.com/my-org/widget/pull/5",
        "http://github.localhost/my-org/widget/pull/1",
        "https://github.com@evil.test/my-org/widget/pull/1",
        "https://github.com:8443/my-org/widget/pull/1",
        "https://github.com.evil.test/my-org/widget/pull/1",
        "https://evil.test/my-org/widget/pull/1",
        "HTTPS://github.com/my-org/widget/pull/1",
        "ssh://git@github.com/my-org/widget",
    ] {
        for given in [
            args(&["pr", "view", refused]),
            args(&["pr", "create", "--", refused]),
        ] {
            assert!(refuse_foreign_urls(&widget(), &given).is_err(), "{refused}");
        }
    }
    let text = args(&[
        "pr",
        "comment",
        "--body",
        "see: https://example.test",
        "-f",
        "x=http://y",
    ]);
    assert_eq!(refuse_foreign_urls(&widget(), &text), Ok(()));
}

#[test]
fn header_names_are_found_in_every_form() {
    for header in [
        &["-H=Authorization: x"][..],
        &["-H=host: x"],
        &["-H", "=Authorization: x"],
        &["-H=  AUTHORIZATION: x"],
        &["--header=Authorization: x"],
        &["--header==Host: x"],
        &["--header", " authorization : x"],
        &["-H", "Authorization: x"],
        &["-HAuthorization: x"],
    ] {
        let mut given = vec!["api", "x"];
        given.extend(header);
        assert!(check_args(&args(&given)).is_err(), "{header:?}");
    }
    let fine = args(&["api", "x", "-H=Accept: y", "--header=X-Authorization-Id: z"]);
    assert_eq!(check_args(&fine), Ok(()));
}

#[test]
fn repo_view_names_no_repository_or_only_the_pinned_one() {
    for allowed in [
        &["repo", "view"][..],
        &["repo", "view", "my-org/widget"],
        &["repo", "view", "My-Org/Widget", "--json", "name,url"],
        &[
            "repo", "view", "--json", "name", "-q", ".name", "-b", "main", "--web",
        ],
        &["repo", "view", "https://github.com/my-org/widget"],
    ] {
        assert_eq!(
            check_against_repo(&widget(), &args(allowed)),
            Ok(()),
            "{allowed:?}"
        );
    }
    for refused in [
        &["repo", "view", "github.localhost/my-org/widget"][..],
        &["repo", "view", "other/widget"],
        &["repo", "view", "widget"],
        &["repo", "view", "--json", "name", "other/repo"],
        &["repo", "view", "--", "other/repo"],
        &["repo", "view", "my-org/widget", "other/repo"],
    ] {
        assert!(
            check_against_repo(&widget(), &args(refused)).is_err(),
            "{refused:?}"
        );
    }
}
