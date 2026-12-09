//! The redirect GitHub sends back to the loopback server: the state that ties it to this
//! run, and how a request is judged against it.

/// Where the loopback server expects GitHub's redirect.
pub(crate) const CALLBACK_PATH: &str = "/callback";
/// Bytes of randomness in the state token, before hex encoding.
const STATE_BYTES: usize = 32;

/// A random token that ties GitHub's redirect to this run of `init`.
pub(crate) fn new_state() -> Result<String, String> {
    let mut bytes = [0_u8; STATE_BYTES];
    aws_lc_rs::rand::fill(&mut bytes)
        .map_err(|_| "cannot get random bytes from the system".to_owned())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// What one request to the loopback server means.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CallbackRequest {
    /// Some other path; answered and ignored.
    Unrelated,
    /// The callback path without a valid state or code; answered and ignored, so a stray
    /// local request cannot end the flow.
    Rejected(&'static str),
    /// GitHub redirected back with an error.
    Failed(String),
    /// The temporary code to convert into the app.
    Code(String),
}

/// Judges the request target (`/callback?code=...&state=...`) against the state sent.
pub(crate) fn classify_callback(target: &str, expected_state: &str) -> CallbackRequest {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path != CALLBACK_PATH {
        return CallbackRequest::Unrelated;
    }
    let params = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (percent_decode(name), percent_decode(value)))
        .collect::<Vec<_>>();
    let first = |wanted: &str| {
        params
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.as_str())
    };
    match first("state") {
        None => return CallbackRequest::Rejected("the redirect carries no state"),
        Some(state) if !same_text(state, expected_state) => {
            return CallbackRequest::Rejected("the redirect carries a different state");
        }
        Some(_) => {}
    }
    if let Some(error) = first("error") {
        let description = first("error_description").unwrap_or_default();
        let reason = format!("{error} {description}");
        let printable = reason
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>();
        return CallbackRequest::Failed(format!("GitHub reported an error: {}", printable.trim()));
    }
    match first("code") {
        Some(code) if !code.is_empty() => CallbackRequest::Code(code.to_owned()),
        _ => CallbackRequest::Rejected("the redirect carries no code"),
    }
}

/// Equality that does not stop at the first differing byte.
fn same_text(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0_u8, |difference, (a, b)| difference | (a ^ b))
            == 0
}

/// Decodes `%XX` escapes and `+`; invalid escapes are kept as written.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[index], escaped) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                index += 3;
            }
            (b'+', _) => {
                decoded.push(b' ');
                index += 1;
            }
            (byte, _) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATE: &str = "abc123";

    fn classify(target: &str) -> CallbackRequest {
        classify_callback(target, STATE)
    }

    #[test]
    fn states_are_long_hex_and_differ_between_runs() {
        let (first, second) = (new_state().unwrap(), new_state().unwrap());
        assert_eq!(first.len(), STATE_BYTES * 2);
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
        assert_eq!(percent_decode("a%zzb%4"), "a%zzb%4");
        assert_eq!(percent_decode("%e2%82%ac"), "\u{20ac}");
    }
}
