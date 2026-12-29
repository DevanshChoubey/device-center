//! `dcx headset try`: the equalizer that an Arctis Nova 5 uses over Bluetooth, tried by the person on their own headset. The service saves the
//! old value, sends, asks and puts back; here the person is told what will happen and asked whether it worked.

use std::io::IsTerminal as _;
use std::time::{Duration, Instant};

use clap::Subcommand;
use dc_api::ApiError;
use dc_api::headsets::{
    HEADSET_TRIAL, HEADSET_TRIAL_CHANGE, HEADSET_TRIAL_QUESTION, HEADSET_TRIAL_UNSURE,
    HeadsetSnapshot, HeadsetTrial, HeadsetTrialView, HeadsetTry, Headsets,
};
use dc_api::input_devices::{ANSWER_WITHIN, TrialStage};
use dc_core::DeviceId;

use crate::input_try::{ask, end, typed};
use crate::{Failure, USAGE, say};

/// What to do.
#[derive(Debug, Subcommand)]
pub(crate) enum HeadsetTrying {
    /// Save the old value, send one change, and ask you whether it worked. Without a yes within 30 seconds the old value goes
    /// back. Needs a terminal.
    Start,
    /// Put the old value of a trial back that was cut off.
    PutBack,
    /// Forget such a trial and leave the headset as it is.
    Leave,
    /// Close it again after a trial opened it. The headset keeps what it has.
    Close,
}

fn step(headsets: &Headsets, step: HeadsetTry) -> Result<(), Failure> {
    let failed = |error: ApiError| Failure::new(1, error.to_string());
    headsets.try_it(step).wait().map_err(failed)
}

/// A trial of this headset that was cut off.
fn of_this(headsets: &Headsets, id: DeviceId) -> Result<HeadsetTrialView, Failure> {
    let trial = headsets.trial().filter(|t| t.device == id);
    trial.ok_or_else(|| Failure::new(1, "No trial of this headset was cut off."))
}

pub(crate) fn run(
    headsets: &Headsets,
    s: &HeadsetSnapshot,
    query: &str,
    command: Option<&HeadsetTrying>,
) -> Result<u8, Failure> {
    let id = s.peripheral.id;
    match command {
        None => list(headsets, s, query),
        Some(HeadsetTrying::Start) => start(headsets, s),
        Some(HeadsetTrying::PutBack) => {
            of_this(headsets, id)?;
            step(headsets, HeadsetTry::PutBack)?;
            ended(headsets)
        }
        Some(HeadsetTrying::Leave) => {
            of_this(headsets, id)?;
            step(headsets, HeadsetTry::Leave)?;
            say("Forgotten. The headset keeps what it has now.")?;
            Ok(0)
        }
        Some(HeadsetTrying::Close) => {
            let HeadsetTrial::Opened(opened) = &s.trial else {
                let text = "Nothing was opened by a trial on this headset.";
                return Err(Failure::new(1, text));
            };
            step(headsets, HeadsetTry::Close(opened.clone()))?;
            say("Closed again. The headset keeps the value it has.")?;
            Ok(0)
        }
    }
}

fn list(headsets: &Headsets, s: &HeadsetSnapshot, query: &str) -> Result<u8, Failure> {
    if let Ok(trial) = of_this(headsets, s.peripheral.id) {
        say(&format!(
            "A trial was not finished: {HEADSET_TRIAL}. The headset may still have the value that was tried. It had: {}.\n  \
             `dcx headset try \"{query}\" put-back` puts that back; `leave` keeps what it has now.",
            trial.old
        ))?;
    }
    match &s.trial {
        HeadsetTrial::No => say("There is nothing to try on this headset.")?,
        HeadsetTrial::Can => say(&format!(
            "{HEADSET_TRIAL}\n  {HEADSET_TRIAL_UNSURE}\n  `dcx headset try \"{query}\" start` tries it."
        ))?,
        HeadsetTrial::Opened(opened) => say(&format!(
            "{HEADSET_TRIAL}\n  Opened by you, for this model with firmware {}.\n  `dcx headset set \"{query}\" bluetooth-band <band> <dB>` changes \
             a band; `close` closes it again.",
            opened.headset
        ))?,
    }
    Ok(0)
}

fn before() -> String {
    format!(
        "Try it: {HEADSET_TRIAL}\n\nWhat is not certain\n  {HEADSET_TRIAL_UNSURE}\n  No harm from it is known on this headset or one like \
         it.\n\nWhat will happen\n  1. All ten bands are saved on this computer.\n  2. One change is sent. {HEADSET_TRIAL_CHANGE}\n  3. The \
         headset is asked whether it has it. If not, the old value goes back at once.\n  4. You say whether it worked, within {} seconds. \
         Without a yes the old value goes back.\n\nIf this is cut off, `dcx headset try <headset> put-back` or the app puts it back.",
        ANSWER_WITHIN.as_secs()
    )
}

fn start(headsets: &Headsets, s: &HeadsetSnapshot) -> Result<u8, Failure> {
    if s.trial != HeadsetTrial::Can {
        let text = "Nothing can be tried on this headset, or it is open already.";
        return Err(Failure::new(1, text));
    }
    if !std::io::stdin().is_terminal() {
        let text = "Only a person at a terminal can say whether it worked, so nothing was sent.";
        return Err(Failure::new(USAGE, text));
    }
    let typed = typed();
    say(&before())?;
    if !ask("\nTry it?", &typed, None)? {
        say("Nothing was sent.")?;
        return Ok(0);
    }
    step(headsets, HeadsetTry::Start(s.peripheral.id))?;
    if let Some(TrialStage::Asking { until }) = headsets.trial().map(|t| t.stage) {
        let left = until.saturating_duration_since(Instant::now());
        let worked = ask(HEADSET_TRIAL_QUESTION, &typed, Some(left))?;
        // Too late: the old value goes back by itself, as is said below.
        let _ = step(headsets, HeadsetTry::Answer(worked));
    }
    ended(headsets)
}

/// Waits until a trial is over, and says how it ended, with the report.
fn ended(headsets: &Headsets) -> Result<u8, Failure> {
    let trial = loop {
        let Some(trial) = headsets.trial() else {
            return Ok(0);
        };
        match trial.stage {
            TrialStage::Sending | TrialStage::Asking { .. } | TrialStage::PuttingBack => {
                std::thread::sleep(Duration::from_millis(50));
            }
            TrialStage::Kept
            | TrialStage::Back(_)
            | TrialStage::Stuck(_)
            | TrialStage::Unfinished => break trial,
        }
    };
    let (line, code) = end(trial.stage, &trial.old);
    say(&format!("\n{line}"))?;
    if let Some(report) = &trial.report {
        say(&format!("\n{report}"))?;
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_reads_what_is_not_certain_and_that_the_old_value_goes_back() {
        let text = before();
        for part in [
            "What is not certain",
            "within 30 seconds",
            "Nothing gets louder",
            "the old value goes back",
            "saved",
        ] {
            assert!(text.contains(part), "{part}");
        }
    }
}
