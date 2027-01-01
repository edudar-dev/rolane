//! Where the watcher's lines go, and what of them is kept for `status`.

use super::log::BoundedLog;
use super::record::Recorder;
use super::sessions::ProgramOutput;
use super::watcher::Report;

/// A watcher's lines go to the terminal, or to the log of a service.
pub struct Journal {
    log: Option<BoundedLog>,
    recorder: Option<Recorder>,
}

impl Journal {
    pub fn terminal() -> Self {
        Self {
            log: None,
            recorder: None,
        }
    }

    pub fn logging(log: BoundedLog) -> Self {
        Self {
            log: Some(log),
            recorder: None,
        }
    }

    /// From now on, problems are kept in `recorder` as well.
    pub fn keep_in(&mut self, recorder: Recorder) {
        self.recorder = Some(recorder);
    }

    /// Records that comments are being watched.
    pub fn watching(&mut self) -> Result<(), String> {
        match &mut self.recorder {
            Some(recorder) => recorder.watching(),
            None => Ok(()),
        }
    }

    pub fn report(&mut self, report: Report) {
        match &self.log {
            Some(_) => self.write(report.text()),
            None => println!("{}", report.text()),
        }
        if let Report::Problem(text) = report {
            self.keep(text);
        }
    }

    /// Something wrong beside what a look at GitHub reports.
    pub fn trouble(&mut self, text: &str) {
        match &self.log {
            Some(_) => self.write(text),
            None => eprintln!("rolane: {text}"),
        }
        self.keep(text);
    }

    /// What ended the watch. The terminal shows it anyway, as the command's error.
    pub fn ended(&mut self, error: &str) {
        self.write(error);
        self.keep(error);
    }

    /// Where the programs that start sessions are to print, without a terminal.
    pub fn program_output(&self) -> Result<Option<ProgramOutput>, String> {
        let output = self.log.as_ref().map(|log| {
            let path = log.path().to_owned();
            log.handle().map(|file| ProgramOutput { file, path })
        });
        output.transpose()
    }

    /// Keeps the log to its size, which those programs add to as well.
    pub fn trim(&mut self) {
        if let Some(Err(error)) = self.log.as_mut().map(BoundedLog::trim) {
            self.keep(&error);
        }
    }

    fn write(&mut self, text: &str) {
        if let Some(Err(error)) = self.log.as_mut().map(|log| log.line(text)) {
            self.keep(&error);
        }
    }

    /// That a problem could not be kept is said, and does not end the watch.
    fn keep(&mut self, text: &str) {
        if let Some(Err(error)) = self.recorder.as_mut().map(|recorder| recorder.failed(text)) {
            eprintln!("rolane: {error}");
        }
    }
}
