use std::time::{Duration, SystemTime};

use rolane::forge::http::{Headers, Response};
use rolane::forge::limits::{Trouble, trouble};

const NOW_SECONDS: u64 = 1_700_000_000;

fn judged(status: u16, body: &str, headers: Headers) -> Option<Trouble> {
    let response = Response {
        status,
        body: body.to_owned(),
        headers,
    };
    trouble(
        &response,
        SystemTime::UNIX_EPOCH + Duration::from_secs(NOW_SECONDS),
    )
}

fn limited(seconds: u64) -> Option<Trouble> {
    Some(Trouble::Limited(Some(Duration::from_secs(seconds))))
}

#[test]
fn a_401_means_the_credentials_are_refused() {
    assert_eq!(
        judged(401, "", Headers::default()),
        Some(Trouble::Unauthorized)
    );
}

#[test]
fn a_404_for_an_unknown_app_means_the_credentials_are_refused() {
    let unknown = r#"{"message": "Integration not found"}"#;
    assert_eq!(
        judged(404, unknown, Headers::default()),
        Some(Trouble::Unauthorized)
    );
}

#[test]
fn retry_after_says_how_long_to_wait() {
    let headers = Headers {
        retry_after: Some(90),
        ..Headers::default()
    };
    assert_eq!(judged(403, "", headers.clone()), limited(90));
    assert_eq!(judged(429, "", headers), limited(90));
}

#[test]
fn a_used_up_limit_waits_until_it_starts_over() {
    let headers = Headers {
        rate_limit_remaining: Some(0),
        rate_limit_reset: Some(NOW_SECONDS + 120),
        ..Headers::default()
    };
    assert_eq!(judged(403, "", headers), limited(120));
}

#[test]
fn a_limit_without_a_time_is_still_a_limit() {
    let body = r#"{"message": "You have exceeded a secondary rate limit."}"#;
    let unknown = Some(Trouble::Limited(None));
    assert_eq!(judged(403, body, Headers::default()), unknown);
    assert_eq!(judged(429, "", Headers::default()), unknown);
}

#[test]
fn other_answers_are_no_trouble() {
    let forbidden = r#"{"message": "Resource not accessible by integration"}"#;
    let spent = Headers {
        rate_limit_remaining: Some(0),
        ..Headers::default()
    };
    assert_eq!(judged(403, forbidden, Headers::default()), None);
    assert_eq!(judged(404, "", Headers::default()), None);
    assert_eq!(judged(200, "rate limit", spent), None);
}
