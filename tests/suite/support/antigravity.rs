//! The Antigravity app's files, as the app writes them.

use std::path::Path;

use rolane::antigravity::setup::config_folder;

pub(crate) const PROJECT: &str = "0a1b2c3d-0000-4000-8000-000000000000";

pub(crate) fn write(home: &Path, file: &str, text: &str) {
    let path = config_folder(home).join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The sidecar turned on, with a project that has these rules.
pub(crate) fn turned_on(home: &Path, allow: &[&str], deny: &[&str]) {
    let config = serde_json::json!({
        "sidecars": {"rolane-plan": {"enabled": true, "projectId": PROJECT}}
    });
    write(home, "config.json", &config.to_string());
    let project = serde_json::json!({
        "id": PROJECT,
        "name": "rolane-plan",
        "projectResources": {},
        "permissionGrants": {
            "permissionGrants": {"allow": allow, "deny": deny},
            "v2Migrated": true,
        },
        "sidecar": {"sidecarId": "rolane-plan"},
    });
    write(
        home,
        &format!("projects/{PROJECT}.json"),
        &project.to_string(),
    );
}
