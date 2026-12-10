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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::Token;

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
        check_roles(&config(CONFIG), repo, connect).expect("a report")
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
        let error = check_roles(&config(""), Ok(&widget()), connect).unwrap_err();
        assert!(error.contains("no roles"), "{error}");
    }
}
