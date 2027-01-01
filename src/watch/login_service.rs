//! The per-user login service that keeps `watch` running.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The path to start rolane by that an upgrade leaves in place. Homebrew installs each
/// version in a folder of its own and keeps `opt/<formula>` pointing at the current one.
pub fn stable_program(program: &Path) -> PathBuf {
    homebrew_link(program).unwrap_or_else(|| program.to_owned())
}

/// `<prefix>/opt/<formula>/bin/<file>` for `<prefix>/Cellar/<formula>/<version>/bin/<file>`.
fn homebrew_link(program: &Path) -> Option<PathBuf> {
    let bin = program.parent().filter(|folder| folder.ends_with("bin"))?;
    let formula = bin.parent()?.parent()?;
    let cellar = formula
        .parent()
        .filter(|folder| folder.ends_with("Cellar"))?;
    let link = cellar.parent()?.join("opt").join(formula.file_name()?);
    Some(link.join("bin").join(program.file_name()?))
}

/// The folders of a `PATH` that mean the same wherever a program is started.
pub fn search_path(path: &OsStr) -> Result<String, String> {
    let folders = std::env::split_paths(path).filter(|folder| folder.is_absolute());
    let joined = std::env::join_paths(folders)
        .map_err(|error| format!("cannot pass on the PATH: {error}"))?
        .into_string()
        .map_err(|_| "cannot pass on the PATH: it is not UTF-8".to_owned())?;
    if joined.is_empty() {
        return Err("the PATH holds no folder to find `git` and the harnesses in".to_owned());
    }
    Ok(joined)
}
