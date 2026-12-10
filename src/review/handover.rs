//! What a review says about verified threads that rolane may not resolve (D8). Pure.

use crate::forge::ReviewThread;
use crate::output::thread_location;

/// The part of the review body that asks the maintainer to resolve `thread_ids`, which
/// are all among `threads`.
pub(super) fn review_note(threads: &[ReviewThread], thread_ids: &[String]) -> String {
    let lines: Vec<String> = thread_ids
        .iter()
        .filter_map(|id| threads.iter().find(|thread| &thread.thread_id == id))
        .map(|thread| format!("- `{}` {}", thread_location(thread), thread.comment_url))
        .collect();
    format!(
        "Verified as fixed. This app may not resolve review threads, so please resolve:\n\n{}",
        lines.join("\n")
    )
}

/// Why the threads were left open, for whoever ran the command.
pub(super) fn notice(count: usize) -> String {
    format!(
        "{count} verified thread(s) are listed in the review body for the maintainer to \
         resolve, because the app has no Contents: write permission; grant it Contents: \
         Read and write to resolve them automatically"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(id: &str, line: Option<u64>) -> ReviewThread {
        ReviewThread {
            thread_id: id.into(),
            path: "src/lib.rs".into(),
            line,
            original_line: Some(40),
            is_outdated: line.is_none(),
            author: None,
            opened_by: None,
            comment_url: format!("https://example.test/{id}"),
            comment_body: "Please rename.".into(),
        }
    }

    #[test]
    fn the_note_lists_only_the_named_threads_in_the_given_order() {
        let threads = [
            thread("a", Some(3)),
            thread("b", None),
            thread("c", Some(9)),
        ];
        let note = review_note(&threads, &["b".to_owned(), "a".to_owned()]);
        assert!(
            note.ends_with(
                "resolve:\n\n\
                 - `src/lib.rs (outdated, originally line 40)` https://example.test/b\n\
                 - `src/lib.rs:3` https://example.test/a"
            ),
            "{note}"
        );
    }
}
