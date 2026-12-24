//! The app's side of the updater: the handle, and what has been done with what it said. The
//! network, the files and the install all run on the updater's thread (`dc_api::update`).

use dc_api::update::{Command, Restart, Status, Updater, Version};

/// The updater, when this run has one. None in a replay, in a build without the `update`
/// feature, and in tests that give none: no update rows are shown then.
#[derive(Default)]
pub struct UpdateHub {
    updater: Option<Updater>,
    /// The version a notification was asked for.
    told: Option<Version>,
    /// The restart was passed on.
    restarted: bool,
}

impl UpdateHub {
    /// The hub over `updater`.
    #[must_use]
    pub fn new(updater: Updater) -> Self {
        Self {
            updater: Some(updater),
            ..Self::default()
        }
    }

    /// Takes in the newest status; whether it changed.
    pub fn poll(&mut self) -> bool {
        self.updater.as_mut().is_some_and(Updater::poll)
    }

    /// Where the update stands.
    #[must_use]
    pub fn status(&self) -> Option<&Status> {
        self.updater.as_ref().map(Updater::status)
    }

    /// Asks the updater for `command`.
    pub fn send(&self, command: Command) {
        if let Some(updater) = &self.updater {
            updater.send(command);
        }
    }

    /// A version to show a notification for, once; `None` when there is none.
    pub(crate) fn take_news(&mut self) -> Option<Version> {
        let version = self.status()?.tell.filter(|v| self.told != Some(*v))?;
        self.told = Some(version);
        self.send(Command::Told(version));
        Some(version)
    }

    /// What the app must do after an install, once.
    pub(crate) fn take_restart(&mut self) -> Option<Restart> {
        if self.restarted {
            return None;
        }
        let restart = self.status()?.restart.clone()?;
        self.restarted = true;
        Some(restart)
    }
}
