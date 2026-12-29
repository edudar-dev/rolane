//! The log of a detached session, which also tells whether that session still runs.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use crate::config::Repo;

/// Where the output of an issue's implementing session goes, on every platform. GitHub
/// ignores case in names, so the path does as well.
pub fn log_path(home: &Path, repo: &Repo, number: u64) -> PathBuf {
    home.join(".local/state/rolane/implement")
        .join(repo.owner.to_ascii_lowercase())
        .join(repo.name.to_ascii_lowercase())
        .join(format!("{number}.log"))
}

/// Opens the log for one session, or returns `None` while another one has it. The claim
/// passes on to a process that gets the file as its output, and ends when the last holder
/// exits, however it ends.
pub fn claim(path: &Path) -> Result<Option<File>, String> {
    let open = || {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        open_unless_held(options, path)
    };
    open().map_err(|error| format!("cannot open {}: {error}", path.display()))
}

#[cfg(unix)]
fn open_unless_held(mut options: OpenOptions, path: &Path) -> io::Result<Option<File>> {
    use std::fs::TryLockError;
    use std::os::unix::fs::OpenOptionsExt;

    // The output can quote private code.
    const OWNER_ONLY: u32 = 0o600;
    let log = options.mode(OWNER_ONLY).open(path)?;
    match log.try_lock() {
        Ok(()) => Ok(Some(log)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// A Windows lock stays with the process that took it and stops others from writing, so
/// here the open file itself keeps other writers out.
#[cfg(windows)]
fn open_unless_held(mut options: OpenOptions, path: &Path) -> io::Result<Option<File>> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 1;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    match options.share_mode(FILE_SHARE_READ).open(path) {
        Ok(log) => Ok(Some(log)),
        Err(error) if error.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => Ok(None),
        Err(error) => Err(error),
    }
}
