//! `dcx headset …`: gaming headsets with a USB dongle. They are not Bluetooth devices, so none of this
//! starts Bluetooth or asks the running app.

mod buttons;
mod virtuoso;

use std::sync::Arc;

use clap::{Subcommand, ValueEnum};
use dc_api::headsets::{
    Balance, Extra, ExtraOffer, ExtraReading, HEADSET_BAND_LIMIT, HeadsetOffers, HeadsetSetting,
    HeadsetSnapshot, HeadsetState, HeadsetUnread, Headsets, Values, headset_gain, headset_levels,
    headset_unread_line,
};
use dc_api::peripherals::{Charge, Level, PeripheralBattery};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{Clock, Part, Reading};

use crate::args::Cli;
use crate::headset_try::{self, HeadsetTrying};
use crate::select::MIN_PREFIX;
use crate::{Failure, NOT_CONFIRMED, USAGE, app, render, say};

/// What to do with the headsets that have a USB dongle.
#[derive(Debug, Subcommand)]
pub(crate) enum HeadsetCommand {
    /// One line per headset: short id, name, whether it is on, battery.
    List,
    /// Battery, sidetone, power-off timer and what else one headset has.
    Status {
        /// Id prefix (at least 4 hex characters, see `dcx headset list`) or exact name.
        headset: String,
    },
    /// Change a setting; waits for the headset to confirm it.
    Set {
        /// Id prefix (at least 4 hex characters, see `dcx headset list`) or exact name.
        headset: String,
        /// Allow a change that may make a Corsair headset pop. Take the headset off first.
        #[arg(long)]
        allow_pop: bool,
        #[command(subcommand)]
        change: HeadsetChange,
    },
    /// Restore normal operation on a Corsair headset if a temporary settings change was interrupted.
    Restore {
        /// Id prefix (at least 4 hex characters, see `dcx headset list`) or exact name.
        headset: String,
    },
    /// Send a value to a headset that never says what it is set to. Nobody can check whether it took it, there is no old value to put back,
    /// and `status` does not show it. Without a value: what can be sent.
    Send {
        /// Id prefix (at least 4 hex characters, see `dcx headset list`) or exact name.
        headset: String,
        /// What to set.
        #[arg(requires = "value")]
        what: Option<SendWhat>,
        /// off, low, medium or high; for the timer never or minutes; for the equalizer ten gains such as "3,2,0,0,0,0,-1.5,0,1,2".
        #[arg(allow_hyphen_values = true)]
        value: Option<String>,
        /// Then have it keep everything it has now, also what another program set. It does not say whether it did.
        #[arg(long, requires = "what")]
        keep: bool,
    },
    /// What one source alone shows for a headset, tried by you on your own one: the equalizer that an Arctis Nova 5 uses over Bluetooth. The
    /// old value goes back unless you say that it worked. Without a step: what can be tried.
    Try {
        /// Id prefix (at least 4 hex characters, see `dcx headset list`) or exact name.
        headset: String,
        #[command(subcommand)]
        step: Option<HeadsetTrying>,
    },
}

/// What can be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SendWhat {
    /// How loud you hear your own voice.
    Sidetone,
    /// When the headset switches itself off.
    PowerOff,
    /// How loud the microphone is.
    MicrophoneLevel,
    /// How much of the sounds around you the microphone leaves out.
    NoiseFilter,
    /// How bright the light of the muted microphone is.
    MuteLight,
    /// What the game does while a call over Bluetooth is on.
    CallSound,
    /// Bluetooth when the headset is switched on.
    StartBluetooth,
    /// How loud you hear your own voice through the microphone in the ear cup.
    EarCupSidetone,
    /// What the line-out of the base is for.
    LineOut,
    /// The ten bands of the equalizer, all of them at once, in decibels.
    Equalizer,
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
    /// Corsair Virtuoso XT light brightness.
    Brightness {
        /// 0 (off) or 100 (full).
        #[arg(value_parser = off_or_number)]
        level: u8,
    },
    /// How much of the sounds around you the microphone leaves out, in the words `status` shows.
    NoiseFilter {
        /// Such as `off`, `low` or `high`.
        level: String,
    },
    /// Noise cancelling, ambient sound or off, in the words `status` shows.
    NoiseControl {
        /// `off`, `noise-cancelling` or `ambient-sound`.
        mode: String,
    },
    /// How strong noise cancelling is.
    CancellingLevel {
        /// `low`, `medium` or `high`.
        level: String,
    },
    /// How much ambient sound comes through.
    AmbientLevel {
        /// A number up to the one `status` shows.
        level: String,
    },
    /// Reassign one single or double press on Arctis `GameBuds` for both 2.4 GHz and Bluetooth.
    /// Call controls, holds and triple presses stay the same. Untested in Device Center.
    Button(buttons::Button),
    /// Whether earbuds notice that they are taken out.
    WearSensor {
        /// `on` or `off`.
        state: String,
    },
    /// Whether voices come through more than other ambient sound.
    VoiceFocus {
        /// `on` or `off`.
        state: String,
    },
    /// The balance of game and chat.
    Balance {
        /// `even`, or steps towards one, such as `game+2` or `chat+2`.
        place: String,
    },
    /// Noise control when the headset is switched on.
    StartNoise {
        /// `off`, `noise-cancelling`, `ambient-sound` or `as-it-was`.
        mode: String,
    },
    /// Bluetooth when the headset is switched on.
    StartBluetooth {
        /// `off`, `on` or `as-it-was`.
        state: String,
    },
    /// The language of the spoken messages.
    VoiceLanguage {
        /// `english`, `japanese` or `chinese`.
        language: String,
    },
    /// Spoken messages of the headset.
    VoicePrompts {
        /// `on` or `off`; on an Audeze Maxwell how loud, 0 (off) to 15.
        state: String,
    },
    /// Whether calls over Bluetooth are kept out.
    BlockCalls {
        /// `on` or `off`.
        state: String,
    },
    /// Whether it saves power when it is not used.
    PowerSaving {
        /// `on` or `off`.
        state: String,
    },
    /// How loud the microphone is.
    MicrophoneLevel {
        /// A number up to the one `status` shows.
        level: String,
    },
    /// From which loudness on the microphone sends, in the words `status` shows.
    NoiseGate {
        /// Such as `night` or `home`.
        mode: String,
    },
    /// How loud the microphone is on the stream port.
    StreamMicrophone {
        /// A number up to the one `status` shows.
        level: String,
    },
    /// How loud the chat is on the stream port.
    StreamChat {
        /// A number up to the one `status` shows.
        level: String,
    },
    /// How loud the game is on the stream port.
    StreamGame {
        /// A number up to the one `status` shows.
        level: String,
    },
    /// How loud the aux input is on the stream port.
    StreamAux {
        /// A number up to the one `status` shows.
        level: String,
    },
    /// How strong noise cancelling or ambient sound is.
    NoiseLevel {
        /// A number up to the one `status` shows.
        level: String,
    },
    /// What the game does while a call over Bluetooth is on.
    CallSound {
        /// `mixed`, `lower` or `muted`.
        sound: String,
    },
    /// What the function key does, in the words `status` shows.
    FunctionKey {
        /// Such as `sidetone`.
        does: String,
    },
    /// What the light of the dongle shows, in the words `status` shows.
    DongleLight {
        /// Such as `nothing` or `battery`.
        shows: String,
    },
    /// One band of the equalizer in the headset, counted from 1.
    Band {
        /// Which band; `status` shows them.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=10))]
        band: u8,
        /// Decibels, such as `-3` or `1.5`.
        #[arg(allow_hyphen_values = true)]
        decibels: String,
    },
    /// The same of the equalizer for sound over Bluetooth.
    BluetoothBand {
        /// Which band; `status` shows them.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=10))]
        band: u8,
        /// Decibels, such as `-3` or `1.5`.
        #[arg(allow_hyphen_values = true)]
        decibels: String,
    },
    /// The same of the equalizer of the microphone.
    MicrophoneBand {
        /// Which band; `status` shows them.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=10))]
        band: u8,
        /// Decibels, such as `-3` or `1.5`.
        #[arg(allow_hyphen_values = true)]
        decibels: String,
    },
    /// Surround sound of the headset.
    Surround {
        /// `on` or `off`.
        state: String,
    },
    /// How bright the light of the microphone is while it is muted, in the words `status` shows.
    MuteLight {
        /// A number, or a word such as `low`.
        level: String,
    },
    /// What the line-out of the base is for.
    LineOut {
        /// `speakers` or `stream`.
        carries: String,
    },
    /// How loud the computer is on the line-out while that carries a stream.
    StreamMain {
        /// 0 to 100.
        level: String,
    },
    /// How bright the screen of the base is.
    ScreenBrightness {
        /// 1 to 10.
        level: String,
    },
    /// When the screen of the base goes dark.
    ScreenOff {
        /// `never`, or such as `5-minutes`.
        after: String,
    },
    /// What the screen of the base shows.
    HomeScreen {
        /// `detailed` or `simple`.
        shows: String,
    },
    /// The strips of light: a colour, `all-colours-in-turn` or `off`.
    Strips {
        /// Such as `blue`.
        shows: String,
    },
    /// The light of the logo: a colour, `all-colours-in-turn` or `off`.
    Logo {
        /// Such as `blue`.
        shows: String,
    },
    /// The equalizer preset, by the number or the word `status` shows.
    Equalizer {
        /// A preset's number, from 1, or its word, such as `game`.
        preset: String,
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
    // What a person opened with a trial can be changed, and an old value that is not back can go back.
    let dir = app::data_dir()?;
    headsets.keep_trials_in(&dir);
    headsets
        .listed()
        .wait()
        .map_err(|e| Failure::new(1, e.to_string()))?;
    match command {
        HeadsetCommand::List => list(&headsets),
        HeadsetCommand::Status { headset } => status(&headsets, headset),
        HeadsetCommand::Set {
            headset,
            allow_pop,
            change,
        } => set(&headsets, headset, change, *allow_pop),
        HeadsetCommand::Restore { headset } => {
            let s = find(&headsets, headset)?;
            virtuoso::restore(&headsets, &s)
        }
        HeadsetCommand::Send {
            headset,
            what,
            value,
            keep,
        } => send(&headsets, headset, what.zip(value.as_deref()), *keep),
        HeadsetCommand::Try { headset, step } => {
            let s = find(&headsets, headset)?;
            headset_try::run(&headsets, &s, headset, step.as_ref())
        }
    }
}

fn status(headsets: &Headsets, headset: &str) -> Result<u8, Failure> {
    let s = find(headsets, headset)?;
    say(&line(&s))?;
    let xt = headsets.virtuoso(&s.peripheral.id);
    let rows = xt
        .as_ref()
        .map_or_else(|| lines(&s), |xt| virtuoso::lines(&s, xt));
    // The longest title sets the column.
    let width = rows
        .iter()
        .map(|(l, _)| l.len())
        .max()
        .map_or(26, |w| w.max(26));
    for (label, text) in rows {
        say(&render::value_line(&format!("{label:<width$}"), &text))?;
    }
    if let Some(text) = s.about_its_battery() {
        say(text)?;
    }
    if let Some(text) = s.about_its_base() {
        say(text)?;
    }
    if let Some(xt) = xt {
        virtuoso::describe(&xt)?;
    } else if let Some(text) = s.settings_not_tried().or_else(|| s.some_not_tried()) {
        say(&text)?;
    }
    match &s.state {
        HeadsetState::NoAccess => Err(Failure::new(1, format!("{}.", s.no_access))),
        HeadsetState::Failed(reason) => Err(Failure::new(1, format!("{reason}."))),
        HeadsetState::NotReadYet
        | HeadsetState::On
        | HeadsetState::Off
        | HeadsetState::SeemsOff
        | HeadsetState::NoAnswer
        | HeadsetState::Unplugged => Ok(0),
    }
}

pub(crate) fn start(cli: &Cli) -> Result<Headsets, Failure> {
    let dir = app::data_dir()?;
    let key = dc_api::load_or_create_id_key(&dir).map_err(|e| Failure::new(1, e.to_string()))?;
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
    Headsets::start_with_virtuoso(key, Clock::system(), repaint, Some(&dir)).map_err(failed)
}

fn list(headsets: &Headsets) -> Result<u8, Failure> {
    let all = headsets.snapshots();
    if all.is_empty() {
        say("No supported headset dongle is plugged in.")?;
    }
    for s in &all {
        say(&line(s))?;
    }
    let mut closed: Vec<&str> = all
        .iter()
        .filter(|s| s.state == HeadsetState::NoAccess)
        .map(|s| s.no_access)
        .collect();
    closed.sort_unstable();
    closed.dedup();
    if !closed.is_empty() {
        return Err(Failure::new(1, format!("{}.", closed.join(".\n"))));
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

/// The setting that a command changes.
fn setting_of(s: &HeadsetSnapshot, change: &HeadsetChange) -> Result<HeadsetSetting, Failure> {
    let band = |band: &u8| band.saturating_sub(1);
    Ok(match change {
        HeadsetChange::Sidetone { level } => HeadsetSetting::Sidetone(*level),
        HeadsetChange::PowerOff { minutes } => HeadsetSetting::PowerOff(*minutes),
        HeadsetChange::Brightness { .. } => {
            return Err(Failure::new(
                USAGE,
                "This brightness control is for the Corsair Virtuoso XT.",
            ));
        }
        HeadsetChange::Equalizer { preset } => match preset.parse() {
            Ok(number) if !s.equalizer_presets.is_empty() => HeadsetSetting::Equalizer(number),
            _ if s.extras.iter().any(|e| e.offer.what == Extra::Preset) => {
                extra_setting(s, Extra::Preset, preset)?
            }
            // A model without presets says so itself, whatever was typed.
            _ if s.equalizer_presets.is_empty() => HeadsetSetting::Equalizer(1),
            _ => {
                let most = s.equalizer_presets.len();
                return Err(Failure::new(USAGE, format!("Give 1 to {most}.")));
            }
        },
        HeadsetChange::BlockCalls { state } => extra_setting(s, Extra::BlockCalls, state)?,
        HeadsetChange::PowerSaving { state } => extra_setting(s, Extra::PowerSaving, state)?,
        HeadsetChange::MicrophoneLevel { level } => {
            extra_setting(s, Extra::MicrophoneLevel, level)?
        }
        HeadsetChange::NoiseGate { mode } => extra_setting(s, Extra::NoiseGate, mode)?,
        HeadsetChange::StreamMicrophone { level } => {
            extra_setting(s, Extra::StreamMicrophone, level)?
        }
        HeadsetChange::StreamChat { level } => extra_setting(s, Extra::StreamChat, level)?,
        HeadsetChange::StreamGame { level } => extra_setting(s, Extra::StreamGame, level)?,
        HeadsetChange::StreamAux { level } => extra_setting(s, Extra::StreamAux, level)?,
        HeadsetChange::NoiseLevel { level } => extra_setting(s, Extra::NoiseLevel, level)?,
        HeadsetChange::CallSound { sound } => extra_setting(s, Extra::CallSound, sound)?,
        HeadsetChange::FunctionKey { does } => extra_setting(s, Extra::FunctionKey, does)?,
        HeadsetChange::DongleLight { shows } => extra_setting(s, Extra::DongleLight, shows)?,
        HeadsetChange::NoiseFilter { level } => extra_setting(s, Extra::NoiseFilter, level)?,
        HeadsetChange::NoiseControl { mode } => extra_setting(s, Extra::NoiseControl, mode)?,
        HeadsetChange::CancellingLevel { level } => {
            extra_setting(s, Extra::CancellingLevel, level)?
        }
        HeadsetChange::Button(button) => button.setting(s)?,
        HeadsetChange::WearSensor { state } => extra_setting(s, Extra::WearSensor, state)?,
        HeadsetChange::AmbientLevel { level } => extra_setting(s, Extra::AmbientLevel, level)?,
        HeadsetChange::VoiceFocus { state } => extra_setting(s, Extra::VoiceFocus, state)?,
        HeadsetChange::Balance { place } => extra_setting(s, Extra::Balance, place)?,
        HeadsetChange::StartNoise { mode } => extra_setting(s, Extra::StartNoise, mode)?,
        HeadsetChange::StartBluetooth { state } => extra_setting(s, Extra::StartBluetooth, state)?,
        HeadsetChange::VoiceLanguage { language } => {
            extra_setting(s, Extra::VoiceLanguage, language)?
        }
        HeadsetChange::VoicePrompts { state } => extra_setting(s, Extra::VoicePrompts, state)?,
        HeadsetChange::Band { band: n, decibels } => {
            extra_setting(s, Extra::Band(band(n)), decibels)?
        }
        HeadsetChange::BluetoothBand { band: n, decibels } => {
            extra_setting(s, Extra::BluetoothBand(band(n)), decibels)?
        }
        HeadsetChange::MicrophoneBand { band: n, decibels } => {
            extra_setting(s, Extra::MicrophoneBand(band(n)), decibels)?
        }
        HeadsetChange::Surround { state } => extra_setting(s, Extra::Surround, state)?,
        HeadsetChange::MuteLight { level } => extra_setting(s, Extra::MuteLight, level)?,
        HeadsetChange::LineOut { carries } => extra_setting(s, Extra::LineOut, carries)?,
        HeadsetChange::StreamMain { level } => extra_setting(s, Extra::StreamMain, level)?,
        HeadsetChange::ScreenBrightness { level } => {
            extra_setting(s, Extra::ScreenBrightness, level)?
        }
        HeadsetChange::ScreenOff { after } => extra_setting(s, Extra::ScreenOff, after)?,
        HeadsetChange::HomeScreen { shows } => extra_setting(s, Extra::HomeScreen, shows)?,
        HeadsetChange::Strips { shows } => extra_setting(s, Extra::SideLight, shows)?,
        HeadsetChange::Logo { shows } => extra_setting(s, Extra::LogoLight, shows)?,
    })
}

fn set(
    headsets: &Headsets,
    query: &str,
    change: &HeadsetChange,
    allow_pop: bool,
) -> Result<u8, Failure> {
    let s = find(headsets, query)?;
    if let Some(xt) = headsets.virtuoso(&s.peripheral.id) {
        return virtuoso::set(headsets, (&s, &xt), change, allow_pop);
    }
    let setting = setting_of(&s, change)?;
    let ticket = if let HeadsetSetting::Extra(what, value) = setting
        && what.game_buds_button()
    {
        say(dc_api::headsets::GAME_BUDS_BUTTON_NOTE)?;
        headsets.set_button(&s, what, value)
    } else {
        headsets.set(&s.peripheral.id, setting)
    };
    match ticket.wait() {
        Ok(WriteOutcome::Confirmed) => {
            say("Confirmed")?;
            Ok(0)
        }
        Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) => {
            if matches!(setting, HeadsetSetting::Extra(what, _) if what.game_buds_button()) {
                say(
                    "The headset did not confirm the full button table. Check the buttons again with `dcx headset status`.",
                )?;
            } else {
                say(&not_confirmed(&find(headsets, query).unwrap_or(s), setting))?;
            }
            Ok(NOT_CONFIRMED)
        }
        Err(ApiError::InvalidValue { what }) => Err(Failure::new(
            USAGE,
            format!(
                "That is not a {what} this headset takes. {}",
                choices(&s, setting)
            ),
        )),
        Err(e) => {
            let text = sentence(&e.to_string());
            let now = find(headsets, query).unwrap_or(s);
            Err(Failure::new(1, and_an_earlier_one(&now, text, " ")))
        }
    }
}

/// What the headset has after a change that it did not confirm.
fn not_confirmed(now: &HeadsetSnapshot, setting: HeadsetSetting) -> String {
    let (label, text) = match setting {
        HeadsetSetting::Extra(what, _) => (what.title(), extra(now, what)),
        HeadsetSetting::Sidetone(_) => ("sidetone", sidetone(now)),
        HeadsetSetting::PowerOff(_) => ("power-off timer", power_off(now)),
        HeadsetSetting::Equalizer(_) => ("equalizer preset", equalizer(now)),
    };
    let text = format!("Not confirmed by the headset. Its {label}: {text}");
    and_an_earlier_one(now, text, "\n")
}

/// `text` about a change that failed, and that an earlier one may be lost with it, where that is so.
fn and_an_earlier_one(now: &HeadsetSnapshot, text: String, between: &str) -> String {
    match now.about_an_earlier_change() {
        Some(more) => format!("{text}{between}{more}"),
        None => text,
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
        SendWhat::MicrophoneLevel => sent_extra(offers, Extra::MicrophoneLevel),
        SendWhat::NoiseFilter => sent_extra(offers, Extra::NoiseFilter),
        SendWhat::MuteLight => sent_extra(offers, Extra::MuteLight),
        SendWhat::CallSound => sent_extra(offers, Extra::CallSound),
        SendWhat::StartBluetooth => sent_extra(offers, Extra::StartBluetooth),
        SendWhat::LineOut => sent_extra(offers, Extra::LineOut),
        SendWhat::EarCupSidetone => sent_extra(offers, Extra::EarSidetone),
        // Too many to name them all: `sent_bands`.
        SendWhat::Equalizer => Vec::new(),
    }
}

/// The values of a further setting that can only be sent.
fn sent_extra(offers: &HeadsetOffers, what: Extra) -> Vec<(String, HeadsetUnread)> {
    let Some(offer) = offers.extras.iter().find(|o| o.what == what) else {
        return Vec::new();
    };
    let word = |v: u8| match offer.values {
        Values::Level { .. } => v.to_string(),
        Values::Named(_) | Values::Switch | Values::Balance { .. } | Values::Decibels { .. } => {
            offer.words(v).to_lowercase()
        }
    };
    let all = offer.all().into_iter();
    all.map(|v| (word(v), HeadsetUnread::Extra(what, v)))
        .collect()
}

fn words_of(values: &[(String, HeadsetUnread)]) -> String {
    let words: Vec<&str> = values.iter().map(|v| v.0.as_str()).collect();
    words.join(", ")
}

/// What the ten bands take.
fn bands_taken(offers: &HeadsetOffers) -> String {
    let hertz: Vec<String> = offers.bands.iter().map(u16::to_string).collect();
    let most = HEADSET_BAND_LIMIT / 2;
    format!(
        "ten gains from -{most} to {most} dB in steps of 0.5, such as \"3,2,0,0,0,0,-1.5,0,1,2\", for {} Hz; all ten are sent together",
        hertz.join(", ")
    )
}

/// Ten gains in half decibels, when that is what `text` has.
fn ten_gains(text: &str) -> Option<[i8; 10]> {
    let gain = |word: &str| {
        let word = word.trim();
        (-HEADSET_BAND_LIMIT..=HEADSET_BAND_LIMIT).find(|halves| {
            let name = headset_gain(*halves);
            name == word || name.trim_start_matches('+') == word
        })
    };
    let gains: Option<Vec<i8>> = text.split(',').map(gain).collect();
    gains?.try_into().ok()
}

/// The value to send that `text` names.
fn sent_value(
    offers: &HeadsetOffers,
    what: SendWhat,
    text: &str,
) -> Result<HeadsetUnread, Failure> {
    let values = sent_values(offers, what);
    let bands = what == SendWhat::Equalizer && !offers.bands.is_empty();
    let chosen = if bands {
        ten_gains(text).map(HeadsetUnread::Bands)
    } else {
        let named = values.iter().find(|v| v.0.eq_ignore_ascii_case(text));
        named.map(|v| v.1)
    };
    chosen.ok_or_else(|| {
        let takes = if bands {
            bands_taken(offers)
        } else if values.is_empty() {
            return Failure::new(USAGE, "This cannot be sent to this headset.");
        } else {
            words_of(&values)
        };
        Failure::new(USAGE, format!("It does not take \"{text}\". Give {takes}."))
    })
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
        say(if offers.says_others {
            "This headset does not say these settings, so nobody can check what is sent, and there is no old value to put back."
        } else {
            "This headset never says what it is set to, so nobody can check what is sent, and there is no old value to put back."
        })?;
        for (name, what) in [
            ("sidetone", SendWhat::Sidetone),
            ("power-off", SendWhat::PowerOff),
            ("microphone-level", SendWhat::MicrophoneLevel),
            ("noise-filter", SendWhat::NoiseFilter),
            ("mute-light", SendWhat::MuteLight),
            ("call-sound", SendWhat::CallSound),
            ("start-bluetooth", SendWhat::StartBluetooth),
            ("line-out", SendWhat::LineOut),
            ("ear-cup-sidetone", SendWhat::EarCupSidetone),
        ] {
            let values = sent_values(offers, what);
            if !values.is_empty() {
                say(&format!("{name}: {}", words_of(&values)))?;
            }
        }
        if !offers.bands.is_empty() {
            say(&format!("equalizer: {}", bands_taken(offers)))?;
        }
        return Ok(0);
    };
    let chosen = sent_value(offers, what, value)?;
    let failed = |e: ApiError| Failure::new(1, sentence(&e.to_string()));
    let id = &s.peripheral.id;
    let sent = headsets.send_unread(id, chosen).wait().map_err(failed)?;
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
        HeadsetSetting::Extra(what, _) => format!("Give {}.", extra_values(s, what)),
        HeadsetSetting::Sidetone(_) => format!("Give off or 1 to {}.", s.sidetone_max),
        HeadsetSetting::PowerOff(_) => format!("Give {}.", minutes_offered(s)),
        HeadsetSetting::Equalizer(_) => format!("Give 1 to {}.", s.equalizer_presets.len()),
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
        if s.state == HeadsetState::On && s.may_be_off() {
            "its base answers"
        } else {
            state(&s.state)
        },
        battery(s)
    )
}

fn state(state: &HeadsetState) -> &'static str {
    match state {
        HeadsetState::NotReadYet => "not read yet",
        HeadsetState::On => "on",
        HeadsetState::Off => "off or out of reach",
        HeadsetState::SeemsOff => "seems to be off (its dongle can only be opened while it is on)",
        HeadsetState::NoAnswer => "no answer (it may be off)",
        HeadsetState::NoAccess => "no access",
        HeadsetState::Unplugged => "dongle unplugged",
        HeadsetState::Failed(_) => "failed",
    }
}

/// The lines of a status block.
fn lines(s: &HeadsetSnapshot) -> Vec<(&'static str, String)> {
    let mut lines = batteries(s);
    lines.push(("Sidetone", sidetone(s)));
    if s.sidetone_max > 1 {
        lines.push(("", format!("off or 1 to {}", s.sidetone_max)));
    }
    lines.push(("Power-off timer", power_off(s)));
    if !s.power_off_choices.is_empty() {
        lines.push(("", format!("minutes: {}", minutes_offered(s))));
    }
    if !s.equalizer_presets.is_empty() {
        lines.push(("Equalizer preset", equalizer(s)));
        let names: Vec<String> = (1..)
            .zip(s.equalizer_presets)
            .map(|(number, name): (u8, _)| format!("{number} {name}"))
            .collect();
        lines.push(("", names.join(", ")));
    }
    for e in &s.extras {
        extra_lines(s, e, &mut lines);
    }
    if s.extras.iter().any(|e| e.offer.what.game_buds_button()) {
        lines.push(("", dc_api::headsets::GAME_BUDS_BUTTON_NOTE.to_owned()));
    }
    for t in &s.told {
        let words = render::reading(&t.reading, |v| t.what.words(*v).to_lowercase());
        lines.push((t.what.title(), words));
        lines.push(("", "set on the headset itself".to_owned()));
    }
    if !matches!(s.volume_limiter, Reading::Unsupported { .. }) {
        lines.push((
            "Volume limiter",
            render::reading(&s.volume_limiter, |on| {
                if *on { "on" } else { "off" }.to_owned()
            }),
        ));
    }
    lines.push((
        "Game and chat",
        render::reading(&s.balance, |b| balance(*b)),
    ));
    lines
}

/// What a further setting is and what it takes. The bands of one equalizer all take the same, and when it is not known as a whole one line
/// says so.
fn extra_lines(s: &HeadsetSnapshot, e: &ExtraReading, lines: &mut Vec<(&'static str, String)>) {
    let what = e.offer.what;
    if what.game_buds_button()
        && let Some(reason) = s.button_lock(what)
    {
        lines.push((what.title(), reason.to_owned()));
        return;
    }
    let band = what.band();
    if band.is_some_and(|n| n > 0) && e.reading.value().is_none() {
        return;
    }
    let text = extra(s, what);
    lines.push((
        what.title(),
        match e.hertz {
            Some(hertz) => format!("{text}  at {hertz} Hz"),
            None => text,
        },
    ));
    let kind = std::mem::discriminant(&what);
    let mut ours = s.extras.iter().map(|o| o.offer.what);
    let last = ours.rfind(|o| std::mem::discriminant(o) == kind);
    if e.reading.value().is_none() || last == Some(what) {
        let takes = e
            .only_shown
            .map_or_else(|| extra_values(s, what), str::to_owned);
        lines.push(("", takes));
    }
}

/// A line for each battery.
fn batteries(s: &HeadsetSnapshot) -> Vec<(&'static str, String)> {
    if !s.is_earbuds() {
        return vec![("Battery", battery(s))];
    }
    let label = |part| match part {
        Part::Left => "Battery, left",
        Part::Right => "Battery, right",
        // As of when an earbud was last put in.
        Part::Case => "Battery, case (old)",
        Part::Single => "Battery",
        Part::FirstEarbud => "Battery, earbud 1",
        Part::SecondEarbud => "Battery, earbud 2",
    };
    let parts = &s.peripheral.batteries;
    parts
        .iter()
        .map(|b| (label(b.part), battery_text(&b.reading)))
        .collect()
}

fn battery(s: &HeadsetSnapshot) -> String {
    let text = s.battery().map_or_else(String::new, battery_text);
    if s.state == HeadsetState::On && s.may_be_off() {
        format!("{text} \u{b7} may be off")
    } else {
        text
    }
}

fn battery_text(reading: &Reading<PeripheralBattery>) -> String {
    render::reading(reading, |PeripheralBattery { charge, charging }| {
        let level = match charge {
            Charge::Percent(p) => format!("{}%", p.get()),
            Charge::Level(level) => word(*level).to_owned(),
        };
        match charging {
            Some(true) => format!("{level}, charging"),
            Some(false) | None => level,
        }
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
            // Another program can set more than is offered.
            (v, max) if *v > max => v.to_string(),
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

fn equalizer(s: &HeadsetSnapshot) -> String {
    let names = s.equalizer_presets;
    render::reading(&s.equalizer, |w| {
        render::write_state(w, |v| {
            names
                .get(usize::from(*v).wrapping_sub(1))
                .map_or_else(|| format!("preset {v}"), |name| format!("{v} {name}"))
        })
    })
}

/// What a further setting is set to.
fn extra(s: &HeadsetSnapshot, what: Extra) -> String {
    s.extras
        .iter()
        .find(|e| e.offer.what == what)
        .map_or_else(String::new, |e| {
            render::reading(&e.reading, |w| {
                render::write_state(w, |v| {
                    let words = e.offer.words(*v);
                    if matches!(e.offer.values, Values::Decibels { .. }) {
                        words
                    } else {
                        words.to_lowercase()
                    }
                })
            })
        })
}

/// A value of a further setting as it is typed.
fn typed(offer: &ExtraOffer, value: u8) -> String {
    match offer.values {
        Values::Level { .. } => value.to_string(),
        Values::Balance { .. } => offer.words(value).to_lowercase().replace(' ', ""),
        Values::Decibels { .. } => {
            let words = offer.words(value);
            words
                .trim_end_matches(" dB")
                .trim_start_matches('+')
                .to_owned()
        }
        Values::Named(_) if offer.what.game_buds_button() => offer
            .words(value)
            .to_lowercase()
            .replace(" / ", "-")
            .replace(' ', "-"),
        Values::Named(_) | Values::Switch => offer.words(value).to_lowercase().replace(' ', "-"),
    }
}

/// The words a further setting takes.
fn extra_values(s: &HeadsetSnapshot, what: Extra) -> String {
    let Some(e) = s.extras.iter().find(|e| e.offer.what == what) else {
        return String::new();
    };
    if let Values::Level { min, max } = e.offer.values {
        return format!("{min} to {max}");
    }
    let all = e.offer.all();
    if let (Values::Decibels { .. }, [first, second, .., last]) = (e.offer.values, &all[..]) {
        let [first, second, last] = [first, second, last].map(|v| typed(&e.offer, *v));
        return format!("decibels: {first}, {second} and so on to {last}");
    }
    let all: Vec<String> = all
        .into_iter()
        .filter(|&v| !what.game_buds_button() || s.button_takes(what, v))
        .map(|v| typed(&e.offer, v))
        .collect();
    all.join(", ")
}

/// The change a word asks for. A headset without the setting is asked for it all the same, and says why not.
fn extra_setting(s: &HeadsetSnapshot, what: Extra, word: &str) -> Result<HeadsetSetting, Failure> {
    let Some(e) = s.extras.iter().find(|e| e.offer.what == what) else {
        return Ok(HeadsetSetting::Extra(what, 0));
    };
    // It says why, whatever was asked for.
    if e.only_shown.is_some() {
        return Ok(HeadsetSetting::Extra(what, 0));
    }
    let word = if what.game_buds_button() {
        word
    } else {
        word.trim_start_matches('+')
    };
    e.offer
        .all()
        .into_iter()
        .filter(|&v| !what.game_buds_button() || s.button_takes(what, v))
        .find(|value| typed(&e.offer, *value).eq_ignore_ascii_case(word))
        .map(|value| HeadsetSetting::Extra(what, value))
        .ok_or_else(|| Failure::new(USAGE, format!("Give {}.", extra_values(s, what))))
}

fn balance(b: Balance) -> String {
    format!("game {}%, chat {}%", b.game, b.chat)
}

#[cfg(test)]
mod tests;
