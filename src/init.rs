//! `init`: creating a role's GitHub App through the manifest flow (D2, D5, D6).
//!
//! This module holds the decisions: which presets exist, what manifest each one sends,
//! and how the redirect GitHub sends back is judged. Sockets, the browser and the API
//! sit behind it.

use std::time::Duration;

use serde_json::json;

mod browser;
#[cfg(test)]
#[path = "init/browser/reap_tests.rs"]
mod browser_reap_tests;
#[cfg(test)]
#[path = "init/browser/tests.rs"]
mod browser_tests;
mod callback;
#[cfg(test)]
#[path = "init/create/factory_tests.rs"]
mod callback_factory_tests;
#[cfg(test)]
#[path = "init/callback/tests.rs"]
mod callback_tests;
mod create;
#[cfg(test)]
#[path = "init/create/tests.rs"]
mod create_tests;
mod form;
#[cfg(test)]
#[path = "init/form/tests.rs"]
mod form_tests;
mod loopback;
mod role_config;
#[cfg(test)]
#[path = "init/role_config/tests.rs"]
mod role_config_tests;
#[cfg(test)]
mod temp_dir;

pub(crate) use browser::SystemBrowser;
pub(crate) use create::{Environment, init_role};
pub(crate) use loopback::LoopbackFactory;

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
