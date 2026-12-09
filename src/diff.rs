//! Which lines of a pull request diff accept inline review comments (D9).
//!
//! GitHub answers `422` to a comment outside a diff hunk, so such comments are folded
//! into the review body instead.

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "consumed by submit-review in #7")
)]

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::iter::Peekable;
use std::ops::{Range, RangeInclusive};
use std::str;

const FILE_START: &str = "diff --git ";
const BINARY_PATCH: &str = "GIT binary patch";
const NO_PATH: &str = "/dev/null";
/// Lines git may put between `diff --git` and `---`.
const EXTENDED_HEADERS: [&str; 11] = [
    "index ",
    "old mode ",
    "new mode ",
    "new file mode ",
    "deleted file mode ",
    "similarity index ",
    "rename from ",
    "rename to ",
    "copy from ",
    "copy to ",
    "Binary files ",
];

/// Which version of a file a line number refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    /// The old file: deleted and context lines.
    Left,
    /// The new file: added and context lines.
    Right,
}

/// The line numbers one hunk shows on each side.
#[derive(Debug)]
struct Hunk {
    left: Range<u32>,
    right: Range<u32>,
}

/// Hunks per file, keyed by the new path (the old path for deleted files).
#[derive(Debug, Default)]
pub(crate) struct Diff {
    hunks_by_path: HashMap<String, Vec<Hunk>>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DiffError {
    line: usize,
    reason: &'static str,
}

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "malformed diff at line {}: {}", self.line, self.reason)
    }
}

impl std::error::Error for DiffError {}

impl Diff {
    /// Parses `git diff` output with the default `a/` and `b/` prefixes.
    pub(crate) fn parse(text: &str) -> Result<Self, DiffError> {
        let mut diff = Self::default();
        let mut lines = Lines {
            rest: text.lines().peekable(),
            number: 0,
        };
        while let Some(line) = lines.next() {
            if !line.starts_with(FILE_START) {
                return Err(lines.error("expected `diff --git`"));
            }
            diff.parse_file(&mut lines)?;
        }
        Ok(diff)
    }

    /// Reads one file entry. Entries without hunks (binary, pure rename, mode change)
    /// show no lines, so they are not recorded.
    fn parse_file(&mut self, lines: &mut Lines) -> Result<(), DiffError> {
        while let Some(line) = lines.next_in_file() {
            if let Some(old) = line.strip_prefix("--- ") {
                return self.parse_hunks(old, lines);
            }
            if line == BINARY_PATCH {
                while lines.next_in_file().is_some() {}
            } else if !EXTENDED_HEADERS.iter().any(|h| line.starts_with(h)) {
                return Err(lines.error("unknown file header"));
            }
        }
        Ok(())
    }

    fn parse_hunks(&mut self, old: &str, lines: &mut Lines) -> Result<(), DiffError> {
        let new = lines.next().and_then(|line| line.strip_prefix("+++ "));
        let new = new.ok_or_else(|| lines.error("expected `+++`"))?;
        let old = header_path(old, "a/").map_err(|reason| lines.error(reason))?;
        let new = header_path(new, "b/").map_err(|reason| lines.error(reason))?;
        let path = new.or(old).ok_or_else(|| lines.error("no file path"))?;
        // A type change lists one path twice, so hunks accumulate.
        let hunks = self.hunks_by_path.entry(path).or_default();
        let mut header = lines.next();
        loop {
            let hunk = header.and_then(parse_hunk_header);
            let hunk = hunk.ok_or_else(|| lines.error("expected a hunk header"))?;
            skip_hunk_body(&hunk, lines)?;
            hunks.push(hunk);
            while lines.next_if(|line| line.starts_with('\\')).is_some() {}
            header = lines.next_if(|line| line.starts_with("@@ "));
            if header.is_none() {
                return Ok(());
            }
        }
    }

    /// Whether one hunk of `path` shows every line of `lines` on `side`.
    fn shows(&self, path: &str, side: Side, lines: RangeInclusive<u32>) -> bool {
        self.hunks_by_path.get(path).is_some_and(|hunks| {
            hunks.iter().any(|hunk| {
                let shown = match side {
                    Side::Left => &hunk.left,
                    Side::Right => &hunk.right,
                };
                shown.contains(lines.start()) && shown.contains(lines.end())
            })
        })
    }
}

/// The remaining diff lines, counting them for error messages.
struct Lines<'a> {
    rest: Peekable<str::Lines<'a>>,
    number: usize,
}

impl<'a> Lines<'a> {
    fn next(&mut self) -> Option<&'a str> {
        self.next_if(|_| true)
    }

    fn next_if(&mut self, wanted: impl Fn(&str) -> bool) -> Option<&'a str> {
        let line = self.rest.next_if(|line| wanted(line))?;
        self.number += 1;
        Some(line)
    }

    fn next_in_file(&mut self) -> Option<&'a str> {
        self.next_if(|line| !line.starts_with(FILE_START))
    }

    fn error(&self, reason: &'static str) -> DiffError {
        DiffError {
            line: self.number,
            reason,
        }
    }
}

/// Parses `@@ -start[,count] +start[,count] @@ [heading]`.
fn parse_hunk_header(line: &str) -> Option<Hunk> {
    let (ranges, _heading) = line.strip_prefix("@@ ")?.split_once(" @@")?;
    let (left, right) = ranges.split_once(' ')?;
    Some(Hunk {
        left: parse_range(left.strip_prefix('-')?)?,
        right: parse_range(right.strip_prefix('+')?)?,
    })
}

fn parse_range(field: &str) -> Option<Range<u32>> {
    let (start, count) = field.split_once(',').unwrap_or((field, "1"));
    let start: u32 = start.parse().ok()?;
    Some(start..start.checked_add(count.parse().ok()?)?)
}

/// Consumes exactly the lines the header counts, so content that looks like a header
/// (a deleted `-- a` shows as `--- a`) stays content.
fn skip_hunk_body(hunk: &Hunk, lines: &mut Lines) -> Result<(), DiffError> {
    let mut left = hunk.left.end - hunk.left.start;
    let mut right = hunk.right.end - hunk.right.start;
    while left > 0 || right > 0 {
        let line = lines.next().ok_or_else(|| lines.error("truncated hunk"))?;
        let (from_left, from_right) = match line.bytes().next() {
            Some(b' ') => (1, 1),
            Some(b'-') => (1, 0),
            Some(b'+') => (0, 1),
            Some(b'\\') => (0, 0),
            _ => return Err(lines.error("unexpected line in hunk")),
        };
        let overrun = || lines.error("hunk is longer than its header says");
        left = left.checked_sub(from_left).ok_or_else(overrun)?;
        right = right.checked_sub(from_right).ok_or_else(overrun)?;
    }
    Ok(())
}

/// Decodes the name on a `---` or `+++` line; `None` means `/dev/null`.
fn header_path(name: &str, prefix: &str) -> Result<Option<String>, &'static str> {
    // Git ends a name containing a space with a tab.
    let name = name.strip_suffix('\t').unwrap_or(name);
    if name == NO_PATH {
        return Ok(None);
    }
    let name = match name.strip_prefix('"') {
        Some(quoted) => quoted
            .strip_suffix('"')
            .and_then(unquote)
            .ok_or("bad quoted path")?,
        None => name.to_owned(),
    };
    let path = name.strip_prefix(prefix).ok_or("path lacks a/ or b/")?;
    Ok(Some(path.to_owned()))
}

/// Reverses git's C-style quoting, where `core.quotePath` writes non-ASCII bytes as
/// three-digit octal escapes.
fn unquote(quoted: &str) -> Option<String> {
    let mut input = quoted.bytes();
    let mut bytes = Vec::with_capacity(quoted.len());
    while let Some(byte) = input.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        bytes.push(match input.next()? {
            b'a' => 0x07,
            b'b' => 0x08,
            b't' => b'\t',
            b'n' => b'\n',
            b'v' => 0x0b,
            b'f' => 0x0c,
            b'r' => b'\r',
            literal @ (b'"' | b'\\') => literal,
            high @ b'0'..=b'3' => {
                let mut value = high - b'0';
                for _ in 0..2 {
                    let digit = input.next().filter(|d| (b'0'..=b'7').contains(d))?;
                    value = value * 8 + (digit - b'0');
                }
                value
            }
            _ => return None,
        });
    }
    String::from_utf8(bytes).ok()
}

/// A review comment anchored at `line`, or at `start_line..=line`, both on `side`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Comment {
    pub(crate) path: String,
    pub(crate) side: Side,
    pub(crate) start_line: Option<u32>,
    pub(crate) line: u32,
    pub(crate) body: String,
}

/// A review ready to post: nothing in `inline` is outside the diff.
#[derive(Debug)]
pub(crate) struct SplitReview {
    pub(crate) inline: Vec<Comment>,
    pub(crate) folded_count: usize,
    /// The review body with the folded comments appended.
    pub(crate) body: String,
}

/// Keeps comments the diff can anchor and folds the rest into `body`.
/// A reversed range is folded rather than guessed at.
pub(crate) fn split_review(diff: &Diff, body: &str, comments: Vec<Comment>) -> SplitReview {
    let mut inline = Vec::new();
    let mut folded = Vec::new();
    for mut comment in comments {
        let start = comment.start_line.unwrap_or(comment.line);
        if start <= comment.line && diff.shows(&comment.path, comment.side, start..=comment.line) {
            // GitHub rejects a `start_line` that does not precede `line`.
            comment.start_line = comment.start_line.filter(|&start| start < comment.line);
            inline.push(comment);
        } else {
            folded.push(comment);
        }
    }
    SplitReview {
        inline,
        folded_count: folded.len(),
        body: append_folded(body, &folded),
    }
}

fn append_folded(body: &str, folded: &[Comment]) -> String {
    let mut appended = body.to_owned();
    for comment in folded {
        appended.truncate(appended.trim_end().len());
        if !appended.is_empty() {
            appended.push_str("\n\n");
        }
        let lines = match comment.start_line {
            Some(start) if start != comment.line => format!("{start}-{}", comment.line),
            _ => comment.line.to_string(),
        };
        let version = match comment.side {
            Side::Left => " (old file)",
            Side::Right => "",
        };
        let (path, text) = (&comment.path, &comment.body);
        // Writing to a `String` cannot fail.
        let _ = write!(appended, "`{path}:{lines}`{version}\n\n{text}");
    }
    appended
}

#[cfg(test)]
mod tests {
    use super::Side::{Left, Right};
    use super::*;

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
            let hunks: Vec<_> = diff
                .hunks_by_path
                .get(*path)
                .into_iter()
                .flatten()
                .map(|hunk| (hunk.left.clone(), hunk.right.clone()))
                .collect();
            assert_eq!(hunks, *expected, "{name}");
            assert_eq!(diff.hunks_by_path.len(), 1, "{name}");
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
            assert!(diff.hunks_by_path.is_empty(), "{name}");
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
            assert_eq!(error.line, line, "{name}: {error}");
        }
    }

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
}
