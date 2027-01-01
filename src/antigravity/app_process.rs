//! The app process that started the sidecar. A sidecar that outlives it, as after a crash,
//! can create nothing and would set aside every job it took.

/// Whatever started this process.
#[derive(Debug, Clone, Copy)]
pub struct AppProcess(Option<u32>);

impl AppProcess {
    pub fn starter() -> Self {
        Self(parent_id())
    }

    /// An error once it has ended, which is to end the sidecar.
    pub fn still_running(self) -> Result<(), String> {
        if parent_id() == self.0 {
            Ok(())
        } else {
            Err("the app that started the sidecar has ended".to_owned())
        }
    }
}

#[cfg(unix)]
fn parent_id() -> Option<u32> {
    Some(std::os::unix::process::parent_id())
}

/// Windows does not tell a process that its parent has ended.
#[cfg(not(unix))]
fn parent_id() -> Option<u32> {
    None
}
