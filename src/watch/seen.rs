//! Which comments have been dealt with, so that each is handled once, across restarts.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::Repo;
use crate::forge::comments::IssueComment;

/// Earlier than any comment, for a repository that had none.
const EPOCH: &str = "1970-01-01T00:00:00Z";

/// Per repository: how far its comments have been read.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Seen {
    repositories: BTreeMap<String, Mark>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Mark {
    /// When the newest comment dealt with was written. An older one is history, or an
    /// edit of one dealt with, and edits are ignored.
    since: String,
    /// The comments dealt with that were written at `since`, since times can be shared.
    handled: BTreeSet<u64>,
}

impl Mark {
    fn take(&mut self, comment: &IssueComment) {
        if comment.created_at > self.since {
            self.since.clone_from(&comment.created_at);
            self.handled.clear();
        }
        if comment.created_at == self.since {
            self.handled.insert(comment.id);
        }
    }
}

impl Seen {
    /// The saved record, or an empty one when there is no file yet. A file that cannot
    /// be read is an error: starting afresh could lose or repeat commands.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            text => text.map_err(|error| format!("cannot read {}: {error}", path.display()))?,
        };
        serde_json::from_str(&text).map_err(|error| format!("invalid {}: {error}", path.display()))
    }

    /// Writes a new file and moves it into place, so a crash leaves the old or the new.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string(self)
            .map_err(|error| format!("cannot encode the handled comments: {error}"))?;
        let new = path.with_extension("new");
        let write = || {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&new, &text)?;
            std::fs::rename(&new, path)
        };
        write().map_err(|error| format!("cannot write {}: {error}", path.display()))
    }

    /// The time from which to ask for comments, or `None` for a repository never seen.
    pub fn since(&self, repo: &Repo) -> Option<&str> {
        let mark = self.repositories.get(&key(repo));
        mark.map(|mark| mark.since.as_str())
    }

    /// Takes a repository in: what is there already is history, never to be acted on.
    pub fn begin(&mut self, repo: &Repo, comments: &[IssueComment]) {
        let mut mark = Mark {
            since: EPOCH.to_owned(),
            handled: BTreeSet::new(),
        };
        for comment in comments {
            mark.take(comment);
        }
        self.repositories.insert(key(repo), mark);
    }

    /// Those of `comments` still to be dealt with, oldest first.
    pub fn unhandled(&self, repo: &Repo, mut comments: Vec<IssueComment>) -> Vec<IssueComment> {
        let Some(mark) = self.repositories.get(&key(repo)) else {
            return Vec::new();
        };
        comments.retain(|comment| {
            comment.created_at > mark.since
                || (comment.created_at == mark.since && !mark.handled.contains(&comment.id))
        });
        comments.sort_by(|a, b| (&a.created_at, a.id).cmp(&(&b.created_at, b.id)));
        comments
    }

    /// Notes that a comment is dealt with; call in the order `unhandled` gives them.
    pub fn record(&mut self, repo: &Repo, comment: &IssueComment) {
        if let Some(mark) = self.repositories.get_mut(&key(repo)) {
            mark.take(comment);
        }
    }
}

/// GitHub ignores case in names.
fn key(repo: &Repo) -> String {
    format!("{}/{}", repo.owner, repo.name).to_ascii_lowercase()
}
