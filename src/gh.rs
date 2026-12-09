//! The `gh` pass-through (D7): the provider CLI, authenticated as a role.

use std::ffi::OsString;
use std::io::ErrorKind;
use std::process::{Command, ExitCode};

use crate::config::Repo;
use crate::forge::Access;

/// The only program ever run; there is no generic exec (D7).
const PROGRAM: &str = "gh";
const TOKEN_VAR: &str = "GH_TOKEN";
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

/// The `gh` command for `access`. The token goes only into the child's environment, and
/// the host is pinned so it cannot be sent to another one.
pub(crate) fn command(access: &Access, args: &[OsString]) -> Command {
    let mut command = Command::new(PROGRAM);
    command.args(args);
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
        let command = command(&installed(), &given);
        assert_eq!(command.get_program(), "gh");
        assert_eq!(command.get_args().collect::<Vec<_>>(), given);
    }

    #[test]
    fn installed_role_gets_its_token_in_the_child_environment_only() {
        let command = command(&installed(), &args(&["pr", "list"]));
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
        let command = command(&installed(), &[]);
        for variable in [
            "GITHUB_TOKEN",
            "GH_ENTERPRISE_TOKEN",
            "GITHUB_ENTERPRISE_TOKEN",
        ] {
            assert_eq!(env(&command, variable), Some(None), "{variable}");
        }
    }

    #[test]
    fn uninstalled_role_leaves_the_environment_alone() {
        let command = command(&Access::NotInstalled, &args(&["pr", "list"]));
        assert!(envs(&command).is_empty());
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
