use rolane::config::Repo;
use rolane::forge::comments::*;
use rolane::forge::http::Response;
use serde_json::{Value, json};

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

fn response(status: u16, body: &str) -> Response {
    Response {
        status,
        body: body.to_owned(),
        headers: Default::default(),
    }
}

fn comment(page: &str, user: Value, app: Value) -> Value {
    json!({
        "id": 11,
        "body": "rolane plan it with codex",
        "created_at": "2026-01-02T03:04:05Z",
        "html_url": format!("https://github.com/my-org/widget/{page}/7#issuecomment-11"),
        "issue_url": "https://api.github.com/repos/my-org/widget/issues/7",
        "user": user,
        "performed_via_github_app": app,
    })
}

fn parsed(comment: Value) -> IssueComment {
    let page = response(200, &json!([comment]).to_string());
    comments_page(&page).unwrap().remove(0)
}

fn person() -> Value {
    json!({"login": "octocat", "type": "User"})
}

#[test]
fn lists_newest_first_from_the_given_time() {
    assert_eq!(
        comments_path(&widget(), None, 1),
        "repos/my-org/widget/issues/comments?sort=created&direction=desc&per_page=100&page=1"
    );
    let since = comments_path(&widget(), Some("2026-01-02T03:04:05Z"), 2);
    assert!(
        since.ends_with("&page=2&since=2026-01-02T03:04:05Z"),
        "{since}"
    );
}

#[test]
fn reads_a_comment_on_an_issue() {
    let expected = IssueComment {
        id: 11,
        issue: 7,
        on_pull_request: false,
        author: "octocat".into(),
        by_person: true,
        body: "rolane plan it with codex".into(),
        created_at: "2026-01-02T03:04:05Z".into(),
    };
    assert_eq!(parsed(comment("issues", person(), Value::Null)), expected);
}

#[test]
fn a_comment_on_a_pull_request_is_marked() {
    assert!(parsed(comment("pull", person(), Value::Null)).on_pull_request);
}

#[test]
fn an_issue_in_a_repository_named_pull_is_not_a_pull_request() {
    let mut listed = comment("issues", person(), Value::Null);
    listed["html_url"] = "https://github.com/my-org/pull/issues/7#issuecomment-11".into();
    assert!(!parsed(listed).on_pull_request);
}

#[test]
fn bots_apps_acting_for_people_and_lost_accounts_are_not_persons() {
    let bot = json!({"login": "myname-implementer[bot]", "type": "Bot"});
    let app = json!({"slug": "some-app"});
    assert!(!parsed(comment("issues", bot, Value::Null)).by_person);
    assert!(!parsed(comment("issues", person(), app)).by_person);
    assert!(!parsed(comment("issues", Value::Null, Value::Null)).by_person);
}

#[test]
fn a_refused_list_says_why() {
    let error = comments_page(&response(404, r#"{"message": "Not Found"}"#)).unwrap_err();
    assert_eq!(error, "GitHub answered 404: Not Found");
}

#[test]
fn reacts_with_eyes_and_accepts_an_existing_reaction() {
    assert_eq!(
        reaction_path(&widget(), 11),
        "repos/my-org/widget/issues/comments/11/reactions"
    );
    assert_eq!(reaction_request(), r#"{"content":"eyes"}"#);
    assert_eq!(reaction_added(&response(201, "{}")), Ok(()));
    assert_eq!(reaction_added(&response(200, "{}")), Ok(()));
    assert!(reaction_added(&response(403, "{}")).is_err());
}

#[test]
fn posts_a_comment_on_the_issue() {
    assert_eq!(
        new_comment_path(&widget(), 7),
        "repos/my-org/widget/issues/7/comments"
    );
    assert_eq!(new_comment_request("Done."), r#"{"body":"Done."}"#);
    assert_eq!(comment_posted(&response(201, "{}")), Ok(()));
    assert!(comment_posted(&response(200, "{}")).is_err());
}

#[test]
fn the_app_name_is_its_slug() {
    let app = response(
        200,
        r#"{"id": 1, "slug": "myname-implementer", "name": "Mine"}"#,
    );
    assert_eq!(app_name(&app), Ok("myname-implementer".to_owned()));
    assert!(app_name(&response(401, "{}")).is_err());
    for blank in [r#"{"slug": ""}"#, r#"{"slug": "   "}"#] {
        let error = app_name(&response(200, blank)).unwrap_err();
        assert!(error.contains("empty"), "{blank}: {error}");
    }
}
