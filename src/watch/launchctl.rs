//! launchd through `launchctl`, for the user's own login service.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::login_service::{LABEL, Launchd};

/// `launchctl print` ends with this for a service that is not loaded.
const NOT_LOADED: i32 = 113;
/// `launchctl bootout` ends with this while the service is still stopping.
const STILL_STOPPING: i32 = 36;
/// `launchctl bootout` ends with this, not with [`NOT_LOADED`], for a service already gone.
const ALREADY_GONE: i32 = 3;
const PAUSE: Duration = Duration::from_millis(100);

/// How `launchctl` ended, and what it said about a failure.
pub struct Answer {
    pub code: Option<i32>,
    pub errors: String,
}

pub struct Launchctl<R> {
    domain: String,
    run: R,
}

impl<R: FnMut(&[&OsStr]) -> Result<Answer, String>> Launchctl<R> {
    /// The agents of the user `uid`, reached by `run`, which is [`run`] outside tests.
    pub fn new(uid: u32, run: R) -> Self {
        Self {
            domain: format!("gui/{uid}"),
            run,
        }
    }

    fn service(&self) -> String {
        format!("{}/{LABEL}", self.domain)
    }
}

fn failed(what: &str, answer: &Answer) -> String {
    let code = answer
        .code
        .map_or_else(|| "a signal".to_owned(), |code| format!("status {code}"));
    format!(
        "`launchctl {what}` ended with {code}: {}",
        answer.errors.trim()
    )
}

impl<R: FnMut(&[&OsStr]) -> Result<Answer, String>> Launchd for Launchctl<R> {
    fn is_loaded(&mut self) -> Result<bool, String> {
        let service = self.service();
        let answer = (self.run)(&["print".as_ref(), service.as_ref()])?;
        match answer.code {
            Some(0) => Ok(true),
            Some(NOT_LOADED) => Ok(false),
            _ => Err(failed("print", &answer)),
        }
    }

    fn load(&mut self, plist: &Path) -> Result<(), String> {
        let domain = self.domain.as_ref();
        let answer = (self.run)(&["bootstrap".as_ref(), domain, plist.as_os_str()])?;
        match answer.code {
            Some(0) => Ok(()),
            _ => Err(failed("bootstrap", &answer)),
        }
    }

    fn unload(&mut self) -> Result<(), String> {
        let service = self.service();
        let answer = (self.run)(&["bootout".as_ref(), service.as_ref()])?;
        match answer.code {
            Some(0 | STILL_STOPPING | ALREADY_GONE) => Ok(()),
            _ => Err(failed("bootout", &answer)),
        }
    }

    fn pause(&mut self) {
        std::thread::sleep(PAUSE);
    }
}

pub fn run(arguments: &[&OsStr]) -> Result<Answer, String> {
    let output = Command::new("launchctl")
        .args(arguments)
        .output()
        .map_err(|error| format!("cannot run launchctl: {error}"))?;
    Ok(Answer {
        code: output.status.code(),
        errors: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// The numeric id of the person running rolane, as `id -u` prints it.
pub fn user_id() -> Result<u32, String> {
    let output = Command::new("id")
        .arg("-u")
        .output()
        .map_err(|error| format!("cannot run id: {error}"))?;
    let printed = String::from_utf8_lossy(&output.stdout);
    let id = printed.trim().parse().ok();
    id.filter(|_| output.status.success())
        .ok_or_else(|| "cannot tell the user id: `id -u` failed".to_owned())
}
