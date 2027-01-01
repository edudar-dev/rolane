//! Role configuration (D2) and repository detection.

pub mod origin;

use origin::resolve_repo;

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// The only provider supported in v0.1 (D2), as spelled in the config file.
const GITHUB_PROVIDER: &str = "github";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Github,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Role {
    pub provider: Provider,
    pub app_id: u64,
    pub slug: String,
    pub bot_user_id: u64,
}

impl Role {
    /// The commit trailer that credits this role's bot (D4).
    pub fn co_author_trailer(&self) -> String {
        let Self {
            slug, bot_user_id, ..
        } = self;
        format!("Co-authored-by: {slug}[bot] <{bot_user_id}+{slug}[bot]@users.noreply.github.com>")
    }
}

/// The config file. Roles stay raw tables until looked up, so one that this version
/// cannot read neither blocks the others nor gets lost on save.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    code_roots: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    maintainer: Option<String>,
    #[serde(default)]
    roles: BTreeMap<String, toml::Table>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => format!(
                "no config file at {}; create it with the [roles.<name>] sections or `code_roots` \
                 that the command needs",
                path.display()
            ),
            _ => format!("cannot read {}: {error}", path.display()),
        })?;
        toml::from_str(&text).map_err(|error| format!("invalid {}: {error}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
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

    /// The GitHub login whose comments `watch` acts on.
    pub fn maintainer(&self) -> Result<&str, String> {
        // A login has no spaces, `@` or `[bot]`, and a bot's comments never count.
        let is_login = |login: &&str| {
            !login.is_empty()
                && login
                    .chars()
                    // Enterprise Managed Users have an underscore.
                    .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        };
        self.maintainer.as_deref().filter(is_login).ok_or_else(|| {
            "no usable `maintainer` is configured; add `maintainer = \"<login>\"` with your \
             GitHub login at the top of the config file, above the roles"
                .to_owned()
        })
    }

    /// The folders that hold local clones, with a leading `~` standing for `home`.
    pub fn code_roots(&self, home: &Path) -> Result<Vec<PathBuf>, String> {
        let absolute = |root: &PathBuf| match root.strip_prefix("~") {
            Ok(below) if below.as_os_str().is_empty() => Ok(home.to_owned()),
            Ok(below) => Ok(home.join(below)),
            // A relative root would depend on where the command is run.
            Err(_) if root.is_relative() => Err(format!(
                "`code_roots` needs absolute folders or ones below `~`, got `{}`",
                root.display()
            )),
            Err(_) => Ok(root.clone()),
        };
        self.code_roots.iter().map(absolute).collect()
    }

    /// Every configured role name, sorted, including roles this version cannot read.
    pub fn role_names(&self) -> impl Iterator<Item = &str> {
        self.roles.keys().map(String::as_str)
    }

    pub fn role(&self, name: &str) -> Result<Role, String> {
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

    pub fn set_role(&mut self, name: &str, role: &Role) -> Result<(), String> {
        let table = toml::Table::try_from(role)
            .map_err(|error| format!("cannot encode role `{name}`: {error}"))?;
        self.roles.insert(name.to_owned(), table);
        Ok(())
    }
}

/// `~/.config/rolane/config.toml` on every platform.
pub fn default_path() -> Result<PathBuf, String> {
    Ok(path_in(&home()?))
}

pub fn path_in(home: &Path) -> PathBuf {
    home.join(".config").join("rolane").join("config.toml")
}

pub fn home() -> Result<PathBuf, String> {
    // A relative home would read a config out of the current directory.
    std::env::home_dir()
        .filter(|home| home.is_absolute())
        .ok_or_else(|| "cannot determine the home directory".to_owned())
}

/// A forge repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub owner: String,
    pub name: String,
}

/// The hosted forge an `origin` URL points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteProvider {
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
pub struct DetectedRepo {
    repo: Repo,
    /// `None` for `--repo`, which names no host and so means the role's provider.
    remote_provider: Option<RemoteProvider>,
}

impl DetectedRepo {
    /// The repository, for a command that acts through a GitHub App.
    pub fn for_github(self) -> Result<Repo, String> {
        match self.remote_provider {
            None | Some(RemoteProvider::Github) => Ok(self.repo),
            Some(other) => Err(format!(
                "origin is on {}, but rolane works only with GitHub",
                other.display_name()
            )),
        }
    }
}

/// The GitHub repository for a command that takes `--repo`: the one it names, or the
/// `origin` of the current directory.
pub fn detect_repo(repo_flag: Option<&str>) -> Result<Repo, String> {
    let repo = resolve_repo(repo_flag, || git_origin_url(Command::new("git")))
        .and_then(DetectedRepo::for_github);
    match repo_flag {
        Some(_) => repo,
        None => repo.map_err(|error| format!("{error}; pass --repo owner/repo")),
    }
}

/// The repository the `origin` of the clone in `folder` points at.
pub fn origin_of(folder: &Path) -> Result<DetectedRepo, String> {
    resolve_repo(None, || git_origin_url(clone_command("git", folder)))
}

/// As [`origin_of`], finding `git` on `search_path`.
pub fn origin_of_searching(folder: &Path, search_path: &OsStr) -> Result<DetectedRepo, String> {
    let mut git = clone_command("git", folder);
    git.env("PATH", search_path);
    resolve_repo(None, || git_origin_url(git))
}

/// The top folder of the clone or worktree the current directory is in.
pub fn current_clone() -> Result<PathBuf, String> {
    git_output(Command::new("git"), &["rev-parse", "--show-toplevel"])
        .map(|folder| PathBuf::from(folder.trim_end_matches(['\r', '\n'])))
        .map_err(|error| format!("cannot find the clone of the current directory: {error}"))
}

/// What points `git` at a repository other than the one in its working directory.
const REPOSITORY_VARS: [&str; 3] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR"];

/// `program` in the clone in `folder`, also when rolane was started where `git` had been
/// pointed at another repository, such as in a hook.
pub fn clone_command(program: &str, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(folder);
    for variable in REPOSITORY_VARS {
        command.env_remove(variable);
    }
    command
}

/// Names the program, and the folder it was to run in, which is often what is missing.
pub fn start_error(command: &Command, error: &std::io::Error) -> String {
    let program = command.get_program().display();
    let folder = command.get_current_dir();
    let place = folder.map_or(String::new(), |folder| format!(" in {}", folder.display()));
    format!("cannot start `{program}`{place}: {error}")
}

fn git_origin_url(git: Command) -> Result<String, String> {
    git_output(git, &["remote", "get-url", "origin"])
        .map_err(|error| format!("cannot read the origin remote ({error})"))
}

fn git_output(mut git: Command, args: &[&str]) -> Result<String, String> {
    let output = git
        .args(args)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(reason.trim().to_owned());
    }
    String::from_utf8(output.stdout).map_err(|_| "git did not answer with UTF-8".to_owned())
}
