//! The per-user login service that keeps `watch` running on macOS: a LaunchAgent (D20).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The name launchd knows the watcher by.
pub const LABEL: &str = "dev.edudar.rolane.watch";

/// The least time between two starts. A watcher that cannot go on, say because the
/// keyring was refused, is started again only after this long.
const SECONDS_BETWEEN_STARTS: u32 = 300;

/// launchd, as far as the login service is concerned.
pub trait Launchd {
    fn is_loaded(&mut self) -> Result<bool, String>;
    /// Loads the agent, which starts the watcher.
    fn load(&mut self, plist: &Path) -> Result<(), String>;
    /// Asks for the agent to be unloaded, which stops the watcher.
    fn unload(&mut self) -> Result<(), String>;
    /// Gives launchd, or a watcher that is ending, a moment.
    fn pause(&mut self);
}

pub fn plist_path(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"))
}

/// What launchd is to run: `program` with the `PATH` of `search_path`, in `home`. It
/// names no output file, since launchd never trims one. The sessions a watcher started
/// run on when it is stopped, which `AbandonProcessGroup` sees to.
pub fn plist(program: &str, search_path: &str, home: &str) -> String {
    let (program, search_path, home) = (escape(program), escape(search_path), escape(home));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{LABEL}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{program}</string>
		<string>watch</string>
		<string>--as-service</string>
	</array>
	<key>EnvironmentVariables</key>
	<dict>
		<key>PATH</key>
		<string>{search_path}</string>
	</dict>
	<key>WorkingDirectory</key>
	<string>{home}</string>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<true/>
	<key>ThrottleInterval</key>
	<integer>{SECONDS_BETWEEN_STARTS}</integer>
	<key>AbandonProcessGroup</key>
	<true/>
</dict>
</plist>
"#
    )
}

/// `text` as the content of an XML element.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The path to start rolane by that an upgrade leaves in place. Homebrew installs each
/// version in a folder of its own and keeps `opt/<formula>` pointing at the current one.
pub fn stable_program(program: &Path) -> PathBuf {
    homebrew_link(program).unwrap_or_else(|| program.to_owned())
}

/// `<prefix>/opt/<formula>/bin/<file>` for `<prefix>/Cellar/<formula>/<version>/bin/<file>`.
fn homebrew_link(program: &Path) -> Option<PathBuf> {
    let bin = program.parent().filter(|folder| folder.ends_with("bin"))?;
    let formula = bin.parent()?.parent()?;
    let cellar = formula
        .parent()
        .filter(|folder| folder.ends_with("Cellar"))?;
    let link = cellar.parent()?.join("opt").join(formula.file_name()?);
    Some(link.join("bin").join(program.file_name()?))
}

/// The folders of a `PATH` that mean the same wherever a program is started.
pub fn search_path(path: &OsStr) -> Result<String, String> {
    let folders = std::env::split_paths(path).filter(|folder| folder.is_absolute());
    let joined = std::env::join_paths(folders)
        .map_err(|error| format!("cannot pass on the PATH: {error}"))?
        .into_string()
        .map_err(|_| "cannot pass on the PATH: it is not UTF-8".to_owned())?;
    if joined.is_empty() {
        return Err("the PATH holds no folder to find `git` and the harnesses in".to_owned());
    }
    Ok(joined)
}
