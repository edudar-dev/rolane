use rolane::claude::{NOT_LOGGED_IN, check_login_status};

#[test]
fn logged_in_status_passes() {
    let stdout = br#"{"loggedIn": true, "authMethod": "claude.ai", "loginExpiresAt": null}"#;
    assert_eq!(check_login_status(true, stdout, b""), Ok(()));
}

#[test]
fn logged_out_or_expired_status_fails_with_clear_message() {
    let stdout = br#"{"loggedIn": false, "authMethod": "none", "loginExpiresAt": null}"#;
    for succeeded in [false, true] {
        assert_eq!(
            check_login_status(succeeded, stdout, b"some stderr"),
            Err(NOT_LOGGED_IN.to_owned()),
            "succeeded={succeeded}"
        );
    }
}

#[test]
fn nonzero_exit_without_login_json_fails_without_echoing_stdout() {
    let stdout = b"Email: person@example.com\nNot logged in";
    let error = check_login_status(false, stdout, b"unexpected error").unwrap_err();
    assert!(error.contains("claude auth status --json"), "{error}");
    assert!(error.contains("unexpected error"), "{error}");
    assert!(!error.contains("person@example.com"), "{error}");

    let bare = check_login_status(false, stdout, b"").unwrap_err();
    assert_eq!(bare, "`claude auth status --json` failed");
}

#[test]
fn nonzero_exit_reporting_logged_in_still_fails() {
    let stdout = br#"{"loggedIn": true}"#;
    let error = check_login_status(false, stdout, b"token error").unwrap_err();
    assert!(error.contains("token error"), "{error}");
}

#[test]
fn unreadable_json_on_success_fails() {
    let error = check_login_status(true, b"not json", b"").unwrap_err();
    assert!(
        error.contains("cannot read the output of `claude auth status --json`"),
        "{error}"
    );
}
