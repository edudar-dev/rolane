//! Finding the local clone of a repository under the configured root folders.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::{DetectedRepo, Repo};

/// The clone of `repo` directly inside one of `roots`, told by its `origin` and not by
/// its folder name. `origin_of` reads a clone's `origin`. None or several is an error.
pub fn find_clone(
    repo: &Repo,
    roots: &[PathBuf],
    origin_of: impl Fn(&Path) -> Result<DetectedRepo, String>,
) -> Result<PathBuf, String> {
    if roots.is_empty() {
        return Err(
            "no `code_roots` are configured; list the folders that hold your clones, for \
             example `code_roots = [\"~/code\"]` at the top of the config file"
                .to_owned(),
        );
    }
    let mut found = Vec::new();
    let mut unread = Vec::new();
    for folder in clones_in(roots)? {
        match origin_of(&folder) {
            Ok(origin) if is_on_github(&origin, repo) => found.push(folder),
            Ok(_) => {}
            // A clone without a usable origin is normal, so it matters only if none matches.
            Err(_) => unread.push(folder),
        }
    }
    let Repo { owner, name } = repo;
    match found.as_slice() {
        [clone] => Ok(clone.clone()),
        [] => Err(format!(
            "no clone of {owner}/{name} in {}{}",
            listed(roots),
            skipped(&unread)
        )),
        _ => Err(format!(
            "several clones of {owner}/{name}: {}; keep one of them in `code_roots`",
            listed(&found)
        )),
    }
}

/// The folders of the clones in the roots whose `origin` is on GitHub.
pub fn github_folders(
    roots: &[PathBuf],
    origin_of: impl Fn(&Path) -> Result<DetectedRepo, String>,
) -> Result<Vec<PathBuf>, String> {
    let (mut folders, mut unread) = (Vec::new(), Vec::new());
    for folder in clones_in(roots)? {
        match origin_of(&folder) {
            Ok(origin) if origin.clone().for_github().is_ok() => folders.push(folder),
            Ok(_) => {}
            Err(_) => unread.push(folder),
        }
    }
    // As for `find_clone`, unread clones matter only when nothing else is there.
    if folders.is_empty() && !unread.is_empty() {
        return Err(format!(
            "no clone of a GitHub repository in {}{}",
            listed(roots),
            skipped(&unread)
        ));
    }
    Ok(folders)
}

/// The GitHub repositories with a clone in the roots, and what stands in the way: roots
/// that cannot be read and, when nothing is found, why that may be.
pub fn repositories(
    roots: &[PathBuf],
    origin_of: impl Fn(&Path) -> Result<DetectedRepo, String>,
) -> (Vec<Repo>, Vec<String>) {
    let mut repositories = BTreeMap::new();
    let mut troubles = Vec::new();
    let mut unread = Vec::new();
    // Root by root, so that one that cannot be read does not hide the others.
    for root in roots {
        let clones = match clones_in(std::slice::from_ref(root)) {
            Ok(clones) => clones,
            Err(error) => {
                troubles.push(error);
                continue;
            }
        };
        for folder in clones {
            match origin_of(&folder) {
                Ok(origin) => {
                    // A clone from another forge is not one to watch.
                    if let Ok(repo) = origin.for_github() {
                        let key = format!("{}/{}", repo.owner, repo.name).to_ascii_lowercase();
                        repositories.entry(key).or_insert(repo);
                    }
                }
                Err(_) => unread.push(folder),
            }
        }
    }
    // As for `find_clone`, unread clones matter only when nothing else is there.
    if repositories.is_empty() {
        troubles.push(format!(
            "nothing to watch: no clone of a GitHub repository in {}{}",
            listed(roots),
            skipped(&unread)
        ));
    }
    (repositories.into_values().collect(), troubles)
}

/// A note naming the clones whose `origin` could not be read, if there are any.
fn skipped(unread: &[PathBuf]) -> String {
    if unread.is_empty() {
        return String::new();
    }
    format!(
        " (no usable origin in: {}; run `git remote get-url origin` there to see why)",
        listed(unread)
    )
}

/// Every clone in the roots, once each even when roots repeat or link to each other. A
/// linked worktree has a `.git` file instead of a folder and belongs to its clone. Resolved
/// paths only tell clones apart: on Windows they have a form many programs do not take.
fn clones_in(roots: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut clones = BTreeMap::new();
    for root in roots {
        let unreadable = |error| format!("cannot read `{}`: {error}", root.display());
        for entry in root.read_dir().map_err(unreadable)? {
            let folder = entry.map_err(unreadable)?.path();
            if folder.join(".git").is_dir() {
                let resolved = folder.canonicalize().map_err(unreadable)?;
                clones.entry(resolved).or_insert(folder);
            }
        }
    }
    Ok(clones.into_values().collect())
}

fn is_on_github(origin: &DetectedRepo, repo: &Repo) -> bool {
    origin.clone().for_github().is_ok_and(|origin| {
        origin.owner.eq_ignore_ascii_case(&repo.owner)
            && origin.name.eq_ignore_ascii_case(&repo.name)
    })
}

fn listed(folders: &[PathBuf]) -> String {
    let folders = folders.iter().map(|folder| folder.display().to_string());
    folders.collect::<Vec<_>>().join(", ")
}
