use super::config::{DetectedRepo, Repo, origin};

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
    assert!(error.contains("--repo"), "{error}");
    assert!(!error.contains("my-org"), "{error}");
}

#[test]
fn unknown_hosts_and_ssh_aliases_ask_for_repo() {
    for url in [
        "github-alias:my-org/widget.rs",
        "https://git.example.com/my-org/widget.rs",
        "https://github.com.example.com/my-org/widget.rs",
        "https://example.com:github.com@example.org/my-org/widget.rs",
    ] {
        let error = from_origin(url).unwrap_err();
        assert!(error.contains("recognised provider"), "{url}: {error}");
        assert!(error.contains("--repo"), "{url}: {error}");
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
        assert!(error.contains("--repo"), "{url}: {error}");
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
