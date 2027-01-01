//! `status`: what each configured role can do on a repository (D3, D11), and whether
//! the watcher runs on this computer.

use std::path::Path;

use crate::config::{Config, Repo, Role};
use crate::forge::{Access, Forge};
use crate::output::{Check, RoleStatus, StatusReport, WatcherStatus};
use crate::session_log;
use crate::watch::record::{self, Phase, Record};

/// Checks every configured role. `connect` is the keyring and key step; a failure in one
/// role never stops the others.
pub fn check_roles<F: Forge>(
    config: &Config,
    repo: Result<&Repo, &str>,
    watcher: WatcherStatus,
    connect: impl Fn(&str, &Role) -> Result<F, String>,
) -> Result<StatusReport, String> {
    let names = config.role_names().collect::<Vec<_>>();
    if names.is_empty() {
        return Err("no roles are configured; add a [roles.<name>] section".to_owned());
    }
    let repository = match repo {
        Ok(Repo { owner, name }) => Check::ok(format!("{owner}/{name}")),
        Err(reason) => Check::skipped(reason),
    };
    let roles = names
        .into_iter()
        .map(|name| check_role(name, config, repo, &connect))
        .collect();
    Ok(StatusReport {
        repository,
        roles,
        watcher,
    })
}

/// Whether `watch` runs, from the lock it holds and what it recorded in `folder`.
pub fn check_watcher(folder: &Path) -> WatcherStatus {
    let running = session_log::is_held(&record::lock_path(folder));
    let (state, last_error) = match (running, Record::load(folder)) {
        (Ok(running), Ok(record)) => {
            let state = match (running, record.phase) {
                (false, _) => "not running",
                (true, Phase::Watching) => "running",
                (true, Phase::Starting) => {
                    "starting: waiting for the OS keyring; allow access if you are asked"
                }
            };
            (Check::ok(state), record.last_error)
        }
        (Err(error), _) | (_, Err(error)) => (Check::error(error), None),
    };
    WatcherStatus { state, last_error }
}

fn check_role<F: Forge>(
    name: &str,
    config: &Config,
    repo: Result<&Repo, &str>,
    connect: &impl Fn(&str, &Role) -> Result<F, String>,
) -> RoleStatus {
    let skipped_after = |reason: &str| (Check::skipped(reason), Check::skipped(reason));
    let role = |config: Check, keyring: Check, (installation, token): (Check, Check)| RoleStatus {
        role: name.to_owned(),
        config,
        keyring,
        installation,
        token,
    };

    let loaded = match config.role(name) {
        Ok(loaded) => loaded,
        Err(error) => {
            let reason = "role config is invalid";
            return role(
                Check::error(error),
                Check::skipped(reason),
                skipped_after(reason),
            );
        }
    };
    let forge = match connect(name, &loaded) {
        Ok(forge) => forge,
        Err(error) => {
            let reason = "no usable key";
            return role(Check::ok("ok"), Check::error(error), skipped_after(reason));
        }
    };
    let keyring = Check::ok("key found");
    let repo = match repo {
        Ok(repo) => repo,
        Err(_) => {
            let reason = "no repository";
            return role(Check::ok("ok"), keyring, skipped_after(reason));
        }
    };
    let access = match forge.access(repo) {
        Ok(Access::Installed(..)) => (Check::ok("found"), Check::ok("minted")),
        Ok(Access::NotInstalled) => (
            Check::ok("not installed; gh falls back to normal authentication"),
            Check::skipped("not installed"),
        ),
        Err(error) => (Check::error(error), Check::skipped("no installation")),
    };
    role(Check::ok("ok"), keyring, access)
}
