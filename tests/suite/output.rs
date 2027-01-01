use std::path::Path;

use rolane::cli::ReviewEvent;
use rolane::config::Role;
use rolane::diff::{Comment, Side};
use rolane::forge::{PostedReply, ReviewThread};
use rolane::output::*;
use rolane::review::{Plan, Submission};
use rolane::watch::install::Removal;
use rolane::watch::record::Problem;

fn healthy() -> RoleStatus {
    RoleStatus {
        role: "reviewer".into(),
        config: Check::ok("ok"),
        keyring: Check::ok("key found"),
        installation: Check::ok("found"),
        token: Check::ok("minted"),
    }
}

fn fallback() -> RoleStatus {
    RoleStatus {
        role: "implementer".into(),
        installation: Check::ok("not installed; gh uses normal authentication"),
        token: Check::skipped("not installed"),
        ..healthy()
    }
}

fn report(roles: Vec<RoleStatus>) -> StatusReport {
    StatusReport {
        repository: Check::ok("my-org/widget"),
        roles,
        watcher: WatcherStatus {
            state: Check::ok("running"),
            last_error: None,
        },
    }
}

#[test]
fn plain_text_has_one_labeled_line_per_fact() {
    let text = status_text(&report(vec![healthy(), fallback()]));
    assert_eq!(
        text,
        "repository: my-org/widget\n\
         \n\
         role: reviewer\n  config: ok\n  keyring: key found\n  installation: found\n  \
         token: minted\n\
         \n\
         role: implementer\n  config: ok\n  keyring: key found\n  \
         installation: not installed; gh uses normal authentication\n  \
         token: skipped: not installed\n\
         \n\
         watcher: running\n  last_error: none\n"
    );
}

#[test]
fn plain_text_marks_errors_and_skips() {
    let failed = RoleStatus {
        keyring: Check::error("no private key"),
        installation: Check::skipped("no key"),
        token: Check::skipped("no key"),
        ..healthy()
    };
    let mut report = report(vec![failed]);
    report.repository = Check::skipped("pass --repo");
    let text = status_text(&report);
    assert!(
        text.contains("repository: skipped: pass --repo\n"),
        "{text}"
    );
    assert!(
        text.contains("  keyring: error: no private key\n"),
        "{text}"
    );
}

#[test]
fn json_carries_the_same_facts() {
    let json = status_json(&report(vec![fallback()])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let expected = serde_json::json!({
        "repository": { "status": "ok", "detail": "my-org/widget" },
        "roles": [{
            "role": "implementer",
            "config": { "status": "ok", "detail": "ok" },
            "keyring": { "status": "ok", "detail": "key found" },
            "installation": {
                "status": "ok",
                "detail": "not installed; gh uses normal authentication"
            },
            "token": { "status": "skipped", "detail": "not installed" },
        }],
        "watcher": {
            "state": { "status": "ok", "detail": "running" },
            "last_error": null,
        },
    });
    assert_eq!(value, expected);
}

#[test]
fn the_last_error_of_the_watcher_shows_when_it_happened() {
    let mut report = report(vec![healthy()]);
    report.watcher.state = Check::ok("not running");
    report.watcher.last_error = Some(Problem {
        at: "2026-01-01T12:00:00Z".into(),
        text: "`gh` failed:\nno network".into(),
    });
    let text = status_text(&report);
    assert!(
        text.ends_with(
            "watcher: not running\n  last_error: 2026-01-01T12:00:00Z `gh` failed:\n  no network\n"
        ),
        "{text}"
    );
    let value: serde_json::Value = serde_json::from_str(&status_json(&report).unwrap()).unwrap();
    assert_eq!(value["watcher"]["last_error"]["at"], "2026-01-01T12:00:00Z");
}

#[test]
fn only_an_error_check_makes_the_report_fail() {
    assert!(!report(vec![healthy(), fallback()]).has_errors());
    let broken = RoleStatus {
        config: Check::error("unsupported provider"),
        ..healthy()
    };
    assert!(report(vec![healthy(), broken]).has_errors());
    let mut skipped_repo = report(vec![healthy()]);
    skipped_repo.repository = Check::skipped("no origin");
    assert!(!skipped_repo.has_errors());
}

fn thread() -> ReviewThread {
    ReviewThread {
        thread_id: "PRRT_example1".into(),
        path: "src/lib.rs".into(),
        line: Some(12),
        original_line: Some(12),
        is_outdated: false,
        author: Some("octocat".into()),
        opened_by: Some("octocat".into()),
        comment_url: "https://example.test/pull/1#discussion_r1".into(),
        comment_body: "Please rename this.\n\nIt shadows the module.\n".into(),
    }
}

fn outdated() -> ReviewThread {
    ReviewThread {
        thread_id: "PRRT_example2".into(),
        line: None,
        original_line: Some(40),
        is_outdated: true,
        author: None,
        comment_body: "Gone now?".into(),
        ..thread()
    }
}

#[test]
fn threads_text_has_labeled_blocks_starting_with_the_id() {
    assert_eq!(
        threads_text(&[thread(), outdated()]),
        "thread_id: PRRT_example1\nlocation: src/lib.rs:12\nauthor: octocat\n\
         url: https://example.test/pull/1#discussion_r1\n\
         comment: Please rename this.\n  \n  It shadows the module.\n\
         \n\
         thread_id: PRRT_example2\n\
         location: src/lib.rs (outdated, originally line 40)\n\
         author: (deleted user)\n\
         url: https://example.test/pull/1#discussion_r1\ncomment: Gone now?\n"
    );
}

#[test]
fn locations_never_invent_a_line() {
    let located = |line, original_line, is_outdated| {
        thread_location(&ReviewThread {
            line,
            original_line,
            is_outdated,
            ..thread()
        })
    };
    assert_eq!(located(Some(3), Some(3), false), "src/lib.rs:3");
    assert_eq!(located(Some(3), Some(1), true), "src/lib.rs:3 (outdated)");
    assert_eq!(located(None, None, true), "src/lib.rs (outdated)");
    assert_eq!(located(None, None, false), "src/lib.rs");
}

#[test]
fn no_threads_says_so() {
    assert_eq!(threads_text(&[]), "unresolved_threads: 0\n");
    assert_eq!(threads_json(&[]).unwrap(), r#"{"threads":[]}"#);
}

#[test]
fn threads_json_carries_the_same_facts() {
    let value: serde_json::Value =
        serde_json::from_str(&threads_json(&[thread(), outdated()]).unwrap()).unwrap();
    assert_eq!(
        value["threads"][0],
        serde_json::json!({
            "thread_id": "PRRT_example1", "path": "src/lib.rs", "line": 12,
            "original_line": 12, "outdated": false, "author": "octocat",
            "url": "https://example.test/pull/1#discussion_r1",
            "comment": "Please rename this.\n\nIt shadows the module.\n",
        })
    );
    let second = &value["threads"][1];
    assert_eq!(second["line"], serde_json::Value::Null);
    assert_eq!(second["author"], serde_json::Value::Null);
    assert_eq!(second["outdated"], true);
}

#[test]
fn init_output_names_the_role_and_where_the_key_is_but_holds_no_key() {
    let role = Role {
        provider: rolane::config::Provider::Github,
        app_id: 123456,
        slug: "myname-reviewer".into(),
        bot_user_id: 987654321,
    };
    assert_eq!(
        init_text(
            "reviewer",
            &role,
            Path::new("/home/me/.config/rolane/config.toml")
        ),
        "role: reviewer\napp_id: 123456\nslug: myname-reviewer\nbot_user_id: 987654321\n\
         config: /home/me/.config/rolane/config.toml\n\
         keyring: service rolane, account reviewer\n"
    );
}

#[test]
fn reply_output_names_thread_and_comment() {
    let reply = PostedReply {
        comment_id: "PRRC_example".into(),
        url: "https://example.test/pull/1#discussion_r2".into(),
    };
    assert_eq!(
        reply_text("PRRT_example1", &reply),
        "thread_id: PRRT_example1\ncomment_id: PRRC_example\n\
         url: https://example.test/pull/1#discussion_r2\n"
    );
    let value: serde_json::Value =
        serde_json::from_str(&reply_json("PRRT_example1", &reply).unwrap()).unwrap();
    assert_eq!(value["thread_id"], "PRRT_example1");
    assert_eq!(value["comment_id"], "PRRC_example");
    assert_eq!(value["url"], "https://example.test/pull/1#discussion_r2");
}

fn plan() -> Plan {
    Plan {
        pr: 7,
        head_sha: "0123456789abcdef0123456789abcdef01234567".into(),
        requested_event: ReviewEvent::Approve,
        event: ReviewEvent::Approve,
        body: "Summary.\n\n`f:40`\n\nnote".into(),
        inline: vec![
            Comment {
                path: "f".into(),
                side: Side::Right,
                start_line: None,
                line: 2,
                body: "P3: nit.".into(),
            },
            Comment {
                path: "g".into(),
                side: Side::Left,
                start_line: Some(4),
                line: 6,
                body: "Why?".into(),
            },
        ],
        folded_count: 1,
        resolve_thread_ids: vec!["PRRT_a".into(), "PRRT_b".into()],
        left_to_resolve: Vec::new(),
        notices: Vec::new(),
    }
}

fn posted(plan: Plan) -> Submission {
    Submission::Posted {
        plan,
        review_url: "https://example.test/pull/7#pullrequestreview-1".into(),
    }
}

fn json(submission: &Submission) -> serde_json::Value {
    serde_json::from_str(&submission_json(submission).unwrap()).unwrap()
}

#[test]
fn posted_review_text_gives_the_url_and_the_counts() {
    assert_eq!(
        submission_text(&posted(plan())),
        "review_url: https://example.test/pull/7#pullrequestreview-1\nevent: APPROVE\n\
         inline: 2\nfolded: 1\nresolved: 2\n"
    );
}

#[test]
fn a_downgrade_is_visible_in_text_and_json() {
    let downgraded = Plan {
        event: ReviewEvent::Comment,
        notices: vec!["this is bot's own pull request".into()],
        ..plan()
    };
    let text = submission_text(&posted(downgraded.clone()));
    assert!(
        text.contains("event: COMMENT (requested APPROVE)\n"),
        "{text}"
    );
    assert!(
        text.contains("notice: this is bot's own pull request\n"),
        "{text}"
    );
    let value = json(&posted(downgraded));
    assert_eq!(value["event"], "COMMENT");
    assert_eq!(value["requested_event"], "APPROVE");
    assert_eq!(value["downgraded"], true);
    assert_eq!(value["notices"][0], "this is bot's own pull request");
    assert_eq!(json(&posted(plan()))["downgraded"], false);
}

#[test]
fn posted_review_json_carries_the_same_facts() {
    let value = json(&posted(plan()));
    assert_eq!(
        value["review_url"],
        "https://example.test/pull/7#pullrequestreview-1"
    );
    assert_eq!(
        (&value["inline"], &value["folded"], &value["resolved"]),
        (
            &serde_json::json!(2),
            &serde_json::json!(1),
            &serde_json::json!(["PRRT_a", "PRRT_b"])
        )
    );
    assert!(value.get("dry_run").is_none());
}

#[test]
fn dry_run_text_shows_everything_that_would_be_posted() {
    let text = submission_text(&Submission::Planned(plan()));
    assert_eq!(
        text,
        "dry_run: true\npr: 7\nhead: 0123456789abcdef0123456789abcdef01234567\n\
         event: APPROVE\ninline: 2\nfolded: 1\nwould_resolve: PRRT_a PRRT_b\n\
         comment: f:2\n  P3: nit.\n\
         comment: g:4-6 (old file)\n  Why?\n\
         body: Summary.\n  \n  `f:40`\n  \n  note\n"
    );
}

fn left_open() -> Plan {
    Plan {
        resolve_thread_ids: Vec::new(),
        left_to_resolve: vec!["PRRT_a".into(), "PRRT_b".into()],
        ..plan()
    }
}

#[test]
fn threads_left_to_the_maintainer_are_labeled_in_text() {
    let text = submission_text(&posted(left_open()));
    assert!(
        text.ends_with("resolved: 0\nleft_to_resolve: PRRT_a PRRT_b\n"),
        "{text}"
    );
    let text = submission_text(&Submission::Planned(left_open()));
    assert!(
        text.contains("would_resolve: none\nleft_to_resolve: PRRT_a PRRT_b\n"),
        "{text}"
    );
}

#[test]
fn threads_left_to_the_maintainer_are_a_json_field() {
    let ids = serde_json::json!(["PRRT_a", "PRRT_b"]);
    let value = json(&posted(left_open()));
    assert_eq!(value["left_to_resolve"], ids);
    assert_eq!(value["resolved"], serde_json::json!([]));
    let value = json(&Submission::Planned(left_open()));
    assert_eq!(value["left_to_resolve"], ids);
    assert_eq!(value["would_resolve"], serde_json::json!([]));
    assert_eq!(
        json(&posted(plan()))["left_to_resolve"],
        serde_json::json!([])
    );
}

#[test]
fn dry_run_json_carries_the_review_content() {
    let value = json(&Submission::Planned(plan()));
    assert_eq!(value["dry_run"], true);
    assert_eq!(value["body"], "Summary.\n\n`f:40`\n\nnote");
    assert_eq!(
        value["would_resolve"],
        serde_json::json!(["PRRT_a", "PRRT_b"])
    );
    assert_eq!(
        value["comments"][1],
        serde_json::json!({
            "path": "g", "side": "LEFT", "start_line": 4, "line": 6, "body": "Why?"
        })
    );
    assert_eq!(value["comments"][0]["start_line"], serde_json::Value::Null);
    assert!(value.get("review_url").is_none());
}

#[test]
fn installing_the_service_says_where_things_are_and_what_macos_may_ask() {
    let paths = ["agent.plist", "bin/rolane", "watch.log"].map(Path::new);
    let text = install_text(paths[0], paths[1], paths[2]);
    assert!(
        text.starts_with(
            "service: installed\nagent: agent.plist\nprogram: bin/rolane\nlog: watch.log\n"
        ),
        "{text}"
    );
    assert!(text.contains("Always Allow"), "{text}");
    assert!(text.contains("`rolane status`"), "{text}");
}

#[test]
fn removing_the_service_says_what_happened() {
    assert_eq!(removal_text(&Removal::Removed), "service: removed\n");
    assert_eq!(
        removal_text(&Removal::NotInstalled),
        "service: not installed\n"
    );
    let text = removal_text(&Removal::RemovedWhileWatching);
    assert!(text.starts_with("service: removed\nnotice: "), "{text}");
    assert!(text.contains("its record is kept"), "{text}");
}
