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
    const LOOKUP: &str = "GET repos/my-org/widget/installation";

    type Reply = Result<(u16, &'static str), &'static str>;

    const FOUND: Reply = Ok((
        200,
        r#"{"id": 42, "permissions": {"contents": "read", "pull_requests": "write"}}"#,
    ));
    const MISSING: Reply = Ok((404, r#"{"message": "Not Found"}"#));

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
}
