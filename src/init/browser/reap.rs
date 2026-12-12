//! Reap a browser opener without blocking the caller.

/// A child whose exit must be observed.
pub(in crate::init) trait ChildWait: Send + 'static {
    fn wait(self);
}

impl ChildWait for std::process::Child {
    fn wait(mut self) {
        // The opener's exit cannot be reported after control returns to the caller.
        let _ = std::process::Child::wait(&mut self);
    }
}

/// Arrange for a child to be reaped off the caller's thread.
pub(in crate::init) fn reap(child: impl ChildWait) {
    std::thread::spawn(move || child.wait());
}
