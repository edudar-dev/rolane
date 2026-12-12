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
pub(super) mod test_key;
