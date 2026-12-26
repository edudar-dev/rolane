use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use crate::support::memory_store::MemoryStore;
use crate::support::temp_dir::TempDir;
use rolane::config::{Config, Provider, Role};
use rolane::forge::{AppRegistry, NewApp};
use rolane::init::browser::Browser;
use rolane::init::create::{CallbackFactory, CallbackFlow, Environment, init_role};
use rolane::secrets::{Secret, SecretStore};

const FAKE_PEM: &str = "not-a-real-key";
const CODE: &str = "c0de";
const PATIENCE: Duration = Duration::from_secs(30);
const INSTALL_URL: &str = "https://github.com/apps/myname-reviewer/installations/new";
const OTHER_ROLE: &str = "[roles.implementer]\nprovider = \"github\"\napp_id = 2\n\
    slug = \"myname-implementer\"\nbot_user_id = 20\n";

#[derive(Default)]
struct FakeBrowser {
    opened: RefCell<Vec<String>>,
    redirect: bool,
    failing_for: Option<&'static str>,
}
impl FakeBrowser {
    fn confirming() -> Self {
        Self {
            redirect: true,
            ..Self::default()
        }
    }
}
impl Browser for FakeBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        self.opened.borrow_mut().push(url.to_owned());
        if self.failing_for == Some(url) {
            Err("no browser".into())
        } else {
            Ok(())
        }
    }
}
struct FakeCallback {
    redirect: bool,
    page: std::rc::Rc<RefCell<String>>,
}
impl CallbackFactory for FakeCallback {
    type Server = Self;
    fn bind(&self) -> Result<Self, String> {
        Ok(Self {
            redirect: self.redirect,
            page: self.page.clone(),
        })
    }
}
impl CallbackFlow for FakeCallback {
    fn page_url(&self) -> String {
        "http://127.0.0.1:1234/".into()
    }
    fn redirect_url(&self) -> String {
        "http://127.0.0.1:1234/callback".into()
    }
    fn wait_for_code(&self, page: &str, state: &str, _: Duration) -> Result<String, String> {
        assert!(page.contains(&format!("?state={state}")));
        self.page.replace(page.to_owned());
        if self.redirect {
            Ok(CODE.into())
        } else {
            Err("GitHub did not redirect back".into())
        }
    }
}

/// An in-memory keyring that can be locked, so storing a key fails.
#[derive(Default)]
struct Keys {
    inner: MemoryStore,
    locked: bool,
}

impl SecretStore for Keys {
    fn get(&self, role: &str) -> Result<Secret, String> {
        self.inner.get(role)
    }

    fn contains(&self, role: &str) -> Result<bool, String> {
        self.inner.contains(role)
    }

    fn set(&self, role: &str, secret: &Secret) -> Result<(), String> {
        if self.locked {
            return Err("the keychain is locked".to_owned());
        }
        self.inner.set(role, secret)
    }
}

/// Answers the two registration calls and records the code it was given.
struct FakeRegistry {
    bot_user_id: Result<u64, String>,
    codes: RefCell<Vec<String>>,
    /// Runs just before the bot lookup, to change the world while the person waits.
    meanwhile: Option<Box<dyn Fn()>>,
}

impl FakeRegistry {
    fn new() -> Self {
        Self {
            bot_user_id: Ok(987654321),
            codes: RefCell::default(),
            meanwhile: None,
        }
    }
}

impl AppRegistry for FakeRegistry {
    fn convert_manifest(&self, code: &str) -> Result<NewApp, String> {
        self.codes.borrow_mut().push(code.to_owned());
        Ok(NewApp {
            app_id: 123456,
            slug: "myname-reviewer".to_owned(),
            key: Secret::new(FAKE_PEM.as_bytes().to_vec()),
        })
    }

    fn bot_user_id(&self, _slug: &str) -> Result<u64, String> {
        if let Some(meanwhile) = &self.meanwhile {
            meanwhile();
        }
        self.bot_user_id.clone()
    }
}

struct Run {
    outcome: Result<Role, String>,
    notes: String,
    keys: Keys,
    registry: FakeRegistry,
    browser: FakeBrowser,
}

fn run(role_name: &str, config_path: &Path, browser: FakeBrowser, wait: Duration) -> Run {
    let (keys, registry) = (Keys::default(), FakeRegistry::new());
    run_with(role_name, config_path, keys, registry, browser, wait)
}

fn run_with(
    role_name: &str,
    config_path: &Path,
    keys: Keys,
    registry: FakeRegistry,
    browser: FakeBrowser,
    wait: Duration,
) -> Run {
    let mut notes = Vec::new();
    let callback = FakeCallback {
        redirect: browser.redirect,
        page: Default::default(),
    };
    let environment = Environment {
        org: None,
        name: None,
        config_path,
        keys: &keys,
        registry: &registry,
        browser: &browser,
        callback: &callback,
        wait,
    };
    let outcome = init_role(role_name, &environment, &mut notes);
    let notes = String::from_utf8(notes).expect("UTF-8 notes");
    Run {
        outcome,
        notes,
        keys,
        registry,
        browser,
    }
}

fn reviewer() -> Role {
    Role {
        provider: Provider::Github,
        app_id: 123456,
        slug: "myname-reviewer".to_owned(),
        bot_user_id: 987654321,
    }
}

#[test]
fn organization_and_custom_name_reach_github_without_changing_the_role() {
    let dir = TempDir::new();
    let callback = FakeCallback {
        redirect: true,
        page: Default::default(),
    };
    let environment = Environment {
        org: Some("example-team"),
        name: Some("Review & Check"),
        config_path: &dir.config(),
        keys: &Keys::default(),
        registry: &FakeRegistry::new(),
        browser: &FakeBrowser::confirming(),
        callback: &callback,
        wait: PATIENCE,
    };
    let mut notes = Vec::new();
    assert_eq!(
        init_role("reviewer", &environment, &mut notes),
        Ok(reviewer())
    );
    let page = callback.page.borrow();
    assert!(
        page.contains("https://github.com/organizations/example-team/settings/apps/new?state=")
    );
    assert!(page.contains("&quot;name&quot;:&quot;Review &amp; Check&quot;"));
    assert!(String::from_utf8(notes).unwrap().contains("Review & Check"));
}

#[test]
fn creates_the_role_stores_the_key_and_keeps_other_roles() {
    let dir = TempDir::new();
    std::fs::write(dir.config(), OTHER_ROLE).unwrap();
    let run = run(
        "reviewer",
        &dir.config(),
        FakeBrowser::confirming(),
        PATIENCE,
    );

    assert_eq!(run.outcome, Ok(reviewer()));
    assert_eq!(
        run.keys.get("reviewer").unwrap().expose(),
        FAKE_PEM.as_bytes()
    );
    assert_eq!(*run.registry.codes.borrow(), [CODE]);
    let config = Config::load(&dir.config()).unwrap();
    assert_eq!(config.role("reviewer"), Ok(reviewer()));
    assert_eq!(config.role("implementer").unwrap().app_id, 2);
    assert!(run.notes.contains("rolane-reviewer"), "{}", run.notes);
    assert!(!run.notes.contains(FAKE_PEM));
    let opened = run.browser.opened.borrow();
    assert!(opened[0].starts_with("http://127.0.0.1:"), "{opened:?}");
    assert_eq!(opened[1], INSTALL_URL);
}

#[test]
fn a_role_without_a_preset_fails_before_anything_happens() {
    let dir = TempDir::new();
    let run = run(
        "planner",
        &dir.config(),
        FakeBrowser::confirming(),
        PATIENCE,
    );
    assert!(
        run.outcome
            .unwrap_err()
            .contains("no preset for role `planner`")
    );
    assert!(run.browser.opened.borrow().is_empty());
    assert!(!dir.config().exists());
}

#[test]
fn a_configured_role_is_refused_before_the_browser_opens() {
    let dir = TempDir::new();
    std::fs::write(dir.config(), OTHER_ROLE).unwrap();
    let run = run(
        "implementer",
        &dir.config(),
        FakeBrowser::confirming(),
        PATIENCE,
    );
    assert!(
        run.outcome
            .unwrap_err()
            .contains("already in the config file")
    );
    assert!(run.browser.opened.borrow().is_empty());
}

#[test]
fn a_stored_key_is_refused_and_left_alone() {
    let dir = TempDir::new();
    let keys = Keys::default();
    keys.set("reviewer", &Secret::new(b"older-key".to_vec()))
        .unwrap();
    let (registry, browser) = (FakeRegistry::new(), FakeBrowser::confirming());
    let run = run_with("reviewer", &dir.config(), keys, registry, browser, PATIENCE);
    assert!(run.outcome.unwrap_err().contains("already has a key"));
    assert_eq!(run.keys.get("reviewer").unwrap().expose(), b"older-key");
    assert!(run.browser.opened.borrow().is_empty());
}

#[test]
fn no_confirmation_in_time_creates_nothing() {
    let dir = TempDir::new();
    let run = run(
        "reviewer",
        &dir.config(),
        FakeBrowser::default(),
        Duration::ZERO,
    );
    assert!(run.outcome.unwrap_err().contains("did not redirect back"));
    assert!(run.registry.codes.borrow().is_empty());
    assert!(run.keys.get("reviewer").is_err());
    assert!(!dir.config().exists());
}

#[test]
fn a_key_that_cannot_be_stored_is_reported_with_the_app_to_delete() {
    let dir = TempDir::new();
    let keys = Keys {
        locked: true,
        ..Keys::default()
    };
    let (registry, browser) = (FakeRegistry::new(), FakeBrowser::confirming());
    let run = run_with("reviewer", &dir.config(), keys, registry, browser, PATIENCE);
    let error = run.outcome.unwrap_err();
    assert!(error.contains("the keychain is locked"), "{error}");
    assert!(error.contains("settings/apps/myname-reviewer"), "{error}");
    assert!(!error.contains(FAKE_PEM), "{error}");
    assert!(!dir.config().exists());
    assert!(
        !run.browser
            .opened
            .borrow()
            .iter()
            .any(|url| url == INSTALL_URL)
    );
}

#[test]
fn a_failed_bot_lookup_keeps_the_key_and_says_how_to_finish() {
    let dir = TempDir::new();
    let mut registry = FakeRegistry::new();
    registry.bot_user_id = Err("offline".to_owned());
    let browser = FakeBrowser::confirming();
    let run = run_with(
        "reviewer",
        &dir.config(),
        Keys::default(),
        registry,
        browser,
        PATIENCE,
    );
    let error = run.outcome.unwrap_err();
    assert!(
        error.contains("`myname-reviewer` (id 123456) exists"),
        "{error}"
    );
    assert!(error.contains("offline"), "{error}");
    assert!(
        error.contains("gh api 'users/myname-reviewer[bot]'"),
        "{error}"
    );
    assert!(!error.contains(FAKE_PEM), "{error}");
    assert!(run.keys.contains("reviewer").unwrap());
    assert!(!dir.config().exists());
}

const OTHER_ROLE_REVIEWER: &str = "[roles.reviewer]\nprovider = \"github\"\napp_id = 7\n\
    slug = \"theirs\"\nbot_user_id = 70\n";

#[test]
fn a_failed_config_write_keeps_the_key_and_prints_the_role_to_add() {
    let dir = TempDir::new();
    let path = dir.config();
    let mut registry = FakeRegistry::new();
    let blocker = path.clone();
    registry.meanwhile = Some(Box::new(move || std::fs::create_dir(&blocker).unwrap()));
    let browser = FakeBrowser::confirming();
    let run = run_with(
        "reviewer",
        &path,
        Keys::default(),
        registry,
        browser,
        PATIENCE,
    );
    let error = run.outcome.unwrap_err();
    assert!(
        error.contains("private key is stored in the OS keyring"),
        "{error}"
    );
    assert!(error.contains("[roles.reviewer]"), "{error}");
    assert!(error.contains("bot_user_id = 987654321"), "{error}");
    assert!(!error.contains(FAKE_PEM), "{error}");
    assert!(run.keys.contains("reviewer").unwrap());
}

#[test]
fn a_role_added_while_waiting_is_not_overwritten() {
    let dir = TempDir::new();
    let path = dir.config();
    let mut registry = FakeRegistry::new();
    let writer = path.clone();
    registry.meanwhile = Some(Box::new(move || {
        std::fs::write(&writer, OTHER_ROLE_REVIEWER).unwrap()
    }));
    let browser = FakeBrowser::confirming();
    let run = run_with(
        "reviewer",
        &path,
        Keys::default(),
        registry,
        browser,
        PATIENCE,
    );
    assert!(
        run.outcome
            .unwrap_err()
            .contains("already in the config file")
    );
    assert_eq!(
        Config::load(&path)
            .unwrap()
            .role("reviewer")
            .unwrap()
            .app_id,
        7
    );
}

#[test]
fn both_addresses_are_printed_even_when_the_opener_starts() {
    let dir = TempDir::new();
    let run = run(
        "reviewer",
        &dir.config(),
        FakeBrowser::confirming(),
        PATIENCE,
    );
    assert_eq!(run.outcome, Ok(reviewer()));
    let page = run.browser.opened.borrow()[0].clone();
    for url in [page.as_str(), INSTALL_URL] {
        let line = format!("If no browser appeared, open this address: {url}");
        assert!(run.notes.contains(&line), "{}", run.notes);
    }
    assert!(!run.notes.contains("Could not start"), "{}", run.notes);
}

#[test]
fn an_unopenable_install_page_is_a_notice_with_the_address() {
    let dir = TempDir::new();
    let browser = FakeBrowser {
        failing_for: Some(INSTALL_URL),
        ..FakeBrowser::confirming()
    };
    let run = run("reviewer", &dir.config(), browser, PATIENCE);
    assert_eq!(run.outcome, Ok(reviewer()));
    assert!(
        run.notes.contains(&format!(
            "Could not start the browser (no browser). Open this address: {INSTALL_URL}"
        )),
        "{}",
        run.notes
    );
}
