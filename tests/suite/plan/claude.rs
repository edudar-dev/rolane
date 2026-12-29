use std::path::{Path, PathBuf};

use rolane::plan::PlanningSession;
use rolane::plan::claude::{command, saved_session};
use rolane::plan::turn::Finished;

fn finished(succeeded: bool, stdout: &str, stderr: &str) -> Finished {
    Finished {
        succeeded,
        stdout: stdout.to_owned(),
        stderr: stderr.to_owned(),
    }
}

#[test]
fn the_session_has_only_tools_that_read() {
    let session = PlanningSession {
        name: "widget#7 Fix it".to_owned(),
        folder: PathBuf::from("widget-clone"),
        prompt: "the prompt".to_owned(),
    };
    let command = command(&session);
    let args = command
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect::<Vec<_>>();
    let value_of = |flag| args[args.iter().position(|arg| *arg == flag).unwrap() + 1];
    assert_eq!(command.get_program(), "claude");
    assert_eq!(command.get_current_dir(), Some(Path::new("widget-clone")));
    assert_eq!(value_of("--tools"), "Read,Grep,Glob");
    assert_eq!(value_of("--permission-mode"), "plan");
    assert_eq!(value_of("--name"), "widget#7 Fix it");
    assert!(args.contains(&"--strict-mcp-config"));
    assert!(!args.contains(&"the prompt"));
}

#[test]
fn a_finished_turn_links_to_its_session() {
    let result = r#"{"type":"result","is_error":false,"result":"A plan","session_id":"ab-12"}"#;
    // Claude prints every message in an array when its `verbose` setting is on.
    let verbose = format!(r#"[{{"type":"system","session_id":"ab-12"}},{result}]"#);
    for stdout in [result, &verbose] {
        assert_eq!(
            saved_session(&finished(true, stdout, "")).as_deref(),
            Ok("claude://resume?session=ab-12")
        );
    }
}

#[test]
fn a_failed_turn_says_what_claude_said() {
    let stdout =
        r#"{"type":"result","is_error":true,"result":"Usage limit reached","session_id":"ab-12"}"#;
    for succeeded in [true, false] {
        let error = saved_session(&finished(succeeded, stdout, "noise")).unwrap_err();
        assert!(error.contains("Usage limit reached"), "{error}");
    }
}

#[test]
fn a_failure_without_a_result_says_what_was_on_standard_error() {
    let error = saved_session(&finished(false, "", "unknown option --tools")).unwrap_err();
    assert!(error.contains("unknown option --tools"), "{error}");
}

#[test]
fn an_unreadable_answer_of_a_successful_run_is_an_error() {
    let error = saved_session(&finished(true, "hello", "")).unwrap_err();
    assert!(error.contains("unexpected answer"), "{error}");
}
