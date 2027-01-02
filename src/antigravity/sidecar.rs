//! The sidecar's work: take each queued job, check it again, and create one conversation
//! for it. What a job says is not trusted just because it is in the queue.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::queue::{Queue, Ticket};
use super::setup::{self, Project, Setup};
use crate::config::origin::resolve_repo;
use crate::config::{self, Config, DetectedRepo};
use crate::issue::Assignment;
use crate::{clones, plan};

const INTERRUPTED: &str = "the sidecar stopped while it was creating a conversation, which may \
     already exist; look in the Antigravity app before asking again";

/// The app, as far as the sidecar is concerned.
pub trait Conversations {
    /// Creates a conversation and returns its id.
    fn create(&mut self, title: &str, prompt: &str) -> Result<String, String>;
}

pub struct Sidecar<C, O> {
    home: PathBuf,
    queue: Queue,
    origin_of: O,
    conversations: C,
    /// Jobs that could not be taken, which are not tried over and over.
    stuck: HashSet<Ticket>,
}

impl<C, O> Sidecar<C, O>
where
    C: Conversations,
    O: Fn(&Path) -> Result<DetectedRepo, String>,
{
    pub fn new(home: PathBuf, origin_of: O, conversations: C) -> Self {
        Self {
            queue: Queue::new(&home),
            home,
            origin_of,
            conversations,
            stuck: HashSet::new(),
        }
    }

    /// Sets aside what an earlier run had taken and not finished: a conversation may
    /// already exist for it, so it is not tried again.
    pub fn recover(&mut self, report: &mut dyn FnMut(&str)) -> Result<(), String> {
        for ticket in self.queue.taken()? {
            self.set_aside(&ticket, INTERRUPTED, report);
        }
        Ok(())
    }

    /// Starts every job that waits. The error says why none can start for now.
    pub fn look(&mut self, report: &mut dyn FnMut(&str)) -> Result<(), String> {
        for ticket in self.queue.waiting()? {
            if self.stuck.contains(&ticket) {
                continue;
            }
            // Read for each job, as the rules can be removed at any time.
            let project = self.guarded_project()?;
            if let Err(why) = self.queue.take(&ticket) {
                report(&why);
                self.stuck.insert(ticket);
                continue;
            }
            match self.start(&ticket, &project) {
                Ok(started) => {
                    report(&started);
                    if let Err(why) = self.queue.done(&ticket) {
                        report(&why);
                    }
                }
                Err(why) => self.set_aside(&ticket, &why, report),
            }
        }
        Ok(())
    }

    fn set_aside(&mut self, ticket: &Ticket, why: &str, report: &mut dyn FnMut(&str)) {
        match self.queue.set_aside(ticket, why) {
            Ok(kept) => report(&format!("set aside {}: {why}", kept.display())),
            Err(error) => report(&format!("{why}; {error}")),
        }
    }

    /// The sidecar's project, once it holds an agent to reading.
    fn guarded_project(&self) -> Result<Project, String> {
        let Setup::Project(project) = setup::read(&self.home)? else {
            return Err("the app has not given the sidecar a project yet".to_owned());
        };
        if !project.on {
            return Err("the sidecar is off".to_owned());
        }
        let missing = project.missing_rules();
        if !missing.is_empty() {
            return Err(setup::steps_for(&missing));
        }
        Ok(project)
    }

    /// Creates the conversation for a taken job, and says so.
    fn start(&mut self, ticket: &Ticket, project: &Project) -> Result<String, String> {
        let job = self.queue.read(ticket)?;
        let (number, folder, notes) = (job.issue, job.folder, job.notes);
        let repo = resolve_repo(Some(&job.repo), || Err(String::new()))?.for_github()?;
        if number == 0 {
            return Err("there is no issue 0".to_owned());
        }
        let roots = Config::load(&config::path_in(&self.home))?.code_roots(&self.home)?;
        let clone = clones::find_clone(&repo, &roots, &self.origin_of)?;
        if clone != folder {
            return Err(format!(
                "the job names {}, but the clone of {}/{} is {}",
                folder.display(),
                repo.owner,
                repo.name,
                clone.display()
            ));
        }
        if !project.may_read(&clone) {
            return Err(format!(
                "the sidecar has no read grant for {}; run `rolane sidecar install` again, then \
                 turn the sidecar off and on in the app",
                clone.display()
            ));
        }
        let issue = Assignment {
            repo: &repo,
            number,
            notes: notes.as_deref(),
        };
        let named = format!("{}/{}#{number}", repo.owner, repo.name);
        let prompt = plan::antigravity_request(&issue, &clone);
        let id = self
            .conversations
            .create(&format!("Plan {named}"), &prompt)?;
        Ok(format!("{named}: planning in conversation {id}"))
    }
}
