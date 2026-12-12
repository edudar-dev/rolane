use std::ffi::OsString;

use super::cli::{Cli, Command, RoleCommand, Shim, rewrite_shim_args, shim_from_argv0};
use clap::Parser;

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
