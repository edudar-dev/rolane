use serde_json::{Value, json};

use rolane::init::Preset;

const REDIRECT: &str = "http://127.0.0.1:5555/callback";

fn manifest(preset: Preset, role: &str) -> Value {
    serde_json::from_str(&preset.manifest(role, REDIRECT)).expect("JSON")
}

#[test]
fn reviewer_manifest_has_the_permissions_of_d5() {
    let manifest = manifest(Preset::Reviewer, "reviewer");
    assert_eq!(
        manifest["default_permissions"],
        json!({"pull_requests": "write", "contents": "read", "issues": "read"})
    );
}

#[test]
fn implementer_manifest_has_the_permissions_of_d5() {
    let manifest = manifest(Preset::Implementer, "implementer");
    assert_eq!(
        manifest["default_permissions"],
        json!({
            "pull_requests": "write",
            "issues": "write",
            "contents": "read",
            "checks": "read",
        })
    );
}

#[test]
fn manifest_is_private_named_for_the_role_and_redirects_to_the_loopback() {
    let manifest = manifest(Preset::Reviewer, "reviewer");
    assert_eq!(manifest["name"], "rolane-reviewer");
    assert_eq!(manifest["redirect_url"], REDIRECT);
    assert_eq!(manifest["public"], false);
    assert_eq!(manifest["request_oauth_on_install"], false);
    assert!(manifest["url"].as_str().unwrap().starts_with("https://"));
}

#[test]
fn manifest_subscribes_to_no_events_and_sets_no_webhook() {
    let manifest = manifest(Preset::Implementer, "implementer");
    assert!(manifest.get("default_events").is_none());
    assert!(manifest.get("hook_attributes").is_none());
}

#[test]
fn presets_exist_for_reviewer_and_implementer_only() {
    assert_eq!(Preset::for_role("reviewer"), Ok(Preset::Reviewer));
    assert_eq!(Preset::for_role("implementer"), Ok(Preset::Implementer));
    let error = Preset::for_role("planner").unwrap_err();
    assert!(error.contains("no preset for role `planner`"), "{error}");
    assert!(Preset::for_role("Reviewer").is_err());
}
