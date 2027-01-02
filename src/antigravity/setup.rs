//! What the Antigravity app's own files say about rolane's sidecar. Their layout is not
//! documented, so whatever is not as expected is an error and never a default.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;

/// The sidecar's folder name, which the app also gives the project it makes for it.
pub const SIDECAR_ID: &str = "rolane-plan";

/// Without these on the sidecar's project, the app's own preset and allow rules would let
/// an agent that is only to plan change files. A sidecar cannot declare deny rules.
pub const DENY_RULES: [&str; 3] = ["command(*)", "write_file(*)", "mcp(*)"];

/// The app's configuration folder, where sidecars are looked for.
pub fn config_folder(home: &Path) -> PathBuf {
    home.join(".gemini/config")
}

/// What declares the sidecar to the app.
pub fn sidecar_file(home: &Path) -> PathBuf {
    config_folder(home)
        .join("sidecars")
        .join(SIDECAR_ID)
        .join("sidecar.json")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Setup {
    /// The app has given the sidecar no project, as before it is first turned on.
    NeverOn,
    Project(Project),
}

/// The project whose permissions the sidecar's conversations get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub on: bool,
    pub allow: Vec<String>,
    pub deny: Vec<String>,
}

impl Project {
    /// The deny rules it still lacks. A narrower rule does not stand in for one of them.
    pub fn missing_rules(&self) -> Vec<&'static str> {
        let has = |rule: &str| self.deny.iter().any(|found| found == rule);
        DENY_RULES.into_iter().filter(|rule| !has(rule)).collect()
    }

    /// Whether it grants reading the clone in `folder`.
    pub fn may_read(&self, folder: &Path) -> bool {
        read_grant(folder).is_ok_and(|grant| self.allow.contains(&grant))
    }
}

/// The permission to read everything in `folder`, as the app writes it.
pub fn read_grant(folder: &Path) -> Result<String, String> {
    let folder = folder
        .to_str()
        .ok_or_else(|| format!("{} is not UTF-8", folder.display()))?;
    Ok(format!("read_file({folder})"))
}

/// What to do about deny rules that are missing.
pub fn steps_for(missing: &[&str]) -> String {
    format!(
        "the `{SIDECAR_ID}` project in the Antigravity app lacks deny rules, without which an \
         agent that is to plan could change files; add them in the project's settings: {}",
        missing.join(", ")
    )
}

/// What to do when the project may not read a clone.
pub fn no_grant(clone: &Path) -> String {
    format!(
        "the sidecar has no read grant for {}; run `rolane sidecar install` again, then turn \
         the sidecar off and on in the app",
        clone.display()
    )
}

/// The app's `config.json`. Other sidecars' entries are not read.
#[derive(Deserialize)]
struct AppConfig {
    #[serde(default)]
    sidecars: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SidecarEntry {
    #[serde(default)]
    enabled: bool,
    project_id: Option<String>,
}

/// One of the app's `projects/<id>.json`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectFile {
    id: String,
    sidecar: ProjectSidecar,
    #[serde(default)]
    permission_grants: Grants,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectSidecar {
    sidecar_id: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grants {
    #[serde(default)]
    permission_grants: Rules,
}

#[derive(Default, Deserialize)]
struct Rules {
    #[serde(default)]
    allow: Vec<String>,
    #[serde(default)]
    deny: Vec<String>,
}

/// Reads the sidecar's entry in the app's config and the project it names.
pub fn read(home: &Path) -> Result<Setup, String> {
    let folder = config_folder(home);
    let config_file = folder.join("config.json");
    let Some(mut config) = load::<AppConfig>(&config_file)? else {
        return Ok(Setup::NeverOn);
    };
    let unexpected = |path: &Path, what: &str| format!("cannot use {}: {what}", path.display());
    let Some(entry) = config.sidecars.remove(SIDECAR_ID) else {
        return Ok(Setup::NeverOn);
    };
    let entry: SidecarEntry = serde_json::from_value(entry)
        .map_err(|error| unexpected(&config_file, &error.to_string()))?;
    let Some(id) = entry.project_id else {
        return match entry.enabled {
            false => Ok(Setup::NeverOn),
            true => Err(unexpected(
                &config_file,
                "the sidecar is on without a project",
            )),
        };
    };
    // The id names a file, so it must not lead anywhere else.
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(unexpected(
            &config_file,
            "the project id is not a file name",
        ));
    }
    let project_file = folder.join("projects").join(format!("{id}.json"));
    let project = load::<ProjectFile>(&project_file)?
        .ok_or_else(|| unexpected(&project_file, "the sidecar's project is not there"))?;
    if project.id != id || project.sidecar.sidecar_id != SIDECAR_ID {
        return Err(unexpected(&project_file, "it is not the sidecar's project"));
    }
    let Rules { allow, deny } = project.permission_grants.permission_grants;
    Ok(Setup::Project(Project {
        on: entry.enabled,
        allow,
        deny,
    }))
}

/// The JSON in the file at `path`, or `None` when there is no file.
fn load<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let text = match std::fs::read_to_string(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        text => text.map_err(|error| format!("cannot read {}: {error}", path.display()))?,
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("cannot use {}: {error}", path.display()))
}
