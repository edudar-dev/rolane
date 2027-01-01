use crate::support::temp_dir::TempDir;
use crate::watch::fakes::{Fake, comment};
use rolane::config::Repo;
use rolane::forge::comments::IssueComment;
use rolane::watch::inbox::{Failure, Polled};
use rolane::watch::watcher::Watcher;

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
    fn look(&mut self) -> Result<(), String> {
        let said = &mut self.said;
        self.watcher
            .look(&[widget()], &mut |line| said.push(line.to_owned()))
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

#[test]
fn a_failing_repository_is_only_reported() {
    let folder = TempDir::new();
    let mut fixture = watching(&folder);
    let failed = Failure::Other("GitHub answered 500".into());
    fixture.fake.0.polls.borrow_mut().push_back(Err(failed));
    fixture.look().unwrap();
    assert_eq!(fixture.said, ["my-org/widget: GitHub answered 500"]);
}
