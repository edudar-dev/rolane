//! Configure the GitHub HTTP client.

use std::time::Duration;

/// The whole exchange, from name lookup to the last body byte.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Configure transport rules for GitHub requests.
pub(in crate::forge) fn config() -> ureq::config::Config {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(REQUEST_TIMEOUT))
        .build()
}
