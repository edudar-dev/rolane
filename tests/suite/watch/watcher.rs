use std::path::Path;
use std::time::Duration;

use crate::support::temp_dir::TempDir;
use crate::watch::fakes::{Fake, comment};
use rolane::config::Repo;
use rolane::forge::comments::IssueComment;
use rolane::watch::inbox::{Failure, Polled};
use rolane::watch::watcher::{Mode, Pause, Report, StartError, Watcher, Watching};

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

    fn look(&mut self) -> Result<Option<Pause>, String> {
        self.look_at(&[widget()])
    }

    fn look_at(&mut self, repos: &[Repo]) -> Result<Option<Pause>, String> {
        let said = &mut self.said;
        self.watcher
            .look(repos, &mut |report| said.push(report.text().to_owned()))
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
    fixture.said.clear();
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
    let form = "@myname-implementer <plan|implement|fix> [it] with <claude|codex|agy> [notes]";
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

fn gadget() -> Repo {
    Repo {
        name: "gadget".into(),
        ..widget()
    }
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

#[test]
fn a_failing_repository_does_not_stop_the_next() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let failed = Failure::Other("GitHub answered 500".into());
    let found = Polled::Comments(Vec::new());
    let polls = &fixture.fake.0.polls;
    polls.borrow_mut().extend([Err(failed), Ok(found)]);
    fixture.look_at(&[widget(), gadget()]).unwrap();
    assert_eq!(
        fixture.said,
        [
            "my-org/widget: GitHub answered 500",
            "my-org/gadget: watching for new comments"
        ]
    );
}

#[test]
fn a_rate_limit_ends_the_look_with_the_wait_github_gave() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let wait = Some(Duration::from_secs(300));
    let limited = Err(Failure::Limited(wait));
    fixture.fake.0.polls.borrow_mut().push_back(limited);
    fixture.fake.0.sinces.take();
    let pause = fixture.look_at(&[widget(), gadget()]);
    assert_eq!(pause, Ok(Some(Pause(wait))));
    assert_eq!(fixture.fake.0.sinces.take().len(), 1);
}

#[test]
fn a_rate_limit_on_the_bot_name_asks_about_no_repository() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let limited = Failure::Limited(None);
    fixture.fake.0.name_failures.borrow_mut().push_back(limited);
    fixture.fake.0.sinces.take();
    assert_eq!(fixture.look(), Ok(Some(Pause(None))));
    assert!(fixture.fake.0.sinces.take().is_empty());
}

#[test]
fn comments_are_asked_for_since_the_newest_one_dealt_with() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    fixture.sees(&[comment(2, 1, PLAN)]);
    fixture.look().unwrap();
    let old = comment(1, 0, PLAN).created_at;
    let new = comment(2, 1, PLAN).created_at;
    assert_eq!(fixture.fake.0.sinces.take(), [None, Some(old), Some(new)]);
}

#[test]
fn a_rate_limited_reaction_or_reply_ends_the_look_after_its_repository() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let script = &fixture.fake.0;
    for (id, failures) in [(2, &script.react_failures), (3, &script.reply_failures)] {
        let found = Polled::Comments(vec![comment(id, id, PLAN)]);
        script.polls.borrow_mut().push_back(Ok(found));
        failures.borrow_mut().push_back(Failure::Limited(None));
        script.sinces.take();
        let said = &mut fixture.said;
        let repos = [widget(), gadget()];
        let mut report = |report: Report| said.push(report.text().to_owned());
        let pause = fixture.watcher.look(&repos, &mut report);
        assert_eq!(pause, Ok(Some(Pause(None))), "comment {id}");
        assert_eq!(script.sinces.take().len(), 1, "comment {id}");
    }
}

#[test]
fn comments_after_a_pause_are_left_for_the_next_look() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let limited = Failure::Limited(None);
    fixture
        .fake
        .0
        .react_failures
        .borrow_mut()
        .push_back(limited);
    let waiting = [comment(2, 1, PLAN), comment(3, 2, PLAN)];
    let first = fixture.sees(&waiting);
    assert!(!first.contains(&"react 3".to_owned()), "{first:?}");
    let second = fixture.sees(&waiting);
    assert!(second.contains(&"react 3".to_owned()), "{second:?}");
    assert!(!second.contains(&"react 2".to_owned()), "{second:?}");
}

#[test]
fn only_what_went_wrong_is_reported_as_a_problem() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let script = &fixture.fake.0;
    let missing = StartError::Failed("no clone".into());
    script.start_failures.borrow_mut().push_back(missing);
    let refused = Failure::Other("refused".into());
    script.reply_failures.borrow_mut().push_back(refused);
    let found = Polled::Comments(vec![comment(2, 1, PLAN)]);
    let limited = Err(Failure::Limited(None));
    script.polls.borrow_mut().extend([Ok(found), limited]);
    let mut problems = Vec::new();
    for _ in 0..2 {
        let mut keep = |report: Report| {
            if let Report::Problem(text) = report {
                problems.push(text.to_owned());
            }
        };
        fixture.watcher.look(&[widget()], &mut keep).unwrap();
    }
    assert_eq!(
        problems,
        [
            "my-org/widget#7: cannot start: no clone",
            "my-org/widget#7: cannot reply: refused",
            "my-org/widget: GitHub asks for a pause",
        ]
    );
}

#[test]
fn a_command_that_did_not_start_points_to_the_watchers_output() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let starts = &fixture.fake.0.start_failures;
    starts
        .borrow_mut()
        .push_back(StartError::Failed("no".into()));
    let journal = fixture.sees(&[comment(2, 1, PLAN)]);
    let reply = journal.last().unwrap();
    assert!(reply.contains("terminal or the log"), "{reply}");
    // `status` keeps only the latest problem, which may be another by then.
    assert!(!reply.contains("status"), "{reply}");
}

#[test]
fn a_plan_for_antigravity_is_queued_and_its_wait_is_told_apart() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let why = "it waits: see /home/octocat".to_owned();
    fixture.fake.0.waits.borrow_mut().push_back(why.clone());
    let body = "rolane plan it with agy";
    let journal = fixture.sees(&[comment(2, 1, body), comment(3, 2, body)]);
    let replies = journal.iter().filter(|line| line.starts_with("reply"));
    assert_eq!(
        replies.collect::<Vec<_>>(),
        [
            "reply #7: Queued a plan for Antigravity. It starts once the rolane sidecar is set \
             up and running; the terminal or the log of `rolane watch` says what it waits for.",
            "reply #7: Queued a plan for Antigravity.",
        ]
    );
    // The reason is for the person at the computer only.
    assert!(fixture.said.join("\n").contains(&why));
}

#[test]
fn implementing_with_agy_is_refused_and_starts_nothing() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let journal = fixture.sees(&[comment(2, 1, "rolane fix it with agy")]);
    assert_eq!(journal.len(), 1, "{journal:?}");
    assert!(journal[0].contains("does not work with agy"), "{journal:?}");
}
