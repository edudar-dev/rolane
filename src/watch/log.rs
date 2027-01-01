//! The log of a watcher run as a service. launchd appends to an output file for ever, so
//! the watcher writes its own and keeps it to a size.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::timestamp;

/// `~/Library/Logs/rolane/watch.log`, among the logs that macOS Console shows.
pub fn path(home: &Path) -> PathBuf {
    home.join("Library/Logs/rolane/watch.log")
}

/// Where the log goes once it has grown past its size; the one before it is dropped.
pub fn earlier_path(path: &Path) -> PathBuf {
    path.with_extension("log.old")
}

/// The size past which the log starts anew, so the two files stay near twice this.
pub const SIZE_LIMIT: u64 = 1024 * 1024;

pub struct BoundedLog {
    path: PathBuf,
    file: File,
    limit: u64,
    now: fn() -> SystemTime,
}

impl BoundedLog {
    pub fn open(path: &Path, limit: u64, now: fn() -> SystemTime) -> Result<Self, String> {
        let open = || {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            open_for_appending(path)
        };
        let file = open().map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        Ok(Self {
            path: path.to_owned(),
            file,
            limit,
            now,
        })
    }

    /// Adds `text` with the time in UTC.
    pub fn line(&mut self, text: &str) -> Result<(), String> {
        let line = format!("{} {text}\n", timestamp::utc((self.now)()));
        let size = self.size()?;
        if size > 0 && size + line.len() as u64 > self.limit {
            self.start_anew()?;
        }
        self.file
            .write_all(line.as_bytes())
            .map_err(|error| self.cannot("write", &error))
    }

    /// Starts the log anew if it has grown past its limit. Programs that write to a
    /// handle of it go on in the new one.
    pub fn trim(&mut self) -> Result<(), String> {
        if self.size()? > self.limit {
            self.start_anew()?;
        }
        Ok(())
    }

    /// The file for another program to append to.
    pub fn handle(&self) -> Result<File, String> {
        self.file
            .try_clone()
            .map_err(|error| self.cannot("share", &error))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn size(&self) -> Result<u64, String> {
        let metadata = self.file.metadata();
        let metadata = metadata.map_err(|error| self.cannot("read", &error))?;
        Ok(metadata.len())
    }

    /// Copied and then emptied rather than renamed, so that open handles stay in use.
    fn start_anew(&mut self) -> Result<(), String> {
        let empty = || {
            std::fs::copy(&self.path, earlier_path(&self.path))?;
            // Windows does not let a handle opened for appending set the length.
            OpenOptions::new().write(true).open(&self.path)?.set_len(0)
        };
        empty().map_err(|error| self.cannot("trim", &error))
    }

    fn cannot(&self, what: &str, error: &io::Error) -> String {
        format!("cannot {what} {}: {error}", self.path.display())
    }
}

/// Every write goes to the end of the file, also after it was emptied.
fn open_for_appending(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;

        // What harnesses print can quote private code.
        const OWNER_ONLY: u32 = 0o600;
        options.mode(OWNER_ONLY);
    }
    options.open(path)
}
