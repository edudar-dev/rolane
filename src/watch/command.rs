//! Reading an issue comment as a command to the watcher. Pure: no I/O.

use clap::ValueEnum;

use crate::cli::Harness;

/// The name that needs no `@`.
const PLAIN_NAME: &str = "rolane";
/// Another account's mention, which people type by mistake for the bot's.
const OTHER_ACCOUNT: &str = "@rolane";
/// Harness words that make a phrase a command. `agy` is no harness yet, but asking for it
/// still asks for a second session.
const HARNESS_WORDS: [&str; 3] = ["claude", "codex", "agy"];

/// What a command asks the harness to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Plan,
    Implement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentCommand {
    pub task: Task,
    pub harness: Harness,
    /// What follows the command, for the agent.
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// Does not address the bot at its start.
    NotAddressed,
    /// Addresses the bot without being one command in the accepted form.
    Unclear,
    Command(CommentCommand),
}

/// Reads `body` as `<name> <implement|fix|plan> [it] with <claude|codex> [notes]`,
/// where the name is `@<bot>` or plain `rolane`.
pub fn read_comment(body: &str, bot: &str) -> Reading {
    let Some(start) = opening(body) else {
        return Reading::NotAddressed;
    };
    let mention = format!("@{bot}");
    let named = after_mention(start, &mention).or_else(|| after_plain_name(start));
    match named {
        Some(rest) => command(rest).map_or(Reading::Unclear, Reading::Command),
        None if after_mention(start, OTHER_ACCOUNT).is_some() => Reading::Unclear,
        None => Reading::NotAddressed,
    }
}

/// The text of the comment from its first line that is not blank, unless that line is
/// code. A quote keeps its `>`, so it starts with no name.
fn opening(body: &str) -> Option<&str> {
    let mut rest = body;
    while let Some((line, below)) = rest.split_once('\n')
        && line.trim().is_empty()
    {
        rest = below;
    }
    (!is_indented_code(rest)).then(|| rest.trim_start())
}

fn is_indented_code(line: &str) -> bool {
    line.starts_with("    ") || line.starts_with('\t')
}

/// What follows `name` at the start of `text`, whatever the case.
fn after<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let head = text.get(..name.len())?;
    head.eq_ignore_ascii_case(name).then(|| &text[name.len()..])
}

/// What follows a mention that is not the start of a longer login.
fn after_mention<'a>(text: &'a str, mention: &str) -> Option<&'a str> {
    let continues = |next: char| next.is_alphanumeric() || "-_".contains(next);
    after(text, mention).filter(|rest| !rest.starts_with(continues))
}

/// What follows the plain name used as a word, not as part of one such as `rolane's`.
fn after_plain_name(text: &str) -> Option<&str> {
    after(text, PLAIN_NAME).filter(|rest| {
        let rest = rest
            .strip_prefix([',', ':', ';', '.', '!', '?'])
            .unwrap_or(rest);
        rest.is_empty() || rest.starts_with(char::is_whitespace)
    })
}

/// The first word on the current line, and what follows it.
fn next_word(text: &str) -> (&str, &str) {
    let text = text.trim_start_matches([' ', '\t', '\r']);
    text.split_at(text.find(char::is_whitespace).unwrap_or(text.len()))
}

/// The command in what follows the name: its words on one line, then any notes.
fn command(rest: &str) -> Option<CommentCommand> {
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let (verb, rest) = next_word(rest);
    let task = task_named(verb)?;
    let (mut with, mut rest) = next_word(rest);
    if with.eq_ignore_ascii_case("it") {
        (with, rest) = next_word(rest);
    }
    if !with.eq_ignore_ascii_case("with") {
        return None;
    }
    let (name, rest) = next_word(rest);
    let harness = Harness::from_str(name, true).ok()?;
    // Untrimmed, so that an indented code block below keeps its indentation.
    let asks_again = asks_again(rest);
    let notes = rest.trim();
    (!asks_again).then(|| CommentCommand {
        task,
        harness,
        notes: (!notes.is_empty()).then(|| notes.to_owned()),
    })
}

fn task_named(verb: &str) -> Option<Task> {
    match verb.to_ascii_lowercase().as_str() {
        "plan" => Some(Task::Plan),
        "implement" | "fix" => Some(Task::Implement),
        _ => None,
    }
}

/// Whether what follows a command asks for a second session: another harness for the same work, or a
/// whole command anywhere outside quotes and code.
fn asks_again(rest: &str) -> bool {
    let words = prose_words(rest);
    let is_harness = |word: &String| HARNESS_WORDS.contains(&word.as_str());
    let another_harness = matches!(
        words.as_slice(),
        [join, name, ..] if (join == "and" || join == "or") && is_harness(name)
    );
    another_harness
        || (0..words.len()).any(|start| match &words[start..] {
            [verb, with, name, ..] if with == "with" => {
                task_named(verb).is_some() && is_harness(name)
            }
            [verb, it, with, name, ..] if it == "it" && with == "with" => {
                task_named(verb).is_some() && is_harness(name)
            }
            _ => false,
        })
}

/// The words outside quotes, code blocks and inline code, in lower case and without
/// punctuation. The first line ends the command's own, so its spaces are not code.
fn prose_words(text: &str) -> Vec<String> {
    let mut in_code_block = false;
    let mut words = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let start = line.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            in_code_block = !in_code_block;
            continue;
        }
        let is_code = in_code_block || (number > 0 && is_indented_code(line));
        if is_code || start.starts_with('>') {
            continue;
        }
        // Inline code is between backticks, so every second piece.
        let outside_code = line.split('`').step_by(2);
        words.extend(
            outside_code
                .flat_map(str::split_whitespace)
                .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
                .filter(|word| !word.is_empty())
                .map(str::to_ascii_lowercase),
        );
    }
    words
}
