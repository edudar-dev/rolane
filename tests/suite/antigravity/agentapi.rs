use std::time::Duration;

use rolane::antigravity::agentapi::{Agentapi, conversation_id};
use rolane::antigravity::sidecar::Conversations;

const LIMIT: Duration = Duration::from_secs(30);

#[test]
fn a_conversation_is_created_with_a_title_and_the_prompt() {
    let command = Agentapi::new("agentapi", LIMIT).command("Plan a#1", "--not a flag");
    let args = command
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(command.get_program(), "agentapi");
    assert_eq!(
        args,
        ["new-conversation", "--title=Plan a#1", "--", "--not a flag"]
    );
}

#[test]
fn the_id_comes_from_the_answer() {
    let answer = r#"{"response":{"newConversation":{"prompt":"p","conversationId":"abc"}}}"#;
    assert_eq!(conversation_id(answer), Ok("abc".to_owned()));
    for unexpected in [
        "",
        "created",
        r#"{"response":{}}"#,
        r#"{"response":{"newConversation":{"conversationId":""}}}"#,
    ] {
        let error = conversation_id(unexpected).unwrap_err();
        assert!(error.contains("may already exist"), "{error}");
        assert!(error.ends_with(unexpected), "{error}");
    }
}

/// `git` stands in: it knows no `new-conversation` and says so.
#[test]
fn a_failing_program_is_an_error_with_what_it_said() {
    let error = Agentapi::new("git", LIMIT).create("t", "p").unwrap_err();
    assert!(error.contains("new-conversation"), "{error}");
}

#[cfg(unix)]
#[test]
fn a_program_that_does_not_answer_is_stopped() {
    use std::os::unix::fs::PermissionsExt;

    let folder = crate::support::temp_dir::TempDir::new();
    let program = folder.0.join("agentapi");
    // Never ends by itself, so returning at all shows that it was stopped.
    std::fs::write(&program, "#!/bin/sh\nexec tail -f /dev/null\n").unwrap();
    let executable = std::fs::Permissions::from_mode(0o700);
    std::fs::set_permissions(&program, executable).unwrap();
    let mut app = Agentapi::new(program, Duration::from_millis(100));
    let error = app.create("t", "p").unwrap_err();
    assert!(error.contains("did not answer"), "{error}");
}
