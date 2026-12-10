//! GitHub: a role acts through a token of its app's installation (D3).

use std::time::SystemTime;

use super::answers::{confirm_app, installation};
use super::app_jwt::AppKey;
use super::http::{Http, Method, Request, Response};
use super::mint::{ThreadResolver, repository_token};
use super::threads::{all_unresolved_threads, posted_reply, reply_request};
use super::{Access, Forge, PostedReply, ReviewThread, ReviewThreads, Token};
use crate::config::{Repo, Role};
use crate::secrets::SecretStore;

pub(super) struct Github<H> {
    role_name: String,
    app_id: u64,
    app_key: AppKey,
    http: H,
    now: fn() -> SystemTime,
}

impl<H: Http> Github<H> {
    /// The role's app, with its private key read from `keys`.
    pub(super) fn new(
        role_name: &str,
        role: &Role,
        keys: &impl SecretStore,
        http: H,
        now: fn() -> SystemTime,
    ) -> Result<Self, String> {
        let pem = keys.get(role_name)?;
        let app_key = AppKey::new(role.app_id, &pem)
            .map_err(|error| format!("the stored key for role `{role_name}` is {error}"))?;
        Ok(Self {
            role_name: role_name.to_owned(),
            app_id: role.app_id,
            app_key,
            http,
            now,
        })
    }

    fn graphql(&self, body: String, bearer: &Token) -> Result<Response, String> {
        let method = Method::Post(body);
        self.http.send(&Request {
            method,
            path: "graphql",
            bearer: Some(bearer),
        })
    }

    fn get(&self, path: &str, bearer: &Token) -> Result<Response, String> {
        let method = Method::Get;
        self.http.send(&Request {
            method,
            path,
            bearer: Some(bearer),
        })
    }
}

impl<H: Http> Forge for Github<H> {
    fn access(&self, repo: &Repo) -> Result<Access, String> {
        let Repo { owner, name } = repo;
        let jwt = self.app_key.sign((self.now)())?;

        // Looked up every time: no installation ID is stored (D3).
        let lookup = format!("repos/{owner}/{name}/installation");
        let installation = self
            .get(&lookup, &jwt)
            .and_then(|response| installation(&response))
            .map_err(|error| {
                format!("cannot look up the app installation for {owner}/{name}: {error}")
            })?;
        let Some(installation) = installation else {
            // GitHub also answers `404` to an app ID it does not know (D3).
            let role = &self.role_name;
            self.get("app", &jwt)
                .and_then(|response| confirm_app(&response, self.app_id))
                .map_err(|error| {
                    format!(
                        "cannot tell whether the app is installed on {owner}/{name}; \
                         check `app_id` for role `{role}`: {error}"
                    )
                })?;
            return Ok(Access::NotInstalled);
        };

        let token = repository_token(&self.http, &jwt, &installation, name)
            .map_err(|error| format!("cannot mint a token for {owner}/{name}: {error}"))?;
        let resolver = ThreadResolver::for_installation(jwt, &installation, name);
        Ok(Access::Installed(token, resolver))
    }
}

impl<H: Http> ReviewThreads for Github<H> {
    fn unresolved_threads(
        &self,
        token: &Token,
        repo: &Repo,
        pr: u64,
    ) -> Result<Vec<ReviewThread>, String> {
        all_unresolved_threads(repo, pr, |body| self.graphql(body, token))
    }

    fn reply(&self, token: &Token, thread_id: &str, body: &str) -> Result<PostedReply, String> {
        self.graphql(reply_request(thread_id, body), token)
            .and_then(|response| posted_reply(&response))
            .map_err(|error| format!("cannot reply to the review thread: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::time::Duration;

    use super::*;
    use crate::config::Provider;
    use crate::forge::app_jwt::test_key;
    use crate::secrets::{MemoryStore, Secret};

    const APP_ID: u64 = 123456;
    const FAKE_TOKEN: &str = "not-a-real-token";
    const LOOKUP: &str = "GET repos/my-org/widget/installation";

    type Reply = Result<(u16, &'static str), &'static str>;

    const FOUND: Reply = Ok((
        200,
        r#"{"id": 42, "permissions": {"contents": "read", "pull_requests": "write"}}"#,
    ));
    const FOUND_WRITABLE: Reply = Ok((
        200,
        r#"{"id": 42, "permissions": {"contents": "write", "pull_requests": "write"}}"#,
    ));
    const MISSING: Reply = Ok((404, r#"{"message": "Not Found"}"#));
    const KNOWN_APP: Reply = Ok((200, r#"{"id": 123456}"#));
    const MINTED: Reply = Ok((201, r#"{"token": "not-a-real-token"}"#));

    /// Answers with the scripted replies in order and records what was sent.
    #[derive(Default)]
    struct FakeHttp {
        replies: RefCell<VecDeque<Reply>>,
        sent: RefCell<Vec<(String, String)>>,
    }

    impl Http for FakeHttp {
        fn send(&self, request: &Request) -> Result<Response, String> {
            let line = match &request.method {
                Method::Get => format!("GET {}", request.path),
                Method::GetDiff => format!("GET-DIFF {}", request.path),
                Method::Post(body) => format!("POST {} {body}", request.path),
            };
            let bearer = request.bearer.expect("a bearer").expose().to_owned();
            self.sent.borrow_mut().push((line, bearer));
            let reply = self.replies.borrow_mut().pop_front();
            let (status, body) = reply.expect("a scripted reply")?;
            Ok(Response {
                status,
                body: body.to_owned(),
            })
        }
    }

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
    }

    fn role() -> Role {
        Role {
            provider: Provider::Github,
            app_id: APP_ID,
            slug: "myname-reviewer".into(),
            bot_user_id: 123456789,
        }
    }

    fn github(pem: &Secret, replies: &[Reply]) -> Github<FakeHttp> {
        let keys = MemoryStore::default();
        keys.set("reviewer", pem).unwrap();
        let http = FakeHttp::default();
        http.replies.borrow_mut().extend(replies);
        Github::new("reviewer", &role(), &keys, http, now).unwrap()
    }

    /// The outcome for `my-org/widget` and the request lines it took.
    fn access(replies: &[Reply]) -> (Result<Access, String>, Vec<String>) {
        let github = github(&test_key::generate().pem, replies);
        let outcome = github.access(&widget());
        let sent = github.http.sent.into_inner();
        (outcome, sent.into_iter().map(|(line, _)| line).collect())
    }

    fn widget() -> Repo {
        Repo {
            owner: "my-org".into(),
            name: "widget".into(),
        }
    }

    #[test]
    fn installed_repository_gets_a_token_limited_to_it() {
        let (outcome, sent) = access(&[FOUND, MINTED]);
        let Ok(Access::Installed(token, None)) = outcome else {
            panic!("expected a token, got {outcome:?}");
        };
        assert_eq!(token.expose(), FAKE_TOKEN);
        let mint = r#"POST app/installations/42/access_tokens {"repositories":["widget"]}"#;
        assert_eq!(sent, [LOOKUP, mint]);
    }

    #[test]
    fn writable_contents_still_give_a_token_that_only_reads_them() {
        let (outcome, sent) = access(&[FOUND_WRITABLE, MINTED]);
        assert!(
            matches!(outcome, Ok(Access::Installed(_, Some(_)))),
            "{outcome:?}"
        );
        let mint = r#"POST app/installations/42/access_tokens {"permissions":{"contents":"read","pull_requests":"write"},"repositories":["widget"]}"#;
        assert_eq!(sent, [LOOKUP, mint]);
    }

    #[test]
    fn access_debug_shows_neither_the_token_nor_the_app_jwt() {
        let (outcome, _) = access(&[FOUND_WRITABLE, MINTED]);
        let shown = format!("{outcome:?}");
        assert!(
            !shown.contains(FAKE_TOKEN) && !shown.contains("eyJ"),
            "{shown}"
        );
        assert!(shown.contains("ThreadResolver"), "{shown}");
    }

    #[test]
    fn every_call_looks_up_the_installation_as_the_app() {
        let pem = test_key::generate().pem;
        let github = github(&pem, &[FOUND, MINTED, MISSING, KNOWN_APP]);
        github.access(&widget()).unwrap();
        github.access(&widget()).unwrap();

        // RS256 signatures are deterministic, so the same key and clock give this JWT.
        let jwt = AppKey::new(APP_ID, &pem).unwrap().sign(now()).unwrap();
        let sent = github.http.sent.borrow();
        assert_eq!(sent.len(), 4);
        assert!(sent.iter().all(|(_, bearer)| bearer == jwt.expose()));
        assert_eq!([&sent[0].0, &sent[2].0], [LOOKUP, LOOKUP]);
    }

    #[test]
    fn lookup_404_for_a_known_app_means_not_installed() {
        let (outcome, sent) = access(&[MISSING, KNOWN_APP]);
        assert!(matches!(outcome, Ok(Access::NotInstalled)), "{outcome:?}");
        assert_eq!(sent, [LOOKUP, "GET app"]);
    }

    #[test]
    fn lookup_404_for_an_unconfirmed_app_is_an_error() {
        for reply in [
            Ok((404, r#"{"message": "Integration not found"}"#)),
            Ok((401, "")),
            Ok((200, r#"{"id": 1}"#)),
            Err("connection reset"),
        ] {
            let (outcome, sent) = access(&[MISSING, reply]);
            let error = outcome.expect_err("an error");
            assert!(error.contains("`app_id`"), "{reply:?}: {error}");
            assert!(error.contains("role `reviewer`"), "{reply:?}: {error}");
            assert!(error.contains("my-org/widget"), "{reply:?}: {error}");
            assert_eq!(sent, [LOOKUP, "GET app"], "{reply:?}");
        }
    }

    #[test]
    fn failed_lookup_is_an_error_and_mints_nothing() {
        for reply in [Ok((401, "")), Err("connection refused")] {
            let (outcome, sent) = access(&[reply]);
            let error = outcome.expect_err("an error");
            assert!(error.contains("look up"), "{reply:?}: {error}");
            assert!(error.contains("my-org/widget"), "{reply:?}: {error}");
            assert_eq!(sent, [LOOKUP], "{reply:?}");
        }
    }

    #[test]
    fn failed_minting_is_an_error_even_on_404() {
        for reply in [Ok((404, "")), Err("connection reset")] {
            let (outcome, _) = access(&[FOUND, reply]);
            let error = outcome.expect_err("an error");
            assert!(error.contains("mint"), "{reply:?}: {error}");
            assert!(error.contains("my-org/widget"), "{reply:?}: {error}");
        }
    }

    #[test]
    fn missing_or_invalid_key_is_an_error_naming_the_role() {
        let keys = MemoryStore::default();
        let new = |keys: &MemoryStore| {
            Github::new("reviewer", &role(), keys, FakeHttp::default(), now)
                .err()
                .expect("an error")
        };
        assert!(new(&keys).contains("no private key for role `reviewer`"));
        keys.set("reviewer", &Secret::new(b"not-a-real-key".to_vec()))
            .unwrap();
        assert!(new(&keys).contains("key for role `reviewer` is not an RSA"));
    }

    fn page(id: &str, resolved: bool, next: Option<&str>) -> String {
        let thread = serde_json::json!({
            "id": id, "isResolved": resolved, "isOutdated": false,
            "path": "src/lib.rs", "line": 3, "originalLine": 3,
            "comments": {"nodes": [{"url": "u", "body": "b", "author": {"login": "octocat"}}]},
            "opening": {"nodes": [{"author": {"login": "octocat"}}]},
        });
        let threads = serde_json::json!({
            "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
            "nodes": [thread],
        });
        let data = serde_json::json!({"repository": {"pullRequest": {"reviewThreads": threads}}});
        serde_json::json!({ "data": data }).to_string()
    }

    fn github_with(replies: &[Reply]) -> Github<FakeHttp> {
        github(&test_key::generate().pem, replies)
    }

    fn leak(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    #[test]
    fn threads_are_collected_across_pages_as_the_given_token() {
        let (first, second) = (
            leak(page("T1", false, Some("c1"))),
            leak(page("T2", true, None)),
        );
        let github = github_with(&[Ok((200, first)), Ok((200, second))]);
        let token = Token::new(FAKE_TOKEN.into());
        let threads = github.unresolved_threads(&token, &widget(), 15).unwrap();
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].thread_id, "T1");
        let sent = github.http.sent.borrow();
        assert_eq!(sent.len(), 2);
        assert!(
            sent.iter().all(|(line, bearer)| {
                line.starts_with("POST graphql ") && bearer == FAKE_TOKEN
            })
        );
        assert!(!sent[0].0.contains("c1") && sent[1].0.contains(r#""after":"c1""#));
    }

    #[test]
    fn repeated_cursor_stops_instead_of_looping() {
        let looping = leak(page("T1", false, Some("c1")));
        let github = github_with(&[Ok((200, looping)), Ok((200, looping)), Ok((200, looping))]);
        let token = Token::new(FAKE_TOKEN.into());
        let error = github
            .unresolved_threads(&token, &widget(), 15)
            .unwrap_err();
        assert!(error.contains("repeated"), "{error}");
    }

    #[test]
    fn failed_listing_names_the_pull_request_and_never_the_token() {
        for reply in [
            Ok((401, "")),
            Err("connection reset"),
            Ok((200, r#"{"errors": [{"message": "x"}]}"#)),
        ] {
            let github = github_with(&[reply]);
            let token = Token::new(FAKE_TOKEN.into());
            let error = github
                .unresolved_threads(&token, &widget(), 15)
                .unwrap_err();
            assert!(error.contains("my-org/widget#15"), "{reply:?}: {error}");
            assert!(!error.contains(FAKE_TOKEN), "{error}");
        }
    }

    #[test]
    fn reply_posts_the_body_to_the_thread() {
        let created = Ok((
            200,
            r#"{"data": {"addPullRequestReviewThreadReply":
            {"comment": {"id": "C1", "url": "https://example.test/C1"}}}}"#,
        ));
        let github = github_with(&[created]);
        let token = Token::new(FAKE_TOKEN.into());
        let reply = github.reply(&token, "T1", "Fixed in abc1234.").unwrap();
        assert_eq!(reply.comment_id, "C1");
        let sent = github.http.sent.borrow();
        assert!(sent[0].0.starts_with("POST graphql "), "{}", sent[0].0);
        assert!(sent[0].0.contains(r#""thread":"T1""#) && sent[0].0.contains("Fixed in abc1234."));
        assert_eq!(sent[0].1, FAKE_TOKEN);
    }

    #[test]
    fn failed_reply_is_an_error() {
        let github = github_with(&[Ok((200, r#"{"errors": [{"message": "no such thread"}]}"#))]);
        let token = Token::new(FAKE_TOKEN.into());
        let error = github.reply(&token, "T1", "x").unwrap_err();
        assert!(error.contains("no such thread"), "{error}");
    }
}
