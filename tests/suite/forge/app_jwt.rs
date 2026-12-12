use std::time::{Duration, SystemTime};

use jsonwebtoken::{Algorithm, DecodingKey, Validation};

use crate::support::test_key;
use rolane::forge::app_jwt::AppKey;
use rolane::secrets::Secret;

const APP_ID: u64 = 123456;
const NOW: u64 = 1_700_000_000;

#[test]
fn jwt_is_rs256_with_a_backdated_iat_and_a_short_exp() {
    let test_key = test_key::generate();
    let key = AppKey::new(APP_ID, &test_key.pem).unwrap();
    let jwt = key
        .sign(SystemTime::UNIX_EPOCH + Duration::from_secs(NOW))
        .unwrap();

    // The clock is fixed in the past, so expiry is asserted rather than validated.
    let mut validation = Validation::new(Algorithm::RS256);
    validation.validate_exp = false;
    let public = DecodingKey::from_rsa_der(&test_key.public_der);
    let decoded = jsonwebtoken::decode::<serde_json::Value>(jwt.expose(), &public, &validation)
        .expect("signed by this key");
    assert_eq!(
        decoded.claims,
        serde_json::json!({"iat": NOW - 60, "exp": NOW + 540, "iss": APP_ID.to_string()})
    );
}

#[test]
fn a_key_that_is_not_rsa_pem_is_rejected_without_echoing_it() {
    let pem = Secret::new(b"not-a-real-key".to_vec());
    let error = AppKey::new(APP_ID, &pem).err().expect("rejected");
    assert!(error.contains("RSA private key"), "{error}");
    assert!(!error.contains("not-a-real-key"), "{error}");
}

#[test]
fn a_clock_before_1970_is_an_error() {
    let key = AppKey::new(APP_ID, &test_key::generate().pem).unwrap();
    let error = key.sign(SystemTime::UNIX_EPOCH).unwrap_err();
    assert!(error.contains("clock"), "{error}");
}
