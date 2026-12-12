//! The role entry of the config file and the keyring slot of a role, as `init` needs
//! them: read, refuse to replace, and add.

use std::path::Path;

use crate::config::{Config, Role};
use crate::secrets::SecretStore;

/// The config file, or an empty one when `init` is the first thing run.
pub(super) fn load_config(path: &Path) -> Result<Config, String> {
    let exists = path
        .try_exists()
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if exists {
        Config::load(path)
    } else {
        Ok(Config::default())
    }
}

/// Refuses a configured role, so `init` never replaces a working identity.
pub(super) fn refuse_configured(role_name: &str, config: &Config) -> Result<(), String> {
    if config.role_names().any(|name| name == role_name) {
        return Err(format!(
            "role `{role_name}` is already in the config file; remove it first to create \
             the app again"
        ));
    }
    Ok(())
}

/// Refuses a stored key, which the keyring would silently overwrite.
pub(super) fn refuse_stored(role_name: &str, keys: &impl SecretStore) -> Result<(), String> {
    if keys.contains(role_name)? {
        return Err(format!(
            "the OS keyring already has a key for role `{role_name}`; delete it first to \
             create the app again"
        ));
    }
    Ok(())
}

/// Adds the role to the file as it is now, since it may have changed while the person
/// was in the browser.
pub(super) fn write_role(role_name: &str, role: &Role, path: &Path) -> Result<(), String> {
    let mut config = load_config(path)?;
    refuse_configured(role_name, &config)?;
    config.set_role(role_name, role)?;
    config.save(path)
}
