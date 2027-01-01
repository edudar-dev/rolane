//! What the watcher last said about itself, for `rolane status` to read.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::timestamp;

const RECORD: &str = "state.json";

/// Where the watcher keeps its lock and its records, on every platform.
pub fn folder(home: &Path) -> PathBuf {
    home.join(".local/state/rolane/watch")
}

/// The file in `folder` that a watcher holds for as long as it runs.
pub fn lock_path(folder: &Path) -> PathBuf {
    folder.join("watch.lock")
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The role's key is being read. Where the keyring asks the person first, as macOS
    /// does after an upgrade, the watcher waits here.
    #[default]
    Starting,
    Watching,
}

/// Something that went wrong, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub at: String,
    pub text: String,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub phase: Phase,
    pub last_error: Option<Problem>,
}

impl Record {
    /// An empty record when no watcher has written one.
    pub fn load(folder: &Path) -> Result<Self, String> {
        let path = folder.join(RECORD);
        let text = match std::fs::read_to_string(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            text => text.map_err(|error| format!("cannot read {}: {error}", path.display()))?,
        };
        serde_json::from_str(&text).map_err(|error| format!("invalid {}: {error}", path.display()))
    }

    /// Writes a new file and moves it into place, so a reader never sees half of one.
    fn save(&self, folder: &Path) -> Result<(), String> {
        let path = folder.join(RECORD);
        let new = path.with_extension("new");
        let text = serde_json::to_string(self)
            .map_err(|error| format!("cannot encode the watcher's record: {error}"))?;
        let write = || {
            std::fs::create_dir_all(folder)?;
            std::fs::write(&new, &text)?;
            std::fs::rename(&new, &path)
        };
        write().map_err(|error| format!("cannot write {}: {error}", path.display()))
    }
}

/// The running watcher's own record, saved at each change.
pub struct Recorder {
    folder: PathBuf,
    record: Record,
    now: fn() -> SystemTime,
}

impl Recorder {
    /// Records that a watcher is starting. The earlier one's last error is kept.
    pub fn starting(folder: &Path, now: fn() -> SystemTime) -> Result<Self, String> {
        let mut record = Record::load(folder)?;
        record.phase = Phase::Starting;
        record.save(folder)?;
        Ok(Self {
            folder: folder.to_owned(),
            record,
            now,
        })
    }

    /// Records that the key has been read and comments are being watched.
    pub fn watching(&mut self) -> Result<(), String> {
        self.record.phase = Phase::Watching;
        self.record.save(&self.folder)
    }

    /// Records the watcher's last error.
    pub fn failed(&mut self, text: &str) -> Result<(), String> {
        self.record.last_error = Some(Problem {
            at: timestamp::utc((self.now)()),
            text: text.to_owned(),
        });
        self.record.save(&self.folder)
    }
}
