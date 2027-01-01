use crate::support::temp_dir::TempDir;
use rolane::config::{Config, Repo, Role};
use rolane::forge::{Access, Forge, Token};
use rolane::output::{Check, StatusReport, WatcherStatus};
use rolane::session_log::claim;
use rolane::status::{check_roles, check_watcher};
use rolane::watch::record::{Recorder, lock_path};

const CONFIG: &str = r#"
[roles.implementer]
provider = "github"
app_id = 234567
slug = "myname-implementer"
bot_user_id = 234567890

[roles.planner]
provider = "gitlab"

[roles.reviewer]
provider = "github"
app_id = 123456
slug = "myname-reviewer"
bot_user_id = 123456789
"#;

const FAKE_TOKEN: &str = "not-a-real-token";

#[derive(Clone, Copy)]
enum Scripted {
    Installed,
    NotInstalled,
    Failed(&'static str),
}

struct FakeForge(Scripted);

impl Forge for FakeForge {
    fn access(&self, _repo: &Repo) -> Result<Access, String> {
        match self.0 {
            Scripted::Installed => Ok(Access::Installed(Token::new(FAKE_TOKEN.into()), None)),
            Scripted::NotInstalled => Ok(Access::NotInstalled),
            Scripted::Failed(error) => Err(error.to_owned()),
        }
    }
}

fn widget() -> Repo {
    Repo {
        owner: "my-org".into(),
        name: "widget".into(),
    }
}

fn stopped() -> WatcherStatus {
    WatcherStatus {
        state: Check::ok("not running"),
        last_error: None,
    }
}

fn config(text: &str) -> Config {
    toml::from_str(text).expect("parses")
}

/// Statuses of `implementer`, `planner` and `reviewer`, in that order, when connecting
/// gives each role the scripted forge or error.
fn check(
    repo: Result<&Repo, &str>,
    implementer: Result<Scripted, &str>,
    reviewer: Result<Scripted, &str>,
) -> StatusReport {
    let connect = |name: &str, _: &Role| {
        let scripted = match name {
            "implementer" => implementer,
            "reviewer" => reviewer,
            other => panic!("`{other}` must not be connected"),
        };
        scripted.map(FakeForge).map_err(str::to_owned)
    };
    check_roles(&config(CONFIG), repo, stopped(), connect).expect("a report")
}

#[test]
fn installed_role_mints_and_uninstalled_role_falls_back() {
    let widget = widget();
    let report = check(
        Ok(&widget),
        Ok(Scripted::NotInstalled),
        Ok(Scripted::Installed),
    );
    assert_eq!(report.repository, Check::ok("my-org/widget"));
    let [implementer, planner, reviewer] = &report.roles[..] else {
        panic!("three roles");
    };
    let fallback = "not installed; gh falls back to normal authentication";
    assert_eq!(implementer.installation, Check::ok(fallback));
    assert_eq!(implementer.token, Check::skipped("not installed"));
    assert_eq!(reviewer.keyring, Check::ok("key found"));
    assert_eq!(reviewer.installation, Check::ok("found"));
    assert_eq!(reviewer.token, Check::ok("minted"));
    // The gitlab role is reported without stopping the others or being connected.
    assert!(
        planner
            .config
            .to_string()
            .contains("unsupported provider `gitlab`")
    );
    assert_eq!(planner.keyring, Check::skipped("role config is invalid"));
    assert!(report.has_errors());
}

#[test]
fn keyring_failure_is_an_error_and_skips_the_forge_steps() {
    let widget = widget();
    let report = check(Ok(&widget), Err("no private key"), Ok(Scripted::Installed));
    let implementer = &report.roles[0];
    assert_eq!(implementer.keyring, Check::error("no private key"));
    assert_eq!(implementer.installation, Check::skipped("no usable key"));
    assert_eq!(implementer.token, Check::skipped("no usable key"));
    assert_eq!(report.roles[2].installation, Check::ok("found"));
}

#[test]
fn forge_failure_is_an_error_not_a_fallback() {
    let widget = widget();
    let failed = Scripted::Failed("cannot look up the app installation");
    let report = check(Ok(&widget), Ok(failed), Ok(Scripted::Installed));
    let implementer = &report.roles[0];
    assert!(
        implementer
            .installation
            .to_string()
            .starts_with("error: cannot look up")
    );
    assert_eq!(implementer.token, Check::skipped("no installation"));
}

#[test]
fn missing_repository_still_checks_the_keyring() {
    let report = check(
        Err("pass --repo"),
        Err("no private key"),
        Ok(Scripted::Installed),
    );
    assert_eq!(report.repository, Check::skipped("pass --repo"));
    assert_eq!(report.roles[0].keyring, Check::error("no private key"));
    let reviewer = &report.roles[2];
    assert_eq!(reviewer.keyring, Check::ok("key found"));
    assert_eq!(reviewer.installation, Check::skipped("no repository"));
}

#[test]
fn no_roles_is_an_error() {
    let connect = |_: &str, _: &Role| Ok(FakeForge(Scripted::Installed));
    let error = check_roles(&config(""), Ok(&widget()), stopped(), connect).unwrap_err();
    assert!(error.contains("no roles"), "{error}");
}

#[test]
fn the_watcher_is_running_while_its_lock_is_held() {
    let folder = TempDir::new();
    assert_eq!(check_watcher(&folder.0), stopped());
    let mut recorder = Recorder::starting(&folder.0, std::time::SystemTime::now).unwrap();
    let held = claim(&lock_path(&folder.0)).unwrap();
    assert!(held.is_some());
    let starting = check_watcher(&folder.0).state.to_string();
    assert!(starting.contains("keyring"), "{starting}");
    recorder.watching().unwrap();
    assert_eq!(check_watcher(&folder.0).state, Check::ok("running"));
}

#[test]
fn a_stopped_watcher_keeps_its_last_error() {
    let folder = TempDir::new();
    let mut recorder = Recorder::starting(&folder.0, std::time::SystemTime::now).unwrap();
    recorder.failed("refused").unwrap();
    let status = check_watcher(&folder.0);
    assert_eq!(status.state, Check::ok("not running"));
    assert_eq!(status.last_error.unwrap().text, "refused");
}

#[test]
fn a_record_that_cannot_be_read_is_an_error_of_the_watcher_only() {
    let folder = TempDir::new();
    std::fs::write(folder.0.join("state.json"), "{").unwrap();
    let state = check_watcher(&folder.0).state.to_string();
    assert!(state.starts_with("error: invalid"), "{state}");
}
