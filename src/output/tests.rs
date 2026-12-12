use std::path::Path;

use super::output::*;
use crate::config::Role;
use crate::forge::{PostedReply, ReviewThread};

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
         token: skipped: not installed\n"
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
    });
    assert_eq!(value, expected);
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
        provider: crate::config::Provider::Github,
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
