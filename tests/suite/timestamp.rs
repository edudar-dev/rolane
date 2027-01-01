use std::time::{Duration, SystemTime};

use rolane::timestamp::utc;

#[test]
fn a_time_is_written_as_its_utc_date_and_clock() {
    // Around a leap day, the ends of a year and of a century year without one.
    let cases = [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_399, "2000-02-28T23:59:59Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (1_767_225_599, "2025-12-31T23:59:59Z"),
        (1_767_225_600, "2026-01-01T00:00:00Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
    ];
    for (seconds, expected) in cases {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        assert_eq!(utc(time), expected, "{seconds}");
    }
}
