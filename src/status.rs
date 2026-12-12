//! `status`: what each configured role can do on a repository (D3, D11).

use crate::config::{Config, Repo, Role};
use crate::forge::{Access, Forge};
use crate::output::{Check, RoleStatus, StatusReport};

/// Checks every configured role. `connect` is the keyring and key step; a failure in one
/// role never stops the others.
pub(crate) fn check_roles<F: Forge>(
    config: &Config,
    repo: Result<&Repo, &str>,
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
    Ok(StatusReport { repository, roles })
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
