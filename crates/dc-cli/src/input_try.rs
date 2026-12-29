//! `dcx input try`: what the sources leave open on a mouse or keyboard, tried by the person on their own one. The service saves
//! the old value, sends, asks and puts back; here the person is told what will happen and asked whether it worked.

use std::io::{BufRead as _, IsTerminal as _, Write as _};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Duration;

use clap::{Subcommand, ValueEnum};
use dc_api::input_devices::{
    ANSWER_WITHIN, Because, InputDevices, StuckBy, Trial, TrialStage, TrialValue, TrialView,
    trial_goes_back, trial_ways, trial_words,
};
use dc_core::DeviceId;

use crate::input::{failed, find};
use crate::{Failure, NOT_CONFIRMED, USAGE, say};

/// What can be tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Which {
    /// Which number means one fixed colour of the light.
    LightColour,
    /// The brightness of the light at the sides.
    SideLight,
    /// The brightness of the logo.
    LogoBrightness,
    /// The effect and colour of the logo.
    LogoLight,
    /// The stored profile in use.
    Profile,
    /// The stored profile that a keyboard uses.
    KeyboardProfile,
    /// How a wheel with three ways turns.
    WheelModes,
    /// What the lamp of the receiver shows.
    ReceiverLamp,
    /// When the light of a keyboard gets darker on its battery.
    DimOnBattery,
    /// Whether a keyboard tells presses apart as is best for typing.
    TypingPresses,
    /// What the dial of a keyboard does.
    Dial,
    /// Of two magnetic keys the last one pressed wins.
    LastWins,
    /// A magnetic key that types another key when it is only tapped.
    TapHold,
    /// The number that says when a magnetic key counts as let go.
    LetGo,
    /// The dead zone at the top of a magnetic key.
    TopZone,
}

impl Which {
    fn trial(self) -> Trial {
        match self {
            Self::LightColour => Trial::LightColour,
            Self::SideLight => Trial::SideLight,
            Self::LogoBrightness => Trial::LogoBrightness,
            Self::LogoLight => Trial::LogoLight,
            Self::Profile => Trial::Profile,
            Self::KeyboardProfile => Trial::KeyboardProfile,
            Self::WheelModes => Trial::Value(TrialValue::WheelModes),
            Self::ReceiverLamp => Trial::Value(TrialValue::ReceiverLamp),
            Self::DimOnBattery => Trial::Value(TrialValue::DimOnBattery),
            Self::TypingPresses => Trial::Value(TrialValue::TunedPresses),
            Self::Dial => Trial::Value(TrialValue::Dial),
            Self::LastWins => Trial::LastWins,
            Self::TapHold => Trial::TapHold,
            Self::LetGo => Trial::LetGo,
            Self::TopZone => Trial::Top,
        }
    }

    fn of(trial: Trial) -> Self {
        match trial {
            Trial::LightColour => Self::LightColour,
            Trial::SideLight => Self::SideLight,
            Trial::LogoBrightness => Self::LogoBrightness,
            Trial::LogoLight => Self::LogoLight,
            Trial::Profile => Self::Profile,
            Trial::KeyboardProfile => Self::KeyboardProfile,
            Trial::Value(value) => match value {
                TrialValue::WheelModes => Self::WheelModes,
                TrialValue::ReceiverLamp => Self::ReceiverLamp,
                TrialValue::DimOnBattery => Self::DimOnBattery,
                TrialValue::TunedPresses => Self::TypingPresses,
                TrialValue::Dial => Self::Dial,
            },
            Trial::LastWins => Self::LastWins,
            Trial::TapHold => Self::TapHold,
            Trial::LetGo => Self::LetGo,
            Trial::Top => Self::TopZone,
        }
    }

    fn word(self) -> String {
        self.to_possible_value()
            .map_or_else(String::new, |v| v.get_name().to_owned())
    }
}

/// What to do.
#[derive(Debug, Subcommand)]
pub(crate) enum TryCommand {
    /// Save the old value, send one change, and ask you whether it worked. Without a yes within 30 seconds the old value goes
    /// back. Needs a terminal.
    Start {
        /// What to try: `dcx input try <device>` lists it.
        what: Which,
        /// Which of the possible numbers to send, when the first one did not work.
        #[arg(long)]
        number: Option<u8>,
    },
    /// Put the old value of a trial back that was cut off.
    PutBack,
    /// Forget such a trial and leave the device as it is.
    Leave,
    /// Close a setting again that a trial opened. The device keeps the value it has.
    Close {
        /// Which one.
        what: Which,
    },
}

pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    command: Option<&TryCommand>,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    match command {
        None => list(devices, id, query),
        Some(TryCommand::Start { what, number }) => start(devices, id, *what, *number),
        Some(TryCommand::PutBack) => {
            of_this(devices, id)?;
            devices.put_trial_back().wait().map_err(|e| failed(&e))?;
            ended(devices)
        }
        Some(TryCommand::Leave) => {
            of_this(devices, id)?;
            devices.leave_trial().wait().map_err(|e| failed(&e))?;
            say("Forgotten. The device keeps what it has now.")?;
            Ok(0)
        }
        Some(TryCommand::Close { what }) => close(devices, id, *what),
    }
}

/// A trial that was cut off, when it is of this device. At another port a device has another id, so its name counts too.
fn of_this(devices: &InputDevices, id: DeviceId) -> Result<(), Failure> {
    let name = |id| {
        let all = devices.snapshots();
        all.into_iter()
            .find(|s| s.peripheral.id == id)?
            .peripheral
            .name
    };
    let ours = |t: &TrialView| t.device == id || name(id).as_ref() == Some(&t.name);
    let trial = devices.trial().filter(ours);
    let none = || Failure::new(1, "No trial of this device was cut off.");
    trial.map(|_| ()).ok_or_else(none)
}

fn read(devices: &InputDevices, id: DeviceId) -> Result<(), Failure> {
    devices.read_settings(id).wait().map_err(|e| failed(&e))
}

fn list(devices: &InputDevices, id: DeviceId, query: &str) -> Result<u8, Failure> {
    if let Some(trial) = devices.trial().filter(|_| of_this(devices, id).is_ok()) {
        say(&cut_off(&trial, query))?;
    }
    read(devices, id)?;
    let trials = devices.trials(id);
    if trials.can.is_empty() && trials.opened.is_empty() {
        say("There is nothing to try on this device.")?;
    }
    for trial in &trials.can {
        let words = trial_words(*trial);
        let name = Which::of(*trial).word();
        say(&format!("{name}: {}\n  {}", words.title, words.unsure))?;
    }
    for opened in &trials.opened {
        let name = Which::of(opened.trial).word();
        let title = trial_words(opened.trial).title;
        say(&format!(
            "{name}: {title}\n  Opened by you, for this model with this firmware."
        ))?;
    }
    Ok(0)
}

fn cut_off(trial: &TrialView, query: &str) -> String {
    let title = trial_words(trial.trial).title;
    format!(
        "A trial was not finished: {title}. The device may still have the value that was tried. It had: {}.\n  `dcx input try \
         \"{query}\" put-back` puts that back; `leave` keeps what it has now.",
        trial.old
    )
}

/// The lines a person types, read on a thread of their own: a question has a time limit.
pub(crate) fn typed() -> Receiver<String> {
    let (lines, typed) = sync_channel(1);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { return };
            if lines.send(line).is_err() {
                return;
            }
        }
    });
    typed
}

/// Only the whole word: one key could come from the keyboard that is tried. The end of the input is a no.
pub(crate) fn is_yes(line: &str) -> bool {
    line.trim().eq_ignore_ascii_case("yes")
}

pub(crate) fn ask(
    question: &str,
    typed: &Receiver<String>,
    within: Option<Duration>,
) -> Result<bool, Failure> {
    let mut out = std::io::stdout().lock();
    let written =
        write!(out, "{question} Type yes, or anything else for no: ").and_then(|()| out.flush());
    written.map_err(|e| Failure::new(1, e.to_string()))?;
    drop(out);
    let line = match within {
        Some(limit) => typed.recv_timeout(limit).ok(),
        None => typed.recv().ok(),
    };
    Ok(line.is_some_and(|l| is_yes(&l)))
}

fn before(trial: Trial, way: u8) -> String {
    let words = trial_words(trial);
    let unsure = if trial_ways(trial).first() == Some(&way) {
        words.unsure
    } else {
        words.other
    };
    // Typing yes needs none of the keys of a trial.
    let care = if words.care.is_some() {
        "If the key goes on typing, wait: the old value goes back by itself."
    } else {
        "No harm from it is known on this model or one like it."
    };
    format!(
        "Try it: {}\n\nWhat is not certain\n  {unsure}\n  {care}\n\nWhat will \
         happen\n  1. What the device has now is saved on this computer.\n  2. One change is sent. {}\n  3. The device is asked \
         whether it has it. If not, the old value goes back at once.\n  4. You say whether it worked, within {} seconds. {}\n\nIf this is cut off, `dcx input try <device> put-back` or the app puts it back.",
        words.title,
        words.change,
        ANSWER_WITHIN.as_secs(),
        if trial_goes_back(trial) {
            "Then the old value goes back in any case. A yes opens the setting for you."
        } else {
            "Without a yes the old value goes back."
        }
    )
}

fn start(
    devices: &InputDevices,
    id: DeviceId,
    what: Which,
    number: Option<u8>,
) -> Result<u8, Failure> {
    let trial = what.trial();
    let ways = trial_ways(trial);
    let way = number
        .or(ways.first().copied())
        .filter(|w| ways.contains(w));
    let Some(way) = way else {
        let all: Vec<String> = ways.iter().map(u8::to_string).collect();
        let text = format!("The number is one of these: {}.", all.join(", "));
        return Err(Failure::new(USAGE, text));
    };
    read(devices, id)?;
    if !devices.trials(id).can.contains(&trial) {
        return Err(Failure::new(
            1,
            "This cannot be tried on this device, or it is open already.",
        ));
    }
    if !std::io::stdin().is_terminal() {
        let text = "Only a person at a terminal can say whether it worked, so nothing was sent.";
        return Err(Failure::new(USAGE, text));
    }
    let typed = typed();
    say(&before(trial, way))?;
    if !ask("\nTry it?", &typed, None)? {
        say("Nothing was sent.")?;
        return Ok(0);
    }
    devices
        .try_it(id, trial, way)
        .wait()
        .map_err(|e| failed(&e))?;
    if let Some(TrialStage::Asking { until }) = devices.trial().map(|t| t.stage) {
        let left = until.saturating_duration_since(std::time::Instant::now());
        let words = trial_words(trial);
        if let Some(how) = words.how {
            say(&format!("\n{how}"))?;
        }
        let worked = ask(words.question, &typed, Some(left))?;
        let answered = devices.answer_trial(worked).wait();
        // Too late: the service has put it back by itself, and says so below.
        if let Err(error) = answered
            && matches!(
                devices.trial().map(|t| t.stage),
                Some(TrialStage::Asking { .. })
            )
        {
            return Err(failed(&error));
        }
    }
    ended(devices)
}

/// After a yes to a trial of which the old value goes back all the same.
fn open(trial: Trial) -> String {
    let command = match trial {
        Trial::LetGo => "let-go",
        Trial::Top => "dead-zone --top",
        Trial::LightColour
        | Trial::SideLight
        | Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::LastWins
        | Trial::TapHold => "job",
        // Of these the new value stays.
        Trial::KeyboardProfile | Trial::Value(_) => "set",
    };
    format!(
        "It works, and it is open now: `dcx input {command}` sets it. The keys of the trial are as before. This counts for every device of this model \
         with this firmware on this computer. After an update of the firmware it is closed again."
    )
}

/// How it ended, and the report.
fn ended(devices: &InputDevices) -> Result<u8, Failure> {
    let Some(trial) = devices.trial() else {
        return Ok(0);
    };
    let (line, code) = end(trial.stage, &trial.old);
    let opened = trial.stage == TrialStage::Kept && trial_goes_back(trial.trial);
    let line = if opened { open(trial.trial) } else { line };
    say(&format!("\n{line}"))?;
    if let Some(report) = &trial.report {
        say(&format!("\n{report}"))?;
    }
    Ok(code)
}

/// How a trial ended, with the code for it; `old` is the old value in words.
pub(crate) fn end(stage: TrialStage, old: &str) -> (String, u8) {
    match stage {
        TrialStage::Kept => {
            let line = "It works, and it stays. This counts for every device of this model with this firmware on this computer. After an \
                        update of the firmware it is closed again.";
            (line.to_owned(), 0)
        }
        TrialStage::Back(because) => {
            let why = match because {
                Because::No | Because::CutOff => "",
                Because::Late => "No answer in time. ",
                Because::NotTaken => "The device did not take the change. ",
            };
            (format!("{why}The old value is back: {old}."), 0)
        }
        TrialStage::Stuck(by) => {
            let why = match by {
                StuckBy::Away => "The device does not answer. Connect it again".to_owned(),
                StuckBy::OtherProfile(profile) => {
                    let number = u16::from(profile).saturating_add(1);
                    format!("The device uses another profile. Choose profile {number} on it")
                }
                StuckBy::OtherDevice => {
                    "This is another device, or it got other firmware. Connect the one that was tried".to_owned()
                }
                StuckBy::NotTaken => "The device still says something else. Connect it again".to_owned(),
            };
            let line = format!("The old value is not back yet: {old}. {why}, then use put-back.");
            (line, NOT_CONFIRMED)
        }
        TrialStage::Unfinished
        | TrialStage::Sending
        | TrialStage::PuttingBack
        | TrialStage::Asking { .. } => ("The trial is not over.".to_owned(), NOT_CONFIRMED),
    }
}

fn close(devices: &InputDevices, id: DeviceId, what: Which) -> Result<u8, Failure> {
    read(devices, id)?;
    let opened = devices.trials(id).opened;
    let one = opened.into_iter().find(|o| o.trial == what.trial());
    let one =
        one.ok_or_else(|| Failure::new(1, "This was not opened by a trial on this device."))?;
    devices.close_opened(one).wait().map_err(|e| failed(&e))?;
    say("Closed again. The device keeps the value it has.")?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_yes_is_one() {
        assert!([" yes ", "YES", "yes\r"].into_iter().all(is_yes));
        assert!(
            !["", "y", "Y", "n", "no", "ye", "yep", "maybe", "ja", "1"]
                .into_iter()
                .any(is_yes)
        );
    }

    #[test]
    fn the_person_reads_what_is_not_certain_and_that_the_old_value_goes_back() {
        for which in Which::value_variants() {
            let trial = which.trial();
            assert_eq!(Which::of(trial), *which);
            for way in trial_ways(trial) {
                let text = before(trial, *way);
                assert!(text.contains("What is not certain") && text.contains("within 30 seconds"));
                assert!(text.contains("the old value goes back") && text.contains("saved"));
            }
        }
        assert_ne!(before(Trial::LightColour, 7), before(Trial::LightColour, 8));
    }

    #[test]
    fn a_value_that_did_not_go_back_is_never_called_back() {
        let end = |stage| end(stage, "breathing");
        for by in [
            StuckBy::Away,
            StuckBy::OtherProfile(1),
            StuckBy::OtherDevice,
            StuckBy::NotTaken,
        ] {
            let (line, code) = end(TrialStage::Stuck(by));
            assert!(
                line.starts_with("The old value is not back yet: breathing."),
                "{line}"
            );
            assert_eq!(code, NOT_CONFIRMED);
        }
        assert!(
            end(TrialStage::Stuck(StuckBy::OtherProfile(1)))
                .0
                .contains("profile 2")
        );
        let (line, code) = end(TrialStage::Back(Because::Late));
        assert_eq!(
            (line.as_str(), code),
            ("No answer in time. The old value is back: breathing.", 0)
        );
    }
}
