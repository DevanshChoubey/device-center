//! `dcx try`: what one source alone shows for a model of earbuds or headphones, tried by the person on their own ones. The device
//! manager saves the old value, sends, asks and puts back; here the person is told what will happen and asked whether it worked.

use std::io::IsTerminal as _;
use std::time::{Duration, Instant};

use clap::Subcommand;
use dc_api::buds_trials::{BudsTrial, BudsTrialView, buds_trial_words};
use dc_api::input_devices::{ANSWER_WITHIN, TrialStage};
use dc_api::{ApiError, DeviceManager, DeviceSnapshot, WriteOutcome};
use dc_core::DeviceId;

use crate::app::{App, data_dir};
use crate::input_try::{ask, end, typed};
use crate::{Failure, NOT_CONFIRMED, USAGE, say, settle};

/// How long the device has to say what an open setting has now.
const READ_WITHIN: Duration = Duration::from_secs(20);

/// What to do.
#[derive(Debug, Subcommand)]
pub(crate) enum BudsTry {
    /// Save the old value, send one change, and ask you whether it worked. Without a yes within 30 seconds the old value goes
    /// back. Needs a terminal.
    Start,
    /// Change a setting that a trial opened on this device, and wait for the device to confirm it.
    Set {
        /// One of the values that `dcx try <device>` lists.
        value: String,
    },
    /// Put the old value of a trial back that was cut off.
    PutBack,
    /// Forget such a trial and leave the device as it is.
    Leave,
    /// Close a setting again that a trial opened. The device keeps the value it has.
    Close,
}

fn failed(error: &ApiError) -> Failure {
    Failure::new(1, error.to_string())
}

pub(crate) fn run(app: &App, query: &str, command: Option<&BudsTry>) -> Result<u8, Failure> {
    let manager = app.own()?;
    manager.keep_trials_in(&data_dir()?);
    let s = settle(app, query)?;
    match command {
        None => list(manager, &s, query),
        Some(BudsTry::Start) => start(manager, s.id),
        Some(BudsTry::Set { value }) => set(app, manager, s.id, value),
        Some(BudsTry::PutBack) => {
            of_this(manager, s.id)?;
            let back = manager.put_buds_trial_back().wait();
            back.map_err(|e| failed(&e))?;
            ended(manager)
        }
        Some(BudsTry::Leave) => {
            of_this(manager, s.id)?;
            manager.leave_buds_trial().map_err(|e| failed(&e))?;
            say("Forgotten. The device keeps what it has now.")?;
            Ok(0)
        }
        Some(BudsTry::Close) => {
            let opened = manager.buds_trials(&s.id).opened;
            let opened = opened
                .ok_or_else(|| Failure::new(1, "Nothing was opened by a trial on this device."))?;
            manager.close_on_buds(&opened).map_err(|e| failed(&e))?;
            say("Closed again. The device keeps the value it has.")?;
            Ok(0)
        }
    }
}

/// A trial of this device that was cut off.
fn of_this(manager: &DeviceManager, id: DeviceId) -> Result<BudsTrialView, Failure> {
    let trial = manager.buds_trial().filter(|t| t.device == id);
    trial.ok_or_else(|| Failure::new(1, "No trial of this device was cut off."))
}

fn list(manager: &DeviceManager, s: &DeviceSnapshot, query: &str) -> Result<u8, Failure> {
    if let Ok(trial) = of_this(manager, s.id) {
        say(&format!(
            "A trial was not finished: {}. The device may still have the value that was tried. It had: {}.\n  `dcx try \"{query}\" \
             put-back` puts that back; `leave` keeps what it has now.",
            buds_trial_words(trial.trial).title,
            trial.old.word()
        ))?;
    }
    let trials = manager.buds_trials(&s.id);
    if let Some(trial) = trials.can {
        let words = buds_trial_words(trial);
        say(&format!(
            "{}\n  {}\n  `dcx try \"{query}\" start` tries it.",
            words.title, words.unsure
        ))?;
    }
    if let Some(opened) = &trials.opened {
        let all: Vec<_> = trials.values.iter().map(|(v, _)| v.word()).collect();
        let now = trials.now.map_or("not known", |v| v.word());
        say(&format!(
            "{}: {now}\n  Opened by you, for this model with firmware {}.\n  `dcx try \"{query}\" set <value>` changes it: {}.",
            buds_trial_words(opened.trial).title,
            opened.firmware,
            all.join(", ")
        ))?;
    }
    if trials.can.is_none() && trials.opened.is_none() {
        say("There is nothing to try on this device.")?;
    }
    Ok(0)
}

fn before(trial: BudsTrial) -> String {
    let words = buds_trial_words(trial);
    format!(
        "Try it: {}\n\nWhat is not certain\n  {}\n  No harm from it is known on this model or one like it.\n\nWhat will happen\n  \
         1. What the device has now is saved on this computer.\n  2. One change is sent. {}\n  3. The device is asked whether it has \
         it. If not, the old value goes back at once.\n  4. You say whether it worked, within {} seconds. Without a yes the old \
         value goes back.\n\nIf this is cut off, `dcx try <device> put-back` or the app puts it back.",
        words.title,
        words.unsure,
        words.change,
        ANSWER_WITHIN.as_secs()
    )
}

fn start(manager: &DeviceManager, id: DeviceId) -> Result<u8, Failure> {
    let Some(trial) = manager.buds_trials(&id).can else {
        let text = "Nothing can be tried on this device, or it is open already.";
        return Err(Failure::new(1, text));
    };
    if !std::io::stdin().is_terminal() {
        let text = "Only a person at a terminal can say whether it worked, so nothing was sent.";
        return Err(Failure::new(USAGE, text));
    }
    let typed = typed();
    say(&before(trial))?;
    if !ask("\nTry it?", &typed, None)? {
        say("Nothing was sent.")?;
        return Ok(0);
    }
    manager.try_on_buds(&id).wait().map_err(|e| failed(&e))?;
    if let Some(TrialStage::Asking { until }) = manager.buds_trial().map(|t| t.stage) {
        let left = until.saturating_duration_since(Instant::now());
        let worked = ask(buds_trial_words(trial).question, &typed, Some(left))?;
        // Too late: the old value goes back by itself, as is said below.
        let _ = manager.answer_buds_trial(worked);
    }
    ended(manager)
}

/// Waits until a trial is over, and says how it ended, with the report.
fn ended(manager: &DeviceManager) -> Result<u8, Failure> {
    let trial = loop {
        let Some(trial) = manager.buds_trial() else {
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
    let (line, code) = end(trial.stage, trial.old.word());
    say(&format!("\n{line}"))?;
    if let Some(report) = &trial.report {
        say(&format!("\n{report}"))?;
    }
    Ok(code)
}

fn set(app: &App, manager: &DeviceManager, id: DeviceId, value: &str) -> Result<u8, Failure> {
    let trials = manager.buds_trials(&id);
    if trials.opened.is_none() {
        let text = "This is not open on this device. `dcx try <device> start` tries it first.";
        return Err(Failure::new(1, text));
    }
    let mut all = trials.values.iter().map(|(v, _)| *v);
    let Some(wanted) = all.find(|v| v.word().eq_ignore_ascii_case(value.trim())) else {
        let all: Vec<_> = trials.values.iter().map(|(v, _)| v.word()).collect();
        let text = format!("The value is one of these: {}.", all.join(", "));
        return Err(Failure::new(USAGE, text));
    };
    let end = Instant::now().checked_add(READ_WITHIN);
    while manager.buds_trials(&id).now.is_none() && end.is_some_and(|end| Instant::now() < end) {
        app.wake.wait(Duration::from_millis(50));
    }
    match manager.set_opened(&id, wanted).wait() {
        Ok(WriteOutcome::Confirmed) => {
            say("Confirmed")?;
            Ok(0)
        }
        Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) => {
            let now = manager.buds_trials(&id).now;
            let now = now.map_or("not known", |v| v.word());
            say(&format!("Not confirmed. The device last said: {now}."))?;
            Ok(NOT_CONFIRMED)
        }
        Err(error) => Err(failed(&error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_reads_what_is_not_certain_and_that_the_old_value_goes_back() {
        for trial in [
            BudsTrial::WeakerCancelling,
            BudsTrial::NoiseMode,
            BudsTrial::Equalizer,
        ] {
            let text = before(trial);
            assert!(text.contains("What is not certain") && text.contains("within 30 seconds"));
            assert!(text.contains("the old value goes back") && text.contains("saved"));
        }
    }
}
