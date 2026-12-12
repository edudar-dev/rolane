use rolane::secrets::{Secret, SecretStore, keyring_error};

/// In-memory test double.
#[derive(Default)]
pub(crate) struct MemoryStore(std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>>);

impl SecretStore for MemoryStore {
    fn get(&self, role: &str) -> Result<Secret, String> {
        let keys = self.0.borrow();
        let key = keys
            .get(role)
            .ok_or_else(|| keyring_error::describe(role, &keyring::Error::NoEntry, &Ok(())))?;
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
