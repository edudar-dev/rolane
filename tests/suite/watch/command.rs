use rolane::cli::Harness;
use rolane::watch::command::{CommentCommand, Reading, Task, read_comment};

const BOT: &str = "myname-implementer";

fn read(body: &str) -> Reading {
    read_comment(body, BOT)
}

fn command(task: Task, harness: Harness, notes: Option<&str>) -> Reading {
    Reading::Command(CommentCommand {
        task,
        harness,
        notes: notes.map(str::to_owned),
    })
}

#[test]
fn the_bot_mention_or_the_plain_name_starts_a_command() {
    let plan = command(Task::Plan, Harness::Codex, None);
    for body in [
        "@myname-implementer plan it with codex",
        "rolane plan it with codex",
        "Rolane PLAN IT WITH Codex",
        "@MyName-Implementer plan with codex",
        "\n\n  rolane\tplan it  with codex\r\n",
    ] {
        assert_eq!(read(body), plan, "{body:?}");
    }
}

#[test]
fn implement_and_fix_both_implement() {
    let implement = command(Task::Implement, Harness::Claude, None);
    for body in ["rolane implement it with claude", "rolane fix with claude"] {
        assert_eq!(read(body), implement, "{body:?}");
    }
}

#[test]
fn agy_is_a_harness_to_command() {
    let plan = command(Task::Plan, Harness::Agy, None);
    assert_eq!(read("rolane plan it with agy"), plan);
    // Read as a command, so that the reply can say why it is refused.
    let implement = command(Task::Implement, Harness::Agy, None);
    assert_eq!(read("rolane implement it with Agy"), implement);
}

#[test]
fn what_follows_the_command_is_the_notes() {
    let body = "rolane fix it with claude keep it small\n\n> quoted log\n```\ncode\n```\n";
    let notes = "keep it small\n\n> quoted log\n```\ncode\n```";
    assert_eq!(
        read(body),
        command(Task::Implement, Harness::Claude, Some(notes))
    );
}

#[test]
fn anything_else_that_addresses_the_bot_is_unclear() {
    for body in [
        "rolane don't implement it yet",
        "@myname-implementer don't implement it yet",
        "rolane implement it with gemini",
        "rolane implement it",
        "rolane implement this with claude",
        "rolane plan it with codex?",
        "rolane plan it with claude, then stop",
        "rolane plan\nit with codex",
        "rolane, plan it with codex",
        "@myname-implementer: plan it with codex",
        "rolane",
        "@rolane plan it with codex",
        "@myname-implementer[bot] plan it with codex",
    ] {
        assert_eq!(read(body), Reading::Unclear, "{body:?}");
    }
}

#[test]
fn two_commands_are_unclear() {
    for body in [
        "rolane plan it with codex and implement it with claude",
        "rolane plan it with codex\n\nrolane implement it with claude",
        "rolane plan it with codex. Then fix with codex",
        "rolane plan it with codex and claude",
        "rolane implement it with claude or codex",
    ] {
        assert_eq!(read(body), Reading::Unclear, "{body:?}");
    }
}

#[test]
fn quotes_and_code_in_the_notes_are_not_a_second_command() {
    for notes in [
        "> implement it with claude",
        "```\nrolane implement it with claude\n```",
        "~~~sh\nfix with codex\n~~~",
        "the form is `plan it with codex`",
        "    plan it with codex",
    ] {
        let body = format!("rolane plan it with codex\n\n{notes}");
        assert!(matches!(read(&body), Reading::Command(_)), "{body:?}");
    }
}

#[test]
fn only_the_start_of_the_comment_addresses_the_bot() {
    for body in [
        "",
        "Looks good. rolane plan it with codex",
        "Please ask @myname-implementer to plan it with codex",
        "> rolane plan it with codex",
        "```\nrolane plan it with codex\n```",
        "`rolane plan it with codex`",
        "    rolane plan it with codex",
        "\trolane plan it with codex",
        "rolane-chisel plan it with codex",
        "rolane's status is wrong",
        "rolane.edudar.dev is down",
        "rolanes plan it with codex",
        "@myname-implementer-two plan it with codex",
        "@someone plan it with codex",
    ] {
        assert_eq!(read(body), Reading::NotAddressed, "{body:?}");
    }
}
