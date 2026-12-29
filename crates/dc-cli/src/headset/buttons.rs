//! A single reversible `GameBuds` gesture, using the names offered by the selected headset.

use clap::{Args, ValueEnum};
use dc_api::headsets::{Extra, HeadsetSetting, HeadsetSnapshot};

use super::{Failure, extra_setting};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Ear {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Press {
    Single,
    Double,
}

#[derive(Debug, Args)]
pub(crate) struct Button {
    ear: Ear,
    press: Press,
    /// An action listed by `dcx headset status`, such as `play-pause` or `next-track`.
    action: String,
}

impl Button {
    pub(super) fn setting(&self, s: &HeadsetSnapshot) -> Result<HeadsetSetting, Failure> {
        let what = match (self.ear, self.press) {
            (Ear::Left, Press::Single) => Extra::GameBudsLeftSingle,
            (Ear::Left, Press::Double) => Extra::GameBudsLeftDouble,
            (Ear::Right, Press::Single) => Extra::GameBudsRightSingle,
            (Ear::Right, Press::Double) => Extra::GameBudsRightDouble,
        };
        if let Some(reason) = s.button_lock(what) {
            return Err(Failure::new(1, format!("{}: {reason}", what.title())));
        }
        extra_setting(s, what, &self.action)
    }
}
