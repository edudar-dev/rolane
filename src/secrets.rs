//! Private key storage (D6): keys live only in the OS keyring.

pub(crate) mod keyring_error;

use std::fmt;

use keyring_error::describe;

/// Keyring service name; the account is the role name (D6).
const SERVICE: &str = "rolane";

/// Private key bytes. `Debug` is redacted so a key cannot reach logs or messages.
pub(crate) struct Secret(Vec<u8>);

impl Secret {
    pub(crate) fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub(crate) fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(<redacted>)")
    }
}

/// Stores one private key per role.
pub(crate) trait SecretStore {
    /// A role without a stored key is an error, never an empty key.
    fn get(&self, role: &str) -> Result<Secret, String>;
    /// Whether a key is stored, so `init` can refuse to replace one. Any failure other
    /// than a missing entry is an error: it must not be read as "nothing there".
    fn contains(&self, role: &str) -> Result<bool, String>;
    fn set(&self, role: &str, secret: &Secret) -> Result<(), String>;
}

/// The OS keyring (D6). Uses the byte-valued calls because a PEM stored as a UTF-16
/// password would exceed the Windows credential size limit.
pub(crate) struct KeyringStore;

impl SecretStore for KeyringStore {
    fn get(&self, role: &str) -> Result<Secret, String> {
        keyring::Entry::new(SERVICE, role)
            .and_then(|entry| entry.get_secret())
            .map(Secret::new)
            .map_err(|error| describe(role, &error, keyring::Entry::store_status()))
    }

    fn contains(&self, role: &str) -> Result<bool, String> {
        match keyring::Entry::new(SERVICE, role).and_then(|entry| entry.get_secret()) {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(error) => Err(describe(role, &error, keyring::Entry::store_status())),
        }
    }

    fn set(&self, role: &str, secret: &Secret) -> Result<(), String> {
        keyring::Entry::new(SERVICE, role)
            .and_then(|entry| entry.set_secret(secret.expose()))
            .map_err(|error| describe(role, &error, keyring::Entry::store_status()))
    }
}

fn missing_key(role: &str) -> String {
    format!(
        "no private key for role `{role}` in the OS keyring \
         (service `{SERVICE}`, account `{role}`)"
    )
}

#[cfg(test)]
mod memory;
#[cfg(test)]
pub(crate) use memory::MemoryStore;
