use std::cell::Cell;
use std::time::Duration;

use crate::support::memory_store::MemoryStore;
use crate::support::temp_dir::TempDir;
use rolane::forge::{AppRegistry, NewApp};
use rolane::init::browser::Browser;
use rolane::init::create::{CallbackFactory, CallbackFlow, Environment, init_role};

struct Unavailable;
struct Server;

impl CallbackFlow for Server {
    fn page_url(&self) -> String {
        String::new()
    }
    fn redirect_url(&self) -> String {
        String::new()
    }
    fn wait_for_code(&self, _: &str, _: &str, _: Duration) -> Result<String, String> {
        Err("unused server".into())
    }
}

impl CallbackFactory for Unavailable {
    type Server = Server;
    fn bind(&self) -> Result<Server, String> {
        Err("callback unavailable".into())
    }
}

struct Registry;
impl AppRegistry for Registry {
    fn convert_manifest(&self, _: &str) -> Result<NewApp, String> {
        Err("unused registry".into())
    }
    fn bot_user_id(&self, _: &str) -> Result<u64, String> {
        Err("unused registry".into())
    }
}
struct Opener(Cell<bool>);
impl Browser for Opener {
    fn open(&self, _: &str) -> Result<(), String> {
        self.0.set(true);
        Err("unused opener".into())
    }
}

#[test]
fn reports_callback_binding_failure_before_opening_the_browser() {
    let dir = TempDir::new();
    let path = dir.config();
    let opener = Opener(Cell::new(false));
    let environment = Environment {
        org: None,
        name: None,
        config_path: &path,
        keys: &MemoryStore::default(),
        registry: &Registry,
        browser: &opener,
        callback: &Unavailable,
        wait: Duration::ZERO,
    };
    let error = init_role("reviewer", &environment, &mut Vec::new()).unwrap_err();
    assert_eq!(error, "callback unavailable");
    assert!(!opener.0.get());
}
