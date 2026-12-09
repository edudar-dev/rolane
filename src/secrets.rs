//! Private key storage (D6): keys live only in the OS keyring.

use std::fmt;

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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "`init` is wired in a later commit")
    )]
    fn contains(&self, role: &str) -> Result<bool, String>;
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "`init` is wired in a later commit")
    )]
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

fn describe(role: &str, error: &keyring::Error, store_status: &keyring::Result<()>) -> String {
    // keyring reports only that there is no store; why is in its status. The cause is
    // described like any other error, so secret bytes stay unformatted.
    if let keyring::Error::NoDefaultStore = error
        && let Err(cause) = store_status
    {
        return describe(role, cause, &Ok(()));
    }
    match error {
        keyring::Error::NoEntry => missing_key(role),
        // These variants carry the secret bytes, so nothing from them is formatted.
        keyring::Error::BadEncoding(_) | keyring::Error::BadDataFormat(..) => {
            format!("the OS keyring entry for role `{role}` is unreadable")
        }
        other => format!("OS keyring error for role `{role}`: {other}"),
    }
}

/// In-memory test double.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct MemoryStore(std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>>);

#[cfg(test)]
impl SecretStore for MemoryStore {
    fn get(&self, role: &str) -> Result<Secret, String> {
        let keys = self.0.borrow();
        let key = keys.get(role).ok_or_else(|| missing_key(role))?;
        Ok(Secret::new(key.clone()))
    }

    fn contains(&self, role: &str) -> Result<bool, String> {
        Ok(self.0.borrow().contains_key(role))
    }

    fn set(&self, role: &str, secret: &Secret) -> Result<(), String> {
        let key = secret.expose().to_vec();
        self.0.borrow_mut().insert(role.to_owned(), key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE_KEY: &[u8] = b"not-a-real-key";

    #[test]
    fn memory_store_keeps_one_key_per_role() {
        let store = MemoryStore::default();
        store
            .set("reviewer", &Secret::new(FAKE_KEY.to_vec()))
            .unwrap();
        assert_eq!(store.get("reviewer").unwrap().expose(), FAKE_KEY);
        let error = store.get("implementer").unwrap_err();
        assert!(error.contains("no private key"), "{error}");
    }

    #[test]
    fn memory_store_reports_whether_a_key_is_stored() {
        let store = MemoryStore::default();
        assert_eq!(store.contains("reviewer"), Ok(false));
        store
            .set("reviewer", &Secret::new(FAKE_KEY.to_vec()))
            .unwrap();
        assert_eq!(store.contains("reviewer"), Ok(true));
        assert_eq!(store.contains("implementer"), Ok(false));
    }

    #[test]
    fn secret_debug_is_redacted() {
        let secret = Secret::new(FAKE_KEY.to_vec());
        assert_eq!(format!("{secret:?}"), "Secret(<redacted>)");
    }

    #[test]
    fn missing_entry_error_names_service_and_account() {
        assert_eq!(
            describe("reviewer", &keyring::Error::NoEntry, &Ok(())),
            "no private key for role `reviewer` in the OS keyring \
             (service `rolane`, account `reviewer`)"
        );
    }

    #[test]
    fn errors_carrying_secret_bytes_are_described_without_them() {
        let bytes = FAKE_KEY.to_vec();
        for error in [
            keyring::Error::BadEncoding(bytes.clone()),
            keyring::Error::BadDataFormat(bytes.clone(), "not-a-real-key".into()),
        ] {
            let direct = describe("reviewer", &error, &Ok(()));
            let status = Err(error);
            let as_cause = describe("reviewer", &keyring::Error::NoDefaultStore, &status);
            for message in [direct, as_cause] {
                assert!(message.contains("unreadable"), "{message}");
                assert!(!message.contains("not-a-real-key"), "{message}");
                assert!(!message.contains(&format!("{}, {}", bytes[0], bytes[1])));
            }
        }
    }

    #[test]
    fn other_keyring_errors_keep_their_cause() {
        let error = keyring::Error::NoStorageAccess("keychain is locked".into());
        let message = describe("reviewer", &error, &Ok(()));
        assert!(message.contains("keychain is locked"), "{message}");
    }

    #[test]
    fn unavailable_store_error_reports_why_it_failed_to_open() {
        let status = Err(keyring::Error::PlatformFailure("no secret service".into()));
        let message = describe("reviewer", &keyring::Error::NoDefaultStore, &status);
        assert!(message.contains("no secret service"), "{message}");
    }
}
