//! `dcx headset …`: gaming headsets with a USB dongle. They are not Bluetooth devices, so none of this
//! starts Bluetooth or asks the running app.

use std::sync::Arc;

use clap::{Subcommand, ValueEnum};
use dc_api::headsets::{
    Balance, HeadsetOffers, HeadsetSetting, HeadsetSnapshot, HeadsetState, HeadsetUnread, Headsets,
    NO_ACCESS, headset_levels, headset_unread_line,
};
use dc_api::peripherals::{Charge, Level, PeripheralBattery};
use dc_api::{ApiError, WriteOutcome};
use dc_core::Clock;

use crate::args::Cli;
use crate::select::MIN_PREFIX;
use crate::{Failure, NOT_CONFIRMED, USAGE, app, render, say};

/// What to do with the headsets that have a USB dongle.
#[derive(Debug, Subcommand)]
pub(crate) enum HeadsetCommand {
    /// One line per headset: short id, name, whether it is on, battery.
    List,
    /// Battery, sidetone, power-off timer and game and chat balance of one headset.
    Status {
        /// Id prefix (at least 4 hex characters, see `dcx headset list`) or exact name.
        headset: String,
    },
    /// Change a setting; waits for the headset to confirm it.
    Set {
        /// Id prefix (at least 4 hex characters, see `dcx headset list`) or exact name.
        headset: String,
        #[command(subcommand)]
        change: HeadsetChange,
    },
    /// Send a value to a headset that never says what it is set to. Nobody can check whether it took it, there is no old value to put back,
    /// and `status` does not show it. Without a value: what can be sent.
    Send {
        /// Id prefix (at least 4 hex characters, see `dcx headset list`) or exact name.
        headset: String,
        /// What to set.
        #[arg(requires = "value")]
        what: Option<SendWhat>,
        /// off, low, medium or high; for the timer never or minutes.
        value: Option<String>,
        /// Then have it keep everything it has now, also what another program set. It does not say whether it did.
        #[arg(long, requires = "what")]
        keep: bool,
    },
}

/// What can be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SendWhat {
    /// How loud you hear your own voice.
    Sidetone,
    /// When the headset switches itself off.
    PowerOff,
}

/// A headset setting to change. What a model does not have is refused with the reason.
#[derive(Debug, Subcommand)]
pub(crate) enum HeadsetChange {
    /// How loud you hear your own voice: off, or a level up to the one `status` shows. 1 turns it on
    /// on a headset that has only on and off.
    Sidetone {
        /// `off` or a level.
        #[arg(value_parser = off_or_number)]
        level: u8,
    },
    /// When the headset switches itself off: `never`, or one of the minutes `status` shows.
    PowerOff {
        /// `never` or minutes.
        #[arg(value_parser = never_or_number)]
        minutes: u8,
    },
}

/// A number, or `word` for 0.
fn word_or_number(text: &str, word: &str) -> Result<u8, String> {
    if text == word {
        return Ok(0);
    }
    text.parse()
        .map_err(|_| format!("give \"{word}\" or a number"))
}

fn off_or_number(text: &str) -> Result<u8, String> {
    word_or_number(text, "off")
}

fn never_or_number(text: &str) -> Result<u8, String> {
    word_or_number(text, "never")
}

/// Runs the command.
pub(crate) fn run(cli: &Cli, command: &HeadsetCommand) -> Result<u8, Failure> {
    let headsets = start(cli)?;
    headsets
        .listed()
        .wait()
        .map_err(|e| Failure::new(1, e.to_string()))?;
    match command {
        HeadsetCommand::List => list(&headsets),
        HeadsetCommand::Status { headset } => {
            let s = find(&headsets, headset)?;
            say(&line(&s))?;
            for (label, text) in lines(&s) {
                say(&render::value_line(label, &text))?;
            }
            if let Some(text) = s.settings_not_tried() {
                say(&text)?;
            }
            match &s.state {
                HeadsetState::NoAccess => Err(Failure::new(1, format!("{NO_ACCESS}."))),
                HeadsetState::Failed(reason) => Err(Failure::new(1, format!("{reason}."))),
                HeadsetState::NotReadYet
                | HeadsetState::On
                | HeadsetState::Off
                | HeadsetState::NoAnswer
                | HeadsetState::Unplugged => Ok(0),
            }
        }
        HeadsetCommand::Set { headset, change } => set(&headsets, headset, change),
        HeadsetCommand::Send {
            headset,
            what,
            value,
            keep,
        } => send(&headsets, headset, what.zip(value.as_deref()), *keep),
    }
}

pub(crate) fn start(cli: &Cli) -> Result<Headsets, Failure> {
    let key = dc_api::load_or_create_id_key(&app::data_dir()?)
        .map_err(|e| Failure::new(1, e.to_string()))?;
    let failed = |e: ApiError| Failure::new(1, format!("{e}."));
    let repaint: dc_api::Repaint = Arc::new(|| {});
    #[cfg(feature = "replay")]
    if let Some(path) = cli.replay.first() {
        let recording = std::fs::read_to_string(path)
            .map_err(|e| Failure::new(USAGE, format!("Cannot read {}: {e}", path.display())))?;
        return Headsets::replay(&recording, key, Clock::system(), repaint)
            .map_err(|_| Failure::new(USAGE, "This is not a headset recording."));
    }
    #[cfg(not(feature = "replay"))]
    let _ = cli;
    Headsets::start(key, Clock::system(), repaint).map_err(failed)
}

fn list(headsets: &Headsets) -> Result<u8, Failure> {
    let all = headsets.snapshots();
    if all.is_empty() {
        say("No supported headset dongle is plugged in.")?;
    }
    for s in &all {
        say(&line(s))?;
    }
    if all.iter().any(|s| s.state == HeadsetState::NoAccess) {
        return Err(Failure::new(1, format!("{NO_ACCESS}.")));
    }
    Ok(0)
}

/// The one headset `query` names.
fn find(headsets: &Headsets, query: &str) -> Result<HeadsetSnapshot, Failure> {
    let prefix = (query.len() >= MIN_PREFIX && query.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| query.to_ascii_lowercase());
    let mut found: Vec<HeadsetSnapshot> = headsets
        .snapshots()
        .into_iter()
        .filter(|s| {
            s.peripheral.name.as_deref() == Some(query)
                || prefix
                    .as_deref()
                    .is_some_and(|p| s.peripheral.id.to_string().starts_with(p))
        })
        .collect();
    match (found.pop(), found.is_empty()) {
        (Some(one), true) => Ok(one),
        (Some(_), false) => Err(Failure::new(
            USAGE,
            format!(
                "\"{query}\" matches several headsets. Give the id instead (at least {MIN_PREFIX} \
                 characters of it)."
            ),
        )),
        (None, _) => Err(Failure::new(
            USAGE,
            format!(
                "No headset matches \"{query}\". Give its exact name or at least {MIN_PREFIX} \
                 characters of its id; `dcx headset list` shows both."
            ),
        )),
    }
}

fn set(headsets: &Headsets, query: &str, change: &HeadsetChange) -> Result<u8, Failure> {
    let s = find(headsets, query)?;
    let setting = match change {
        HeadsetChange::Sidetone { level } => HeadsetSetting::Sidetone(*level),
        HeadsetChange::PowerOff { minutes } => HeadsetSetting::PowerOff(*minutes),
    };
    match headsets.set(&s.peripheral.id, setting).wait() {
        Ok(WriteOutcome::Confirmed) => {
            say("Confirmed")?;
            Ok(0)
        }
        Ok(WriteOutcome::NotConfirmed) => {
            let now = find(headsets, query).unwrap_or(s);
            let (label, text) = match setting {
                HeadsetSetting::Sidetone(_) => ("sidetone", sidetone(&now)),
                HeadsetSetting::PowerOff(_) => ("power-off timer", power_off(&now)),
            };
            say(&format!(
                "Not confirmed by the headset. Its {label}: {text}"
            ))?;
            Ok(NOT_CONFIRMED)
        }
        Err(ApiError::InvalidValue { what }) => Err(Failure::new(
            USAGE,
            format!(
                "That is not a {what} this headset takes. {}",
                choices(&s, setting)
            ),
        )),
        Err(e) => Err(Failure::new(1, sentence(&e.to_string()))),
    }
}

/// The values of `what` with their words.
fn sent_values(offers: &HeadsetOffers, what: SendWhat) -> Vec<(String, HeadsetUnread)> {
    match what {
        SendWhat::Sidetone => (headset_levels(offers).into_iter())
            .map(|(name, level)| (name.to_lowercase(), level))
            .collect(),
        SendWhat::PowerOff => (offers.power_off.iter())
            .map(|m| {
                let word = if *m == 0 {
                    "never".to_owned()
                } else {
                    m.to_string()
                };
                (word, HeadsetUnread::PowerOff(*m))
            })
            .collect(),
    }
}

fn words_of(values: &[(String, HeadsetUnread)]) -> String {
    let words: Vec<&str> = values.iter().map(|v| v.0.as_str()).collect();
    words.join(", ")
}

/// `dcx headset send`. What was sent is never called what the headset has.
fn send(
    headsets: &Headsets,
    query: &str,
    asked: Option<(SendWhat, &str)>,
    keep: bool,
) -> Result<u8, Failure> {
    let s = find(headsets, query)?;
    let Some(offers) = s.sends else {
        let text = "Nothing is sent to this headset without a check. `dcx headset status` shows its settings.";
        return Err(Failure::new(1, text));
    };
    let Some((what, value)) = asked else {
        say(
            "This headset never says what it is set to, so nobody can check what is sent, and there is no old value to put back.",
        )?;
        for (name, what) in [
            ("sidetone", SendWhat::Sidetone),
            ("power-off", SendWhat::PowerOff),
        ] {
            let values = sent_values(offers, what);
            if !values.is_empty() {
                say(&format!("{name}: {}", words_of(&values)))?;
            }
        }
        return Ok(0);
    };
    let values = sent_values(offers, what);
    let chosen = values.iter().find(|v| v.0.eq_ignore_ascii_case(value));
    let Some((_, chosen)) = chosen else {
        let text = if values.is_empty() {
            "This headset has no sidetone.".to_owned()
        } else {
            format!("It does not take \"{value}\". Give {}.", words_of(&values))
        };
        return Err(Failure::new(USAGE, text));
    };
    let failed = |e: ApiError| Failure::new(1, sentence(&e.to_string()));
    let id = &s.peripheral.id;
    let sent = headsets.send_unread(id, *chosen).wait().map_err(failed)?;
    let line = headset_unread_line(offers, sent.what);
    say(&format!(
        "Sent: {line}. The headset does not say whether it took it."
    ))?;
    if keep {
        let kept = headsets.send_unread(id, HeadsetUnread::Keep).wait();
        kept.map_err(failed)?;
        say("Sent: keep what it has now. The headset does not say whether it did.")?;
    }
    Ok(0)
}

fn sentence(text: &str) -> String {
    format!("{}.", crate::capitalised(text).trim_end_matches('.'))
}

/// What can be asked for.
fn choices(s: &HeadsetSnapshot, setting: HeadsetSetting) -> String {
    match setting {
        HeadsetSetting::Sidetone(_) => format!("Give off or 1 to {}.", s.sidetone_max),
        HeadsetSetting::PowerOff(_) => format!("Give {}.", minutes_offered(s)),
    }
}

fn minutes_offered(s: &HeadsetSnapshot) -> String {
    let minutes: Vec<String> = s
        .power_off_choices
        .iter()
        .map(|m| match m {
            0 => "never".to_owned(),
            m => m.to_string(),
        })
        .collect();
    minutes.join(", ")
}

/// One line about a headset.
fn line(s: &HeadsetSnapshot) -> String {
    format!(
        "{}  {}  {}  {}",
        s.peripheral.id.short(),
        s.peripheral.name.as_deref().unwrap_or("Headset"),
        state(&s.state),
        battery(s)
    )
}

fn state(state: &HeadsetState) -> &'static str {
    match state {
        HeadsetState::NotReadYet => "not read yet",
        HeadsetState::On => "on",
        HeadsetState::Off => "off or out of reach",
        HeadsetState::NoAnswer => "no answer (it may be off)",
        HeadsetState::NoAccess => "no access",
        HeadsetState::Unplugged => "dongle unplugged",
        HeadsetState::Failed(_) => "failed",
    }
}

/// The lines of a status block.
fn lines(s: &HeadsetSnapshot) -> Vec<(&'static str, String)> {
    let mut lines = vec![("Battery", battery(s)), ("Sidetone", sidetone(s))];
    if s.sidetone_max > 1 {
        lines.push(("", format!("off or 1 to {}", s.sidetone_max)));
    }
    lines.push(("Power-off timer", power_off(s)));
    if !s.power_off_choices.is_empty() {
        lines.push(("", format!("minutes: {}", minutes_offered(s))));
    }
    lines.push((
        "Game and chat",
        render::reading(&s.balance, |b| balance(*b)),
    ));
    lines
}

fn battery(s: &HeadsetSnapshot) -> String {
    s.battery().map_or_else(String::new, |b| {
        render::reading(b, |PeripheralBattery { charge, charging }| {
            let level = match charge {
                Charge::Percent(p) => format!("{}%", p.get()),
                Charge::Level(level) => word(*level).to_owned(),
            };
            match charging {
                Some(true) => format!("{level}, charging"),
                Some(false) | None => level,
            }
        })
    })
}

const fn word(level: Level) -> &'static str {
    match level {
        Level::Critical => "critical",
        Level::Low => "low",
        Level::Normal => "normal",
        Level::High => "high",
        Level::Full => "full",
    }
}

fn sidetone(s: &HeadsetSnapshot) -> String {
    let max = s.sidetone_max;
    render::reading(&s.sidetone, |w| {
        render::write_state(w, |v| match (v, max) {
            (0, _) => "off".to_owned(),
            (_, 1) => "on".to_owned(),
            (v, max) => format!("{v} of {max}"),
        })
    })
}

fn power_off(s: &HeadsetSnapshot) -> String {
    render::reading(&s.power_off, |w| {
        render::write_state(w, |v| match v {
            0 => "never".to_owned(),
            1 => "after 1 minute".to_owned(),
            v => format!("after {v} minutes"),
        })
    })
}

fn balance(b: Balance) -> String {
    format!("game {}%, chat {}%", b.game, b.chat)
}
