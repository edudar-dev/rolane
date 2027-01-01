use std::ffi::OsString;

use clap::{CommandFactory, Parser, error::ErrorKind};
use rolane::cli::{
    Cli, Command, ReviewEvent, RoleCommand, ServiceCommand, Shim, rewrite_shim_args,
    shim_from_argv0,
};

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
fn watch_installs_and_uninstalls_its_login_service() {
    let service = |args: &[&str]| match parse(args).expect("parses").command {
        Command::Watch(watch) => watch.service,
        other => panic!("expected `watch`, got {other:?}"),
    };
    assert_eq!(service(&["rolane", "watch"]), None);
    let install = service(&["rolane", "watch", "install"]);
    assert_eq!(install, Some(ServiceCommand::Install));
    let uninstall = service(&["rolane", "watch", "uninstall"]);
    assert_eq!(uninstall, Some(ServiceCommand::Uninstall));
    for mixed in [
        &["rolane", "watch", "--dry-run", "install"][..],
        &["rolane", "watch", "install", "--dry-run"],
    ] {
        assert!(parse(mixed).is_err(), "{mixed:?}");
    }
}

#[test]
fn cli_definition_is_consistent() {
    Cli::command().debug_assert();
}

#[test]
fn init_takes_a_role() {
    let Command::Init(args) = parse(&["rolane", "init", "reviewer"]).unwrap().command else {
        panic!("expected init");
    };
    assert_eq!(args.role, "reviewer");
    assert_eq!(args.org, None);
    assert_eq!(args.name, None);
}

#[test]
fn init_accepts_an_organization_and_app_name() {
    let Command::Init(args) = parse(&[
        "rolane",
        "init",
        "reviewer",
        "--org",
        "example",
        "--name",
        "Team Review",
    ])
    .unwrap()
    .command
    else {
        panic!("expected init");
    };
    assert_eq!(args.org.as_deref(), Some("example"));
    assert_eq!(args.name.as_deref(), Some("Team Review"));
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

struct UnreadableStdin;

impl std::io::Read for UnreadableStdin {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("unexpected stdin read"))
    }
}

fn reply_source(flags: &[&str]) -> rolane::cli::BodyArgs {
    let mut args = vec!["rolane", "as", "implementer", "reply", "PRRT_example"];
    args.extend_from_slice(flags);
    let RoleCommand::Reply(reply) = role_command(&args).1 else {
        panic!("expected reply");
    };
    reply.source
}

#[test]
fn reply_uses_inline_body_without_reading_stdin() {
    let source = reply_source(&["--body", "Fixed."]);
    let stdin = UnreadableStdin;
    assert_eq!(
        rolane::input::read_source(&source, stdin).unwrap(),
        "Fixed."
    );
}

#[test]
fn reply_reads_utf8_file_instead_of_stdin() {
    let dir = crate::support::temp_dir::TempDir::new();
    let path = dir.0.join("reply.md");
    std::fs::write(&path, "  Résumé\n\nFixed.\n").unwrap();
    let source = reply_source(&["--body-file", path.to_str().unwrap()]);
    assert_eq!(
        rolane::input::read_source(&source, UnreadableStdin).unwrap(),
        "  Résumé\n\nFixed."
    );
}

#[test]
fn reply_reports_missing_file_without_falling_back() {
    let dir = crate::support::temp_dir::TempDir::new();
    let path = dir.0.join("missing.md");
    let source = reply_source(&["--body-file", path.to_str().unwrap()]);
    let error = rolane::input::read_source(&source, &b"fallback"[..]).unwrap_err();
    assert!(error.contains("missing.md"), "{error}");
}

#[test]
fn reply_defaults_to_stdin() {
    let source = reply_source(&[]);
    assert_eq!(
        rolane::input::read_source(&source, &b"Fixed.\n"[..]).unwrap(),
        "Fixed."
    );
}

#[test]
fn reply_rejects_both_body_flags() {
    let error = parse(&[
        "rolane",
        "as",
        "implementer",
        "reply",
        "PRRT_example",
        "--body",
        "Fixed.",
        "--body-file",
        "reply.md",
    ])
    .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
}

#[test]
fn submit_review_accepts_complete_json_inline() {
    let payload = r#"{"body":"Looks good."}"#;
    let (_, command) = role_command(&[
        "rolane",
        "as",
        "reviewer",
        "submit-review",
        "42",
        "--head",
        "abc1234",
        "--event",
        "COMMENT",
        "--body",
        payload,
    ]);
    let RoleCommand::SubmitReview(review) = command else {
        panic!("expected submit-review");
    };
    assert_eq!(
        rolane::input::read_source(&review.source, UnreadableStdin).unwrap(),
        payload
    );
}
