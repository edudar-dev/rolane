//! GitHub: a role acts through a token of its app's installation (D3).

use std::time::SystemTime;

use super::answers::{confirm_app, installation};
use super::app_jwt::AppKey;
use super::comments::app_name;
use super::http::{Http, Method, Request, Response};
use super::mint::{ThreadResolver, repository_token};
use super::threads::{all_unresolved_threads, posted_reply, reply_request};
use super::{Access, Forge, PostedReply, ReviewThread, ReviewThreads, Token};
use crate::config::{Repo, Role};
use crate::secrets::SecretStore;

pub struct Github<H> {
    role_name: String,
    app_id: u64,
    app_key: AppKey,
    http: H,
    now: fn() -> SystemTime,
}

impl<H: Http> Github<H> {
    /// The role's app, with its private key read from `keys`.
    pub fn new(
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

    /// One request with an installation token; the caller reads the answer.
    pub fn send(&self, token: &Token, method: Method, path: &str) -> Result<Response, String> {
        self.http.send(&Request {
            method,
            path,
            bearer: Some(token),
        })
    }

    /// `GET /app` with the app's own credential.
    pub fn describe_app(&self) -> Result<Response, String> {
        let jwt = self.app_key.sign((self.now)())?;
        self.get("app", &jwt)
    }

    /// The name the app goes by now, from `GET /app`.
    pub fn app_slug(&self) -> Result<String, String> {
        self.describe_app()
            .and_then(|response| app_name(&response))
            .map_err(|error| format!("cannot read the app's name: {error}"))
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
