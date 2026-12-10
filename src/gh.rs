//! The `gh` pass-through (D7): the provider CLI, authenticated as a role.

use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::process::{Command, ExitCode, Stdio};

use crate::config::Repo;
use crate::forge::{Access, GhApi};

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
/// Variables that make `gh` colour its output even into a pipe, which breaks the JSON
/// rolane parses. Pagers and `CLICOLOR` were checked and leave piped output alone.
const FORCED_TERMINAL_VARS: [&str; 2] = ["CLICOLOR_FORCE", "GH_FORCE_TTY"];
/// How much of what a failed `gh` said is passed on in an error.
const MAX_STDERR_CHARS: usize = 300;

/// The `gh` command for `access`, aimed at `repo`, the repository that was checked,
/// whatever `GH_REPO` was inherited. The token goes only into the child's environment,
/// and the host is pinned so it cannot be sent to another one.
pub(crate) fn command(access: &Access, repo: &Repo, args: &[OsString]) -> Command {
    let mut command = Command::new(PROGRAM);
    command
        .args(args)
        .env(REPO_VAR, format!("{}/{}", repo.owner, repo.name));
    if let Access::Installed(token, _) = access {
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
/// everything as positional. `gh` reads a cluster such as `-sR` as `-R`, so any
/// single-dash argument with an `R` in it is refused, and so is a value that merely looks
/// like one, such as a title of `-Release`: the check is deliberately conservative.
pub(crate) fn refuse_repo_flag(args: &[OsString]) -> Result<(), String> {
    let is_repo_flag = |arg: &OsString| {
        let bytes = arg.as_encoded_bytes();
        let is_cluster = bytes.starts_with(b"-") && !bytes.starts_with(b"--");
        bytes == b"--repo" || bytes.starts_with(b"--repo=") || (is_cluster && bytes.contains(&b'R'))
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

/// Flags of the allowed commands whose value is a repository, taken from `gh <command>
/// --help` of gh 2.106 (`pr`, `issue`, `run`, `workflow`, `release`, `repo view`). Only
/// `issue develop --branch-repo` is one besides `--repo`, which has its own check. Flags
/// documented as "number or URL" (`--parent`, `--blocked-by`, `--duplicate-of` ...) stay
/// allowed because their URL values are checked. The list is conservative and may lag
/// behind newer versions of `gh`.
const REPOSITORY_VALUE_FLAGS: [&str; 1] = ["--branch-repo"];
/// `repo view` flags that take a value, which is then not a repository argument.
const REPO_VIEW_VALUE_FLAGS: [&str; 7] =
    ["--json", "-q", "--jq", "-t", "--template", "-b", "--branch"];

/// Checks that need the repository `origin` resolved to, because `gh` would otherwise take
/// a repository or host from the arguments instead of `GH_REPO`. They run before any
/// keyring or network access.
pub(crate) fn check_against_repo(repo: &Repo, args: &[OsString]) -> Result<(), String> {
    refuse_foreign_urls(repo, args)?;
    refuse_repository_flags(args)?;
    refuse_other_repo_view(repo, args)
}

fn is_pinned_url(repo: &Repo, url: &str) -> bool {
    let Some(path) = url.strip_prefix("https://github.com/") else {
        return false;
    };
    let mut segments = path.split('/');
    segments
        .next()
        .is_some_and(|owner| owner.eq_ignore_ascii_case(&repo.owner))
        && segments
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(&repo.name))
        && segments.all(|segment| segment != "." && segment != "..")
}

/// `gh` reads a list-valued flag as CSV, which drops the double quotes around a part, so
/// `1,"https://..."` is a URL list. It keeps spaces, so a part with a leading space has no
/// scheme to `gh` and is left alone.
fn trim_list_part(part: &str) -> &str {
    part.trim_matches('"')
}

/// `gh` takes the repository and host of a URL argument from the URL, not from `GH_REPO`,
/// and also reads `https:/OWNER/REPO/...` as one. So an argument or flag value that is a
/// URL (starts with `scheme://`, or `http:` or `https:` in any case) must be
/// `https://github.com/<owner>/<name>` or below for the pinned repository. Values are split
/// on commas (`--blocked-by` takes lists): where any part is a URL every part must be a
/// pinned URL or a number, after trimming the quotes from each part. Free text is
/// not a list: a URL in the middle of a value, quoted or not, is allowed as long as no
/// comma-separated part of the value starts with one. The value of a `-` argument is the
/// text after its first `=`, or after a single-letter flag (`-bURL`). Scans past `--` like
/// the `api` check.
pub(crate) fn refuse_foreign_urls(repo: &Repo, args: &[OsString]) -> Result<(), String> {
    let is_url = |part: &str| {
        let lower = part.to_ascii_lowercase();
        starts_with_scheme(part) || lower.starts_with("http:") || lower.starts_with("https:")
    };
    let is_allowed = |part: &str| {
        is_pinned_url(repo, part) || (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    };
    let value_of = |arg: &str| -> Option<String> {
        if !arg.starts_with('-') {
            return Some(arg.to_owned());
        }
        match arg.split_once('=') {
            Some((_, value)) => Some(value.to_owned()),
            None if !arg.starts_with("--") => arg.get(2..).map(str::to_owned),
            None => None,
        }
    };
    let foreign = args
        .iter()
        .filter_map(|arg| value_of(&arg.to_string_lossy()))
        .any(|value| {
            let mut parts = value.split(',').map(trim_list_part);
            parts.clone().any(is_url) && !parts.all(is_allowed)
        });
    if foreign {
        return Err(format!(
            "rolane runs gh on {}/{} only, so a URL argument must point at that repository \
             on https://github.com",
            repo.owner, repo.name
        ));
    }
    Ok(())
}

fn refuse_repository_flags(args: &[OsString]) -> Result<(), String> {
    let names_repository = |arg: &OsString| {
        let arg = arg.to_string_lossy();
        REPOSITORY_VALUE_FLAGS.iter().any(|flag| {
            arg == *flag
                || arg
                    .strip_prefix(flag)
                    .is_some_and(|rest| rest.starts_with('='))
        })
    };
    if args.iter().any(names_repository) {
        return Err(format!(
            "rolane runs gh on the repository of `origin`, so {} {} not accepted",
            REPOSITORY_VALUE_FLAGS.join(", "),
            if REPOSITORY_VALUE_FLAGS.len() == 1 {
                "is"
            } else {
                "are"
            },
        ));
    }
    Ok(())
}

/// `gh repo view [HOST/]OWNER/REPO` takes a host from the argument, so the command may
/// name no repository, or exactly the pinned one without a host.
fn refuse_other_repo_view(repo: &Repo, args: &[OsString]) -> Result<(), String> {
    let words = args
        .iter()
        .map(|arg| arg.to_string_lossy())
        .collect::<Vec<_>>();
    let [first, second, rest @ ..] = words.as_slice() else {
        return Ok(());
    };
    if first != "repo" || second != "view" {
        return Ok(());
    }
    let pinned_name = format!("{}/{}", repo.owner, repo.name);
    let mut after_double_dash = false;
    let mut skip_value = false;
    for word in rest {
        let word: &str = word;
        if skip_value {
            skip_value = false;
        } else if !after_double_dash && word == "--" {
            after_double_dash = true;
        } else if !after_double_dash && word.starts_with('-') {
            skip_value = REPO_VIEW_VALUE_FLAGS.contains(&word);
        } else if !word.eq_ignore_ascii_case(&pinned_name) && !is_pinned_url(repo, word) {
            return Err(format!(
                "rolane runs gh on {pinned_name} only, so `repo view` takes no other repository"
            ));
        }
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
/// Subcommands of allowed commands that name a destination repository, host included,
/// which `gh` then sends the token to (`gh issue transfer 1 HOST/OWNER/REPO`). Found in
/// `gh <command> --help` of gh 2.106 for `pr`, `issue`, `run`, `workflow` and `release`;
/// no other subcommand takes a repository positional. The subcommand is matched anywhere
/// after the command, so a flag before it does not hide it.
const REFUSED_SUBCOMMANDS: [(&str, &str); 1] = [("issue", "transfer")];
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
    if let [command, rest @ ..] = words.as_slice()
        && let Some((_, subcommand)) = REFUSED_SUBCOMMANDS
            .iter()
            .find(|(refused, subcommand)| refused == command && rest.contains(subcommand))
    {
        return Err(format!(
            "rolane does not run `{command} {subcommand}`: it names another repository"
        ));
    }
    match words.as_slice() {
        ["api", rest @ ..] => refuse_api_escapes(rest),
        _ => Ok(()),
    }
}

/// Whether the argument is a URL, which `gh` may read a host and repository from.
fn starts_with_scheme(arg: &str) -> bool {
    arg.split_once("://").is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

/// `gh api` can be pointed at another host (`--hostname`, an absolute URL) and can
/// replace the `Authorization` header, so the token could go elsewhere or be swapped.
/// Unlike the repository flags this scans past `--`, where an endpoint may still be.
/// A cluster with an `H` that is not `-H...` is refused whatever it means: conservative.
fn refuse_api_escapes(args: &[&str]) -> Result<(), String> {
    let refusal = |what: &str| format!("rolane does not allow {what} in `gh api`");
    let is_protected_header = |header: &str| {
        // `gh` reads `-H=value` as the value `value`, so a leading `=` is not the name.
        let header = header.trim_start_matches(|c: char| c == '=' || c.is_whitespace());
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
        // `gh` reads `-iH` as `-H`; only `-H` and `-H<value>` are parsed above.
        if arg.starts_with('-')
            && !arg.starts_with("--")
            && arg.contains('H')
            && !arg.starts_with("-H")
        {
            return Err(refusal("a short-flag cluster with `H`"));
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
    let status = command.status().map_err(spawn_error)?;
    Ok(ExitCode::from(exit_status(status.code())))
}

fn spawn_error(error: std::io::Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => {
            format!("`{PROGRAM}` is not installed or not on PATH (https://cli.github.com)")
        }
        _ => format!("cannot run `{PROGRAM}`: {error}"),
    }
}

/// `gh api` with arguments rolane built, as the caller's own login (D11), on `repo`'s
/// host. The role's token is never involved.
pub(crate) struct GhProcess {
    pub(crate) repo: Repo,
}

/// The `gh api` command: normal authentication, but the host pinned so an inherited
/// `GH_HOST` cannot send the call to another server, and no forced terminal output.
fn api_command(repo: &Repo, args: &[&str]) -> Command {
    let mut all = vec![OsString::from("api")];
    all.extend(args.iter().map(OsString::from));
    let mut command = command(&Access::NotInstalled, repo, &all);
    command.env(HOST_VAR, GITHUB_HOST);
    for variable in FORCED_TERMINAL_VARS {
        command.env_remove(variable);
    }
    command
}

impl GhApi for GhProcess {
    fn api(&self, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
        let mut command = api_command(&self.repo, args);
        command
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(spawn_error)?;
        if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
            pipe.write_all(input.as_bytes())
                .map_err(|error| format!("cannot send the request to `{PROGRAM}`: {error}"))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|error| format!("cannot run `{PROGRAM}`: {error}"))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(format!("`{PROGRAM} api` failed: {}", summary(&said)));
        }
        String::from_utf8(output.stdout)
            .map_err(|_| format!("`{PROGRAM} api` did not answer with UTF-8"))
    }
}

/// The start of what `gh` said, on one line, so an error stays short.
fn summary(stderr: &str) -> String {
    let line = stderr.trim().replace('\n', " ");
    match line.char_indices().nth(MAX_STDERR_CHARS) {
        Some((end, _)) => format!("{}...", &line[..end]),
        None => line,
    }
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
    fn clustered_short_flags_cannot_hide_the_repository_or_header_flags() {
        for cluster in ["-sR", "-fR", "-vR", "-wRa/b", "-Rx"] {
            let error = refuse_repo_flag(&args(&["pr", "merge", cluster, "a/b"])).unwrap_err();
            assert!(error.contains("origin"), "{cluster}: {error}");
        }
        for cluster in ["-iH", "-fH", "-iHAuthorization: x"] {
            let refused = refuse_unlisted_command(&args(&["api", "x", cluster, "y"]));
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
            assert_eq!(
                refuse_unlisted_command(&args(allowed)),
                Ok(()),
                "{allowed:?}"
            );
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
            assert!(
                refuse_unlisted_command(&args(&given)).is_err(),
                "{header:?}"
            );
        }
        let fine = args(&["api", "x", "-H=Accept: y", "--header=X-Authorization-Id: z"]);
        assert_eq!(refuse_unlisted_command(&fine), Ok(()));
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
        for flag in REPOSITORY_VALUE_FLAGS {
            for given in [
                args(&["issue", "develop", "1", flag, "other/repo"]),
                args(&["issue", "develop", "1", &format!("{flag}=other/repo")]),
            ] {
                assert!(check_against_repo(&widget(), &given).is_err(), "{given:?}");
            }
        }
        assert!(REPOSITORY_VALUE_FLAGS.contains(&"--branch-repo"));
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
            let error = refuse_unlisted_command(&args(refused)).unwrap_err();
            assert!(error.contains("issue transfer"), "{refused:?}: {error}");
        }
        let other = args(&["issue", "comment", "1", "--body", "transfer"]);
        assert!(
            refuse_unlisted_command(&other).is_err(),
            "conservative on the word"
        );
        assert_eq!(
            refuse_unlisted_command(&args(&["issue", "close", "1"])),
            Ok(())
        );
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
        let long = "é".repeat(MAX_STDERR_CHARS + 5);
        let shortened = summary(&long);
        assert_eq!(shortened.chars().count(), MAX_STDERR_CHARS + 3);
        assert!(shortened.ends_with("..."));
    }
}
