//! Role configuration (D2) and repository detection.

pub(crate) mod origin;

use origin::resolve_repo;

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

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

    pub(crate) fn save(&self, path: &Path) -> Result<(), String> {
        let text =
            toml::to_string(self).map_err(|error| format!("cannot encode config: {error}"))?;
        let write = || {
            if let Some(directory) = path.parent() {
                std::fs::create_dir_all(directory)?;
            }
            std::fs::write(path, &text)
        };
        write().map_err(|error| format!("cannot write {}: {error}", path.display()))
    }

    /// Every configured role name, sorted, including roles this version cannot read.
    pub(crate) fn role_names(&self) -> impl Iterator<Item = &str> {
        self.roles.keys().map(String::as_str)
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

    pub(crate) fn set_role(&mut self, name: &str, role: &Role) -> Result<(), String> {
        let table = toml::Table::try_from(role)
            .map_err(|error| format!("cannot encode role `{name}`: {error}"))?;
        self.roles.insert(name.to_owned(), table);
        Ok(())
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

/// A forge repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Repo {
    pub(crate) owner: String,
    pub(crate) name: String,
}

/// The hosted forge an `origin` URL points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteProvider {
    Github,
    Gitlab,
    Bitbucket,
    Codeberg,
}

impl RemoteProvider {
    /// Only the providers' public hosts are known; SSH aliases cannot be told apart.
    fn from_host(host: &str) -> Option<Self> {
        match host.to_ascii_lowercase().as_str() {
            "github.com" | "ssh.github.com" => Some(Self::Github),
            "gitlab.com" => Some(Self::Gitlab),
            "bitbucket.org" => Some(Self::Bitbucket),
            "codeberg.org" => Some(Self::Codeberg),
            _ => None,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Github => "GitHub",
            Self::Gitlab => "GitLab",
            Self::Bitbucket => "Bitbucket",
            Self::Codeberg => "Codeberg",
        }
    }
}

/// A repository and, when it came from `origin`, the provider that hosts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DetectedRepo {
    repo: Repo,
    /// `None` for `--repo`, which names no host and so means the role's provider.
    remote_provider: Option<RemoteProvider>,
}

impl DetectedRepo {
    /// The repository, for a command that acts through a GitHub App.
    pub(crate) fn for_github(self) -> Result<Repo, String> {
        match self.remote_provider {
            None | Some(RemoteProvider::Github) => Ok(self.repo),
            Some(other) => Err(format!(
                "origin is on {}, but roles act through GitHub Apps; \
                 pass --repo owner/repo for a GitHub repository",
                other.display_name()
            )),
        }
    }
}

/// The repository for a command: `--repo`, or the `origin` of the current directory.
pub(crate) fn detect_repo(repo_flag: Option<&str>) -> Result<DetectedRepo, String> {
    resolve_repo(repo_flag, git_origin_url)
}

fn git_origin_url() -> Result<String, String> {
    let output = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "cannot read the origin remote ({}); pass --repo owner/repo",
            reason.trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|_| "the origin URL is not UTF-8".to_owned())
}
