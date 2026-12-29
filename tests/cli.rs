use asserting::prelude::*;
use std::env::consts::EXE_SUFFIX;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rolane"))
        .args(args)
        .output()
        .expect("runs rolane")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn init_rejects_an_organization_that_can_escape_the_settings_path() {
    let output = run(&["init", "reviewer", "--org", "../other", "--name", "Review"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("organization login"));
}

#[test]
fn help_flag_displays_help() {
    let output = run(&["--help"]);
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output)).contains(format!("Usage: rolane{EXE_SUFFIX} <COMMAND>"));
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn role_help_displays_help() {
    let output = run(&["as", "reviewer", "--help"]);
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output))
        .contains(format!("Usage: rolane{EXE_SUFFIX} as <ROLE> <COMMAND>"));
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn version_flag_displays_package_version() {
    let output = run(&["--version"]);
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output)).contains(env!("CARGO_PKG_VERSION"));
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn no_arguments_shows_help_instead_of_running() {
    let output = run(&[]);
    assert_that!(output.status.success()).is_false();
    assert_that!(stdout(&output)).is_empty();
    assert_that!(stderr(&output)).contains(format!("Usage: rolane{EXE_SUFFIX} <COMMAND>"));
}

#[test]
fn plan_refuses_what_is_not_an_issue() {
    let output = run(&["plan", "seven", "--with", "claude"]);
    assert_that!(output.status.success()).is_false();
    assert_that!(stderr(&output)).contains("issue URL");
}

#[test]
fn plan_runs_only_known_harnesses() {
    let output = run(&["plan", "7", "--with", "sh"]);
    assert_that!(output.status.success()).is_false();
    assert_that!(stderr(&output)).contains("possible values: claude, codex");
}

#[test]
fn plan_with_a_number_outside_a_clone_says_what_to_do() {
    let output = Command::new(env!("CARGO_BIN_EXE_rolane"))
        .args(["plan", "7", "--with", "claude"])
        .current_dir(std::env::temp_dir())
        .output()
        .expect("runs rolane");
    assert_that!(output.status.success()).is_false();
    assert_that!(stderr(&output)).contains("pass the issue URL");
    assert_that!(stderr(&output)).does_not_contain("--repo");
}
