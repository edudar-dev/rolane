use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;

use rolane::plan::PlanningSession;
use rolane::plan::codex::converse;
use serde_json::{Value, json};

const THREAD: &str = "01a2-bf";

/// The healthy answer to a request, by method.
fn answer(method: &str) -> Value {
    match method {
        "config/read" => json!({"config": {"mcp_servers": {"editor": {"command": "edit"}}}}),
        "thread/start" => json!({"thread": {"id": THREAD}}),
        "mcpServerStatus/list" => {
            json!({"data": [{"name": "editor", "tools": {}}], "nextCursor": null})
        }
        _ => json!({}),
    }
}

/// Talks to a server that answers every request, `changed` methods with their own answer,
/// and sends `after_start` once the turn runs. Returns the outcome and what was sent.
fn talk(changed: &[(&str, Value)], after_start: &[String]) -> (Result<String, String>, Vec<Value>) {
    let session = PlanningSession {
        name: "widget#7 Fix it".to_owned(),
        folder: PathBuf::from("widget-clone"),
        prompt: "the prompt".to_owned(),
    };
    let pending = RefCell::new(VecDeque::new());
    let mut sent = Vec::new();
    let send = |message: Value| {
        if let (Some(id), Some(method)) = (message.get("id"), message["method"].as_str()) {
            let changed = changed.iter().find(|(name, _)| *name == method);
            let reply = match changed {
                Some((_, body)) => body.clone(),
                None => json!({"result": answer(method)}),
            };
            let mut reply = reply;
            reply["id"] = id.clone();
            pending.borrow_mut().push_back(reply.to_string());
            if method == "turn/start" {
                pending.borrow_mut().extend(after_start.iter().cloned());
            }
        }
        sent.push(message);
        Ok(())
    };
    let messages = std::iter::from_fn(|| pending.borrow_mut().pop_front().map(Ok));
    let link = converse(&session, send, messages);
    (link, sent)
}

fn turn_completed(thread: &str, turn: Value) -> String {
    json!({"method": "turn/completed", "params": {"threadId": thread, "turn": turn}}).to_string()
}

fn params_of<'a>(sent: &'a [Value], method: &str) -> &'a Value {
    let message = sent.iter().find(|message| message["method"] == method);
    &message.unwrap_or_else(|| panic!("{method} was sent"))["params"]
}

#[test]
fn a_completed_turn_links_to_its_thread() {
    let done = turn_completed(THREAD, json!({"status": "completed"}));
    let (link, _) = talk(&[], &[done]);
    assert_eq!(link.as_deref(), Ok("codex://threads/01a2-bf"));
}

#[test]
fn the_thread_is_read_only_and_named_and_gets_the_prompt() {
    let (_, sent) = talk(&[], &[]);
    let thread = params_of(&sent, "thread/start");
    assert_eq!(thread["sandbox"], "read-only");
    assert_eq!(thread["approvalPolicy"], "never");
    assert_eq!(thread["cwd"], "widget-clone");
    let name = params_of(&sent, "thread/name/set");
    assert_eq!(name["threadId"], THREAD);
    assert_eq!(name["name"], "widget#7 Fix it");
    let turn = params_of(&sent, "turn/start");
    assert_eq!(turn["threadId"], THREAD);
    assert_eq!(turn["input"][0]["text"], "the prompt");
}

#[test]
fn a_failed_turn_says_why() {
    let failed = json!({"status": "failed", "error": {"message": "Usage limit reached"}});
    let (link, _) = talk(&[], &[turn_completed(THREAD, failed)]);
    let error = link.unwrap_err();
    assert!(error.contains("Usage limit reached"), "{error}");
}

#[test]
fn an_interrupted_turn_is_not_a_plan() {
    let interrupted = turn_completed(THREAD, json!({"status": "interrupted"}));
    let (link, _) = talk(&[], &[interrupted]);
    let error = link.unwrap_err();
    assert!(error.contains("interrupted"), "{error}");
}

#[test]
fn the_turn_of_another_thread_does_not_end_the_plan() {
    let other = turn_completed("helper", json!({"status": "completed"}));
    let (link, _) = talk(&[], &[other]);
    let error = link.unwrap_err();
    assert!(error.contains("ended before"), "{error}");
}

#[test]
fn a_refused_request_is_an_error() {
    let refused = json!({"error": {"code": -32600, "message": "not logged in"}});
    let (link, _) = talk(&[("thread/start", refused)], &[]);
    let error = link.unwrap_err();
    assert!(error.contains("not logged in"), "{error}");
}

#[test]
fn a_request_from_the_server_is_declined() {
    let approval = r#"{"id":"a1","method":"item/fileChange/requestApproval","params":{}}"#;
    let (_, sent) = talk(&[], &[approval.to_owned()]);
    let answer = sent.last().unwrap();
    assert_eq!(answer["id"], "a1");
    assert!(answer["error"]["message"].is_string(), "{answer}");
    assert!(answer.get("result").is_none(), "{answer}");
}

#[test]
fn a_message_that_is_not_json_is_an_error() {
    let (link, _) = talk(&[], &["hello".to_owned()]);
    let error = link.unwrap_err();
    assert!(error.contains("unexpected message"), "{error}");
}

#[test]
fn every_configured_mcp_server_is_switched_off() {
    let (_, sent) = talk(&[], &[]);
    let config = &params_of(&sent, "thread/start")["config"];
    assert_eq!(config["mcp_servers"], json!({"editor": {"enabled": false}}));
}

#[test]
fn no_turn_starts_unless_every_outside_tool_is_known_to_be_off() {
    let editor = json!({"name": "editor", "tools": {"write_file": {}}});
    for status in [
        json!({"data": [editor], "nextCursor": null}),
        json!({"data": [{"name": "editor"}], "nextCursor": null}),
        json!({"data": [], "nextCursor": "more"}),
        json!({}),
    ] {
        let (link, sent) = talk(&[("mcpServerStatus/list", json!({"result": status}))], &[]);
        assert!(link.unwrap_err().contains("MCP server"), "{status}");
        assert!(sent.iter().all(|message| message["method"] != "turn/start"));
    }
}
