use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::support::temp_dir::TempDir;
use rolane::session_log::claim;
use rolane::watch::install::{Removal, install, uninstall};
use rolane::watch::log;
use rolane::watch::login_service::{Launchd, plist_path};
use rolane::watch::record;

/// What launchd holds, and what was asked of it.
#[derive(Default)]
struct State {
    loaded: bool,
    /// How many looks still find the agent loaded after it was told to unload.
    lingering: u32,
    unloading: bool,
    refuses_to_load: bool,
    journal: Vec<&'static str>,
}

#[derive(Clone, Default)]
struct FakeLaunchd(Rc<RefCell<State>>);

impl Launchd for FakeLaunchd {
    fn is_loaded(&mut self) -> Result<bool, String> {
        let mut state = self.0.borrow_mut();
        if state.unloading {
            match state.lingering.checked_sub(1) {
                Some(left) => state.lingering = left,
                None => (state.loaded, state.unloading) = (false, false),
            }
        }
        Ok(state.loaded)
    }

    fn load(&mut self, plist: &Path) -> Result<(), String> {
        let mut state = self.0.borrow_mut();
        assert!(plist.is_file(), "the agent is written before it is loaded");
        assert!(!state.loaded, "launchd refuses to load a loaded agent");
        state.journal.push("load");
        if state.refuses_to_load {
            return Err("Bootstrap failed".into());
        }
        state.loaded = true;
        Ok(())
    }

    fn unload(&mut self) -> Result<(), String> {
        let mut state = self.0.borrow_mut();
        state.journal.push("unload");
        state.unloading = true;
        Ok(())
    }

    fn pause(&mut self) {}
}

impl FakeLaunchd {
    fn journal(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.0.borrow_mut().journal)
    }
}

const PROGRAM: &str = "/opt/homebrew/opt/rolane/bin/rolane";

fn installed(home: &TempDir, launchd: &mut FakeLaunchd) -> Result<(), String> {
    install(&home.0, Path::new(PROGRAM), "/usr/bin", launchd)
}

/// A home where the service ran: its agent, logs and records, and a session's log.
fn used(home: &TempDir, launchd: &mut FakeLaunchd) -> (Vec<PathBuf>, PathBuf) {
    installed(home, launchd).unwrap();
    launchd.journal();
    let folder = record::folder(&home.0);
    let log = log::path(&home.0);
    let left = vec![
        plist_path(&home.0),
        log.clone(),
        log::earlier_path(&log),
        folder.join("state.json"),
        folder.join("seen.json"),
        record::lock_path(&folder),
    ];
    let session = home
        .0
        .join(".local/state/rolane/plan/my-org/widget/7-1.log");
    for path in left.iter().skip(1).chain([&session]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "text").unwrap();
    }
    (left, session)
}

#[test]
fn installing_writes_the_agent_and_loads_it() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    installed(&home, &mut launchd).unwrap();
    let agent = std::fs::read_to_string(plist_path(&home.0)).unwrap();
    assert!(agent.contains(PROGRAM), "{agent}");
    assert!(agent.contains("<string>/usr/bin</string>"), "{agent}");
    assert_eq!(launchd.journal(), ["load"]);
}

#[test]
fn installing_again_waits_for_the_old_agent_to_go() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    installed(&home, &mut launchd).unwrap();
    launchd.journal();
    launchd.0.borrow_mut().lingering = 3;
    installed(&home, &mut launchd).unwrap();
    assert_eq!(launchd.journal(), ["unload", "load"]);
}

#[test]
fn a_watcher_started_by_hand_stops_the_installation() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    let _held = claim(&record::lock_path(&record::folder(&home.0))).unwrap();
    let error = installed(&home, &mut launchd).unwrap_err();
    assert!(error.contains("already runs"), "{error}");
    assert!(!plist_path(&home.0).exists());
    assert!(launchd.journal().is_empty());
}

#[test]
fn a_refused_installation_leaves_the_installed_service_loaded() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    installed(&home, &mut launchd).unwrap();
    launchd.journal();
    let _held = claim(&record::lock_path(&record::folder(&home.0))).unwrap();
    installed(&home, &mut launchd).unwrap_err();
    assert_eq!(launchd.journal(), ["unload", "load"]);
}

#[test]
fn an_agent_that_launchd_refuses_is_not_left_behind() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    launchd.0.borrow_mut().refuses_to_load = true;
    let error = installed(&home, &mut launchd).unwrap_err();
    assert!(error.contains("Bootstrap failed"), "{error}");
    assert!(!plist_path(&home.0).exists());
}

#[test]
fn uninstalling_leaves_only_the_session_logs() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    let (left, session) = used(&home, &mut launchd);
    assert_eq!(uninstall(&home.0, &mut launchd), Ok(Removal::Removed));
    assert_eq!(launchd.journal(), ["unload"]);
    for path in left {
        assert!(!path.exists(), "{}", path.display());
    }
    assert!(!record::folder(&home.0).exists());
    assert!(!home.0.join("Library/Logs/rolane").exists());
    assert!(session.is_file());
}

#[test]
fn uninstalling_what_is_not_installed_touches_nothing() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    let seen = record::folder(&home.0).join("seen.json");
    std::fs::create_dir_all(seen.parent().unwrap()).unwrap();
    std::fs::write(&seen, "{}").unwrap();
    assert_eq!(uninstall(&home.0, &mut launchd), Ok(Removal::NotInstalled));
    assert!(launchd.journal().is_empty());
    assert!(seen.is_file());
}

#[test]
fn uninstalling_after_a_refused_reinstall_removes_what_the_service_left() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    let (left, _) = used(&home, &mut launchd);
    launchd.0.borrow_mut().refuses_to_load = true;
    installed(&home, &mut launchd).unwrap_err();
    assert_eq!(uninstall(&home.0, &mut launchd), Ok(Removal::Removed));
    assert!(left.iter().all(|path| !path.exists()));
}

#[test]
fn uninstalling_keeps_the_record_of_a_watcher_started_by_hand() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    let (left, _) = used(&home, &mut launchd);
    let _held = claim(&record::lock_path(&record::folder(&home.0))).unwrap();
    let removal = uninstall(&home.0, &mut launchd);
    assert_eq!(removal, Ok(Removal::RemovedWhileWatching));
    assert!(!plist_path(&home.0).exists());
    assert!(!log::path(&home.0).exists());
    let seen = record::folder(&home.0).join("seen.json");
    assert!(left.contains(&seen) && seen.is_file());
}

#[test]
fn an_agent_that_does_not_unload_is_an_error_and_keeps_its_files() {
    let home = TempDir::new();
    let mut launchd = FakeLaunchd::default();
    let (left, _) = used(&home, &mut launchd);
    launchd.0.borrow_mut().lingering = u32::MAX;
    let error = uninstall(&home.0, &mut launchd).unwrap_err();
    assert!(error.contains("did not unload"), "{error}");
    for path in left {
        assert!(path.exists(), "{}", path.display());
    }
}
