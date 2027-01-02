//! Settings for tests: the recording itself says what they are. Never used on a real device: only
//! [`super::InputDevices::replay`] takes it, on a recording whose first line is [`MARK`].
//!
//! Every report it sends is the model's first question for the battery, which stands for "read the settings",
//! "change one" or "read it back" and changes nothing. An answer is JSON: the list of offers, then the list of
//! `[field, {"Ok": setting}]` or `[field, {"Err": error}]`, and if need be the list of fields nobody has tried to
//! change. All are synthetic; no device talks like this.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, LightEffect, Offer};
use dc_protocol::input::settings::{Dialog, Settings};
use dc_protocol::input::{self, Exchange, Frame, Model};

use super::settings::Dialogs;

/// The first line of such a recording.
const MARK: &str = "made-up settings";

/// The first line of a recording whose device answers at once, so that nothing waits for it. Only for tests and `--replay`; the waits themselves
/// are in the conversations (`dc_protocol`), and are checked there.
const NO_WAITS: &str = "no waits";

/// The recording without the line [`NO_WAITS`], which is taken over for the service that is made next on this thread.
pub(super) fn without_waits(recording: &str) -> &str {
    match recording.split_once('\n') {
        Some((first, rest)) if first.trim() == NO_WAITS => {
            super::talk::QUICK.set(true);
            rest
        }
        Some(_) | None => recording,
    }
}

/// The dialogs for a recording, and the recording without the mark.
pub(super) fn dialogs_for(recording: &str) -> (Dialogs, &str) {
    match recording.split_once('\n') {
        Some((first, rest)) if first.trim() == MARK => (DIALOGS, rest),
        Some(_) | None => (Dialogs::REAL, recording),
    }
}

pub(super) const DIALOGS: Dialogs = Dialogs {
    read,
    change,
    for_now: |_, _, _, _| None,
    glance: |_, _, _, _| None,
    // The report that stands for the change is the one whose answer is not read.
    alters: |next| !next.read,
    fresh: Dialogs::REAL.fresh,
    pace: Dialogs::REAL.pace,
};

struct MadeUp {
    frame: Frame,
    /// For each report still to send, whether its answer is read.
    left: Vec<bool>,
    settings: Settings,
}

fn dialog(model: &'static Model, left: Vec<bool>) -> Option<Box<dyn Dialog>> {
    let frame = input::ask(model).next()?.frame?;
    Some(Box::new(MadeUp {
        frame,
        left,
        settings: Settings::default(),
    }))
}

fn read(model: &'static Model, _slot: u8) -> Option<Box<dyn Dialog>> {
    dialog(model, vec![true])
}

fn change(
    model: &'static Model,
    _slot: u8,
    known: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let takes = known.offers.iter().any(|o| o.takes(setting));
    takes.then(|| dialog(model, vec![true, false])).flatten()
}

impl Dialog for MadeUp {
    fn next(&mut self) -> Option<Exchange> {
        Some(Exchange {
            read: self.left.pop()?,
            frame: Some(self.frame.clone()),
            wait: Duration::ZERO,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        type Said = (
            Vec<Offer>,
            Vec<(InputField, Result<InputSetting, ReadError>)>,
        );
        type Untried = (
            Vec<Offer>,
            Vec<(InputField, Result<InputSetting, ReadError>)>,
            Vec<InputField>,
            Vec<LightEffect>,
        );
        if let Ok((offers, values)) = serde_json::from_slice::<Said>(report) {
            self.settings = Settings {
                offers,
                values,
                not_tried: Vec::new(),
                new_effects: Vec::new(),
                unstored: Vec::new(),
                stage_by_button: false,
                by_hand_only: false,
                stored: None,
            };
        } else if let Ok((offers, values, not_tried, new_effects)) =
            serde_json::from_slice::<Untried>(report)
        {
            self.settings = Settings {
                offers,
                values,
                not_tried,
                new_effects,
                unstored: Vec::new(),
                stage_by_button: false,
                by_hand_only: false,
                stored: None,
            };
        }
    }

    fn settings(&self) -> Settings {
        self.settings.clone()
    }
}
