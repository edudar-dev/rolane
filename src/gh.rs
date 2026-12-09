//! The `gh` pass-through (D7): the provider CLI, authenticated as a role.

use std::ffi::OsString;
use std::io::ErrorKind;
use std::process::{Command, ExitCode};

use crate::config::Repo;
use crate::forge::Access;

/// The only program ever run; there is no generic exec (D7).
const PROGRAM: &str = "gh";
const TOKEN_VAR: &str = "GH_TOKEN";
const REPO_VAR: &str = "GH_REPO";
const HOST_VAR: &str = "GH_HOST";
/// The host the role's token is valid for.
const GITHUB_HOST: &str = "github.com";
/// Other credentials `gh` could pick up beside the role's token.
const OTHER_TOKEN_VARS: [&str; 3] = [
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
];
/// Exit status for a `gh` that was ended by a signal or reported no usable code.
const FAILURE_STATUS: u8 = 1;

/// The `gh` command for `access`, aimed at `repo`, the repository that was checked,
/// whatever `GH_REPO` was inherited. The token goes only into the child's environment,
/// and the host is pinned so it cannot be sent to another one.
pub(crate) fn command(access: &Access, repo: &Repo, args: &[OsString]) -> Command {
    let mut command = Command::new(PROGRAM);
    command
        .args(args)
        .env(REPO_VAR, format!("{}/{}", repo.owner, repo.name));
    if let Access::Installed(token) = access {
        for variable in OTHER_TOKEN_VARS {
            command.env_remove(variable);
        }
        command
            .env(HOST_VAR, GITHUB_HOST)
            .env(TOKEN_VAR, token.expose());
    }
    command
}

/// Refuses `gh`'s own repository flags, which would point it away from the repository
/// whose installation was checked. Scanning stops at `--`, after which `gh` takes
/// everything as positional. A value that merely looks like the flag, such as a title
/// of `-R`, is refused too: the check is deliberately simple.
pub(crate) fn refuse_repo_flag(args: &[OsString]) -> Result<(), String> {
    let is_repo_flag = |arg: &OsString| {
        let bytes = arg.as_encoded_bytes();
        bytes == b"--repo" || bytes.starts_with(b"--repo=") || bytes.starts_with(b"-R")
    };
    if args.iter().take_while(|arg| *arg != "--").any(is_repo_flag) {
        return Err(
            "rolane runs gh on the repository of `origin`, so `-R` and `--repo` are not \
             accepted; run it from a clone of that repository"
                .to_owned(),
        );
    }
    Ok(())
}

/// Runs the checks on `gh`'s arguments that need no network or keyring access.
pub(crate) fn check_args(args: &[OsString]) -> Result<(), String> {
    refuse_repo_flag(args)?;
    refuse_unlisted_command(args)
}

/// Only these commands run; `repo` only with `view`. Everything else, such as `auth`,
/// `alias`, `extension` and the extensions installed on this machine, can print or hand
/// on the token, or change where `gh` sends it.
const ALLOWED_COMMANDS: [(&str, Option<&str>); 7] = [
    ("pr", None),
    ("issue", None),
    ("api", None),
    ("run", None),
    ("workflow", None),
    ("release", None),
    ("repo", Some("view")),
];
/// Accepted only as the whole command line, where `gh` prints help or its version.
const LONE_FLAGS: [&str; 3] = ["--help", "-h", "--version"];

fn refuse_unlisted_command(args: &[OsString]) -> Result<(), String> {
    // Not valid UTF-8 matches nothing, so it is refused.
    let words = args
        .iter()
        .map(|arg| arg.to_str().unwrap_or_default())
        .collect::<Vec<_>>();
    let allowed = match words.as_slice() {
        [flag] if LONE_FLAGS.contains(flag) => true,
        [first, rest @ ..] => ALLOWED_COMMANDS.iter().any(|&(command, subcommand)| {
            command == *first && subcommand.is_none_or(|sub| rest.first() == Some(&sub))
        }),
        [] => false,
    };
    if !allowed {
        let listed = ALLOWED_COMMANDS
            .iter()
            .map(|(command, subcommand)| match subcommand {
                Some(sub) => format!("{command} {sub}"),
                None => (*command).to_owned(),
            })
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "rolane runs only these gh commands: {listed} (and a lone --help or --version)"
        ));
    }
    match words.as_slice() {
        ["api", rest @ ..] => refuse_api_escapes(rest),
        _ => Ok(()),
    }
}

/// `gh api` can be pointed at another host (`--hostname`, an absolute URL) and can
/// replace the `Authorization` header, so the token could go elsewhere or be swapped.
/// Unlike the repository flags this scans past `--`, where an endpoint may still be.
fn refuse_api_escapes(args: &[&str]) -> Result<(), String> {
    let refusal = |what: &str| format!("rolane does not allow {what} in `gh api`");
    let starts_with_scheme = |arg: &str| {
        arg.split_once("://").is_some_and(|(scheme, _)| {
            scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        })
    };
    let is_protected_header = |header: &str| {
        let name = header.split(':').next().unwrap_or_default().trim();
        ["authorization", "host"]
            .iter()
            .any(|protected| name.eq_ignore_ascii_case(protected))
    };
    for (index, arg) in args.iter().enumerate() {
        if *arg == "--hostname" || arg.starts_with("--hostname=") {
            return Err(refusal("`--hostname`"));
        }
        if starts_with_scheme(arg) {
            return Err(refusal("an absolute URL"));
        }
        let header = match *arg {
            "-H" | "--header" => args.get(index + 1).copied(),
            _ => arg
                .strip_prefix("--header=")
                .or_else(|| arg.strip_prefix("-H")),
        };
        if header.is_some_and(is_protected_header) {
            return Err(refusal("an `Authorization` or `Host` header"));
        }
    }
    Ok(())
}

/// Said before running `gh` with the caller's own authentication (D11).
pub(crate) fn fallback_notice(role_name: &str, repo: &Repo) -> String {
    let Repo { owner, name } = repo;
    format!(
        "the app for role `{role_name}` is not installed on {owner}/{name}; \
         running gh with your normal authentication"
    )
}

/// Runs `gh` with the terminal attached and returns its exit status.
pub(crate) fn run(mut command: Command) -> Result<ExitCode, String> {
    let status = command.status().map_err(|error| match error.kind() {
        ErrorKind::NotFound => {
            format!("`{PROGRAM}` is not installed or not on PATH (https://cli.github.com)")
        }
        _ => format!("cannot run `{PROGRAM}`: {error}"),
    })?;
    Ok(ExitCode::from(exit_status(status.code())))
}

fn exit_status(code: Option<i32>) -> u8 {
    code.and_then(|code| u8::try_from(code).ok())
        .unwrap_or(FAILURE_STATUS)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;
    use crate::forge::Token;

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
        Access::Installed(Token::new(FAKE_TOKEN.into()))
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
            assert_eq!(
                refuse_unlisted_command(&args(allowed)),
                Ok(()),
                "{allowed:?}"
            );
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
            &["-R", "a/b", "pr"],
            &[],
        ] {
            let error = refuse_unlisted_command(&args(refused)).unwrap_err();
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
            assert!(
                refuse_unlisted_command(&args(refused)).is_err(),
                "{refused:?}"
            );
        }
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
        assert_eq!(exit_status(None), FAILURE_STATUS);
        assert_eq!(exit_status(Some(-1)), FAILURE_STATUS);
        assert_eq!(exit_status(Some(256)), FAILURE_STATUS);
    }
}
