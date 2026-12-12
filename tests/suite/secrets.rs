use crate::support::memory_store::MemoryStore;
use rolane::secrets::{Secret, SecretStore, keyring_error::describe};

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
