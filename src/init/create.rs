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

use super::browser::Browser;
use super::callback::new_state;
use super::form::form_page;
use super::role_config::{load_config, refuse_configured, refuse_stored, write_role};
use super::{APP_NAME_PREFIX, Preset};
use crate::config::{Provider, Role};
use crate::forge::AppRegistry;
use crate::secrets::SecretStore;

/// A bound callback endpoint used by the manifest flow.
pub trait CallbackFlow {
    fn page_url(&self) -> String;
    fn redirect_url(&self) -> String;
    fn wait_for_code(&self, page: &str, state: &str, timeout: Duration) -> Result<String, String>;
}

/// Binds a callback endpoint after the role and key have been checked.
pub trait CallbackFactory {
    type Server: CallbackFlow;
    fn bind(&self) -> Result<Self::Server, String>;
}

/// Everything `init` touches outside this process.
pub struct Environment<'a, Keys, Registry, Opener, Callback> {
    /// Organization login, or the personal account by default.
    pub org: Option<&'a str>,
    /// Initial name suggested on GitHub's confirmation page.
    pub name: Option<&'a str>,
    pub config_path: &'a Path,
    pub keys: &'a Keys,
    pub registry: &'a Registry,
    pub browser: &'a Opener,
    pub callback: &'a Callback,
    /// How long to wait for the person to confirm the app on GitHub.
    pub wait: Duration,
}

/// Creates the GitHub App for `role_name`, stores its key and writes the role.
/// What the person needs to do and see goes to `notes`.
pub fn init_role(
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
        org,
        name,
        config_path,
        keys,
        registry,
        browser,
        callback,
        wait,
    } = environment;
    let preset = Preset::for_role(role_name)?;
    let settings = app_settings(*org)?;
    let name = match name {
        None => format!("{APP_NAME_PREFIX}{role_name}"),
        Some(name) if name.trim().is_empty() || name.chars().any(char::is_control) => {
            return Err("app name must be nonblank and contain no control characters".into());
        }
        Some(name) => name.to_string(),
    };
    refuse_configured(role_name, &load_config(config_path)?)?;
    refuse_stored(role_name, *keys)?;

    let server = callback.bind()?;
    let state = new_state()?;
    let manifest = preset.manifest(&name, &server.redirect_url());
    let page = form_page(&settings, &manifest, &state);
    say(
        notes,
        &format!(
            "Opening GitHub to create the app `{name}`. Check the name there \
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
             {settings}/{} and retry the same `rolane init {role_name}` command",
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

fn app_settings(org: Option<&str>) -> Result<String, String> {
    let Some(org) = org else {
        return Ok("https://github.com/settings/apps".into());
    };
    if org.is_empty()
        || !org
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err(
            "expected a GitHub organization login with only letters, digits and hyphens".into(),
        );
    }
    Ok(format!(
        "https://github.com/organizations/{org}/settings/apps"
    ))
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
