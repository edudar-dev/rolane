use std::path::Path;

use crate::support::temp_dir::TempDir;
use crate::watch::fakes::{Fake, comment};
use rolane::config::Repo;
use rolane::forge::comments::IssueComment;
use rolane::watch::inbox::{Failure, Polled};
use rolane::watch::watcher::{Mode, StartError, Watcher, Watching};

const PLAN: &str = "rolane plan it with codex";

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

/// A watcher of `octocat`'s comments, and what it said.
struct Fixture {
    watcher: Watcher<Fake, Fake>,
    fake: Fake,
    said: Vec<String>,
}

impl Fixture {
    fn new(record: &Path, mode: Mode) -> Self {
        let fake = Fake::default();
        let watching = Watching {
            maintainer: "OctoCat".into(),
            record: record.to_owned(),
            mode,
        };
        let watcher = Watcher::new(fake.clone(), fake.clone(), watching).unwrap();
        Self {
            watcher,
            fake,
            said: Vec::new(),
        }
    }

    fn look(&mut self) -> Result<(), String> {
        let said = &mut self.said;
        self.watcher
            .look(&[widget()], &mut |line| said.push(line.to_owned()))
    }

    /// One look that finds `comments`, and what it did.
    fn sees(&mut self, comments: &[IssueComment]) -> Vec<String> {
        let found = Polled::Comments(comments.to_vec());
        self.fake.0.polls.borrow_mut().push_back(Ok(found));
        self.look().unwrap();
        self.fake.0.journal()
    }
}

/// A watcher that has taken the repository in, with one old comment in it.
fn watching(folder: &TempDir) -> Fixture {
    let mut fixture = Fixture::new(&folder.0.join("seen.json"), Mode::Act);
    fixture.sees(&[comment(1, 0, PLAN)]);
    fixture
}

#[test]
fn comments_that_were_there_already_start_nothing() {
    let folder = TempDir::new();
    let mut fixture = Fixture::new(&folder.0.join("seen.json"), Mode::Act);
    assert!(fixture.sees(&[comment(1, 0, PLAN)]).is_empty());
    assert!(fixture.sees(&[comment(1, 0, PLAN)]).is_empty());
}

#[test]
fn a_command_gets_eyes_a_session_and_a_reply_once() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let command = comment(2, 1, PLAN);
    assert_eq!(
        fixture.sees(std::slice::from_ref(&command)),
        [
            "react 2",
            "start #7 Plan Codex from 2",
            "reply #7: Planning with Codex.",
        ]
    );
    assert!(fixture.sees(&[command]).is_empty());
}

#[test]
fn notes_are_acknowledged_without_being_repeated() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let body = "@myname-implementer fix it with claude in ~/secret";
    let journal = fixture.sees(&[comment(2, 1, body)]);
    assert_eq!(
        journal.last().unwrap(),
        "reply #7: Implementing with Claude Code. Your notes go with the request."
    );
}

#[test]
fn a_restart_does_not_start_a_handled_command_again() {
    let folder = TempDir::new();
    let command = comment(2, 1, PLAN);
    watching(&folder).sees(std::slice::from_ref(&command));
    let mut restarted = Fixture::new(&folder.0.join("seen.json"), Mode::Act);
    assert!(restarted.sees(&[command]).is_empty());
    let waiting = comment(3, 2, PLAN);
    assert_eq!(restarted.sees(&[waiting]).len(), 3);
}

#[test]
fn a_failed_reaction_still_starts_the_session_only_once() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let failure = Failure::Other("refused".into());
    fixture
        .fake
        .0
        .react_failures
        .borrow_mut()
        .push_back(failure);
    let command = comment(2, 1, PLAN);
    assert_eq!(fixture.sees(std::slice::from_ref(&command)).len(), 3);
    assert!(fixture.sees(&[command]).is_empty());
    assert!(fixture.said.iter().any(|line| line.contains("refused")));
}

#[test]
fn an_unclear_command_gets_one_reply_with_the_accepted_forms() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let unclear = comment(2, 1, "rolane don't implement it yet");
    let journal = fixture.sees(std::slice::from_ref(&unclear));
    assert_eq!(journal.len(), 1, "{journal:?}");
    let form = "@myname-implementer <plan|implement|fix> [it] with <claude|codex> [notes]";
    assert!(journal[0].contains(form), "{journal:?}");
    assert!(fixture.sees(&[unclear]).is_empty());
}

#[test]
fn other_people_bots_apps_and_pull_requests_are_ignored() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let other = IssueComment {
        author: "someone".into(),
        ..comment(2, 1, PLAN)
    };
    let bot = IssueComment {
        author: "myname-implementer[bot]".into(),
        by_person: false,
        ..comment(3, 2, PLAN)
    };
    let through_an_app = IssueComment {
        by_person: false,
        ..comment(4, 3, PLAN)
    };
    let pull_request = IssueComment {
        on_pull_request: true,
        ..comment(5, 4, PLAN)
    };
    let chatter = comment(6, 5, "Please rolane plan it with codex");
    let all = [other, bot, through_an_app, pull_request, chatter];
    assert!(fixture.sees(&all).is_empty());
}

#[test]
fn a_session_that_cannot_start_is_reported_without_local_details() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let starts = &fixture.fake.0.start_failures;
    let missing = StartError::Failed("no clone in /home/octocat/code".into());
    starts.borrow_mut().push_back(missing);
    let busy = StartError::Busy("see /home/octocat/7.log".into());
    starts.borrow_mut().push_back(busy);
    let journal = fixture.sees(&[comment(2, 1, PLAN), comment(3, 2, PLAN)]);
    let replies = journal.iter().filter(|line| line.starts_with("reply"));
    let replies = replies.collect::<Vec<_>>();
    assert_eq!(replies.len(), 2, "{journal:?}");
    assert!(replies[0].contains("could not start"), "{replies:?}");
    assert!(replies[1].contains("already works"), "{replies:?}");
    assert!(!journal.join("\n").contains("/home"), "{journal:?}");
    assert!(fixture.said.join("\n").contains("/home/octocat/code"));
}

#[test]
fn a_dry_run_reports_and_changes_nothing() {
    let folder = TempDir::new();
    let record = folder.0.join("seen.json");
    watching(&folder).sees(&[]);
    let saved = std::fs::read_to_string(&record).unwrap();
    let mut dry = Fixture::new(&record, Mode::DryRun);
    let comments = [comment(2, 1, PLAN), comment(3, 2, "rolane implement it")];
    assert!(dry.sees(&comments).is_empty());
    assert!(dry.sees(&comments).is_empty());
    let said = dry.said.join("\n");
    assert_eq!(said.matches("would plan with Codex").count(), 1, "{said}");
    assert_eq!(said.matches("would reply").count(), 1, "{said}");
    assert_eq!(std::fs::read_to_string(&record).unwrap(), saved);
}

#[test]
fn refused_credentials_end_the_watch() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let refused = Failure::Unauthorized("Bad credentials".into());
    fixture.fake.0.polls.borrow_mut().push_back(Err(refused));
    let error = fixture.look().unwrap_err();
    assert!(error.contains("Bad credentials"), "{error}");
}

#[test]
fn a_record_that_cannot_be_saved_ends_the_watch_before_anything_starts() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    // A folder where the new record is written makes the write fail.
    std::fs::create_dir(folder.0.join("seen.new")).unwrap();
    let found = Polled::Comments(vec![comment(2, 1, PLAN)]);
    fixture.fake.0.polls.borrow_mut().push_back(Ok(found));
    assert!(fixture.look().is_err());
    assert!(fixture.fake.0.journal().is_empty());
}
