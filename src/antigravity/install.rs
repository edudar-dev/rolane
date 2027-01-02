//! Declaring rolane's sidecar to the Antigravity app, and taking that away. The app runs it
//! only once the maintainer turns it on, after seeing what it asks for.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::setup::{self, DENY_RULES};

/// The browser agent needs a separate grant to navigate to the issue.
const ISSUE_GRANTS: [&str; 2] = ["read_url(github.com)", "execute_url(github.com)"];

/// How the app is to run rolane.
#[derive(Debug, Clone, Copy)]
pub struct Launch<'a> {
    pub program: &'a str,
    /// Folders to find `git` in, since the app's `PATH` may not hold it.
    pub search_path: &'a str,
}

/// What the sidecar's conversations may do: read the issue and the `clones`.
pub fn grants(clones: &[PathBuf]) -> Result<Vec<String>, String> {
    if clones.is_empty() {
        return Err(
            "there is no clone of a GitHub repository in `code_roots` to plan in".to_owned(),
        );
    }
    let mut grants = Vec::from(ISSUE_GRANTS.map(str::to_owned));
    for clone in clones {
        grants.push(setup::read_grant(clone)?);
    }
    Ok(grants)
}

/// Writes the sidecar's file, in place of an earlier one, and returns where.
pub fn install(home: &Path, launch: Launch, grants: &[String]) -> Result<PathBuf, String> {
    let Launch {
        program,
        search_path,
    } = launch;
    let description = format!(
        "Creates the conversations that `rolane plan --with agy` queues. Add the deny rules {} \
         to its project: a sidecar cannot declare them.",
        DENY_RULES.join(", ")
    );
    let declared = json!({
        "display_name": "rolane plan",
        "description": description,
        "command": program,
        "args": ["sidecar", "run", format!("--search-path={search_path}")],
        "restart_policy": "always",
        "agent_permissions": {"access_grants": grants},
    });
    let path = setup::sidecar_file(home);
    let new = path.with_extension("new");
    // Moved into place, so the app never reads half of it.
    let write = || {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&new, format!("{declared:#}\n"))?;
        std::fs::rename(&new, &path)
    };
    write().map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(path)
}

/// Removes the sidecar's file, and tells whether there was one. Its folder goes too when
/// nothing else is in it.
pub fn uninstall(home: &Path) -> Result<bool, String> {
    let path = setup::sidecar_file(home);
    let cannot = |error: std::io::Error| format!("cannot remove {}: {error}", path.display());
    match std::fs::remove_file(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        removed => removed.map_err(cannot)?,
    }
    match path.parent().map(std::fs::remove_dir) {
        Some(Err(error)) if error.kind() != ErrorKind::DirectoryNotEmpty => Err(cannot(error)),
        _ => Ok(true),
    }
}
