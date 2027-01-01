//! Putting the login service in place and taking it away again (D20).

use std::io::ErrorKind;
use std::path::Path;

use super::{log, login_service, record};
use crate::session_log;

/// launchd, as far as the login service is concerned.
pub trait Launchd {
    fn is_loaded(&mut self) -> Result<bool, String>;
    /// Loads the agent, which starts the watcher.
    fn load(&mut self, plist: &Path) -> Result<(), String>;
    /// Asks for the agent to be unloaded, which stops the watcher.
    fn unload(&mut self) -> Result<(), String>;
    /// Gives launchd, or a watcher that is ending, a moment.
    fn pause(&mut self);
}

/// What was taken away.
#[derive(Debug, PartialEq, Eq)]
pub enum Removal {
    NotInstalled,
    Removed,
    /// A watcher started by hand runs on, so its record is kept.
    RemovedWhileWatching,
}

/// How often to look whether the agent is unloaded, or the watcher has ended.
const LOOKS: u32 = 50;

/// Writes the agent that runs `program`, and loads it in place of an installed one.
pub fn install(
    home: &Path,
    program: &Path,
    search_path: &str,
    launchd: &mut impl Launchd,
) -> Result<(), String> {
    let text = |path: &Path| {
        path.to_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("{} is not UTF-8", path.display()))
    };
    let agent = login_service::plist(&text(program)?, search_path, &text(home)?);
    if launchd.is_loaded()? {
        unload(launchd)?;
    }
    // A second watcher ends at once, so the service could not run.
    if !watcher_ends(home, launchd)? {
        return Err("`rolane watch` already runs; stop it, then install again".to_owned());
    }
    let path = login_service::plist_path(home);
    write(&path, &agent)?;
    launchd.load(&path).or_else(|error| {
        // Left in place, it would be loaded at the next login.
        remove(&path)?;
        Err(error)
    })
}

/// Stops the service and removes its agent, its logs and the watcher's records. Session
/// logs of plans and implementations are their results, and stay.
pub fn uninstall(home: &Path, launchd: &mut impl Launchd) -> Result<Removal, String> {
    let agent = login_service::plist_path(home);
    let loaded = launchd.is_loaded()?;
    if !loaded && !agent.exists() {
        return Ok(Removal::NotInstalled);
    }
    if loaded {
        unload(launchd)?;
    }
    let ended = watcher_ends(home, launchd)?;
    if ended {
        remove_folder(&record::folder(home))?;
    }
    let log = log::path(home);
    remove(&log)?;
    remove(&log::earlier_path(&log))?;
    if let Some(folder) = log.parent() {
        remove_if_empty(folder)?;
    }
    // Last, so that after a failure above the service still counts as installed.
    remove(&agent)?;
    Ok(if ended {
        Removal::Removed
    } else {
        Removal::RemovedWhileWatching
    })
}

fn unload(launchd: &mut impl Launchd) -> Result<(), String> {
    launchd.unload()?;
    if comes_true(launchd, |launchd| Ok(!launchd.is_loaded()?))? {
        Ok(())
    } else {
        Err(format!("launchd did not unload {}", login_service::LABEL))
    }
}

/// Whether no watcher holds the lock, once one that is ending had the time to.
fn watcher_ends(home: &Path, launchd: &mut impl Launchd) -> Result<bool, String> {
    let lock = record::lock_path(&record::folder(home));
    comes_true(launchd, |_| Ok(!session_log::is_held(&lock)?))
}

/// Looks until `is_true` or it has looked often enough.
fn comes_true<L: Launchd>(
    launchd: &mut L,
    mut is_true: impl FnMut(&mut L) -> Result<bool, String>,
) -> Result<bool, String> {
    for _ in 0..LOOKS {
        if is_true(launchd)? {
            return Ok(true);
        }
        launchd.pause();
    }
    is_true(launchd)
}

/// Writes a new file and moves it into place, so launchd never reads half of one.
fn write(path: &Path, text: &str) -> Result<(), String> {
    let new = path.with_extension("new");
    let write = || {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&new, text)?;
        std::fs::rename(&new, path)
    };
    write().map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn remove(path: &Path) -> Result<(), String> {
    gone(path, std::fs::remove_file(path))
}

fn remove_folder(folder: &Path) -> Result<(), String> {
    gone(folder, std::fs::remove_dir_all(folder))
}

fn remove_if_empty(folder: &Path) -> Result<(), String> {
    match std::fs::remove_dir(folder) {
        Err(error) if error.kind() == ErrorKind::DirectoryNotEmpty => Ok(()),
        removed => gone(folder, removed),
    }
}

/// What is not there needs no removing.
fn gone(path: &Path, removed: std::io::Result<()>) -> Result<(), String> {
    match removed {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(format!("cannot remove {}: {error}", path.display()))
        }
        _ => Ok(()),
    }
}
