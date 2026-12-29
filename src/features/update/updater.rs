use super::{install, Status, Version};
use std::io::{Error, Result};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const BETWEEN_CHECKS: Duration = Duration::from_secs(60 * 60);

/// Checks and installs on a thread of its own, one thing at a time.
#[derive(Default)]
pub struct Updater {
    status: Status,
    checked: Option<Instant>,
    work: Option<JoinHandle<Result<Version>>>,
}

impl Updater {
    pub fn new() -> Self {
        Updater { status: install::manager().map_or(Status::Unknown, Status::Managed), ..Default::default() }
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// Looks for a newer version if that was a while ago. Calls `on_done` at the end.
    pub fn check_now_and_then(&mut self, on_done: impl FnOnce() + Send + 'static) {
        let is_recent = self.checked.is_some_and(|at| at.elapsed() < BETWEEN_CHECKS);
        if !is_recent && !matches!(self.status, Status::Ready(_) | Status::Managed(_)) {
            self.check(on_done);
        }
    }

    /// Looks for a newer version. Calls `on_done` at the end.
    pub fn check(&mut self, on_done: impl FnOnce() + Send + 'static) {
        if self.start(install::latest, on_done) {
            self.status = Status::Checking;
        }
    }

    /// Installs the version that is ready. Calls `on_done` at the end.
    pub fn install(&mut self, on_done: impl FnOnce() + Send + 'static) {
        if let Status::Ready(version) = self.status {
            if self.start(move || install::install(version).map(|()| version), on_done) {
                self.status = Status::Installing(version);
            }
        }
    }

    fn start(
        &mut self,
        work: impl FnOnce() -> Result<Version> + Send + 'static,
        on_done: impl FnOnce() + Send + 'static,
    ) -> bool {
        let is_free = self.work.is_none();
        if is_free {
            self.work = Some(std::thread::spawn(move || {
                let result = work();
                on_done();
                result
            }));
        }
        is_free
    }

    /// Call this after `on_done`. Returns whether a new version is in place, which then
    /// needs a restart. A failed check only shows in the status.
    pub fn finish(&mut self) -> Result<bool> {
        let Some(work) = self.work.take() else { return Ok(false) };
        let result = work.join().unwrap_or_else(|_| Err(Error::other("The update stopped unexpectedly.")));
        self.settle(result)
    }

    fn settle(&mut self, result: Result<Version>) -> Result<bool> {
        match (self.status, result) {
            (Status::Installing(_), Ok(_)) => return Ok(true),
            (Status::Installing(version), Err(why)) => {
                self.status = Status::Ready(version);
                return Err(why);
            }
            (_, Ok(latest)) => {
                self.checked = Some(Instant::now());
                self.status = if latest > Version::current() { Status::Ready(latest) } else { Status::Latest };
            }
            (_, Err(_)) => self.status = Status::CheckFailed,
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEWER: Version = Version(9999, 0, 0);

    fn failed() -> Result<Version> {
        Err(Error::other("no network"))
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        for (latest, status) in
            [(NEWER, Status::Ready(NEWER)), (Version::current(), Status::Latest), (Version(0, 0, 0), Status::Latest)]
        {
            let mut updater = Updater::default();
            assert!(!updater.settle(Ok(latest)).unwrap());
            assert_eq!(updater.status(), status);
        }
    }

    #[test]
    fn a_failed_check_is_quiet_and_a_failed_install_can_be_tried_again() {
        let mut updater = Updater::default();
        assert!(!updater.settle(failed()).unwrap());
        assert_eq!((updater.status(), updater.checked), (Status::CheckFailed, None));

        updater.status = Status::Installing(NEWER);
        assert!(updater.settle(failed()).is_err());
        assert_eq!(updater.status(), Status::Ready(NEWER));

        updater.status = Status::Installing(NEWER);
        assert!(updater.settle(Ok(NEWER)).unwrap());
    }
}
