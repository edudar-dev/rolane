use super::output::*;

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
