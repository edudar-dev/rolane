use std::time::{Duration, SystemTime};

use crate::support::temp_dir::TempDir;
use rolane::watch::record::{Phase, Problem, Record, Recorder};

fn noon() -> SystemTime {
    const NOON_ON_NEW_YEARS_DAY: u64 = 1_767_268_800;
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOON_ON_NEW_YEARS_DAY)
}

fn problem(text: &str) -> Problem {
    Problem {
        at: "2026-01-01T12:00:00Z".into(),
        text: text.into(),
    }
}

#[test]
fn nothing_is_recorded_before_a_watcher_ran() {
    let folder = TempDir::new();
    let record = Record::load(&folder.0.join("none")).unwrap();
    assert_eq!(record, Record::default());
    assert!(!folder.0.join("none").exists());
}

#[test]
fn the_record_follows_the_watcher() {
    let folder = TempDir::new();
    let path = folder.0.join("new");
    let mut recorder = Recorder::starting(&path, noon).unwrap();
    let phase = || Record::load(&path).unwrap().phase;
    assert_eq!(phase(), Phase::Starting);
    recorder.watching().unwrap();
    assert_eq!(phase(), Phase::Watching);
    recorder.failed("first").unwrap();
    recorder.failed("second").unwrap();
    let record = Record::load(&path).unwrap();
    assert_eq!(record.phase, Phase::Watching);
    assert_eq!(record.last_error, Some(problem("second")));
}

#[test]
fn the_next_watcher_keeps_the_last_error() {
    let folder = TempDir::new();
    let mut recorder = Recorder::starting(&folder.0, noon).unwrap();
    recorder.watching().unwrap();
    recorder.failed("refused").unwrap();
    Recorder::starting(&folder.0, noon).unwrap();
    let record = Record::load(&folder.0).unwrap();
    assert_eq!(record.phase, Phase::Starting);
    assert_eq!(record.last_error, Some(problem("refused")));
}

#[test]
fn a_record_that_cannot_be_read_is_an_error() {
    let folder = TempDir::new();
    std::fs::write(folder.0.join("state.json"), "{").unwrap();
    let error = Record::load(&folder.0).unwrap_err();
    assert!(error.contains("state.json"), "{error}");
    assert!(Recorder::starting(&folder.0, noon).is_err());
}
