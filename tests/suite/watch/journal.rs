use std::time::SystemTime;

use crate::support::temp_dir::TempDir;
use rolane::watch::journal::Journal;
use rolane::watch::log::{BoundedLog, SIZE_LIMIT};
use rolane::watch::record::{Phase, Record, Recorder};
use rolane::watch::watcher::Report;

/// A journal that writes to a log and keeps problems, both in `folder`.
fn journal(folder: &TempDir) -> Journal {
    let path = folder.0.join("watch.log");
    let log = BoundedLog::open(&path, SIZE_LIMIT, SystemTime::now).unwrap();
    let mut journal = Journal::logging(log);
    journal.keep_in(Recorder::starting(&folder.0, SystemTime::now).unwrap());
    journal
}

fn logged(folder: &TempDir) -> String {
    std::fs::read_to_string(folder.0.join("watch.log")).unwrap()
}

fn last_error(folder: &TempDir) -> Option<String> {
    let record = Record::load(&folder.0).unwrap();
    record.last_error.map(|problem| problem.text)
}

#[test]
fn progress_is_logged_and_not_kept() {
    let folder = TempDir::new();
    let mut journal = journal(&folder);
    journal.watching().unwrap();
    journal.report(Report::Progress("started"));
    assert!(logged(&folder).contains(" started\n"));
    assert_eq!(last_error(&folder), None);
    assert_eq!(Record::load(&folder.0).unwrap().phase, Phase::Watching);
}

#[test]
fn whatever_goes_wrong_is_logged_and_kept() {
    let folder = TempDir::new();
    let mut journal = journal(&folder);
    let mut wrong = |said: &str, tell: fn(&mut Journal, &str)| {
        tell(&mut journal, said);
        assert!(logged(&folder).contains(said), "{said}");
        assert_eq!(last_error(&folder).as_deref(), Some(said));
    };
    wrong("refused", |journal, text| {
        journal.report(Report::Problem(text))
    });
    wrong("no clone", Journal::trouble);
    wrong("stopped", Journal::ended);
}
