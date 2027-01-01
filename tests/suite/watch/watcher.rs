use std::time::Duration;

use crate::support::temp_dir::TempDir;
use crate::watch::fakes::{Fake, comment};
use rolane::config::Repo;
use rolane::forge::comments::IssueComment;
use rolane::watch::inbox::{Failure, Polled};
use rolane::watch::watcher::{Pause, Watcher};

const PLAN: &str = "rolane plan it with codex";

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

/// A watcher of `octocat`'s comments, and what it said.
struct Fixture {
    watcher: Watcher<Fake>,
    fake: Fake,
    said: Vec<String>,
}

impl Fixture {
    fn look(&mut self) -> Result<Option<Pause>, String> {
        self.look_at(&[widget()])
    }

    fn look_at(&mut self, repos: &[Repo]) -> Result<Option<Pause>, String> {
        let said = &mut self.said;
        self.watcher
            .look(repos, &mut |line| said.push(line.to_owned()))
    }

    /// One look that finds `comments`, and what it said about it.
    fn sees(&mut self, comments: &[IssueComment]) -> Vec<String> {
        let found = Polled::Comments(comments.to_vec());
        self.fake.0.polls.borrow_mut().push_back(Ok(found));
        self.look().unwrap();
        std::mem::take(&mut self.said)
    }
}

/// A watcher that has taken the repository in, with one old comment in it.
fn watching(folder: &TempDir) -> Fixture {
    let fake = Fake::default();
    let record = folder.0.join("seen.json");
    let watcher = Watcher::new(fake.clone(), "OctoCat", &record).unwrap();
    let mut fixture = Fixture {
        watcher,
        fake,
        said: Vec::new(),
    };
    let said = fixture.sees(&[comment(1, 0, PLAN)]);
    assert_eq!(said, ["my-org/widget: watching for new comments"]);
    fixture
}

#[test]
fn a_new_command_is_reported_once() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let command = comment(2, 1, PLAN);
    assert_eq!(
        fixture.sees(std::slice::from_ref(&command)),
        ["my-org/widget#7: would plan with Codex"]
    );
    assert!(fixture.sees(&[command]).is_empty());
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
