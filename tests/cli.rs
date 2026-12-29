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
    assert!(!stdout(&output).contains("\n  help "));
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output)).contains(format!("Usage: rolane{EXE_SUFFIX} <COMMAND>"));
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn role_help_displays_help() {
    let output = run(&["as", "reviewer", "--help"]);
    let help = stdout(&output);
    assert!(!help.contains("\n  help "));
    assert!(!help.contains("stdin"));
    assert!(help.contains("Submit a pull request review"));
    assert!(help.contains("Reply inline to a review thread"));
    assert_that!(output.status.success()).is_true();
    assert_that!(stdout(&output))
        .contains(format!("Usage: rolane{EXE_SUFFIX} as <ROLE> <COMMAND>"));
    assert_that!(stderr(&output)).is_empty();
}

#[test]
fn review_help_describes_json_and_input_flags() {
    let output = run(&["as", "reviewer", "submit-review", "--help"]);
    assert!(output.status.success());
    let help = stdout(&output);
    for field in [
        "body",
        "comments",
        "path",
        "line",
        "start_line",
        "side",
        "resolve_thread_ids",
    ] {
        assert!(help.contains(&format!("\"{field}\"")), "missing {field}");
    }
    assert!(help.contains("--body "));
    assert!(help.contains("--body-file"));
}

#[test]
fn short_help_works_at_each_level() {
    for args in [
        &["-h"][..],
        &["as", "reviewer", "-h"],
        &["as", "reviewer", "submit-review", "-h"],
        &["as", "reviewer", "reply", "-h"],
    ] {
        let output = run(args);
        assert!(output.status.success());
        assert!(stdout(&output).contains("Usage:"));
    }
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
fn role_commands_outside_a_clone_advise_the_repo_flag() {
    let home = std::env::temp_dir().join(format!("rolane-cli-test-{}", std::process::id()));
    let folder = home.join(".config").join("rolane");
    std::fs::create_dir_all(&folder).expect("creates the config folder");
    let role = "[roles.reviewer]\nprovider = \"github\"\napp_id = 1\nslug = \"myname-reviewer\"\n\
                bot_user_id = 2\n";
    std::fs::write(folder.join("config.toml"), role).expect("writes the config");
    let output = Command::new(env!("CARGO_BIN_EXE_rolane"))
        .args(["as", "reviewer", "threads", "7"])
        .current_dir(&home)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .output();
    std::fs::remove_dir_all(&home).expect("removes the test home");
    assert_that!(stderr(&output.expect("runs rolane"))).contains("pass --repo owner/repo");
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
}

#[test]
fn plan_says_when_git_cannot_run() {
    let output = Command::new(env!("CARGO_BIN_EXE_rolane"))
        .args(["plan", "7", "--with", "claude"])
        .env("PATH", "")
        .output()
        .expect("runs rolane");
    assert_that!(output.status.success()).is_false();
    assert_that!(stderr(&output)).contains("cannot run git");
}

#[test]
fn plan_runs_only_known_harnesses() {
    let output = run(&["plan", "7", "--with", "sh"]);
    assert_that!(output.status.success()).is_false();
    assert_that!(stderr(&output)).contains("possible values: claude, codex");
}
