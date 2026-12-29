use std::cell::RefCell;

use rolane::config::Repo;
use rolane::forge::GhApi;
use rolane::issue::{IssueReference, Post, read_issue};

const ISSUE_PATH: &str = "repos/my-org/widget/issues/7";

fn widget() -> Repo {
    Repo {
        owner: "my-org".to_owned(),
        name: "widget".to_owned(),
    }
}

/// Answers the issue call with one text and the comments call with another.
struct FakeGh {
    issue: &'static str,
    comments: &'static str,
    calls: RefCell<Vec<String>>,
}

impl FakeGh {
    fn new(issue: &'static str, comments: &'static str) -> Self {
        Self {
            issue,
            comments,
            calls: RefCell::default(),
        }
    }
}

impl GhApi for FakeGh {
    fn api(&self, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
        assert_eq!(stdin, None);
        self.calls.borrow_mut().push(args.join(" "));
        let answer = if args == [ISSUE_PATH] {
            self.issue
        } else {
            self.comments
        };
        Ok(answer.to_owned())
    }
}

#[test]
fn an_issue_is_named_by_url_or_number() {
    for url in [
        "https://github.com/my-org/widget/issues/7",
        "https://github.com/my-org/widget/issues/7/",
        "https://github.com/my-org/widget/issues/7#issuecomment-12",
        "https://github.com/my-org/widget/issues/7?notification=1",
    ] {
        let parsed = IssueReference::parse(url);
        assert_eq!(parsed, Ok(IssueReference::Url(widget(), 7)), "{url}");
    }
    for number in ["7", "#7"] {
        let parsed = IssueReference::parse(number);
        assert_eq!(parsed, Ok(IssueReference::Number(7)), "{number}");
    }
}

#[test]
fn anything_else_is_not_an_issue() {
    for text in [
        "",
        "0",
        "-7",
        "+7",
        "seven",
        "http://github.com/my-org/widget/issues/7",
        "https://github.com.example.com/my-org/widget/issues/7",
        "https://example.com/my-org/widget/issues/7",
        "https://github.com/my-org/widget/pull/7",
        "https://github.com/my-org/widget/issues",
        "https://github.com/my-org/../issues/7",
        "https://github.com/my-org/widget/issues/7/extra",
    ] {
        let error = IssueReference::parse(text).unwrap_err();
        assert!(error.contains("issue URL"), "{text}: {error}");
    }
}

#[test]
fn reads_the_issue_and_the_comments_of_every_page() {
    let gh = FakeGh::new(
        r#"{"title":"Fix it","body":"It broke.","user":{"login":"octocat"}}"#,
        r#"[[{"body":"First","user":{"login":"hubot"}}],[{"body":"Second","user":null}]]"#,
    );
    let issue = read_issue(&gh, widget(), 7).unwrap();
    let post = |author: Option<&str>, body: &str| Post {
        author: author.map(str::to_owned),
        body: body.to_owned(),
    };
    assert_eq!(issue.title, "Fix it");
    assert_eq!(issue.description, post(Some("octocat"), "It broke."));
    assert_eq!(
        issue.comments,
        [post(Some("hubot"), "First"), post(None, "Second")]
    );
    let calls = gh.calls.borrow();
    assert!(calls[1].contains("--paginate"), "{calls:?}");
}

#[test]
fn an_issue_without_a_description_has_an_empty_one() {
    let gh = FakeGh::new(
        r#"{"title":"Fix it","body":null,"user":{"login":"octocat"}}"#,
        "[[]]",
    );
    let issue = read_issue(&gh, widget(), 7).unwrap();
    assert_eq!(issue.description.body, "");
}

#[test]
fn a_pull_request_is_refused() {
    let gh = FakeGh::new(
        r#"{"title":"A change","body":"","user":null,"pull_request":{"url":"u"}}"#,
        "[[]]",
    );
    let error = read_issue(&gh, widget(), 7).unwrap_err();
    assert!(error.contains("pull request"), "{error}");
}

#[test]
fn an_unexpected_answer_names_the_issue() {
    let error = read_issue(&FakeGh::new("[]", "[]"), widget(), 7).unwrap_err();
    assert!(error.contains("my-org/widget#7"), "{error}");
}
