use rolane::forge::ReviewThread;
use rolane::review::handover::review_note;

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
