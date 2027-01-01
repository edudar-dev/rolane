use std::path::Path;

use crate::support::antigravity::{PROJECT, turned_on, write};
use crate::support::temp_dir::TempDir;
use rolane::antigravity::setup::{DENY_RULES, Project, Setup, read};

fn project(home: &Path) -> Project {
    match read(home) {
        Ok(Setup::Project(project)) => project,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_sidecar_the_app_has_not_turned_on_has_no_project() {
    let home = TempDir::new();
    assert_eq!(read(&home.0), Ok(Setup::NeverOn), "no config at all");
    for config in [
        r#"{"userSettings": {}}"#,
        r#"{"sidecars": {"other": {"enabled": true, "projectId": "p"}}}"#,
        r#"{"sidecars": {"rolane-plan": {"enabled": false}}}"#,
    ] {
        write(&home.0, "config.json", config);
        assert_eq!(read(&home.0), Ok(Setup::NeverOn), "{config}");
    }
}

#[test]
fn the_sidecars_project_says_what_its_conversations_may_do() {
    let home = TempDir::new();
    turned_on(&home.0, &["read_file(/code/widget)"], &DENY_RULES);
    let project = project(&home.0);
    assert!(project.on);
    assert!(project.missing_rules().is_empty());
    assert!(project.may_read(Path::new("/code/widget")));
    assert!(!project.may_read(Path::new("/code/widget-two")));
    assert!(!project.may_read(Path::new("/code")));
}

#[test]
fn each_deny_rule_that_is_not_there_is_missing() {
    let home = TempDir::new();
    // Only the exact rule counts: a narrower one leaves a way open.
    turned_on(&home.0, &[], &["mcp(*)", "command(git)"]);
    let missing = project(&home.0).missing_rules();
    assert_eq!(missing, ["command(*)", "write_file(*)"]);
    // A project as the app first makes it, with no rules at all.
    let bare = format!(r#"{{"id": "{PROJECT}", "sidecar": {{"sidecarId": "rolane-plan"}}}}"#);
    write(&home.0, &format!("projects/{PROJECT}.json"), &bare);
    assert_eq!(self::project(&home.0).missing_rules(), DENY_RULES);
}

#[test]
fn a_layout_that_is_not_as_expected_is_an_error() {
    let config = |entry: &str| format!(r#"{{"sidecars": {{"rolane-plan": {entry}}}}}"#);
    let enabled = config(&format!(r#"{{"enabled": true, "projectId": "{PROJECT}"}}"#));
    let project = |id: &str, sidecar: &str, deny: &str| {
        format!(
            r#"{{"id": "{id}", "sidecar": {{"sidecarId": "{sidecar}"}},
                "permissionGrants": {{"permissionGrants": {{"deny": {deny}}}}}}}"#
        )
    };
    let good = project(PROJECT, "rolane-plan", "[]");
    let cases = [
        ("not JSON", "{", good.as_str()),
        ("sidecars not a map", r#"{"sidecars": []}"#, &good),
        (
            "on without a project",
            &config(r#"{"enabled": true}"#),
            &good,
        ),
        (
            "a project id that is a path",
            &config(r#"{"enabled": true, "projectId": "../x"}"#),
            &good,
        ),
        (
            "another project",
            &enabled,
            &project("other", "rolane-plan", "[]"),
        ),
        (
            "another sidecar",
            &enabled,
            &project(PROJECT, "other", "[]"),
        ),
        (
            "rules not a list",
            &enabled,
            &project(PROJECT, "rolane-plan", "{}"),
        ),
        ("no project file", &enabled, ""),
    ];
    for (name, config, project) in cases {
        let home = TempDir::new();
        write(&home.0, "config.json", config);
        if !project.is_empty() {
            write(&home.0, &format!("projects/{PROJECT}.json"), project);
        }
        assert!(read(&home.0).is_err(), "{name}: {:?}", read(&home.0));
    }
}
