//! Creating a role end to end. The order of effects is the point of this module:
//!
//! 1. Refuse early: an unknown preset, an unreadable config, a role that is already in
//!    the config or a key that is already in the keyring. Nothing has been created yet.
//! 2. Run the manifest flow in the browser and convert the redirect's code into the app.
//! 3. Store the private key in the keyring (D6) before anything else is written: it is
//!    shown once, so it must not be lost to a later failure.
//! 4. Look up the bot account and only then write the role to the config file.
//!
//! A failure after step 2 leaves a real app on GitHub, so its error says what exists and
//! what to do. No error ever contains the key.

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use super::Preset;
use super::browser::Browser;
use super::callback::new_state;
use super::form::form_page;
use super::role_config::{load_config, refuse_configured, refuse_stored, write_role};
use crate::config::{Provider, Role};
use crate::forge::AppRegistry;
use crate::secrets::SecretStore;

/// A bound callback endpoint used by the manifest flow.
pub(crate) trait CallbackFlow {
    fn page_url(&self) -> String;
    fn redirect_url(&self) -> String;
    fn wait_for_code(&self, page: &str, state: &str, timeout: Duration) -> Result<String, String>;
}

/// Binds a callback endpoint after the role and key have been checked.
pub(crate) trait CallbackFactory {
    type Server: CallbackFlow;
    fn bind(&self) -> Result<Self::Server, String>;
}

/// Everything `init` touches outside this process.
pub(crate) struct Environment<'a, Keys, Registry, Opener, Callback> {
    pub(crate) config_path: &'a Path,
    pub(crate) keys: &'a Keys,
    pub(crate) registry: &'a Registry,
    pub(crate) browser: &'a Opener,
    pub(crate) callback: &'a Callback,
    /// How long to wait for the person to confirm the app on GitHub.
    pub(crate) wait: Duration,
}

/// Creates the GitHub App for `role_name`, stores its key and writes the role.
/// What the person needs to do and see goes to `notes`.
pub(crate) fn init_role(
    role_name: &str,
    environment: &Environment<
        impl SecretStore,
        impl AppRegistry,
        impl Browser,
        impl CallbackFactory,
    >,
    notes: &mut impl Write,
) -> Result<Role, String> {
    let Environment {
        config_path,
        keys,
        registry,
        browser,
        callback,
        wait,
    } = environment;
    let preset = Preset::for_role(role_name)?;
    refuse_configured(role_name, &load_config(config_path)?)?;
    refuse_stored(role_name, *keys)?;

    let server = callback.bind()?;
    let state = new_state()?;
    let manifest = preset.manifest(role_name, &server.redirect_url());
    let page = form_page(&manifest, &state);
    say(
        notes,
        &format!(
            "Opening GitHub to create the app `rolane-{role_name}`. Check the name there \
             (app names are unique, so change it if it is taken) and press \
             `Create GitHub App`."
        ),
    );
    // The socket is bound, so it already queues connections while the browser starts.
    open_or_print(*browser, &server.page_url(), notes);
    let code = server.wait_for_code(&page, &state, *wait)?;

    let app = registry.convert_manifest(&code)?;
    keys.set(role_name, &app.key).map_err(|error| {
        format!(
            "GitHub created the app `{}` (id {}) but its private key could not be stored: \
             {error}. The key was not saved anywhere; delete the app at \
             https://github.com/settings/apps/{} and run `rolane init {role_name}` again",
            app.slug, app.app_id, app.slug
        )
    })?;
    say(
        notes,
        &format!(
            "Created the app `{}`; its private key is in the OS keyring. Install it on the \
             repositories it should act on.",
            app.slug
        ),
    );
    open_or_print(
        *browser,
        &format!("https://github.com/apps/{}/installations/new", app.slug),
        notes,
    );

    let created = |detail: String| {
        format!(
            "the app `{}` (id {}) exists and its private key is stored in the OS keyring \
             (service `rolane`, account `{role_name}`), but {detail}",
            app.slug, app.app_id
        )
    };
    let bot_user_id = registry.bot_user_id(&app.slug).map_err(|error| {
        created(format!(
            "the role was not written to {}: {error}. Find the ID with \
             `gh api 'users/{}[bot]' --jq .id`, then add the role by hand",
            config_path.display(),
            app.slug
        ))
    })?;
    let role = Role {
        provider: Provider::Github,
        app_id: app.app_id,
        slug: app.slug.clone(),
        bot_user_id,
    };
    write_role(role_name, &role, config_path).map_err(|error| {
        created(format!(
            "the role was not written to {}: {error}. Add this by hand:\n\
             [roles.{role_name}]\nprovider = \"github\"\napp_id = {}\nslug = \"{}\"\n\
             bot_user_id = {}",
            config_path.display(),
            role.app_id,
            role.slug,
            role.bot_user_id
        ))
    })?;
    Ok(role)
}

fn say(notes: &mut impl Write, line: &str) {
    // Notes are advice for the person; failing to print one must not abandon the flow.
    let _ = writeln!(notes, "{line}");
}

/// Opens the address and always prints it: the opener runs detached, so a person whose
/// opener starts but then fails (over SSH, without a display) is never told otherwise.
fn open_or_print(browser: &impl Browser, url: &str, notes: &mut impl Write) {
    match browser.open(url) {
        Ok(()) => say(
            notes,
            &format!("If no browser appeared, open this address: {url}"),
        ),
        Err(error) => say(
            notes,
            &format!("Could not start the browser ({error}). Open this address: {url}"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::Read;
    use std::net::{Ipv4Addr, TcpStream};
    use std::thread::JoinHandle;

    use super::*;
    use crate::config::Config;
    use crate::forge::NewApp;
    use crate::init::temp_dir::TempDir;
    use crate::secrets::{MemoryStore, Secret};

    const FAKE_PEM: &str = "not-a-real-key";
    const CODE: &str = "c0de";
    const PATIENCE: Duration = Duration::from_secs(30);
    const INSTALL_URL: &str = "https://github.com/apps/myname-reviewer/installations/new";
    const OTHER_ROLE_REVIEWER: &str = "[roles.reviewer]\nprovider = \"github\"\napp_id = 7\n\
        slug = \"theirs\"\nbot_user_id = 70\n";
    const OTHER_ROLE: &str = "[roles.implementer]\nprovider = \"github\"\napp_id = 2\n\
        slug = \"myname-implementer\"\nbot_user_id = 20\n";

    /// Plays the person: loads the form page, reads the state off it and follows the
    /// redirect. Other URLs are only recorded.
    #[derive(Default)]
    struct FakeBrowser {
        opened: RefCell<Vec<String>>,
        redirect: bool,
        failing_for: Option<&'static str>,
        clients: RefCell<Vec<JoinHandle<()>>>,
    }

    impl FakeBrowser {
        fn confirming() -> Self {
            Self {
                redirect: true,
                ..Self::default()
            }
        }

        fn finish(&self) {
            for client in self.clients.borrow_mut().drain(..) {
                client.join().expect("the fake browser ran");
            }
        }
    }

    fn fetch(port: u16, target: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connects");
        write!(
            stream,
            "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
        )
        .expect("writes");
        let mut answer = String::new();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("sets");
        stream.read_to_string(&mut answer).expect("reads");
        answer
    }

    impl Browser for FakeBrowser {
        fn open(&self, url: &str) -> Result<(), String> {
            self.opened.borrow_mut().push(url.to_owned());
            if let Some(local) = url.strip_prefix("http://127.0.0.1:") {
                let port = local.trim_end_matches('/').parse().expect("a port");
                // The first open must already find the server listening.
                assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok());
            }
            if self.failing_for == Some(url) {
                return Err("no browser".to_owned());
            }
            if let Some(local) = url
                .strip_prefix("http://127.0.0.1:")
                .filter(|_| self.redirect)
            {
                let port = local.trim_end_matches('/').parse().expect("a port");
                self.clients.borrow_mut().push(std::thread::spawn(move || {
                    let page = fetch(port, "/");
                    let state = page.split("?state=").nth(1).expect("a state");
                    let state = state.split('"').next().expect("a quote");
                    fetch(port, &format!("/callback?code={CODE}&state={state}"));
                }));
            }
            Ok(())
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
        let environment = Environment {
            config_path,
            keys: &keys,
            registry: &registry,
            browser: &browser,
            callback: &super::super::loopback::LoopbackFactory,
            wait,
        };
        let outcome = init_role(role_name, &environment, &mut notes);
        browser.finish();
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
}
