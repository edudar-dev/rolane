use std::ffi::{OsStr, OsString};
use std::process::Command;

use rolane::config::Repo;
use rolane::forge::{Access, Token};
use rolane::gh::process::{api_command, exit_status, summary};
use rolane::gh::{
    check_against_repo, check_args, command, fallback_notice, refuse_foreign_urls, refuse_repo_flag,
};

const FAILURE_EXIT_CODE: u8 = 1;
const ERROR_SUMMARY_LIMIT: usize = 300;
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

#[test]
fn urls_inside_flag_values_are_checked() {
    for refused in [
        "--branch-repo=https://evil.test/o/r",
        "--x=http://github.localhost/o/r",
        "-bhttps://evil.test/x",
        "--blocked-by=https://github.com/my-org/widget/issues/1,https://github.com/o/r/issues/2",
        "--blocked-by=1,https://github.com/o/r/issues/2",
        "--blocked-by=Https://github.com/my-org/widget/issues/1,o/r#2",
        "--parent=HTTPS:/o/r/issues/1",
    ] {
        let given = args(&["issue", "develop", "1", refused]);
        assert!(check_against_repo(&widget(), &given).is_err(), "{refused}");
    }
    let pinned = args(&[
        "issue",
        "edit",
        "--parent=https://github.com/my-org/widget/issues/1",
    ]);
    assert_eq!(check_against_repo(&widget(), &pinned), Ok(()));
}

#[test]
fn flags_that_name_a_repository_are_refused_in_every_form() {
    for flag in ["--branch-repo"] {
        for given in [
            args(&["issue", "develop", "1", flag, "other/repo"]),
            args(&["issue", "develop", "1", &format!("{flag}=other/repo")]),
        ] {
            assert!(check_against_repo(&widget(), &given).is_err(), "{given:?}");
        }
    }
}

#[test]
fn urls_without_slashes_and_comma_lists_are_checked_in_every_position() {
    let pinned = "https://github.com/my-org/widget/issues/1";
    for refused in [
        "https:/o/r/pull/1",
        "HTTP:/o/r/pull/1",
        "http:o/r",
        "https://github.com/o/r/issues/2,https://github.com/my-org/widget/issues/1",
        &format!("{pinned},https://github.com/o/r/issues/2"),
        &format!("{pinned},o/r#2"),
        &format!("2,{pinned},https:/o/r/issues/3"),
    ] {
        for given in [
            args(&["pr", "merge", refused]),
            args(&["issue", "edit", "--add-blocked-by", refused]),
            args(&["issue", "edit", &format!("--add-blocked-by={refused}")]),
            args(&["issue", "edit", "--", refused]),
        ] {
            assert!(check_against_repo(&widget(), &given).is_err(), "{given:?}");
        }
    }
    let list = args(&["issue", "edit", "--add-blocked-by", &format!("{pinned},3")]);
    assert_eq!(check_against_repo(&widget(), &list), Ok(()));
}

#[test]
fn quoted_list_parts_are_checked_like_bare_ones() {
    let pinned = "https://github.com/my-org/widget/issues/1";
    for refused in [
        "\"https://github.com/o/r/issues/2\"",
        "1,\"https://github.com/o/r/issues/2\"",
        "\"\"HTTPS:/o/r/issues/2\"\"",
    ] {
        for given in [
            args(&["issue", "edit", "--add-blocked-by", refused]),
            args(&["issue", "edit", &format!("--add-blocked-by={refused}")]),
        ] {
            assert!(check_against_repo(&widget(), &given).is_err(), "{given:?}");
        }
    }
    for allowed in [
        &format!("\"{pinned}\""),
        &format!("1,\"{pinned}\",\"2\""),
        "He said \"hi\"",
        "see \"https://example.test/x\" for details",
        "Thanks, https://example.test/x",
        "Thanks,\nhttps://example.test/x",
        " 1 , http:o/r",
    ] {
        for given in [
            args(&["issue", "comment", "1", "--body", allowed]),
            args(&["issue", "comment", "1", &format!("--body={allowed}")]),
        ] {
            assert_eq!(check_against_repo(&widget(), &given), Ok(()), "{allowed}");
        }
    }
}

#[test]
fn subcommands_that_name_a_destination_repository_are_refused() {
    for refused in [
        &["issue", "transfer", "1", "github.localhost/o/r"][..],
        &["issue", "transfer", "1", "o/r"],
        &["issue", "transfer", "1", "git@github.localhost:o/r"],
        &["issue", "transfer", "1", "my-org/widget"],
        &["issue", "--web", "transfer", "1", "o/r"],
    ] {
        let error = check_args(&args(refused)).unwrap_err();
        assert!(error.contains("issue transfer"), "{refused:?}: {error}");
    }
    let other = args(&["issue", "comment", "1", "--body", "transfer"]);
    assert!(check_args(&other).is_err(), "conservative on the word");
    assert_eq!(check_args(&args(&["issue", "close", "1"])), Ok(()));
}

#[test]
fn other_arguments_are_allowed() {
    for allowed in [
        &["pr", "list", "--state", "open"][..],
        &["repo", "view", "a/b"],
        &["pr", "list", "--", "-R", "a/b"],
        &["api", "repos/a/b", "--jq", ".repository"],
        &["-r", "--reporter"],
    ] {
        assert_eq!(refuse_repo_flag(&args(allowed)), Ok(()), "{allowed:?}");
    }
}

#[test]
fn fallback_notice_names_role_and_repository() {
    let repo = Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    };
    let notice = fallback_notice("reviewer", &repo);
    assert!(notice.contains("`reviewer`"), "{notice}");
    assert!(notice.contains("my-org/widget"), "{notice}");
}

#[test]
fn exit_status_passes_gh_codes_through() {
    assert_eq!(exit_status(Some(0)), 0);
    assert_eq!(exit_status(Some(4)), 4);
    assert_eq!(exit_status(None), FAILURE_EXIT_CODE);
    assert_eq!(exit_status(Some(-1)), FAILURE_EXIT_CODE);
    assert_eq!(exit_status(Some(256)), FAILURE_EXIT_CODE);
}

#[test]
fn api_calls_run_gh_api_as_the_caller_on_the_pinned_host() {
    let command = api_command(&widget(), &["--method", "POST", "repos/my-org/widget/x"]);
    assert_eq!(command.get_program(), "gh");
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args, ["api", "--method", "POST", "repos/my-org/widget/x"]);
    assert_eq!(
        env(&command, "GH_HOST"),
        Some(Some(OsStr::new("github.com")))
    );
    assert_eq!(
        env(&command, "GH_REPO"),
        Some(Some(OsStr::new("my-org/widget")))
    );
    // The caller's own credentials stay as they are: no token is set or removed.
    for variable in ["GH_TOKEN", "GITHUB_TOKEN"] {
        assert_eq!(env(&command, variable), None, "{variable}");
    }
    // Either one makes gh colour its JSON even into a pipe, which no parser accepts.
    for variable in ["CLICOLOR_FORCE", "GH_FORCE_TTY"] {
        assert_eq!(env(&command, variable), Some(None), "{variable}");
    }
}

#[test]
fn what_gh_said_is_shortened_to_one_line() {
    assert_eq!(
        summary("gh: Not Found\n(HTTP 404)\n"),
        "gh: Not Found (HTTP 404)"
    );
    let long = "é".repeat(ERROR_SUMMARY_LIMIT + 5);
    let shortened = summary(&long);
    assert_eq!(shortened.chars().count(), ERROR_SUMMARY_LIMIT + 3);
    assert!(shortened.ends_with("..."));
}
