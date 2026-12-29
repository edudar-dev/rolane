use std::process::Command;
use std::time::Duration;

use rolane::plan::turn::run;

/// Far more than `git` needs, so only a hang reaches it.
const AMPLE: Duration = Duration::from_secs(60);

/// Reads all of its input before it answers, on every platform.
fn hash_input() -> Command {
    let mut command = Command::new("git");
    command.args(["hash-object", "--stdin"]);
    command
}

#[test]
fn a_program_gets_the_input_and_returns_its_output() {
    let finished = run(hash_input(), "hello\n", AMPLE).unwrap();
    assert!(finished.succeeded);
    assert_eq!(
        finished.stdout.trim(),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
}

#[test]
fn a_failing_program_is_reported_with_what_it_said() {
    let mut command = Command::new("git");
    command.arg("no-such-command");
    let finished = run(command, "", AMPLE).unwrap();
    assert!(!finished.succeeded);
    assert!(finished.stderr.contains("no-such-command"));
}

#[test]
fn a_program_over_the_limit_is_an_error() {
    let error = run(hash_input(), "", Duration::ZERO).err().unwrap();
    assert!(error.contains("did not finish"), "{error}");
}

#[test]
fn a_missing_program_is_named() {
    let command = Command::new("rolane-no-such-program");
    let error = run(command, "", AMPLE).err().unwrap();
    assert!(error.contains("`rolane-no-such-program` is not installed"));
}
