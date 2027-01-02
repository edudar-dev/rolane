//! Handing a plan to the sidecar, and telling what the job has to wait for.

use std::path::Path;
use std::time::SystemTime;

use super::queue::{Job, JobCommand, Queue};
use super::setup::{self, DENY_RULES, SIDECAR_ID, Setup};
use crate::issue::Assignment;
use crate::session_log;

/// Queues a plan of the issue, to be read from `clone`. Refused while the sidecar's project
/// would let an agent change files. Returns what the job waits for, if anything.
pub fn queue_plan(home: &Path, issue: &Assignment, clone: &Path) -> Result<Option<String>, String> {
    let setup = setup::read(home)?;
    if let Setup::Project(project) = &setup {
        let missing = project.missing_rules();
        if !missing.is_empty() {
            return Err(setup::steps_for(&missing));
        }
        if !project.may_read(clone) {
            return Err(setup::no_grant(clone));
        }
    }
    let queue = Queue::new(home);
    // Looked at before queuing: a failure after it would invite a second request.
    let running = session_log::is_held(&queue.lock_path())?;
    let job = Job {
        command: JobCommand::Plan,
        repo: format!("{}/{}", issue.repo.owner, issue.repo.name),
        issue: issue.number,
        folder: clone.to_owned(),
        notes: issue.notes.map(str::to_owned),
    };
    queue.add(&job, SystemTime::now())?;
    Ok(waits_for(home, &setup, running))
}

fn waits_for(home: &Path, setup: &Setup, running: bool) -> Option<String> {
    let on = matches!(setup, Setup::Project(project) if project.on);
    if running && on {
        return None;
    }
    let reason = if !setup::sidecar_file(home).exists() {
        "the sidecar is not installed; run `rolane sidecar install`"
    } else if !on {
        "the sidecar is off; turn on `rolane plan` on the Automations page of the \
         Antigravity app"
    } else {
        "the Antigravity app is closed, or has not started the sidecar yet"
    };
    // Without a project there are no rules to check yet; the sidecar checks before it acts.
    let rules = match setup {
        Setup::NeverOn => format!(
            ". Nothing starts until the `{SIDECAR_ID}` project has the deny rules {}",
            DENY_RULES.join(", ")
        ),
        Setup::Project(_) => String::new(),
    };
    Some(format!("It waits: {reason}{rules}"))
}
