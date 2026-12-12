use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rolane"))
        .args(args)
        .output()
        .expect("runs rolane")
}

#[test]
fn help_flag_displays_help() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("Usage: rolane <COMMAND>")
    );
}

#[test]
fn role_help_displays_help() {
    let output = run(&["as", "reviewer", "--help"]);
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("Usage: rolane as <ROLE> <COMMAND>")
    );
}

#[test]
fn version_flag_displays_package_version() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains(env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn no_arguments_shows_help_instead_of_running() {
    let output = run(&[]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("Usage: rolane <COMMAND>")
    );
}
