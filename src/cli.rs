//! Command-line surface of `rolane` (design decisions D2 and D3).
//!
//! Handlers live elsewhere; this module only defines the argument shapes and the
//! `argv[0]` shim that maps `rolane-<role>` / `gh-<role>` onto `rolane as <role> ...`.

use std::ffi::OsString;
use std::path::Path;

use clap::{Args, Parser, Subcommand, ValueEnum};

const ROLANE_SHIM_PREFIX: &str = "rolane-";
const GH_SHIM_PREFIX: &str = "gh-";

/// Scoped SDLC role identities for agents.
#[derive(Debug, Parser)]
#[command(name = "rolane", version, about, arg_required_else_help = true)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    /// Parses the process arguments, honouring the `argv[0]` role shim.
    pub fn parse_from_env() -> Self {
        Self::parse_from(rewrite_shim_args(std::env::args_os()))
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create and install the GitHub App for a role and store its key in the OS keyring.
    Init(InitArgs),
    /// Show configured roles and whether repo-scoped tokens can be minted.
    Status(StatusArgs),
    /// Run a command as a role identity.
    As(AsArgs),
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Role to create (v0.1 presets: reviewer, implementer).
    pub role: String,
}

#[derive(Debug, Args)]
pub struct StatusArgs {
    /// Repository as `owner/repo`; defaults to the `origin` remote of the current directory.
    #[arg(long)]
    pub repo: Option<String>,
    /// Emit JSON instead of plain text.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct AsArgs {
    /// Role name from the config file, for example `reviewer`.
    pub role: String,
    #[command(subcommand)]
    pub command: RoleCommand,
}

#[derive(Debug, Subcommand)]
pub enum RoleCommand {
    /// Submit a pull request review; the JSON or text body is read from stdin.
    SubmitReview(SubmitReviewArgs),
    /// List review threads on a pull request.
    Threads(ThreadsArgs),
    /// Reply inline to a review thread; the reply body is read from stdin.
    Reply(ReplyArgs),
    /// Print the `Co-authored-by` trailer line for this role's bot.
    CoAuthor,
    /// Run the provider CLI (`gh` for GitHub) authenticated as this role.
    // Help flags belong to the provider CLI, so they must reach it unchanged.
    #[command(disable_help_flag = true)]
    Gh(GhArgs),
}

/// Review verdict sent to the forge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewEvent {
    Approve,
    RequestChanges,
    Comment,
}

#[derive(Debug, Args)]
pub struct SubmitReviewArgs {
    /// Pull request number.
    pub pr: u64,
    /// Head commit SHA the review was written against; the submission fails if it moved.
    #[arg(long)]
    pub head: String,
    /// Review verdict.
    #[arg(long, value_enum)]
    pub event: ReviewEvent,
    /// Repository as `owner/repo`; defaults to the `origin` remote of the current directory.
    #[arg(long)]
    pub repo: Option<String>,
    /// Validate and print what would be submitted without calling the forge to write.
    #[arg(long)]
    pub dry_run: bool,
    /// Allow `APPROVE` while this role still has unresolved threads not being resolved.
    #[arg(long)]
    pub allow_unresolved: bool,
    /// Emit JSON instead of plain text.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ThreadsArgs {
    /// Pull request number.
    pub pr: u64,
    /// Repository as `owner/repo`; defaults to the `origin` remote of the current directory.
    #[arg(long)]
    pub repo: Option<String>,
    /// Emit JSON instead of plain text.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ReplyArgs {
    /// Review thread node ID, as printed by `threads`.
    pub thread_id: String,
    /// Repository as `owner/repo`; defaults to the `origin` remote of the current directory.
    #[arg(long)]
    pub repo: Option<String>,
    /// Emit JSON instead of plain text.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct GhArgs {
    /// Arguments passed to `gh` unchanged.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub args: Vec<OsString>,
}

/// How the binary was invoked, as far as `argv[0]` shims are concerned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shim {
    /// `rolane-<role>`: remaining arguments are a `rolane as <role>` subcommand.
    Rolane { role: String },
    /// `gh-<role>`: remaining arguments go to the `gh` pass-through.
    Gh { role: String },
}

impl Shim {
    pub fn role(&self) -> &str {
        match self {
            Shim::Rolane { role } | Shim::Gh { role } => role,
        }
    }
}

/// Detects a role shim from `argv[0]`, ignoring directories and a Windows `.exe` suffix.
/// Returns `None` for plain `rolane` or an empty role.
pub fn shim_from_argv0(argv0: &OsString) -> Option<Shim> {
    let file_name = Path::new(argv0).file_name()?.to_str()?;
    let name = file_name.strip_suffix(".exe").unwrap_or(file_name);
    let non_empty = |role: &str| (!role.is_empty()).then(|| role.to_owned());
    if let Some(role) = name.strip_prefix(ROLANE_SHIM_PREFIX).and_then(non_empty) {
        return Some(Shim::Rolane { role });
    }
    name.strip_prefix(GH_SHIM_PREFIX)
        .and_then(non_empty)
        .map(|role| Shim::Gh { role })
}

/// Rewrites shim invocations into the canonical `rolane as <role> ...` argument list.
/// Arguments of a plain `rolane` invocation are returned unchanged.
pub fn rewrite_shim_args(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut args = args.into_iter();
    let Some(argv0) = args.next() else {
        return Vec::new();
    };
    let rest = args.collect::<Vec<_>>();
    let Some(shim) = shim_from_argv0(&argv0) else {
        return std::iter::once(argv0).chain(rest).collect();
    };
    let mut rewritten = vec![OsString::from("rolane"), "as".into(), shim.role().into()];
    if matches!(shim, Shim::Gh { .. }) {
        rewritten.push("gh".into());
    }
    rewritten.extend(rest);
    rewritten
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;
    use clap::error::ErrorKind;

    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(rewrite_shim_args(os(args)))
    }

    fn role_command(args: &[&str]) -> (String, RoleCommand) {
        match parse(args).expect("parses").command {
            Command::As(as_args) => (as_args.role, as_args.command),
            other => panic!("expected `as`, got {other:?}"),
        }
    }

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn help_flag_displays_help() {
        let error = parse(&["rolane", "--help"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DisplayHelp);
    }

    #[test]
    fn role_help_displays_help() {
        let error = parse(&["rolane", "as", "reviewer", "--help"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DisplayHelp);
    }

    #[test]
    fn version_flag_displays_package_version() {
        let error = parse(&["rolane", "--version"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DisplayVersion);
        assert!(error.to_string().contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn no_arguments_shows_help_instead_of_running() {
        let error = parse(&["rolane"]).unwrap_err();
        assert_eq!(
            error.kind(),
            ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
        );
    }

    #[test]
    fn init_takes_a_role() {
        let Command::Init(args) = parse(&["rolane", "init", "reviewer"]).unwrap().command else {
            panic!("expected init");
        };
        assert_eq!(args.role, "reviewer");
    }

    #[test]
    fn status_accepts_json_and_repo() {
        let cli = parse(&["rolane", "status", "--json", "--repo", "o/r"]).unwrap();
        let Command::Status(args) = cli.command else {
            panic!("expected status");
        };
        assert!(args.json);
        assert_eq!(args.repo.as_deref(), Some("o/r"));
    }

    #[test]
    fn submit_review_parses_all_flags() {
        let (role, command) = role_command(&[
            "rolane",
            "as",
            "reviewer",
            "submit-review",
            "42",
            "--head",
            "abc123",
            "--event",
            "REQUEST_CHANGES",
            "--repo",
            "o/r",
            "--dry-run",
            "--allow-unresolved",
            "--json",
        ]);
        assert_eq!(role, "reviewer");
        let RoleCommand::SubmitReview(args) = command else {
            panic!("expected submit-review");
        };
        assert_eq!(args.pr, 42);
        assert_eq!(args.head, "abc123");
        assert_eq!(args.event, ReviewEvent::RequestChanges);
        assert_eq!(args.repo.as_deref(), Some("o/r"));
        assert!(args.dry_run && args.allow_unresolved && args.json);
    }

    #[test]
    fn submit_review_requires_head_and_event() {
        let error = parse(&["rolane", "as", "reviewer", "submit-review", "42"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn submit_review_rejects_unknown_event() {
        let error = parse(&[
            "rolane",
            "as",
            "reviewer",
            "submit-review",
            "1",
            "--head",
            "a",
            "--event",
            "MERGE",
        ])
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidValue);
    }

    #[test]
    fn threads_and_reply_accept_json() {
        let (_, threads) = role_command(&["rolane", "as", "implementer", "threads", "7", "--json"]);
        assert!(matches!(threads, RoleCommand::Threads(args) if args.pr == 7 && args.json));
        let (_, reply) =
            role_command(&["rolane", "as", "implementer", "reply", "PRRT_x", "--json"]);
        assert!(
            matches!(reply, RoleCommand::Reply(args) if args.thread_id == "PRRT_x" && args.json)
        );
    }

    #[test]
    fn co_author_takes_no_arguments() {
        let (role, command) = role_command(&["rolane", "as", "implementer", "co-author"]);
        assert_eq!(role, "implementer");
        assert!(matches!(command, RoleCommand::CoAuthor));
    }

    #[test]
    fn gh_passes_trailing_arguments_through_verbatim() {
        let (_, command) = role_command(&[
            "rolane",
            "as",
            "implementer",
            "gh",
            "pr",
            "create",
            "--title",
            "x",
            "--json",
            "url",
        ]);
        let RoleCommand::Gh(args) = command else {
            panic!("expected gh");
        };
        assert_eq!(
            args.args,
            os(&["pr", "create", "--title", "x", "--json", "url"])
        );
    }

    #[test]
    fn gh_forwards_help_flags_to_the_provider_cli() {
        for flag in ["--help", "-h"] {
            let (_, command) = role_command(&["rolane", "as", "implementer", "gh", flag]);
            let RoleCommand::Gh(args) = command else {
                panic!("expected gh");
            };
            assert_eq!(args.args, os(&[flag]));
        }
    }

    #[test]
    fn gh_shim_forwards_help_flag_to_the_provider_cli() {
        let (role, command) = role_command(&["gh-implementer", "--help"]);
        assert_eq!(role, "implementer");
        let RoleCommand::Gh(args) = command else {
            panic!("expected gh");
        };
        assert_eq!(args.args, os(&["--help"]));
    }

    #[test]
    fn role_help_still_lists_gh() {
        let error = parse(&["rolane", "as", "reviewer", "--help"]).unwrap_err();
        assert!(error.to_string().contains("gh "));
    }

    #[test]
    fn argv0_extracts_rolane_role() {
        assert_eq!(
            shim_from_argv0(&"rolane-reviewer".into()),
            Some(Shim::Rolane {
                role: "reviewer".into()
            })
        );
    }

    #[test]
    fn argv0_extracts_gh_role() {
        assert_eq!(
            shim_from_argv0(&"gh-implementer".into()),
            Some(Shim::Gh {
                role: "implementer".into()
            })
        );
    }

    #[test]
    fn argv0_ignores_directories() {
        assert_eq!(
            shim_from_argv0(&"/home/user/.local/bin/rolane-reviewer".into()),
            Some(Shim::Rolane {
                role: "reviewer".into()
            })
        );
    }

    #[test]
    fn argv0_ignores_windows_exe_suffix_and_separators() {
        assert_eq!(
            shim_from_argv0(&"rolane-reviewer.exe".into()),
            Some(Shim::Rolane {
                role: "reviewer".into()
            })
        );
        #[cfg(windows)]
        assert_eq!(
            shim_from_argv0(&r"C:\bin\gh-planner.exe".into()),
            Some(Shim::Gh {
                role: "planner".into()
            })
        );
    }

    #[test]
    fn argv0_keeps_dashes_inside_role_names() {
        assert_eq!(
            shim_from_argv0(&"rolane-release-bot".into()),
            Some(Shim::Rolane {
                role: "release-bot".into()
            })
        );
    }

    #[test]
    fn argv0_plain_rolane_has_no_role() {
        assert_eq!(shim_from_argv0(&"rolane".into()), None);
        assert_eq!(shim_from_argv0(&"/usr/local/bin/rolane".into()), None);
        assert_eq!(shim_from_argv0(&"rolane.exe".into()), None);
    }

    #[test]
    fn argv0_without_role_name_has_no_role() {
        assert_eq!(shim_from_argv0(&"rolane-".into()), None);
        assert_eq!(shim_from_argv0(&"gh-".into()), None);
        assert_eq!(shim_from_argv0(&"gh".into()), None);
    }

    #[test]
    fn rolane_shim_rewrites_to_as_role() {
        let (role, command) = role_command(&["rolane-reviewer", "threads", "5"]);
        assert_eq!(role, "reviewer");
        assert!(matches!(command, RoleCommand::Threads(args) if args.pr == 5));
    }

    #[test]
    fn gh_shim_sends_arguments_to_gh_passthrough() {
        let (role, command) = role_command(&["/bin/gh-implementer", "pr", "view", "--web"]);
        assert_eq!(role, "implementer");
        let RoleCommand::Gh(args) = command else {
            panic!("expected gh");
        };
        assert_eq!(args.args, os(&["pr", "view", "--web"]));
    }

    #[test]
    fn plain_invocation_is_not_rewritten() {
        let args = os(&["rolane", "status"]);
        assert_eq!(rewrite_shim_args(args.clone()), args);
    }
}
