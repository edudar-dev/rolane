use std::sync::mpsc;

use rolane::init::browser::reap::{ChildWait, reap};

struct WaitingChild {
    release: mpsc::Receiver<()>,
    finished: mpsc::Sender<()>,
}

impl ChildWait for WaitingChild {
    fn wait(self) {
        self.release.recv().expect("released");
        self.finished.send(()).expect("observed");
    }
}

#[test]
fn reaps_without_waiting_on_the_caller() {
    let (release, released) = mpsc::channel();
    let (finished, observed) = mpsc::channel();
    reap(WaitingChild {
        release: released,
        finished,
    });
    release.send(()).expect("child is waiting");
    observed.recv().expect("child was reaped");
}
