//! Role configuration (D2).

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The only provider supported in v0.1 (D2), as spelled in the config file.
const GITHUB_PROVIDER: &str = "github";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Provider {
    Github,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Role {
    pub(crate) provider: Provider,
    pub(crate) app_id: u64,
    pub(crate) slug: String,
    pub(crate) bot_user_id: u64,
}

impl Role {
    /// The commit trailer that credits this role's bot (D4).
    pub(crate) fn co_author_trailer(&self) -> String {
        let Self {
            slug, bot_user_id, ..
        } = self;
        format!("Co-authored-by: {slug}[bot] <{bot_user_id}+{slug}[bot]@users.noreply.github.com>")
    }
}

/// The config file. Roles stay raw tables until looked up, so one that this version
/// cannot read neither blocks the others nor gets lost on save.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Config {
    #[serde(default)]
    roles: BTreeMap<String, toml::Table>,
}

impl Config {
    pub(crate) fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => format!(
                "no config file at {}; add a [roles.<name>] section there",
                path.display()
            ),
            _ => format!("cannot read {}: {error}", path.display()),
        })?;
        toml::from_str(&text).map_err(|error| format!("invalid {}: {error}", path.display()))
    }

    pub(crate) fn role(&self, name: &str) -> Result<Role, String> {
        let table = self.roles.get(name).ok_or_else(|| {
            let configured = self.roles.keys().map(String::as_str).collect::<Vec<_>>();
            let listed = if configured.is_empty() {
                "none".to_owned()
            } else {
                configured.join(", ")
            };
            format!("unknown role `{name}` (configured: {listed})")
        })?;
        // Checked first: another provider's role need not have GitHub's fields.
        if let Some(provider) = table.get("provider").and_then(toml::Value::as_str)
            && provider != GITHUB_PROVIDER
        {
            return Err(format!(
                "role `{name}` uses unsupported provider `{provider}` \
                 (supported: {GITHUB_PROVIDER})"
            ));
        }
        table.clone().try_into().map_err(|error: toml::de::Error| {
            // The caller appends to this, and the parser ends its text with a newline.
            format!("invalid role `{name}`: {}", error.to_string().trim_end())
        })
    }
}

/// `~/.config/rolane/config.toml` on every platform.
pub(crate) fn default_path() -> Result<PathBuf, String> {
    // A relative home would read a config out of the current directory.
    let home = std::env::home_dir()
        .filter(|home| home.is_absolute())
        .ok_or("cannot determine the home directory")?;
    Ok(home.join(".config").join("rolane").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    const TWO_ROLES: &str = r#"
[roles.implementer]
provider = "github"
app_id = 234567
slug = "myname-implementer"
bot_user_id = 234567890

[roles.planner]
provider = "gitlab"
token_name = "planner"
"#;

    /// A directory under the system temp dir, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let unique = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("rolane-test-{}-{unique}", std::process::id());
            let path = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&path).expect("creates temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn config(text: &str) -> Config {
        let dir = TempDir::new();
        let path = dir.0.join("config.toml");
        std::fs::write(&path, text).expect("writes config");
        Config::load(&path).expect("loads")
    }

    fn implementer() -> Role {
        Role {
            provider: Provider::Github,
            app_id: 234567,
            slug: "myname-implementer".into(),
            bot_user_id: 234567890,
        }
    }

    #[test]
    fn loads_a_role() {
        assert_eq!(config(TWO_ROLES).role("implementer"), Ok(implementer()));
    }

    #[test]
    fn missing_file_error_names_the_path() {
        let dir = TempDir::new();
        let path = dir.0.join("config.toml");
        let error = Config::load(&path).unwrap_err();
        assert!(error.contains("no config file"), "{error}");
        assert!(error.contains(&path.display().to_string()), "{error}");
    }

    #[test]
    fn parse_error_names_the_path_and_line() {
        let dir = TempDir::new();
        let path = dir.0.join("config.toml");
        std::fs::write(&path, "[roles.reviewer]\nslug = \n").unwrap();
        let error = Config::load(&path).unwrap_err();
        assert!(error.contains(&path.display().to_string()), "{error}");
        assert!(error.contains("line 2"), "{error}");
    }

    #[test]
    fn unknown_role_error_lists_configured_roles() {
        let error = config(TWO_ROLES).role("reviewer").unwrap_err();
        assert_eq!(
            error,
            "unknown role `reviewer` (configured: implementer, planner)"
        );
    }

    #[test]
    fn unsupported_provider_is_reported() {
        let error = config(TWO_ROLES).role("planner").unwrap_err();
        assert_eq!(
            error,
            "role `planner` uses unsupported provider `gitlab` (supported: github)"
        );
    }

    #[test]
    fn incomplete_role_error_names_the_missing_field() {
        let error = config("[roles.reviewer]\nprovider = \"github\"\n")
            .role("reviewer")
            .unwrap_err();
        assert!(error.contains("role `reviewer`"), "{error}");
        assert!(error.contains("app_id"), "{error}");
        assert_eq!(error, error.trim_end());
    }

    #[test]
    fn co_author_trailer_is_exact() {
        assert_eq!(
            implementer().co_author_trailer(),
            "Co-authored-by: myname-implementer[bot] \
             <234567890+myname-implementer[bot]@users.noreply.github.com>"
        );
    }
}
