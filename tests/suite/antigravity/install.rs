use std::path::PathBuf;

use crate::support::temp_dir::TempDir;
use rolane::antigravity::install::{Launch, grants, install, uninstall};
use rolane::antigravity::setup::sidecar_file;
use serde_json::{Value, json};

const LAUNCH: Launch = Launch {
    program: "/opt/rolane",
    search_path: "/usr/bin",
};

#[test]
fn conversations_may_browse_github_and_read_each_clone_and_nothing_else() {
    let clones = ["/code/widget", "/code/gadget"].map(PathBuf::from);
    assert_eq!(
        grants(&clones).unwrap(),
        [
            "read_url(github.com)",
            "execute_url(github.com)",
            "read_file(/code/widget)",
            "read_file(/code/gadget)"
        ]
    );
    assert!(grants(&[]).is_err(), "a sidecar that may read nothing");
}

#[test]
fn installing_declares_a_sidecar_that_runs_rolane_with_those_permissions() {
    let home = TempDir::new();
    let grant = "read_file(/code/widget)".to_owned();
    let file = install(&home.0, LAUNCH, &[]).unwrap();
    // Installing again replaces it.
    assert_eq!(install(&home.0, LAUNCH, &[grant]).unwrap(), file);
    assert_eq!(file, sidecar_file(&home.0));
    assert!(file.ends_with(".gemini/config/sidecars/rolane-plan/sidecar.json"));
    let text = std::fs::read_to_string(&file).unwrap();
    let mut declared: Value = serde_json::from_str(&text).unwrap();
    let description = declared["description"].take();
    assert!(description.as_str().unwrap().contains("mcp(*)"), "{text}");
    assert_eq!(
        declared,
        json!({
            "display_name": "rolane plan",
            "description": null,
            "command": "/opt/rolane",
            "args": ["sidecar", "run", "--search-path=/usr/bin"],
            "restart_policy": "always",
            // No workspace folder: the app allows writes in those.
            "agent_permissions": {"access_grants": ["read_file(/code/widget)"]},
        })
    );
}

#[test]
fn uninstalling_removes_only_what_was_installed() {
    let home = TempDir::new();
    assert!(!uninstall(&home.0).unwrap());
    let file = install(&home.0, LAUNCH, &[]).unwrap();
    let own = file.with_file_name("notes.txt");
    std::fs::write(&own, "x").unwrap();
    assert!(uninstall(&home.0).unwrap());
    assert!(!file.exists() && own.exists());
    std::fs::remove_file(own).unwrap();
    install(&home.0, LAUNCH, &[]).unwrap();
    assert!(uninstall(&home.0).unwrap());
    assert!(!file.parent().unwrap().exists());
}
