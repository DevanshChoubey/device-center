//! `dcx input ready`: the ready sets for games. The service saves what the keys have, changes them and puts them back; here it is said.

use clap::{Subcommand, ValueEnum};
use dc_api::ApiError;
use dc_api::input_devices::{
    InputDevices, InputKeys, InputSnapshot, PressDepth, RapidGoal, ReadyPlan, ReadySet,
};
use dc_core::DeviceId;

use crate::input::{failed, find};
use crate::render::day_time;
use crate::{Failure, NOT_CONFIRMED, say};

const OURS: &str = "These sets are a starting point from Device Center, not from the maker of the keyboard. Nobody measured which numbers are best.";

/// The sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Which {
    /// Shooters: W A S D react early and let go at once.
    QuickSteps,
    /// Rhythm games: D F J K react alike and are ready again fast.
    OnTheBeat,
    /// Strategy and typing: every key must go deeper.
    NoSlips,
}

impl Which {
    fn set(self) -> ReadySet {
        match self {
            Self::QuickSteps => ReadySet::QuickSteps,
            Self::OnTheBeat => ReadySet::OnTheBeat,
            Self::NoSlips => ReadySet::NoSlips,
        }
    }

    fn of(set: ReadySet) -> Self {
        match set {
            ReadySet::QuickSteps => Self::QuickSteps,
            ReadySet::OnTheBeat => Self::OnTheBeat,
            ReadySet::NoSlips => Self::NoSlips,
        }
    }

    fn word(self) -> String {
        self.to_possible_value()
            .map_or_else(String::new, |v| v.get_name().to_owned())
    }
}

/// What to do.
#[derive(Debug, Subcommand)]
pub(crate) enum ReadyCommand {
    /// Save what the keys have now on this computer, then give them the set. The same again goes on after it was cut off.
    Use {
        /// Which set: `dcx input ready <device>` says what each changes.
        set: Which,
    },
    /// Give every key that a set changed what it had before, also when it was changed again since.
    PutBack,
}

pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    command: Option<&ReadyCommand>,
) -> Result<u8, Failure> {
    let id = find(devices, query)?.peripheral.id;
    match command {
        None => {
            devices.read_keys(id).wait().map_err(|e| failed(&e))?;
            list(&find(devices, query)?)
        }
        Some(ReadyCommand::Use { set }) => {
            let done = devices.use_ready_set(id, set.set()).wait();
            ended(devices, id, done, true)
        }
        Some(ReadyCommand::PutBack) => {
            let done = devices.leave_ready_set(id).wait();
            ended(devices, id, done, false)
        }
    }
}

fn mm(PressDepth(depth): PressDepth) -> String {
    format!(
        "{}.{} mm",
        depth.div_euclid(100),
        depth.rem_euclid(100) / 10
    )
}

/// What a set does, in one line, and what it leaves out.
fn words(keys: &InputKeys, plan: &ReadyPlan) -> Vec<String> {
    let n = plan.keys.len();
    let rapid = match plan.rapid {
        Ok(RapidGoal::On(moves)) => format!("rapid trigger on, {} down and up", mm(moves)),
        Ok(RapidGoal::Off) => "rapid trigger off".to_owned(),
        Err(why) => format!("rapid trigger stays as it is: {why}"),
    };
    let mut all = vec![format!("  {n} keys at {}; {rapid}", mm(plan.depth))];
    for (position, why) in &plan.left_out {
        let offer = keys.offers.iter().find(|o| o.position == *position);
        let name = offer.map_or("a key", |o| o.name.as_str());
        all.push(format!("  Not {name}: {why}"));
    }
    all
}

fn list(device: &InputSnapshot) -> Result<u8, Failure> {
    let none = || Failure::new(1, "There is no ready set for this device.");
    let keys = device.keys.as_ref().ok_or_else(none)?;
    let plans = ReadySet::ALL.map(|set| (set, keys.ready_plan(set)));
    if plans.iter().all(|(_, plan)| plan.is_err()) {
        return Err(none());
    }
    say(OURS)?;
    for (set, plan) in &plans {
        let which = Which::of(*set);
        say(&which.word())?;
        match plan {
            Ok(plan) => {
                for line in words(keys, plan) {
                    say(&line)?;
                }
            }
            Err(why) => say(&format!("  Not for this keyboard: {why}"))?,
        }
    }
    if let Some(state) = &keys.ready {
        let at = day_time(state.at);
        let (all, name) = (state.keys.len(), Which::of(state.set).word());
        let have = all.saturating_sub(state.missing.len());
        say(&format!(
            "In use since {at}: {name}, which {have} of {all} keys have now. `put-back` undoes it."
        ))?;
    }
    if let Some(note) = device.depth_page_not_tried() {
        say(&note)?;
    }
    Ok(0)
}

/// Says how it ended, by what the keyboard says now.
fn ended(
    devices: &InputDevices,
    id: DeviceId,
    done: Result<dc_api::WriteOutcome, ApiError>,
    on: bool,
) -> Result<u8, Failure> {
    let done = done.map_err(|e| failed(&e))?;
    let all = devices.snapshots();
    let device = all.into_iter().find(|s| s.peripheral.id == id);
    let state = device.and_then(|d| {
        let live = matches!(d.state, dc_api::input_devices::InputState::On);
        d.keys.filter(|_| live)?.ready
    });
    let count = state.map(|s| (s.keys.len().saturating_sub(s.missing.len()), s.keys.len()));
    match (done, count) {
        (dc_api::WriteOutcome::Confirmed, Some((have, all))) if on => {
            say(&format!("Confirmed: {have} of {all} keys have the set."))?;
        }
        (dc_api::WriteOutcome::Confirmed, _) if on => {
            say("Confirmed. The keys had all of it already.")?;
        }
        (dc_api::WriteOutcome::Confirmed, _) => {
            say("Confirmed: every key has what it had before the set.")?;
        }
        (dc_api::WriteOutcome::NotStored | dc_api::WriteOutcome::NotConfirmed, count) => {
            let have = count.map_or_else(
                || "How many keys have the set is not known.".to_owned(),
                |(have, all)| format!("{have} of {all} keys have the set now."),
            );
            let text = format!(
                "The keyboard did not confirm all of it. {have} The same command goes on; `put-back` gives every key what it had."
            );
            return Err(Failure::new(NOT_CONFIRMED, text));
        }
    }
    Ok(0)
}
