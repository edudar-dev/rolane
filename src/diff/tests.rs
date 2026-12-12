use super::diff::{Comment, Diff, Side, split_review};
use Side::{Left, Right};

/// Old lines 1..=3 and 10..=11, new lines 1..=4 and 11, in a renamed file.
const REVIEWED: &str = "diff --git a/old b/new\nrename from old\nrename to new\n\
    --- a/old\n+++ b/new\n@@ -1,3 +1,4 @@\n a\n+b\n c\n d\n@@ -10,2 +11 @@\n-e\n f\n";

fn comment(path: &str, side: Side, start_line: Option<u32>, line: u32) -> Comment {
    Comment {
        path: path.to_owned(),
        side,
        start_line,
        line,
        body: "note".to_owned(),
    }
}

#[test]
fn comments_are_inline_only_when_one_hunk_shows_the_whole_range() {
    let cases = [
        ("added line", "new", Right, None, 2, true),
        ("context, right", "new", Right, None, 4, true),
        ("context, left", "new", Left, None, 3, true),
        ("deleted line", "new", Left, None, 10, true),
        ("past the hunk", "new", Right, None, 5, false),
        ("right number, wrong side", "new", Left, None, 4, false),
        ("line zero", "new", Right, None, 0, false),
        ("old path of a rename", "old", Right, None, 2, false),
        ("file not in the diff", "other", Right, None, 1, false),
        ("range, right", "new", Right, Some(1), 4, true),
        ("range, left", "new", Left, Some(10), 11, true),
        ("range across hunks", "new", Left, Some(3), 10, false),
        ("range starting outside", "new", Right, Some(9), 11, false),
        ("reversed range", "new", Right, Some(3), 2, false),
    ];
    let diff = Diff::parse(REVIEWED).unwrap();
    for (name, path, side, start_line, line, is_inline) in cases {
        let review = split_review(&diff, "", vec![comment(path, side, start_line, line)]);
        assert_eq!(review.inline.len(), usize::from(is_inline), "{name}");
        assert_eq!(review.folded_count, usize::from(!is_inline), "{name}");
    }
}

#[test]
fn one_line_range_is_sent_as_a_single_line_comment() {
    let diff = Diff::parse(REVIEWED).unwrap();
    let review = split_review(&diff, "", vec![comment("new", Right, Some(2), 2)]);
    assert_eq!(review.inline, [comment("new", Right, None, 2)]);
}

#[test]
fn folded_comments_are_appended_to_the_body_with_citations() {
    let diff = Diff::parse(REVIEWED).unwrap();
    let comments = vec![
        comment("new", Right, None, 7),
        comment("new", Right, None, 2),
        comment("new", Left, Some(3), 10),
    ];
    let review = split_review(&diff, "Summary.\n", comments);
    assert_eq!(
        review.body,
        "Summary.\n\n`new:7`\n\nnote\n\n`new:3-10` (old file)\n\nnote"
    );
    assert_eq!((review.inline.len(), review.folded_count), (1, 2));
}

#[test]
fn folding_into_an_empty_body_adds_no_leading_blank_lines() {
    let review = split_review(&Diff::default(), "", vec![comment("f", Right, None, 1)]);
    assert_eq!(review.body, "`f:1`\n\nnote");
}

#[test]
fn body_is_untouched_when_nothing_is_folded() {
    let diff = Diff::parse(REVIEWED).unwrap();
    let review = split_review(&diff, "Summary.\n", vec![comment("new", Right, None, 2)]);
    assert_eq!(review.body, "Summary.\n");
}
