use crate::support::memory_store::MemoryStore;
use crate::support::temp_dir::TempDir;
use rolane::config::Provider;
use rolane::config::{Config, Role};
use rolane::init::role_config::*;
use rolane::secrets::{Secret, SecretStore};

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

#[test]
fn writing_a_role_keeps_the_code_roots() {
    let dir = TempDir::new();
    let root = dir.0.join("code");
    let setting = toml::Table::from_iter([(
        "code_roots".to_owned(),
        toml::Value::from(vec![root.display().to_string()]),
    )]);
    std::fs::write(dir.config(), setting.to_string()).unwrap();
    write_role("reviewer", &reviewer(), &dir.config()).unwrap();
    let config = Config::load(&dir.config()).unwrap();
    assert_eq!(config.code_roots(&dir.0), Ok(vec![root]));
}
