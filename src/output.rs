//! Output formatting (D10): labeled plain text and JSON. Pure, so tests need no I/O.

use std::fmt;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Outcome {
    Ok,
    Error,
    Skipped,
}

/// One checked fact, as a status word plus what to tell the reader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Check {
    status: Outcome,
    detail: String,
}

impl Check {
    pub(crate) fn ok(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Ok, detail)
    }

    pub(crate) fn error(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Error, detail)
    }

    pub(crate) fn skipped(detail: impl Into<String>) -> Self {
        Self::new(Outcome::Skipped, detail)
    }

    fn new(status: Outcome, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self { status, detail }
    }

    fn is_error(&self) -> bool {
        self.status == Outcome::Error
    }
}

impl fmt::Display for Check {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let detail = &self.detail;
        match self.status {
            Outcome::Ok => write!(formatter, "{detail}"),
            Outcome::Error => write!(formatter, "error: {detail}"),
            Outcome::Skipped => write!(formatter, "skipped: {detail}"),
        }
    }
}

/// What `status` found for one role. None of these ever holds a key or a token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct RoleStatus {
    pub(crate) role: String,
    pub(crate) config: Check,
    pub(crate) keyring: Check,
    pub(crate) installation: Check,
    pub(crate) token: Check,
}

impl RoleStatus {
    fn has_error(&self) -> bool {
        [&self.config, &self.keyring, &self.installation, &self.token]
            .into_iter()
            .any(Check::is_error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StatusReport {
    pub(crate) repository: Check,
    pub(crate) roles: Vec<RoleStatus>,
}

impl StatusReport {
    pub(crate) fn has_errors(&self) -> bool {
        self.roles.iter().any(RoleStatus::has_error)
    }
}

pub(crate) fn status_text(report: &StatusReport) -> String {
    let mut text = format!("repository: {}\n", report.repository);
    for status in &report.roles {
        let RoleStatus {
            role,
            config,
            keyring,
            installation,
            token,
        } = status;
        text.push_str(&format!(
            "\nrole: {role}\n  config: {config}\n  keyring: {keyring}\n  \
             installation: {installation}\n  token: {token}\n"
        ));
    }
    text
}

pub(crate) fn status_json(report: &StatusReport) -> Result<String, String> {
    serde_json::to_string(report).map_err(|error| format!("cannot encode JSON: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy() -> RoleStatus {
        RoleStatus {
            role: "reviewer".into(),
            config: Check::ok("ok"),
            keyring: Check::ok("key found"),
            installation: Check::ok("found"),
            token: Check::ok("minted"),
        }
    }

    fn fallback() -> RoleStatus {
        RoleStatus {
            role: "implementer".into(),
            installation: Check::ok("not installed; gh uses normal authentication"),
            token: Check::skipped("not installed"),
            ..healthy()
        }
    }

    fn report(roles: Vec<RoleStatus>) -> StatusReport {
        StatusReport {
            repository: Check::ok("my-org/widget"),
            roles,
        }
    }

    #[test]
    fn plain_text_has_one_labeled_line_per_fact() {
        let text = status_text(&report(vec![healthy(), fallback()]));
        assert_eq!(
            text,
            "repository: my-org/widget\n\
             \n\
             role: reviewer\n  config: ok\n  keyring: key found\n  installation: found\n  \
             token: minted\n\
             \n\
             role: implementer\n  config: ok\n  keyring: key found\n  \
             installation: not installed; gh uses normal authentication\n  \
             token: skipped: not installed\n"
        );
    }

    #[test]
    fn plain_text_marks_errors_and_skips() {
        let failed = RoleStatus {
            keyring: Check::error("no private key"),
            installation: Check::skipped("no key"),
            token: Check::skipped("no key"),
            ..healthy()
        };
        let mut report = report(vec![failed]);
        report.repository = Check::skipped("pass --repo");
        let text = status_text(&report);
        assert!(
            text.contains("repository: skipped: pass --repo\n"),
            "{text}"
        );
        assert!(
            text.contains("  keyring: error: no private key\n"),
            "{text}"
        );
    }

    #[test]
    fn json_carries_the_same_facts() {
        let json = status_json(&report(vec![fallback()])).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let expected = serde_json::json!({
            "repository": { "status": "ok", "detail": "my-org/widget" },
            "roles": [{
                "role": "implementer",
                "config": { "status": "ok", "detail": "ok" },
                "keyring": { "status": "ok", "detail": "key found" },
                "installation": {
                    "status": "ok",
                    "detail": "not installed; gh uses normal authentication"
                },
                "token": { "status": "skipped", "detail": "not installed" },
            }],
        });
        assert_eq!(value, expected);
    }

    #[test]
    fn only_an_error_check_makes_the_report_fail() {
        assert!(!report(vec![healthy(), fallback()]).has_errors());
        let broken = RoleStatus {
            config: Check::error("unsupported provider"),
            ..healthy()
        };
        assert!(report(vec![healthy(), broken]).has_errors());
        let mut skipped_repo = report(vec![healthy()]);
        skipped_repo.repository = Check::skipped("no origin");
        assert!(!skipped_repo.has_errors());
    }
}
