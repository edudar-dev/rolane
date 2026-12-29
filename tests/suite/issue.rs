use rolane::config::Repo;
use rolane::issue::IssueReference;

fn widget() -> Repo {
    Repo {
        owner: "my-org".to_owned(),
        name: "widget".to_owned(),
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
