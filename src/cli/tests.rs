use std::ffi::OsString;

use super::cli::{
    Cli, Command, ReviewEvent, RoleCommand, Shim, rewrite_shim_args, shim_from_argv0,
};
use clap::{CommandFactory, Parser, error::ErrorKind};

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn role_command(args: &[&str]) -> (String, RoleCommand) {
    match Cli::try_parse_from(rewrite_shim_args(os(args)))
        .expect("parses")
        .command
    {
        Command::As(as_args) => (as_args.role, as_args.command),
        other => panic!("expected `as`, got {other:?}"),
    }
}

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(rewrite_shim_args(os(args)))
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
    let (_, reply) = role_command(&["rolane", "as", "implementer", "reply", "PRRT_x", "--json"]);
    assert!(matches!(reply, RoleCommand::Reply(args) if args.thread_id == "PRRT_x" && args.json));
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
