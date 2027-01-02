//! Command-line surface of `rolane` (design decisions D2 and D3).
//!
//! Handlers live elsewhere; this module only defines the argument shapes and the
//! `argv[0]` shim that maps `rolane-<role>` / `gh-<role>` onto `rolane as <role> ...`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand, ValueEnum};

const ROLANE_SHIM_PREFIX: &str = "rolane-";
const GH_SHIM_PREFIX: &str = "gh-";

/// Scoped SDLC role identities for agents.
#[derive(Debug, Parser)]
#[command(name = "rolane", version, about, arg_required_else_help = true)]
#[command(disable_help_subcommand = true)]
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
    #[command(disable_help_subcommand = true)]
    As(AsArgs),
    /// Start an agent session that plans the work on an issue.
    Plan(SessionArgs),
    /// Start an agent session that implements an issue and opens a pull request.
    #[command(visible_alias = "fix")]
    Implement(SessionArgs),
    /// Start sessions from your own comments on issues, until stopped.
    Watch(WatchArgs),
    /// The Antigravity sidecar, which creates the conversations rolane queues.
    #[command(subcommand, disable_help_subcommand = true)]
    Sidecar(SidecarCommand),
}

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum SidecarCommand {
    /// Declare the sidecar to the app, to be turned on there.
    Install,
    /// Remove the sidecar from the app.
    Uninstall,
    /// Take queued jobs, as the Antigravity app runs it.
    #[command(hide = true)]
    Run {
        /// Folders to add to the `PATH`, to find `git` in.
        #[arg(long)]
        search_path: String,
    },
}

/// The agent program that runs a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Harness {
    Claude,
    Codex,
    /// The Antigravity desktop app, which only plans.
    Agy,
}

#[derive(Debug, Args)]
pub struct SessionArgs {
    /// Issue URL, or its number in the repository of the current directory.
    pub issue: String,
    /// Harness that runs the session.
    #[arg(long, value_enum)]
    pub with: Harness,
}

/// The login service that runs `watch` on macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum ServiceCommand {
    /// Run watch at login from now on, starting now (macOS).
    Install,
    /// Stop the login service and remove it, with its logs and records (macOS).
    Uninstall,
}

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true, disable_help_subcommand = true)]
pub struct WatchArgs {
    #[command(subcommand)]
    pub service: Option<ServiceCommand>,
    /// Report what would start, and change nothing on GitHub.
    #[arg(long)]
    pub dry_run: bool,
    /// Run as the login service does: write to its log file, not the terminal.
    #[arg(long, hide = true, conflicts_with = "dry_run")]
    pub as_service: bool,
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Role to create (v0.1 presets: reviewer, implementer).
    pub role: String,
    /// GitHub organization that owns the app (default: your personal account).
    #[arg(long)]
    pub org: Option<String>,
    /// Initial GitHub App name (default: rolane-<role>).
    #[arg(long)]
    pub name: Option<String>,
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
    /// Submit a pull request review.
    ///
    /// Supply one JSON object via --body, --body-file or standard input.
    ///
    /// Example:
    /// {
    ///   "body": "Please fix the error handling.",
    ///   "comments": [
    ///     {"path": "src/lib.rs", "line": 12, "body": "Propagate the error."},
    ///     {"path": "src/lib.rs", "start_line": 20, "line": 24,
    ///      "side": "RIGHT", "body": "Check this range."}
    ///   ],
    ///   "resolve_thread_ids": ["PRRT_example1"]
    /// }
    ///
    /// The review body is required and may be empty. COMMENT and REQUEST_CHANGES
    /// need text or an inline comment. Both arrays are optional.
    ///
    /// Each comment needs a file path, a positive line number and a body.
    /// Optional start_line begins a range ending at line. Side defaults to
    /// RIGHT (new file). Use LEFT for the old file.
    ///
    /// Use thread IDs from threads to resolve verified fixes after posting.
    #[command(verbatim_doc_comment)]
    SubmitReview(SubmitReviewArgs),
    /// List review threads on a pull request.
    Threads(ThreadsArgs),
    /// Reply inline to a review thread.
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

/// Optional sources for the command's complete input.
#[derive(Debug, Args)]
pub struct BodyArgs {
    /// Input text (review JSON for submit-review).
    #[arg(long, conflicts_with = "body_file")]
    pub body: Option<String>,
    /// Read the input from a UTF-8 file.
    #[arg(long, value_name = "PATH")]
    pub body_file: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct SubmitReviewArgs {
    #[command(flatten)]
    pub source: BodyArgs,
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
    #[command(flatten)]
    pub source: BodyArgs,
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
