use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::support::temp_dir::TempDir;
use rolane::watch::log::{BoundedLog, earlier_path};

fn noon() -> SystemTime {
    const NOON_ON_NEW_YEARS_DAY: u64 = 1_767_268_800;
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOON_ON_NEW_YEARS_DAY)
}

/// Room for two lines of the tests, not three.
const SMALL: u64 = 60;

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn lines_carry_the_time_and_follow_the_earlier_ones() {
    let folder = TempDir::new();
    let path = folder.0.join("new/watch.log");
    let mut log = BoundedLog::open(&path, SMALL, noon).unwrap();
    log.line("first").unwrap();
    drop(log);
    let mut log = BoundedLog::open(&path, SMALL, noon).unwrap();
    log.line("second").unwrap();
    assert_eq!(
        read(&path),
        "2026-01-01T12:00:00Z first\n2026-01-01T12:00:00Z second\n"
    );
}

#[test]
fn a_log_past_its_size_starts_anew_and_keeps_one_earlier_file() {
    let folder = TempDir::new();
    let path = folder.0.join("watch.log");
    let mut log = BoundedLog::open(&path, SMALL, noon).unwrap();
    for number in 1..=8 {
        log.line(&format!("line {number}")).unwrap();
        assert!(read(&path).len() as u64 <= SMALL);
        assert!(read(&earlier_path(&path)).len() as u64 <= 2 * SMALL);
    }
    assert!(read(&earlier_path(&path)).contains("line 6"));
    assert!(!read(&earlier_path(&path)).contains("line 3"));
}

#[test]
fn what_another_program_writes_counts_and_it_goes_on_in_the_new_log() {
    let folder = TempDir::new();
    let path = folder.0.join("watch.log");
    let mut log = BoundedLog::open(&path, SMALL, noon).unwrap();
    let mut program = log.handle().unwrap();
    let long = "x".repeat(100);
    writeln!(program, "{long}").unwrap();
    log.trim().unwrap();
    assert!(read(&earlier_path(&path)).contains(&long));
    writeln!(program, "after").unwrap();
    assert_eq!(read(&path), "after\n");
}

#[cfg(unix)]
#[test]
fn the_log_is_for_the_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let folder = TempDir::new();
    let path = folder.0.join("watch.log");
    let mut log = BoundedLog::open(&path, SMALL, noon).unwrap();
    log.line(&"x".repeat(100)).unwrap();
    log.line("next").unwrap();
    for path in [earlier_path(&path), path] {
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{}", path.display());
    }
}
