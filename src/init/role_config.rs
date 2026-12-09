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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Provider;
    use crate::init::temp_dir::TempDir;
    use crate::secrets::{MemoryStore, Secret};

    const OTHER_ROLE: &str = "[roles.implementer]\nprovider = \"github\"\napp_id = 2\n\
        slug = \"myname-implementer\"\nbot_user_id = 20\n";

    fn reviewer() -> Role {
        Role {
            provider: Provider::Github,
            app_id: 1,
            slug: "myname-reviewer".to_owned(),
            bot_user_id: 10,
        }
    }

    #[test]
    fn a_missing_config_file_is_an_empty_config() {
        let dir = TempDir::new();
        assert_eq!(load_config(&dir.config()).unwrap().role_names().count(), 0);
    }

    #[test]
    fn an_unreadable_config_file_is_an_error_not_an_empty_config() {
        let dir = TempDir::new();
        std::fs::write(dir.config(), "roles = [").unwrap();
        assert!(load_config(&dir.config()).unwrap_err().contains("invalid"));
    }

    #[test]
    fn a_configured_role_is_refused_even_when_this_version_cannot_read_it() {
        let dir = TempDir::new();
        std::fs::write(dir.config(), "[roles.reviewer]\nprovider = \"gitlab\"\n").unwrap();
        let config = load_config(&dir.config()).unwrap();
        assert!(refuse_configured("reviewer", &config).is_err());
        assert!(refuse_configured("implementer", &config).is_ok());
    }

    #[test]
    fn a_stored_key_is_refused() {
        let keys = MemoryStore::default();
        assert!(refuse_stored("reviewer", &keys).is_ok());
        keys.set("reviewer", &Secret::new(b"not-a-real-key".to_vec()))
            .unwrap();
        assert!(
            refuse_stored("reviewer", &keys)
                .unwrap_err()
                .contains("already has a key")
        );
    }

    #[test]
    fn writing_a_role_keeps_the_others() {
        let dir = TempDir::new();
        std::fs::write(dir.config(), OTHER_ROLE).unwrap();
        write_role("reviewer", &reviewer(), &dir.config()).unwrap();
        let config = Config::load(&dir.config()).unwrap();
        assert_eq!(config.role("reviewer"), Ok(reviewer()));
        assert_eq!(config.role("implementer").unwrap().bot_user_id, 20);
    }

    #[test]
    fn writing_a_role_that_appeared_meanwhile_is_refused_and_leaves_it() {
        let dir = TempDir::new();
        std::fs::write(dir.config(), OTHER_ROLE).unwrap();
        let error = write_role("implementer", &reviewer(), &dir.config()).unwrap_err();
        assert!(error.contains("already in the config file"), "{error}");
        let config = Config::load(&dir.config()).unwrap();
        assert_eq!(config.role("implementer").unwrap().app_id, 2);
    }

    #[test]
    fn writing_creates_the_directory_of_a_first_config() {
        let dir = TempDir::new();
        let path = dir.0.join("nested").join("config.toml");
        write_role("reviewer", &reviewer(), &path).unwrap();
        assert_eq!(
            Config::load(&path).unwrap().role("reviewer"),
            Ok(reviewer())
        );
    }
}
