use std::ops::Range;

use Side::{Left, Right};
use rolane::diff::{Comment, Diff, Side, split_review};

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

/// Each hunk's `(left, right)` line numbers as `start..end`.
type Hunks = &'static [(Range<u32>, Range<u32>)];

#[test]
fn parses_the_lines_each_file_kind_shows() {
    let cases: &[(&str, &str, &str, Hunks)] = &[
        (
            "modified, two hunks",
            "diff --git a/f b/f\nindex 1..2 100644\n--- a/f\n+++ b/f\n\
             @@ -1,2 +1,3 @@ fn main() {\n a\n+b\n c\n@@ -10,2 +11 @@\n-d\n e\n",
            "f",
            &[(1..3, 1..4), (10..12, 11..12)],
        ),
        (
            "new",
            "diff --git a/f b/f\nnew file mode 100644\nindex 0..1\n--- /dev/null\n\
             +++ b/f\n@@ -0,0 +1,2 @@\n+a\n+b\n",
            "f",
            &[(0..0, 1..3)],
        ),
        (
            "deleted",
            "diff --git a/f b/f\ndeleted file mode 100644\nindex 1..0\n--- a/f\n\
             +++ /dev/null\n@@ -1 +0,0 @@\n-a\n",
            "f",
            &[(1..2, 0..0)],
        ),
        (
            "renamed with edits, keyed by the new path",
            "diff --git a/old b/new\nsimilarity index 90%\nrename from old\n\
             rename to new\nindex 1..2 100644\n--- a/old\n+++ b/new\n@@ -1 +1 @@\n-a\n+b\n",
            "new",
            &[(1..2, 1..2)],
        ),
        (
            "content that looks like headers",
            "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n--- a/g\n\
             -@@ -9 +9 @@\n+++ b/g\n+diff --git a/g b/g\n",
            "f",
            &[(1..3, 1..3)],
        ),
        (
            "no newline at end of file",
            "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n-a\n\
             \\ No newline at end of file\n+b\n\\ No newline at end of file\n",
            "f",
            &[(1..2, 1..2)],
        ),
        (
            "CRLF content",
            "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n \r\n-a\r\n+b\r\n",
            "f",
            &[(1..3, 1..3)],
        ),
        (
            "type change: two entries for one path",
            "diff --git a/f b/f\ndeleted file mode 100644\n--- a/f\n+++ /dev/null\n\
             @@ -1 +0,0 @@\n-a\ndiff --git a/f b/f\nnew file mode 120000\n\
             --- /dev/null\n+++ b/f\n@@ -0,0 +1 @@\n+g\n",
            "f",
            &[(1..2, 0..0), (0..0, 1..2)],
        ),
        (
            "path with spaces",
            "diff --git a/a b b/a b\n--- a/a b\t\n+++ b/a b\t\n@@ -1 +1 @@\n-a\n+b\n",
            "a b",
            &[(1..2, 1..2)],
        ),
        (
            "quoted path",
            "diff --git \"a/caf\\303\\251 \\\"x\\\"\\t\\\\\" \"b/caf\\303\\251\"\n\
             --- \"a/caf\\303\\251 \\\"x\\\"\\t\\\\\"\t\n+++ /dev/null\n@@ -1 +0,0 @@\n-a\n",
            "café \"x\"\t\\",
            &[(1..2, 0..0)],
        ),
    ];
    for (name, text, path, expected) in cases {
        let diff = Diff::parse(text).expect(name);
        for side in [Left, Right] {
            let ranges = expected
                .iter()
                .map(|(left, right)| match side {
                    Left => left,
                    Right => right,
                })
                .collect::<Vec<_>>();
            let end = ranges.iter().map(|range| range.end).max().unwrap_or(0);
            for line in 0..=end {
                let review = split_review(&diff, "", vec![comment(path, side, None, line)]);
                assert_eq!(
                    !review.inline.is_empty(),
                    ranges.iter().any(|range| range.contains(&line)),
                    "{name}: {side:?} {line}"
                );
            }
        }
        assert!(
            split_review(&diff, "", vec![comment("other", Right, None, 1)])
                .inline
                .is_empty(),
            "{name}"
        );
    }
}

#[test]
fn files_without_hunks_show_no_lines() {
    let cases = [
        ("empty diff", ""),
        (
            "binary",
            "diff --git a/f b/f\nindex 1..2 100644\nBinary files a/f and b/f differ\n",
        ),
        (
            "binary patch",
            "diff --git a/f b/f\nindex 1..2\nGIT binary patch\nliteral 1\nIc${Mz\n\n",
        ),
        (
            "pure rename",
            "diff --git a/f b/g\nsimilarity index 100%\nrename from f\nrename to g\n",
        ),
        (
            "copy",
            "diff --git a/f b/g\nsimilarity index 100%\ncopy from f\ncopy to g\n",
        ),
        (
            "mode only",
            "diff --git a/f b/f\nold mode 100644\nnew mode 100755\n",
        ),
    ];
    for (name, text) in cases {
        let diff = Diff::parse(text).expect(name);
        for path in ["f", "g"] {
            for side in [Left, Right] {
                assert!(
                    split_review(&diff, "", vec![comment(path, side, None, 1)])
                        .inline
                        .is_empty(),
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn rejects_malformed_input_with_the_line_number() {
    const FILE: &str = "diff --git a/f b/f\n--- a/f\n+++ b/f\n";
    let cases = [
        ("not a diff", "{\"message\":\"Not Found\"}".to_owned(), 1),
        ("unknown header", "diff --git a/f b/f\nwhat\n".to_owned(), 2),
        ("missing +++", "diff --git a/f b/f\n--- a/f\n".to_owned(), 2),
        ("no hunks after paths", FILE.to_owned(), 3),
        ("bad hunk header", format!("{FILE}@@ -x +1 @@\n"), 4),
        ("truncated hunk", format!("{FILE}@@ -1,2 +1,2 @@\n a\n"), 5),
        ("short count", format!("{FILE}@@ -1 +1 @@\n a\n+b\n"), 6),
        ("overrun side", format!("{FILE}@@ -1,2 +1 @@\n+a\n+b\n"), 6),
        ("stray body line", format!("{FILE}@@ -1 +1 @@\nxa\n"), 5),
        (
            "no a/ prefix",
            "diff --git f f\n--- f\n+++ f\n".to_owned(),
            3,
        ),
        (
            "bad escape",
            "diff --git a/f b/f\n--- \"a/\\q\"\n+++ /dev/null\n".to_owned(),
            3,
        ),
    ];
    for (name, text, line) in cases {
        let error = Diff::parse(&text).expect_err(name);
        assert!(
            error.to_string().contains(&format!("line {line}:")),
            "{name}: {error}"
        );
    }
}
