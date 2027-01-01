use crate::support::temp_dir::TempDir;
use rolane::config::Repo;
use rolane::forge::comments::IssueComment;
use rolane::watch::seen::Seen;

const EARLY: &str = "2026-01-01T00:00:00Z";
const LATER: &str = "2026-01-02T00:00:00Z";

fn widget() -> Repo {
    Repo {
        owner: "My-Org".into(),
        name: "Widget".into(),
    }
}

fn comment(id: u64, created_at: &str) -> IssueComment {
    IssueComment {
        id,
        issue: 7,
        on_pull_request: false,
        author: "octocat".into(),
        by_person: true,
        body: "hello".into(),
        created_at: created_at.into(),
    }
}

fn ids(comments: Vec<IssueComment>) -> Vec<u64> {
    comments.iter().map(|comment| comment.id).collect()
}

/// A record that took the repository in when its newest comment was 2, written early.
fn begun() -> Seen {
    let mut seen = Seen::default();
    seen.begin(&widget(), &[comment(2, EARLY), comment(1, EARLY)]);
    seen
}

#[test]
fn what_is_there_at_first_sight_is_history() {
    let seen = begun();
    assert_eq!(seen.since(&widget()), Some(EARLY));
    let listed = vec![comment(2, EARLY), comment(1, EARLY)];
    assert!(seen.unhandled(&widget(), listed).is_empty());
}

#[test]
fn a_repository_without_comments_takes_every_later_one() {
    let mut seen = Seen::default();
    assert_eq!(seen.since(&widget()), None);
    seen.begin(&widget(), &[]);
    let found = seen.unhandled(&widget(), vec![comment(1, EARLY)]);
    assert_eq!(ids(found), [1]);
}

#[test]
fn new_comments_come_oldest_first_and_once() {
    let mut seen = begun();
    let listed = vec![comment(4, LATER), comment(3, EARLY), comment(2, EARLY)];
    let found = seen.unhandled(&widget(), listed.clone());
    assert_eq!(ids(found.clone()), [3, 4]);
    for comment in &found {
        seen.record(&widget(), comment);
    }
    assert_eq!(seen.since(&widget()), Some(LATER));
    assert!(seen.unhandled(&widget(), listed).is_empty());
}

#[test]
fn a_second_comment_within_the_same_second_is_not_lost() {
    let mut seen = begun();
    seen.record(&widget(), &comment(3, LATER));
    let found = seen.unhandled(&widget(), vec![comment(5, LATER), comment(3, LATER)]);
    assert_eq!(ids(found), [5]);
}

#[test]
fn an_edit_of_an_older_comment_brings_nothing_back() {
    let mut seen = begun();
    seen.record(&widget(), &comment(3, LATER));
    let edited = vec![comment(9, EARLY)];
    assert!(seen.unhandled(&widget(), edited).is_empty());
}

#[test]
fn the_record_survives_a_restart_whatever_the_case_of_the_repository() {
    let folder = TempDir::new();
    let path = folder.0.join("nested").join("seen.json");
    let mut seen = begun();
    seen.record(&widget(), &comment(3, LATER));
    seen.save(&path).unwrap();
    let again = Seen::load(&path).unwrap();
    let lower = Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    };
    assert_eq!(again.since(&lower), Some(LATER));
    let listed = vec![comment(3, LATER)];
    assert!(again.unhandled(&lower, listed).is_empty());
}

#[test]
fn no_file_is_an_empty_record_but_a_broken_one_is_an_error() {
    let folder = TempDir::new();
    let path = folder.0.join("seen.json");
    assert_eq!(Seen::load(&path).unwrap().since(&widget()), None);
    std::fs::write(&path, "not json").unwrap();
    let error = Seen::load(&path).unwrap_err();
    assert!(error.contains("seen.json"), "{error}");
}
