//! Jobs waiting for the sidecar: one file each, in a folder private to the user. What is
//! in it starts agents, so a job appears only once it is written, and is taken out of the
//! queue before anything is done for it, so that it is done at most once.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// What a job asks for. `implement` is not among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobCommand {
    Plan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub command: JobCommand,
    /// The repository as `owner/name`.
    pub repo: String,
    pub issue: u64,
    /// The clone the agent is to read.
    pub folder: PathBuf,
    /// What the maintainer added to the request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Names one job's file. Tickets sort in the order the jobs were queued.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticket(String);

pub struct Queue {
    root: PathBuf,
}

const WAITING: &str = "queue";
const TAKEN: &str = "started";
const SET_ASIDE: &str = "failed";
const JOB_SUFFIX: &str = ".json";

impl Queue {
    pub fn new(home: &Path) -> Self {
        Self {
            root: home.join(".local/state/rolane/antigravity"),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.root
    }

    /// The file the running sidecar holds.
    pub fn lock_path(&self) -> PathBuf {
        self.root.join("sidecar.lock")
    }

    /// Makes the queue's folder, for the user alone, before anything else is put there.
    pub fn prepare(&self) -> Result<(), String> {
        self.subfolder(WAITING).map(drop)
    }

    /// Puts `job` at the end of the queue.
    pub fn add(&self, job: &Job, now: SystemTime) -> Result<Ticket, String> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let text =
            serde_json::to_string(job).map_err(|error| format!("cannot encode a job: {error}"))?;
        let since_epoch = now.duration_since(SystemTime::UNIX_EPOCH);
        let nanos = since_epoch.map_or(0, |since| since.as_nanos());
        // The process and the count tell apart jobs queued at the same moment.
        let count = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("{nanos:020}-{}-{count:04}{JOB_SUFFIX}", std::process::id());
        let folder = self.subfolder(WAITING)?;
        // Hidden until whole, so the sidecar never reads half a job.
        let unfinished = folder.join(format!(".{name}"));
        let path = folder.join(&name);
        write_new(&unfinished, &text)
            .and_then(|()| fs::rename(&unfinished, &path))
            .map_err(|error| cannot("write", &path, &error))?;
        Ok(Ticket(name))
    }

    /// The jobs no one has taken, oldest first.
    pub fn waiting(&self) -> Result<Vec<Ticket>, String> {
        self.tickets(WAITING)
    }

    /// Takes a waiting job out of the queue.
    pub fn take(&self, ticket: &Ticket) -> Result<(), String> {
        let from = self.root.join(WAITING).join(&ticket.0);
        let to = self.subfolder(TAKEN)?.join(&ticket.0);
        fs::rename(&from, &to).map_err(|error| cannot("take", &from, &error))
    }

    /// The jobs that were taken and neither done nor set aside.
    pub fn taken(&self) -> Result<Vec<Ticket>, String> {
        self.tickets(TAKEN)
    }

    /// Reads a taken job.
    pub fn read(&self, ticket: &Ticket) -> Result<Job, String> {
        let path = self.root.join(TAKEN).join(&ticket.0);
        let text = fs::read_to_string(&path).map_err(|error| cannot("read", &path, &error))?;
        serde_json::from_str(&text).map_err(|error| cannot("read", &path, &error))
    }

    /// Forgets a taken job that has been done.
    pub fn done(&self, ticket: &Ticket) -> Result<(), String> {
        let path = self.root.join(TAKEN).join(&ticket.0);
        fs::remove_file(&path).map_err(|error| cannot("remove", &path, &error))
    }

    /// Keeps a taken job aside with the reason, never to be tried again. Returns where.
    pub fn set_aside(&self, ticket: &Ticket, why: &str) -> Result<PathBuf, String> {
        let from = self.root.join(TAKEN).join(&ticket.0);
        let to = self.subfolder(SET_ASIDE)?.join(&ticket.0);
        fs::rename(&from, &to).map_err(|error| cannot("set aside", &from, &error))?;
        let reason = to.with_extension("error");
        write_new(&reason, &format!("{why}\n"))
            .map_err(|error| cannot("write", &reason, &error))?;
        Ok(to)
    }

    /// A folder of the queue, made and kept readable by the user alone.
    fn subfolder(&self, name: &str) -> Result<PathBuf, String> {
        let folder = self.root.join(name);
        private_folder(&self.root)
            .and_then(|()| private_folder(&folder))
            .map_err(|error| cannot("create", &folder, &error))?;
        Ok(folder)
    }

    fn tickets(&self, name: &str) -> Result<Vec<Ticket>, String> {
        let folder = self.root.join(name);
        let entries = match fs::read_dir(&folder) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(|error| cannot("read", &folder, &error))?,
        };
        let mut tickets = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| cannot("read", &folder, &error))?;
            // A name that is not UTF-8 is none that `add` made.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.ends_with(JOB_SUFFIX) && !name.starts_with('.') {
                tickets.push(Ticket(name));
            }
        }
        tickets.sort();
        Ok(tickets)
    }
}

fn cannot(action: &str, path: &Path, error: &dyn std::fmt::Display) -> String {
    format!("cannot {action} {}: {error}", path.display())
}

#[cfg(unix)]
fn private_folder(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    const OWNER_ONLY: u32 = 0o700;
    DirBuilder::new()
        .recursive(true)
        .mode(OWNER_ONLY)
        .create(folder)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(OWNER_ONLY))
}

/// On Windows a folder in the user's home is the user's own already.
#[cfg(not(unix))]
fn private_folder(folder: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).create(folder)
}

/// Writes a file that only the user can read.
fn write_new(path: &Path, text: &str) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;

        const OWNER_ONLY: u32 = 0o600;
        options.mode(OWNER_ONLY);
    }
    options.open(path)?.write_all(text.as_bytes())
}
