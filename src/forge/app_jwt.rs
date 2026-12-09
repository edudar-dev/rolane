//! The RS256 JWT that authenticates a request as the GitHub App itself.

use std::time::{Duration, SystemTime};

use jsonwebtoken::{Algorithm, EncodingKey, Header};
use serde::Serialize;

use super::Token;
use crate::secrets::Secret;

/// GitHub advises backdating `iat` in case the local clock runs ahead of its own.
const BACKDATE: Duration = Duration::from_secs(60);
/// GitHub rejects an `exp` more than ten minutes ahead; the margin is for clock drift.
const LIFETIME: Duration = Duration::from_secs(9 * 60);

#[derive(Serialize)]
#[cfg_attr(test, derive(Debug, PartialEq, serde::Deserialize))]
struct Claims {
    iat: u64,
    exp: u64,
    /// The app ID.
    iss: String,
}

/// An app's signing key, parsed from its PEM and held only in memory.
pub(super) struct AppKey {
    app_id: u64,
    key: EncodingKey,
}

impl AppKey {
    pub(super) fn new(app_id: u64, pem: &Secret) -> Result<Self, String> {
        // The parser's reason is dropped: nothing derived from the key bytes is shown.
        let key = EncodingKey::from_rsa_pem(pem.expose())
            .map_err(|_| "not an RSA private key in PEM form".to_owned())?;
        Ok(Self { app_id, key })
    }

    /// A JWT valid around `now`.
    pub(super) fn sign(&self, now: SystemTime) -> Result<Token, String> {
        let since_epoch = now
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()
            .and_then(|now| now.checked_sub(BACKDATE).map(|iat| (iat, now + LIFETIME)));
        let (iat, exp) = since_epoch.ok_or("the system clock is set before 1970")?;
        let claims = Claims {
            iat: iat.as_secs(),
            exp: exp.as_secs(),
            iss: self.app_id.to_string(),
        };
        jsonwebtoken::encode(&Header::new(Algorithm::RS256), &claims, &self.key)
            .map(Token::new)
            .map_err(|error| format!("cannot sign the app JWT: {error}"))
    }
}

/// A throwaway RSA key pair, generated so that no key material is ever committed.
#[cfg(test)]
pub(super) mod test_key {
    use aws_lc_rs::encoding::{AsDer, Pkcs8V1Der};
    use aws_lc_rs::rsa::{KeyPair, KeySize};
    use aws_lc_rs::signature::KeyPair as _;

    use super::Secret;

    pub(in super::super) struct TestKey {
        pub(in super::super) pem: Secret,
        pub(in super::super) public_der: Vec<u8>,
    }

    pub(in super::super) fn generate() -> TestKey {
        let pair = KeyPair::generate(KeySize::Rsa2048).expect("generates a key");
        let der: Pkcs8V1Der = pair.as_der().expect("encodes the key");
        let label = "PRIVATE KEY";
        let body = base64(der.as_ref());
        let pem = format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n");
        TestKey {
            pem: Secret::new(pem.into_bytes()),
            public_der: pair.public_key().as_ref().to_vec(),
        }
    }

    fn base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut text = String::new();
        for chunk in bytes.chunks(3) {
            let group = (0..3).fold(0, |group, i| {
                group << 8 | u32::from(chunk.get(i).copied().unwrap_or(0))
            });
            for i in 0..4 {
                let sextet = (group >> (18 - 6 * i)) as usize & 63;
                let is_data = i <= chunk.len();
                text.push(if is_data {
                    ALPHABET[sextet].into()
                } else {
                    '='
                });
            }
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use jsonwebtoken::{DecodingKey, Validation};

    use super::*;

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
        let decoded = jsonwebtoken::decode::<Claims>(jwt.expose(), &public, &validation)
            .expect("signed by this key");
        assert_eq!(
            decoded.claims,
            Claims {
                iat: NOW - 60,
                exp: NOW + 540,
                iss: APP_ID.to_string(),
            }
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
}
