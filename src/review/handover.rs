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
