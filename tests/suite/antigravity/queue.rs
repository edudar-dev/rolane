use std::time::{Duration, SystemTime};

use crate::support::temp_dir::TempDir;
use rolane::antigravity::queue::{Job, JobCommand, Queue};

fn job(issue: u64) -> Job {
    Job {
        command: JobCommand::Plan,
        repo: "my-org/widget".to_owned(),
        issue,
        folder: "/code/widget".into(),
        notes: Some("keep it small".to_owned()),
    }
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

#[test]
fn jobs_wait_in_the_order_they_were_queued() {
    let home = TempDir::new();
    let queue = Queue::new(&home.0);
    assert!(queue.waiting().unwrap().is_empty());
    let second = queue.add(&job(2), at(20)).unwrap();
    let first = queue.add(&job(1), at(9)).unwrap();
    assert_eq!(queue.waiting().unwrap(), [first, second]);
}

#[test]
fn a_taken_job_is_read_and_no_longer_waits() {
    let home = TempDir::new();
    let queue = Queue::new(&home.0);
    let ticket = queue.add(&job(7), at(1)).unwrap();
    queue.take(&ticket).unwrap();
    assert!(queue.waiting().unwrap().is_empty());
    assert_eq!(queue.taken().unwrap(), std::slice::from_ref(&ticket));
    assert_eq!(queue.read(&ticket).unwrap(), job(7));
    assert!(queue.take(&ticket).is_err(), "no one takes it twice");
}

#[test]
fn a_done_job_is_gone() {
    let home = TempDir::new();
    let queue = Queue::new(&home.0);
    let ticket = queue.add(&job(7), at(1)).unwrap();
    queue.take(&ticket).unwrap();
    queue.done(&ticket).unwrap();
    assert!(queue.taken().unwrap().is_empty());
    assert!(queue.waiting().unwrap().is_empty());
}

#[test]
fn a_job_set_aside_keeps_its_reason_and_is_not_taken_again() {
    let home = TempDir::new();
    let queue = Queue::new(&home.0);
    let ticket = queue.add(&job(7), at(1)).unwrap();
    queue.take(&ticket).unwrap();
    let kept = queue.set_aside(&ticket, "no clone").unwrap();
    assert!(queue.taken().unwrap().is_empty());
    assert!(queue.waiting().unwrap().is_empty());
    let text = std::fs::read_to_string(&kept).unwrap();
    assert!(text.contains("my-org/widget"), "{text}");
    let why = std::fs::read_to_string(kept.with_extension("error")).unwrap();
    assert_eq!(why, "no clone\n");
}

#[test]
fn only_whole_jobs_count_and_what_cannot_be_read_says_why() {
    let home = TempDir::new();
    let queue = Queue::new(&home.0);
    queue.add(&job(7), at(1)).unwrap();
    let folder = queue.folder().join("queue");
    // A job still being written, and a stray file.
    std::fs::write(folder.join(".half.json"), "{").unwrap();
    std::fs::write(folder.join("notes.txt"), "x").unwrap();
    std::fs::write(folder.join("zzz.json"), r#"{"command": "implement"}"#).unwrap();
    let waiting = queue.waiting().unwrap();
    assert_eq!(waiting.len(), 2, "{waiting:?}");
    queue.take(&waiting[1]).unwrap();
    let error = queue.read(&waiting[1]).unwrap_err();
    assert!(error.contains("implement"), "{error}");
}

#[cfg(unix)]
#[test]
fn the_queue_is_private_to_the_user() {
    use std::os::unix::fs::PermissionsExt;

    let home = TempDir::new();
    let queue = Queue::new(&home.0);
    let mode = |path: &std::path::Path| path.metadata().unwrap().permissions().mode() & 0o777;
    // One opened up by someone is closed again.
    std::fs::create_dir_all(queue.folder()).unwrap();
    let open = std::fs::Permissions::from_mode(0o777);
    std::fs::set_permissions(queue.folder(), open).unwrap();
    queue.add(&job(7), at(1)).unwrap();
    assert_eq!(mode(queue.folder()), 0o700);
    let files = queue.folder().join("queue");
    assert_eq!(mode(&files), 0o700);
    let job = files.read_dir().unwrap().next().unwrap().unwrap();
    assert_eq!(mode(&job.path()), 0o600);
}
