//! Resolve an explicit repository or a supplied origin URL.

use super::{DetectedRepo, RemoteProvider, Repo};

/// The repository named by `--repo`, otherwise the one the `origin` URL points at.
pub(crate) fn resolve_repo(
    repo_flag: Option<&str>,
    origin_url: impl FnOnce() -> Result<String, String>,
) -> Result<DetectedRepo, String> {
    match repo_flag {
        Some(flag) => parse_repo_path(flag)
            .map(|repo| DetectedRepo {
                repo,
                remote_provider: None,
            })
            .ok_or_else(|| format!("--repo must be owner/repo, got `{flag}`")),
        // Messages leave the URL out because it can embed credentials.
        None => parse_remote_url(origin_url()?.trim()),
    }
}

/// Accepts `https://`, `ssh://` and scp-like `[user@]host:path` remotes on a known
/// provider's host.
fn parse_remote_url(url: &str) -> Result<DetectedRepo, String> {
    let not_a_repo = || "origin is not an HTTPS or SSH owner/repo URL; pass --repo owner/repo";
    let (host, path) = match url.split_once("://") {
        Some(("https" | "ssh", rest)) => {
            let (authority, path) = rest.split_once('/').ok_or_else(not_a_repo)?;
            let host = authority
                .rsplit_once('@')
                .map_or(authority, |(_, host)| host);
            // Only a numeric suffix is a port.
            let host = match host.rsplit_once(':') {
                Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
                _ => host,
            };
            (host, path)
        }
        Some(_) => return Err(not_a_repo().to_owned()),
        None => {
            let (host, path) = url.split_once(':').ok_or_else(not_a_repo)?;
            // A slash means a local path; a single letter is a Windows drive.
            if host.len() < 2 || host.contains('/') {
                return Err(not_a_repo().to_owned());
            }
            let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
            (host, path.strip_prefix('/').unwrap_or(path))
        }
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    let repo = parse_repo_path(path.strip_suffix(".git").unwrap_or(path)).ok_or_else(not_a_repo)?;
    let remote_provider = RemoteProvider::from_host(host).ok_or(
        "origin is not on a recognised provider (github.com, gitlab.com, bitbucket.org, \
         codeberg.org); pass --repo owner/repo",
    )?;
    Ok(DetectedRepo {
        repo,
        remote_provider: Some(remote_provider),
    })
}

fn parse_repo_path(path: &str) -> Option<Repo> {
    // Both parts end up in API URLs, so only characters forge names can have pass.
    let is_name = |part: &str| {
        !matches!(part, "" | "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    let (owner, name) = path.split_once('/')?;
    (is_name(owner) && is_name(name)).then(|| Repo {
        owner: owner.to_owned(),
        name: name.to_owned(),
    })
}
