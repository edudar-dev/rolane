use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rolane::config::{
    Config, DetectedRepo, Provider, Repo, Role, clone_command, origin, origin_of,
};

fn from_origin(url: &str) -> Result<DetectedRepo, String> {
    origin::resolve_repo(None, || Ok(url.to_owned()))
}

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget.rs".into(),
    }
}

#[test]
fn parses_https_and_ssh_origin_urls_on_github() {
    for url in [
        "https://github.com/my-org/widget.rs",
        "https://github.com/my-org/widget.rs.git",
        "https://github.com/my-org/widget.rs/",
        "https://user:secret@github.com/my-org/widget.rs.git",
        "https://GitHub.com/my-org/widget.rs",
        "git@github.com:my-org/widget.rs.git",
        "ssh://git@github.com/my-org/widget.rs.git",
        "ssh://git@ssh.github.com:443/my-org/widget.rs.git\n",
    ] {
        let detected = from_origin(url).unwrap_or_else(|error| panic!("{url}: {error}"));
        assert_eq!(detected.for_github(), Ok(widget()), "{url}");
    }
}

#[test]
fn records_the_other_known_providers() {
    for (url, provider) in [
        ("https://gitlab.com/my-org/widget.rs.git", "GitLab"),
        ("git@gitlab.com:my-org/widget.rs.git", "GitLab"),
        ("https://bitbucket.org/my-org/widget.rs", "Bitbucket"),
        ("ssh://git@bitbucket.org/my-org/widget.rs", "Bitbucket"),
        ("https://codeberg.org/my-org/widget.rs", "Codeberg"),
        ("git@codeberg.org:my-org/widget.rs.git", "Codeberg"),
    ] {
        let detected = from_origin(url).unwrap_or_else(|error| panic!("{url}: {error}"));
        let error = detected.for_github().unwrap_err();
        assert!(error.contains(provider), "{url}: {error}");
    }
}

#[test]
fn github_commands_refuse_other_providers_by_name() {
    let error = from_origin("https://gitlab.com/my-org/widget.rs")
        .unwrap()
        .for_github()
        .unwrap_err();
    assert!(error.contains("GitLab"), "{error}");
    assert!(!error.contains("my-org"), "{error}");
}

#[test]
fn unknown_hosts_and_ssh_aliases_are_refused() {
    for url in [
        "github-alias:my-org/widget.rs",
        "https://git.example.com/my-org/widget.rs",
        "https://github.com.example.com/my-org/widget.rs",
        "https://example.com:github.com@example.org/my-org/widget.rs",
    ] {
        let error = from_origin(url).unwrap_err();
        assert!(error.contains("recognised provider"), "{url}: {error}");
        assert!(!error.contains("example"), "{url}: {error}");
    }
}

#[test]
fn rejects_other_urls_without_echoing_them() {
    for url in [
        "/srv/git/secret/repo",
        "../secret/repo",
        "C:/secret/repo",
        "file:///secret/repo",
        "http://github.com/secret/repo",
        "https://github.com/secret",
        "https://user:secret@github.com/a/b/c",
        "git@github.com:secret/..",
    ] {
        let error = from_origin(url).unwrap_err();
        assert!(error.contains("HTTPS or SSH"), "{url}: {error}");
        assert!(!error.contains("secret"), "{url}: {error}");
    }
}

#[test]
fn repo_flag_overrides_origin_without_reading_it() {
    let detected = origin::resolve_repo(Some("my-org/widget.rs"), || panic!("must not run git"));
    // No host was named, so any role's provider applies.
    assert_eq!(detected.unwrap().for_github(), Ok(widget()));
}

#[test]
fn repo_flag_must_be_owner_and_name() {
    for flag in ["widget", "a/b/c", "/b", "a/", "a b/c", "a/.."] {
        let error = origin::resolve_repo(Some(flag), || Ok(String::new())).unwrap_err();
        assert!(error.contains("owner/repo"), "{flag}: {error}");
    }
}

#[test]
fn origin_lookup_failure_is_propagated() {
    let error = origin::resolve_repo(None, || Err("no origin".into())).unwrap_err();
    assert_eq!(error, "no origin");
}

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
fn save_then_load_keeps_new_and_existing_roles() {
    let dir = TempDir::new();
    let path = dir.0.join("nested").join("config.toml");
    let mut saved = config(TWO_ROLES);
    let reviewer = Role {
        slug: "myname-reviewer".into(),
        ..implementer()
    };
    saved.set_role("reviewer", &reviewer).unwrap();
    saved.save(&path).unwrap();

    let loaded = Config::load(&path).unwrap();
    assert_eq!(loaded.role("reviewer"), Ok(reviewer));
    assert_eq!(loaded.role("implementer"), Ok(implementer()));
    assert_eq!(
        loaded.role_names().collect::<Vec<_>>(),
        ["implementer", "planner", "reviewer"]
    );
    let saved_text = std::fs::read_to_string(&path).unwrap();
    let value: toml::Value = toml::from_str(&saved_text).unwrap();
    assert_eq!(
        value["roles"]["planner"]["token_name"].as_str(),
        Some("planner")
    );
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

#[test]
fn a_missing_config_file_error_names_both_settings() {
    let error = Config::load(Path::new("no-such-folder/config.toml")).unwrap_err();
    assert!(error.contains("[roles.<name>]"), "{error}");
    assert!(error.contains("code_roots"), "{error}");
}

#[test]
fn code_roots_may_start_at_the_home_folder_and_must_not_be_relative() {
    let home = std::env::temp_dir();
    let roots = |text: &str| {
        let config: Config = toml::from_str(text).expect("valid config");
        config.code_roots(&home)
    };
    assert_eq!(roots(""), Ok(vec![]));
    assert_eq!(
        roots("code_roots = [\"~/code\", \"~\"]"),
        Ok(vec![home.join("code"), home.clone()])
    );
    let error = roots("code_roots = [\"code\"]").unwrap_err();
    assert!(error.contains("`code`"), "{error}");
}

#[test]
fn a_clone_is_read_by_folder_whatever_repository_git_was_pointed_at() {
    let git = clone_command("git", Path::new("widget-clone"));
    assert_eq!(git.get_current_dir(), Some(Path::new("widget-clone")));
    let removed = git
        .get_envs()
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| name.to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(removed, ["GIT_COMMON_DIR", "GIT_DIR", "GIT_WORK_TREE"]);
}

#[test]
fn reads_the_origin_of_a_real_clone() {
    let clone = TempDir::new();
    let url = "https://github.com/my-org/widget.rs";
    for args in [&["init", "--quiet"][..], &["remote", "add", "origin", url]] {
        assert!(
            clone_command("git", &clone.0)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    assert_eq!(origin_of(&clone.0).unwrap().for_github(), Ok(widget()));
}

#[test]
fn the_maintainer_is_a_login_at_the_top_of_the_file_and_survives_a_save() {
    let dir = TempDir::new();
    let path = dir.0.join("config.toml");
    let saved = config(&format!("maintainer = \"octocat\"\n{TWO_ROLES}"));
    saved.save(&path).unwrap();
    assert_eq!(Config::load(&path).unwrap().maintainer(), Ok("octocat"));
}

#[test]
fn a_managed_users_login_with_an_underscore_is_a_maintainer() {
    let config = config("maintainer = \"octocat_corp\"");
    assert_eq!(config.maintainer(), Ok("octocat_corp"));
}

#[test]
fn a_missing_or_unusable_maintainer_says_what_to_add() {
    for text in [
        "",
        "maintainer = \"\"",
        "maintainer = \"@octocat\"",
        "maintainer = \"myname-implementer[bot]\"",
        "maintainer = \"two names\"",
    ] {
        let error = config(text).maintainer().map(str::to_owned).unwrap_err();
        assert!(
            error.contains("maintainer = \"<login>\""),
            "{text}: {error}"
        );
    }
}
