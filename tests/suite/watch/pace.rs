use std::time::Duration;

use rolane::watch::pace::Pace;
use rolane::watch::watcher::Pause;

fn seconds(wait: Duration) -> u64 {
    wait.as_secs()
}

#[test]
fn a_look_without_trouble_is_followed_by_another_after_a_minute() {
    assert_eq!(seconds(Pace::default().wait_after(None)), 60);
}

#[test]
fn a_pause_github_names_is_kept_but_never_shortens_the_wait() {
    let mut pace = Pace::default();
    let long = Pause(Some(Duration::from_secs(900)));
    assert_eq!(seconds(pace.wait_after(Some(long))), 900);
    let short = Pause(Some(Duration::from_secs(1)));
    assert_eq!(seconds(pace.wait_after(Some(short))), 60);
}

#[test]
fn pauses_without_a_length_double_up_to_a_quarter_hour() {
    let mut pace = Pace::default();
    let waits = [(); 5].map(|()| seconds(pace.wait_after(Some(Pause(None)))));
    assert_eq!(waits, [120, 240, 480, 900, 900]);
    assert_eq!(seconds(pace.wait_after(None)), 60);
    assert_eq!(seconds(pace.wait_after(Some(Pause(None)))), 120);
}
