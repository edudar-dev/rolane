use rolane::init::callback::{CallbackRequest, classify_callback, new_state};

const STATE: &str = "abc123";
const STATE_HEX_LENGTH: usize = 64;

fn classify(target: &str) -> CallbackRequest {
    classify_callback(target, STATE)
}

#[test]
fn states_are_long_hex_and_differ_between_runs() {
    let (first, second) = (new_state().unwrap(), new_state().unwrap());
    assert_eq!(first.len(), STATE_HEX_LENGTH);
    assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_ne!(first, second);
}

#[test]
fn callback_with_the_right_state_yields_the_code() {
    assert_eq!(
        classify("/callback?code=c0de&state=abc123"),
        CallbackRequest::Code("c0de".into())
    );
}

#[test]
fn callback_ignores_extra_params_and_their_order() {
    assert_eq!(
        classify("/callback?x=1&state=abc123&y&code=c0de&state=other"),
        CallbackRequest::Code("c0de".into())
    );
}

#[test]
fn callback_with_another_state_is_rejected() {
    assert_eq!(
        classify("/callback?code=c0de&state=abc124"),
        CallbackRequest::Rejected("the redirect carries a different state")
    );
    assert!(matches!(
        classify("/callback?code=c0de&state=abc1234"),
        CallbackRequest::Rejected(_)
    ));
}

#[test]
fn callback_without_state_or_code_is_rejected() {
    assert_eq!(
        classify("/callback?code=c0de"),
        CallbackRequest::Rejected("the redirect carries no state")
    );
    assert_eq!(
        classify("/callback?state=abc123"),
        CallbackRequest::Rejected("the redirect carries no code")
    );
    assert!(matches!(
        classify("/callback?state=abc123&code="),
        CallbackRequest::Rejected(_)
    ));
    assert!(matches!(
        classify("/callback"),
        CallbackRequest::Rejected(_)
    ));
}

#[test]
fn github_error_with_the_right_state_fails_the_flow() {
    let CallbackRequest::Failed(message) = classify(
        "/callback?state=abc123&error=access_denied&error_description=The+user%20said%20no%0A",
    ) else {
        panic!("expected a failure");
    };
    assert_eq!(
        message,
        "GitHub reported an error: access_denied The user said no"
    );
}

#[test]
fn github_error_with_another_state_cannot_fail_the_flow() {
    assert!(matches!(
        classify("/callback?state=zzz&error=access_denied"),
        CallbackRequest::Rejected(_)
    ));
}

#[test]
fn other_paths_are_unrelated() {
    for target in [
        "/",
        "/favicon.ico",
        "/callback/x?state=abc123&code=c",
        "/callbackx",
    ] {
        assert_eq!(classify(target), CallbackRequest::Unrelated, "{target}");
    }
}

#[test]
fn percent_escapes_in_the_state_are_decoded_before_comparing() {
    assert_eq!(
        classify("/callback?code=c&state=%61bc123"),
        CallbackRequest::Code("c".into())
    );
}

#[test]
fn percent_decoding_keeps_invalid_escapes() {
    assert_eq!(
        classify("/callback?state=abc123&code=a%zzb%4"),
        CallbackRequest::Code("a%zzb%4".into())
    );
    assert_eq!(
        classify("/callback?state=abc123&code=%e2%82%ac"),
        CallbackRequest::Code("\u{20ac}".into())
    );
}
