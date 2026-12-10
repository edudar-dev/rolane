//! Reviewing a pull request as the installed app: the installation token over HTTP.

use std::cell::OnceCell;

use super::http::{Http, Method, Request, Response};
use super::mint::ThreadResolver;
use super::review_wire::{
    diff_text, posted_review, pull_path, pull_request, review_request, reviews_path,
};
use super::threads::{all_unresolved_threads, resolve_request, thread_resolved};
use super::{ReviewThread, Token};
use crate::config::Repo;
use crate::review::{
    ActingAs, PostError, PullRequest, PullRequestReviews, ReviewPost, ThreadResolution,
};

pub(super) struct InstalledReviews<H> {
    http: H,
    token: Token,
    repo: Repo,
    /// `<slug>[bot]`, how GitHub's REST API names the app's bot.
    login: String,
    resolver: Option<ThreadResolver>,
    /// Minted for the first thread to resolve, and never leaves this backend.
    resolver_token: OnceCell<Result<Token, String>>,
}

impl<H: Http> InstalledReviews<H> {
    pub(super) fn new(
        http: H,
        token: Token,
        resolver: Option<ThreadResolver>,
        repo: Repo,
        slug: &str,
    ) -> Self {
        Self {
            http,
            token,
            repo,
            login: format!("{slug}[bot]"),
            resolver,
            resolver_token: OnceCell::new(),
        }
    }

    fn name(&self, pr: u64) -> String {
        let Repo { owner, name } = &self.repo;
        format!("{owner}/{name}#{pr}")
    }

    fn send(&self, method: Method, path: &str) -> Result<Response, String> {
        self.send_as(&self.token, method, path)
    }

    fn send_as(&self, bearer: &Token, method: Method, path: &str) -> Result<Response, String> {
        self.http.send(&Request {
            method,
            path,
            bearer: Some(bearer),
        })
    }

    /// The only token here that can write contents (D8).
    fn resolver_token(&self) -> Result<&Token, String> {
        let resolver = self
            .resolver
            .as_ref()
            .ok_or("the app has no Contents: write permission")?;
        self.resolver_token
            .get_or_init(|| {
                resolver
                    .token(&self.http)
                    .map_err(|error| format!("cannot mint a token to resolve with: {error}"))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    fn graphql(&self, body: String) -> Result<Response, String> {
        self.send(Method::Post(body), "graphql")
    }
}

impl<H: Http> PullRequestReviews for InstalledReviews<H> {
    fn acting_login(&self) -> &str {
        &self.login
    }

    fn acting_as(&self) -> ActingAs {
        ActingAs::RoleBot
    }

    fn thread_resolution(&self) -> ThreadResolution {
        match self.resolver {
            Some(_) => ThreadResolution::Resolves,
            None => ThreadResolution::LeftToMaintainer,
        }
    }

    fn pull_request(&self, pr: u64) -> Result<PullRequest, String> {
        let path = pull_path(&self.repo, pr);
        self.send(Method::Get, &path)
            .and_then(|response| pull_request(&response))
            .map_err(|error| format!("cannot read pull request {}: {error}", self.name(pr)))
    }

    fn diff(&self, pr: u64) -> Result<String, String> {
        let path = pull_path(&self.repo, pr);
        self.send(Method::GetDiff, &path)
            .and_then(|response| diff_text(&response))
            .map_err(|error| format!("cannot read the diff of {}: {error}", self.name(pr)))
    }

    fn unresolved_threads(&self, pr: u64) -> Result<Vec<ReviewThread>, String> {
        all_unresolved_threads(&self.repo, pr, |body| self.graphql(body))
    }

    fn post_review(&self, pr: u64, review: &ReviewPost<'_>) -> Result<String, PostError> {
        let path = reviews_path(&self.repo, pr);
        let context = format!("cannot post the review on {}", self.name(pr));
        // No answer at all, a timeout included, leaves the outcome unknown.
        let response = self
            .send(Method::Post(review_request(review)), &path)
            .map_err(|error| PostError::Unknown(format!("{context}: {error}")))?;
        posted_review(&response).map_err(|error| error.prefixed(&context))
    }

    fn resolve_thread(&self, thread_id: &str) -> Result<(), String> {
        let request = Method::Post(resolve_request(thread_id));
        self.resolver_token()
            .and_then(|token| self.send_as(token, request, "graphql"))
            .and_then(|response| thread_resolved(&response))
            .map_err(|error| format!("cannot resolve review thread {thread_id}: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;
    use crate::cli::ReviewEvent;
    use crate::forge::answers::{ContentsGrant, Installation};

    const FAKE_TOKEN: &str = "not-a-real-token";

    type Reply = Result<(u16, &'static str), &'static str>;

    /// Answers with the scripted replies in order and records `(request line, bearer)`.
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
            let (status, body) = self.replies.borrow_mut().pop_front().expect("a reply")?;
            Ok(Response {
                status,
                body: body.to_owned(),
            })
        }
    }

    fn reviews(replies: &[Reply]) -> InstalledReviews<FakeHttp> {
        let http = FakeHttp::default();
        http.replies.borrow_mut().extend(replies);
        let repo = Repo {
            owner: "my-org".into(),
            name: "widget".into(),
        };
        let token = Token::new(FAKE_TOKEN.into());
        InstalledReviews::new(http, token, None, repo, "myname-reviewer")
    }

    fn sent(reviews: &InstalledReviews<FakeHttp>) -> Vec<String> {
        reviews
            .http
            .sent
            .borrow()
            .iter()
            .map(|(line, _)| line.clone())
            .collect()
    }

    #[test]
    fn acts_as_the_apps_bot() {
        assert_eq!(reviews(&[]).acting_login(), "myname-reviewer[bot]");
    }

    #[test]
    fn reads_head_and_author_of_the_pull_request() {
        let body = r#"{"head": {"sha": "abc123"}, "user": {"login": "octocat"}}"#;
        let reviews = reviews(&[Ok((200, body))]);
        let pull = reviews.pull_request(7).unwrap();
        assert_eq!(
            (pull.head_sha.as_str(), pull.author_login.as_str()),
            ("abc123", "octocat")
        );
        assert_eq!(sent(&reviews), ["GET repos/my-org/widget/pulls/7"]);
    }

    #[test]
    fn reads_the_diff_with_the_diff_media_type() {
        let reviews = reviews(&[Ok((200, "diff --git a/f b/f\n"))]);
        assert_eq!(reviews.diff(7).unwrap(), "diff --git a/f b/f\n");
        assert_eq!(sent(&reviews), ["GET-DIFF repos/my-org/widget/pulls/7"]);
    }

    #[test]
    fn lists_threads_through_graphql_with_the_installation_token() {
        let empty = r#"{"data": {"repository": {"pullRequest": {"reviewThreads":
            {"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": []}}}}}"#;
        let reviews = reviews(&[Ok((200, empty))]);
        assert!(reviews.unresolved_threads(7).unwrap().is_empty());
        let sent = reviews.http.sent.borrow();
        assert!(sent[0].0.starts_with("POST graphql ") && sent[0].0.contains(r#""number":7"#));
        assert_eq!(sent[0].1, FAKE_TOKEN);
    }

    #[test]
    fn posts_the_review_and_returns_its_url() {
        let reviews = reviews(&[Ok((200, r#"{"html_url": "https://example.test/r/1"}"#))]);
        let post = ReviewPost {
            event: ReviewEvent::Comment,
            commit_sha: "abc123",
            body: "Summary.",
            comments: &[],
        };
        assert_eq!(
            reviews.post_review(7, &post).unwrap(),
            "https://example.test/r/1"
        );
        let sent = sent(&reviews);
        assert!(
            sent[0].starts_with("POST repos/my-org/widget/pulls/7/reviews {"),
            "{sent:?}"
        );
        assert!(
            sent[0].contains(r#""commit_id":"abc123""#) && sent[0].contains(r#""event":"COMMENT""#)
        );
    }

    #[test]
    fn a_refused_post_is_known_and_a_lost_answer_is_not() {
        let post = ReviewPost {
            event: ReviewEvent::Comment,
            commit_sha: "abc123",
            body: "x",
            comments: &[],
        };
        let refused = reviews(&[Ok((422, r#"{"message": "Unprocessable"}"#))]);
        assert!(matches!(
            refused.post_review(7, &post),
            Err(PostError::Refused(_))
        ));
        let lost = reviews(&[Err("timed out")]);
        assert!(matches!(
            lost.post_review(7, &post),
            Err(PostError::Unknown(_))
        ));
    }

    const FAKE_JWT: &str = "not-a-real-jwt";
    const WRITE_TOKEN: &str = "not-a-real-write-token";
    const MINTED: Reply = Ok((201, r#"{"token": "not-a-real-write-token"}"#));
    const RESOLVED: Reply = Ok((
        200,
        r#"{"data": {"resolveReviewThread": {"thread": {"id": "T1", "isResolved": true}}}}"#,
    ));

    /// A backend for an app that was granted Contents: write.
    fn resolving(replies: &[Reply]) -> InstalledReviews<FakeHttp> {
        let mut reviews = reviews(replies);
        let installation = Installation {
            id: 42,
            contents: ContentsGrant::Writable(Default::default()),
        };
        let jwt = Token::new(FAKE_JWT.into());
        reviews.resolver = ThreadResolver::for_installation(jwt, &installation, "widget");
        reviews
    }

    #[test]
    fn resolves_threads_with_one_token_minted_for_that_alone() {
        let reviews = resolving(&[MINTED, RESOLVED, RESOLVED]);
        reviews.resolve_thread("T1").unwrap();
        reviews.resolve_thread("T2").unwrap();
        let sent = reviews.http.sent.borrow();
        let mint = r#"POST app/installations/42/access_tokens {"permissions":{"contents":"write","pull_requests":"write"},"repositories":["widget"]}"#;
        assert_eq!((sent[0].0.as_str(), sent[0].1.as_str()), (mint, FAKE_JWT));
        assert!(sent[1].0.contains(r#""thread":"T1""#) && sent[2].0.contains(r#""thread":"T2""#));
        assert_eq!([&sent[1].1, &sent[2].1], [WRITE_TOKEN, WRITE_TOKEN]);
        assert_eq!(sent.len(), 3);
    }

    #[test]
    fn reading_and_posting_never_use_the_write_token() {
        let reviews = resolving(&[
            Ok((200, "diff --git a/f b/f\n")),
            Ok((200, r#"{"html_url": "https://example.test/r/1"}"#)),
        ]);
        reviews.diff(7).unwrap();
        let post = ReviewPost {
            event: ReviewEvent::Comment,
            commit_sha: "abc123",
            body: "x",
            comments: &[],
        };
        reviews.post_review(7, &post).unwrap();
        let sent = reviews.http.sent.borrow();
        assert!(sent.iter().all(|(_, bearer)| bearer == FAKE_TOKEN));
        assert_eq!(sent.len(), 2);
    }

    #[test]
    fn a_failed_mint_is_not_retried_for_every_thread() {
        let reviews = resolving(&[Ok((422, r#"{"message": "Unprocessable"}"#))]);
        for thread in ["T1", "T2"] {
            let error = reviews.resolve_thread(thread).unwrap_err();
            assert!(error.contains(thread) && error.contains("422"), "{error}");
            assert!(!error.contains(FAKE_JWT), "{error}");
        }
        assert_eq!(sent(&reviews).len(), 1);
    }

    #[test]
    fn resolves_threads_only_when_the_app_was_granted_it() {
        assert_eq!(
            reviews(&[]).thread_resolution(),
            ThreadResolution::LeftToMaintainer
        );
        assert_eq!(
            resolving(&[]).thread_resolution(),
            ThreadResolution::Resolves
        );
    }

    #[test]
    fn without_the_permission_nothing_is_sent_to_resolve() {
        let reviews = reviews(&[]);
        let error = reviews.resolve_thread("T1").unwrap_err();
        assert!(error.contains("Contents: write"), "{error}");
        assert!(sent(&reviews).is_empty());
    }

    #[test]
    fn failures_name_what_failed_and_never_the_token() {
        let post = ReviewPost {
            event: ReviewEvent::Comment,
            commit_sha: "abc123",
            body: "x",
            comments: &[],
        };
        let failure = || -> Reply { Ok((401, r#"{"message": "Bad credentials"}"#)) };
        let errors = [
            (
                "pull request",
                reviews(&[failure()]).pull_request(7).unwrap_err(),
            ),
            ("diff", reviews(&[failure()]).diff(7).unwrap_err()),
            (
                "threads",
                reviews(&[failure()]).unresolved_threads(7).unwrap_err(),
            ),
            (
                "post",
                match reviews(&[failure()]).post_review(7, &post).unwrap_err() {
                    PostError::Refused(message) | PostError::Unknown(message) => message,
                },
            ),
            (
                "resolve",
                resolving(&[MINTED, Err("connection reset")])
                    .resolve_thread("T1")
                    .unwrap_err(),
            ),
        ];
        for (what, error) in errors {
            assert!(
                error.contains("my-org/widget") || what == "resolve",
                "{what}: {error}"
            );
            assert!(error.contains(what) || what == "threads", "{what}: {error}");
            assert!(!error.contains(FAKE_TOKEN), "{what}: {error}");
            assert!(!error.contains(WRITE_TOKEN), "{what}: {error}");
        }
    }
}
