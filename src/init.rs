//! `init`: creating a role's GitHub App through the manifest flow (D2, D5, D6).
//!
//! This module holds the decisions: which presets exist, what manifest each one sends,
//! and how the redirect GitHub sends back is judged. Sockets, the browser and the API
//! sit behind it.

use std::time::Duration;

use serde_json::json;

mod browser;
mod callback;
mod create;
mod form;
#[cfg(test)]
#[path = "init/form/tests.rs"]
mod form_tests;
mod loopback;
mod role_config;
#[cfg(test)]
mod temp_dir;

pub(crate) use browser::SystemBrowser;
pub(crate) use create::{Environment, init_role};

/// Prefixes the app name, which GitHub requires to be unique. The maintainer can edit the
/// name on the GitHub page that confirms the manifest.
const APP_NAME_PREFIX: &str = "rolane-";
/// How long `init` waits for the person to confirm the app on GitHub.
pub(crate) const CONFIRMATION_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// The app's required homepage.
const HOMEPAGE_URL: &str = "https://github.com/edudar-dev/rolane";

/// The role presets that exist in v0.1 (D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Preset {
    Reviewer,
    Implementer,
}

impl Preset {
    pub(crate) fn for_role(role: &str) -> Result<Self, String> {
        match role {
            "reviewer" => Ok(Self::Reviewer),
            "implementer" => Ok(Self::Implementer),
            other => Err(format!(
                "no preset for role `{other}`; v0.1 presets are `reviewer` and `implementer`"
            )),
        }
    }

    /// The permissions of D5. Neither role asks for a write permission on contents, so
    /// as created neither bot can push to `main` or merge.
    fn permissions(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Reviewer => &[
                ("pull_requests", "write"),
                ("contents", "read"),
                ("issues", "read"),
            ],
            Self::Implementer => &[
                ("pull_requests", "write"),
                ("issues", "write"),
                ("contents", "read"),
                ("checks", "read"),
            ],
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Reviewer => "Reviewer identity for coding agents, created by rolane.",
            Self::Implementer => "Implementer identity for coding agents, created by rolane.",
        }
    }

    /// The app manifest as JSON. D5 lists no events and rolane polls, so there is no
    /// webhook and no `default_events`.
    pub(crate) fn manifest(self, role: &str, redirect_url: &str) -> String {
        let permissions = self
            .permissions()
            .iter()
            .map(|(name, level)| ((*name).to_owned(), json!(level)))
            .collect::<serde_json::Map<_, _>>();
        json!({
            "name": format!("{APP_NAME_PREFIX}{role}"),
            "url": HOMEPAGE_URL,
            "description": self.description(),
            "redirect_url": redirect_url,
            "public": false,
            "request_oauth_on_install": false,
            "default_permissions": permissions,
        })
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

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
}
