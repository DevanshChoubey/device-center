//! A gaming headset with a USB dongle: its hero, banner, settings page, sidebar row and Home card
//! (design/mock/brands/headsets.js and `dongle` in design/mock/index.html, gap G152). No egui.
//!
//! It is no Bluetooth device, so nothing here connects, disconnects or forgets it. What each model has
//! comes from the snapshot: `Unsupported` with dc-api's reason where a setting is not offered.

use dc_api::headsets::{
    Asked, Balance, Extra, ExtraReading, HeadsetOffers, HeadsetSent, HeadsetSetting,
    HeadsetSnapshot, HeadsetState, HeadsetUnread, LEVEL_WHILE_CHARGING, SpecialMode, Tap, Told,
    Values, headset_levels, headset_unread_line,
};
use dc_api::peripherals::{Charge, Level as Word, PeripheralBattery, Presence};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{Freshness, LinkState, Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use egui::Color32;

use super::batteries::MAY_BE_OFF;
use super::device::{BatteryView, FreshKind, FreshLine, Level, level, read_error_note};
use super::galaxy::WriteLine;
use super::home::{Card, Standing, Via, tone};
use super::input::unread::{UnreadLine, UnreadPage, UnreadRow};
use super::kit::{
    Choice, Face, Group, ModeStrip, Opt, Page, Range, Row, SETTINGS_GROUP, Skeleton, Slider,
    Switch, VALUE_SKELETON, Value, read_error_words, sentence,
};
use super::labels::{ModeBlock, ModeButton, ModeStatus};
use super::nav::{NavItem, NavSub, ring};
use super::notices::{
    self, About, Alert, AlertKind, AlertSub, Attention, Event, Key, Notice, is_well, severity,
    stand,
};
use super::time::{Now, at_phrase, clock_time, day_time};
use crate::paint::svg::Art;
use crate::route::Route;
use crate::theme::tokens::ToneFamily;

/// The line under the name.
/// The line under the name of a headset.
pub const MODEL_LINE: &str = "Headset with a USB dongle";
/// The same of a pair of earbuds.
const EARBUDS_LINE: &str = "Earbuds with a USB dongle";
/// Before the footnote of earbuds: what the level of the case is.
const CASE_NOTE: &str = "The level of the case is from when an earbud was last put in.";
/// Why the level and the voices of ambient sound cannot be changed now.
const ONLY_AMBIENT: &str = "Only while ambient sound is on.";
/// The same of a level for both.
const ONLY_WITH_NOISE: &str = "Only while noise control is on.";
/// How a mode of [`Extra::NoiseControl`] is called; its number is another one on each headset.
const AMBIENT_SOUND: &str = "Ambient sound";
const NOISE_CANCELLING: &str = "Noise cancelling";
/// Why the level of noise cancelling cannot be changed now.
const ONLY_CANCELLING: &str = "Only while noise cancelling is on.";
const SIDETONE: &str = "Hear your own voice";
const SIDETONE_SUB: &str = "Also called sidetone or microphone monitoring";
const BALANCE: &str = "Balance";
const BALANCE_SUB: &str = "Turn the dial on the headset to change it";
const EQUALIZER: &str = "Equalizer";
const EQUALIZER_SUB: &str = "The sound presets kept in the headset";
const LIMITER: &str = "Volume limiter";
const LIMITER_SUB: &str = "Change it in the maker's app";
const POWER_OFF: &str = "Turn off when not used";
const POWER_OFF_SUB: &str = "Minutes until an unused headset switches itself off";
const SAID_ON_CHANGE: &str = "the headset says it only after a change";
const CONFIRMED: &str =
    "Every setting shows what the headset last confirmed. It is read once a minute.";
/// The same of a headset that is asked once.
const CONFIRMED_ONCE: &str = "Every setting shows what the headset last confirmed. It is asked once when it is \
                              switched on, and then tells its battery by itself, because asking often breaks its \
                              radio link.";
/// The same of a headset that is asked for its settings once, and for its battery every minute.
const CONFIRMED_SETTINGS_ONCE: &str = "Every setting shows what the headset last confirmed. It is asked for them when it is switched on and after a \
                                       change, and once a minute only for its battery and the balance, because asking often can make it crackle.";
/// The same of a headset whose receiver has to be put in another mode for it.
const CONFIRMED_SELDOM: &str = "Every setting shows what the headset last confirmed. It is read every five minutes and when you open this page.";
/// The same of the one that takes a change only in Corsair's special mode.
const CONFIRMED_IN_ITS_MODE: &str = "Every setting shows what the headset last confirmed, in its own mode. Others have changed these settings on this \
                                     model, but nobody has yet with Device Center. A change counts only when the headset confirms it after the \
                                     special mode is off.";
const BATTERY_ONLY: &str = "Device Center only reads the battery of this model.";
const UNTIL_IT_ANSWERS: &str = "Changes are off until the headset answers.";
/// A setting that was never read.
const NOT_READ: &str = "Not read";

/// The same of a band of the equalizer.
const ONLY_CUSTOM: &str = "Only while the equalizer is on Custom.";
/// The preset with the own bands, of a headset with presets and bands.
const CUSTOM: &str = "Custom";
/// The footnote of a page where a group says that it is read at another time ([`READ_ONCE`]).
const CONFIRMED_ELSE: &str =
    "Every setting shows what the headset last confirmed. Everything else is read once a minute.";
/// Under an equalizer that is not changed here, before the reason.
const READ_ONLY: &str = "Read when the headset is switched on.";
/// Under settings that are not read every minute.
const READ_ONCE: &str = "Read when the headset is switched on, and after a change.";

/// The band with a number, counted from 0.
type Band = fn(u8) -> Extra;
/// The equalizers: their groups.
const EQUALIZERS: [(&str, Band); 3] = [
    ("Equalizer in the headset", Extra::Band),
    ("Equalizer for Bluetooth", Extra::BluetoothBand),
    ("Equalizer of the microphone", Extra::MicrophoneBand),
];

/// The groups before "Power", each with its rows.
const LATER_GROUPS: [(&str, &[Extra]); 7] = [
    (
        "Left earbud",
        &[Extra::Tap(Tap::LeftSingle), Extra::Tap(Tap::LeftDouble)],
    ),
    (
        "Right earbud",
        &[Extra::Tap(Tap::RightSingle), Extra::Tap(Tap::RightDouble)],
    ),
    (
        "When it is switched on",
        &[Extra::StartNoise, Extra::StartBluetooth],
    ),
    (
        "What the stream port carries",
        &[
            Extra::StreamMicrophone,
            Extra::StreamChat,
            Extra::StreamGame,
            Extra::StreamAux,
        ],
    ),
    (
        "Screen of the base",
        &[Extra::ScreenBrightness, Extra::ScreenOff, Extra::HomeScreen],
    ),
    (
        "Lights",
        &[Extra::SideLight, Extra::LogoLight, Extra::LightLevel],
    ),
    (
        "Voice prompts",
        &[Extra::VoicePrompts, Extra::VoiceLanguage],
    ),
];
/// Under the taps of the `GameBuds`.
const SWITCHES: &str = "\"Dongle or Bluetooth\" switches between the dongle and Bluetooth, so the sound of the computer stops until you tap again.";
/// The group of a base whose line-out can carry a stream. Its shares are in it, not in a group of their own.
const LINE_OUT: (&str, &[Extra]) = (
    "Line-out",
    &[
        Extra::LineOut,
        Extra::StreamMain,
        Extra::StreamAux,
        Extra::StreamMicrophone,
    ],
);

/// What was last asked of a headset here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask<'a> {
    /// Nothing, or its end no longer matters.
    Nothing,
    /// This was chosen on a slider that may still move. Nothing was sent.
    Choosing(HeadsetSetting),
    /// This change was asked for and has no answer yet.
    Waiting(HeadsetSetting),
    /// This change ended so.
    Ended(HeadsetSetting, &'a Result<WriteOutcome, ApiError>),
}

/// The banner under the hero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    /// Something is wrong (`.banner.warn`), rather than only away (`.banner.info`).
    pub warn: bool,
    /// The first sentence, in bold.
    pub title: String,
    /// The rest.
    pub text: String,
}

/// The line under its name.
#[must_use]
pub fn model_line(s: &HeadsetSnapshot) -> &'static str {
    if s.is_earbuds() {
        EARBUDS_LINE
    } else {
        MODEL_LINE
    }
}

/// Its picture.
#[must_use]
pub fn art(s: &HeadsetSnapshot) -> Art {
    if s.is_earbuds() {
        Art::Earbuds
    } else {
        Art::Headphones
    }
}

/// The name it is listed by.
#[must_use]
pub fn name(s: &HeadsetSnapshot) -> String {
    s.peripheral
        .name
        .clone()
        .unwrap_or_else(|| MODEL_LINE.to_owned())
}

/// Whether it is drawn as connected: it answered, its level is known from the system, or the first
/// read is in flight.
#[must_use]
pub fn is_live(s: &HeadsetSnapshot) -> bool {
    s.state == HeadsetState::NotReadYet || matches!(s.peripheral.link, LinkState::Connected { .. })
}

/// The tone of the headset at `position` in the sidebar.
#[must_use]
pub fn tone_at(s: &HeadsetSnapshot, position: usize) -> Color32 {
    tone(ToneFamily::Positional, position, is_live(s))
}

fn time_of<T>(reading: &Reading<T>) -> Option<Timestamp> {
    match reading {
        Reading::Value { freshness, .. } => Some(match *freshness {
            Freshness::Live { received_at } => received_at,
            Freshness::Snapshot { read_at } => read_at,
            Freshness::Stale { since } => since,
        }),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// When its settings were last read.
fn settings_read(s: &HeadsetSnapshot) -> Option<Timestamp> {
    s.settings()
        .map(time_of)
        .chain([time_of(&s.volume_limiter), time_of(&s.balance)])
        .flatten()
        .max_by_key(|t| t.as_millis())
}

/// When anything of it was last read.
fn last_read(s: &HeadsetSnapshot) -> Option<Timestamp> {
    [s.battery().and_then(time_of), settings_read(s)]
        .into_iter()
        .flatten()
        .max_by_key(|t| t.as_millis())
}

/// The freshness line: `short` in the sidebar and on a card. It never says "live": the headset is
/// asked once a minute.
#[must_use]
pub fn fresh(s: &HeadsetSnapshot, now: &Now, short: bool) -> FreshLine {
    let live = is_live(s);
    let word = match &s.state {
        HeadsetState::NotReadYet => "Reading\u{2026}",
        HeadsetState::On if s.may_be_off() => "Base answers",
        HeadsetState::On => "On",
        HeadsetState::Off => "Off",
        HeadsetState::SeemsOff => "Seems off",
        HeadsetState::NoAnswer => "No answer",
        HeadsetState::NoAccess => "No access to the dongle",
        HeadsetState::Unplugged => "Dongle unplugged",
        HeadsetState::Failed(_) => "Not readable",
    };
    let text = match (last_read(s), &s.state) {
        (_, HeadsetState::NotReadYet) => word.to_owned(),
        (_, _) if short => word.to_owned(),
        (Some(at), HeadsetState::On) => format!("{word} \u{b7} read {}", day_time(at, now)),
        (Some(at), _) if !live => format!("{word} \u{b7} last read {}", day_time(at, now)),
        (None, HeadsetState::Off) => format!("{word} \u{b7} nothing read yet"),
        (Some(_) | None, _) => word.to_owned(),
    };
    let kind = if live {
        FreshKind::Plain
    } else {
        FreshKind::Off
    };
    FreshLine { kind, text }
}

/// Its battery. A level the headset gives as a word stays a word (rule A1: never a made-up
/// percentage).
#[must_use]
pub fn battery(s: &HeadsetSnapshot) -> BatteryView {
    battery_view(s, "Headset", s.battery())
}

/// Each battery of its hero: one, or of earbuds left, right and case.
#[must_use]
pub fn batteries(s: &HeadsetSnapshot) -> Vec<BatteryView> {
    if !s.is_earbuds() {
        return vec![battery(s)];
    }
    let part = |part: &PartReading<PeripheralBattery>| {
        let label = match part.part {
            Part::Left => "Left",
            Part::Right => "Right",
            Part::Case => "Case",
            Part::Single => "Headset",
        };
        let mut view = battery_view(s, label, Some(&part.reading));
        if part.part == Part::Case && matches!(view.level, Level::Low | Level::Mid) {
            // It is from when an earbud was last put in, so it warns of nothing.
            view.level = Level::Ok;
        }
        view
    };
    s.peripheral.batteries.iter().map(part).collect()
}

fn battery_view(
    s: &HeadsetSnapshot,
    label: &str,
    reading: Option<&Reading<PeripheralBattery>>,
) -> BatteryView {
    let live = is_live(s);
    let view = |level: Level, note: Option<String>| BatteryView {
        label: label.to_owned(),
        percent: None,
        word: None,
        charging: false,
        level,
        note,
    };
    let unknown = |note: &str| {
        let level = if live { Level::Ok } else { Level::Old };
        view(level, Some(note.to_owned()))
    };
    match reading {
        Some(Reading::Value {
            value: PeripheralBattery { charge, charging },
            freshness,
        }) => {
            let old = !live || matches!(freshness, Freshness::Stale { .. });
            // An old value does not claim that it is charging now.
            let charging = *charging == Some(true) && !old;
            let known = match charge {
                Charge::Percent(p) => BatteryView {
                    percent: Some(p.get()),
                    ..view(level(p.get(), old), charging.then(|| "charging".to_owned()))
                },
                Charge::Level(w) => BatteryView {
                    word: Some(word(*w)),
                    ..view(word_level(*w, old), Some("battery".to_owned()))
                },
            };
            BatteryView { charging, ..known }
        }
        Some(Reading::Unsupported { reason }) if reason == LEVEL_WHILE_CHARGING => {
            unknown("charging, level not reported while charging")
        }
        Some(Reading::Unsupported { .. }) | None => unknown("not reported"),
        Some(Reading::Error(error)) => match error {
            ReadError::NotConnected => unknown(match s.state {
                HeadsetState::NoAccess => "no access",
                HeadsetState::Failed(_) => "not read",
                HeadsetState::NotReadYet
                | HeadsetState::On
                | HeadsetState::Off
                | HeadsetState::SeemsOff
                | HeadsetState::NoAnswer
                | HeadsetState::Unplugged => "not connected",
            }),
            ReadError::NotReadYet => unknown("not read yet"),
            ReadError::NoReply => unknown("no answer"),
            ReadError::ModelNotRecognised
            | ReadError::FeatureNotOnModel
            | ReadError::LinkDropped
            | ReadError::ControlChannelBusy
            | ReadError::HeldBySystem
            | ReadError::ConnectionRefused
            | ReadError::InvalidValue { .. }
            | ReadError::NotReported => unknown(&read_error_note(error)),
        },
    }
}

/// The words of the Batteries page (design/mock/batteries.js `WORD`).
pub(super) fn word(level: Word) -> &'static str {
    match level {
        Word::Critical => "Critical",
        Word::Low => "Low",
        Word::Normal => "Normal",
        Word::High => "High",
        Word::Full => "Full",
    }
}

pub(super) fn word_level(word: Word, old: bool) -> Level {
    if old {
        return Level::Old;
    }
    match word {
        Word::Critical | Word::Low => Level::Low,
        Word::Normal | Word::High | Word::Full => Level::Ok,
    }
}

/// The banner of a headset that cannot be read; `None` while it is on or being read.
#[must_use]
pub fn banner(s: &HeadsetSnapshot, now: &Now) -> Option<Banner> {
    let live = is_live(s);
    let from = last_read(s)
        .filter(|_| !live)
        .map_or_else(String::new, |at| {
            format!("Values below are from {}. ", day_time(at, now))
        });
    let banner = |warn, title: &str, text: String| {
        Some(Banner {
            warn,
            title: title.to_owned(),
            text,
        })
    };
    match &s.state {
        HeadsetState::On => special_banner(s),
        HeadsetState::NotReadYet => None,
        HeadsetState::Off => banner(
            false,
            "The headset is off or out of reach.",
            format!("{from}Switch it on; this page fills in when it answers."),
        ),
        HeadsetState::SeemsOff => banner(
            false,
            "The headset seems to be off.",
            format!(
                "{from}Switch it on. Device Center can only open its dongle while the headset is on."
            ),
        ),
        HeadsetState::NoAnswer => banner(
            true,
            "The headset does not answer.",
            format!("{from}It may be switched off. Its dongle is plugged in."),
        ),
        HeadsetState::Unplugged => banner(
            false,
            "The dongle is unplugged.",
            format!("{from}Plug it in again."),
        ),
        HeadsetState::NoAccess => {
            let (title, todo) = s.no_access.split_once(". ").unwrap_or((s.no_access, ""));
            let own = if live {
                " The battery above is Linux's own reading."
            } else {
                ""
            };
            banner(
                true,
                &format!("{title}."),
                // Not `sentence`: the name of the file stays as it is.
                format!("{from}{todo}.{own}"),
            )
        }
        HeadsetState::Failed(error) => banner(
            true,
            "Device Center could not read this headset.",
            format!("{from}{} It is tried again every minute.", sentence(error)),
        ),
    }
}

/// What is to be said of Corsair's special mode (design/mock/visit.js).
fn special_banner(s: &HeadsetSnapshot) -> Option<Banner> {
    let name = name(s);
    let (warn, title, text) = match s.special {
        SpecialMode::Never => return None,
        SpecialMode::Before | SpecialMode::NoNote => (
            false,
            "A change takes a moment here.".to_owned(),
            "This headset takes a change only in a special mode of Corsair's. Device Center switches it on, makes the one change, and \
             switches it off again. You hear a short pop, and its lights and buttons may pause for that moment.",
        ),
        SpecialMode::Owed | SpecialMode::StillOwed => (
            true,
            format!("{name} may still be in Corsair's special mode."),
            "Turn it off and on again if its buttons or lights behave oddly. Device Center keeps trying to switch the mode off.",
        ),
        SpecialMode::Back => (
            false,
            format!("{name} is back in its own mode."),
            "You can change it again.",
        ),
        SpecialMode::AnotherProgram => (
            false,
            "Another program has this headset.".to_owned(),
            "It is in Corsair's special mode already, and Device Center did not do that. Close iCUE, OpenLinkHub or ckb-next to change it \
             here.",
        ),
        SpecialMode::JustWoke => (
            false,
            "This computer may have just woken up.".to_owned(),
            "Changes are on again in half a minute.",
        ),
    };
    Some(Banner {
        warn,
        title,
        text: text.to_owned(),
    })
}

/// Whether the banner has the button that sends the way back again.
#[must_use]
pub fn can_try_now(s: &HeadsetSnapshot) -> bool {
    s.state == HeadsetState::On && matches!(s.special, SpecialMode::Owed | SpecialMode::StillOwed)
}

// ---- The settings

/// What a row needs to know of the whole page.
struct Rows<'a> {
    s: &'a HeadsetSnapshot,
    ask: Ask<'a>,
    name: String,
    /// It is on and nothing waits.
    enabled: bool,
}

/// How a setting stands: the value shown, the one that waits, and the line under it.
struct Stand {
    shown: Option<u8>,
    waits: Option<u8>,
    line: WriteLine,
    retry: Option<HeadsetSetting>,
}

/// Whether two settings are the same one, whatever their values; the value of the first if so.
fn same(asked: HeadsetSetting, to: &dyn Fn(u8) -> HeadsetSetting) -> Option<u8> {
    let value = asked.value();
    (to(value) == asked).then_some(value)
}

/// The settings part of the page.
#[must_use]
pub fn page(s: &HeadsetSnapshot, ask: Ask<'_>, now: &Now) -> Page<HeadsetSetting> {
    let waits = matches!(ask, Ask::Waiting(_)) || s.waits();
    let rows = Rows {
        s,
        ask,
        name: name(s),
        enabled: s.state == HeadsetState::On && !waits && s.special.takes_a_change(),
    };
    let (groups, fixed) = rows.groups();
    if s.state == HeadsetState::NotReadYet {
        return Page::Loading {
            groups: groups
                .iter()
                .map(|g| {
                    (
                        g.title.clone(),
                        g.rows.iter().filter_map(skeleton).collect(),
                    )
                })
                .collect(),
            note: UNTIL_IT_ANSWERS.to_owned(),
        };
    }
    let on = s.state == HeadsetState::On;
    let from = settings_read(s).filter(|_| !on);
    let unread = !on && from.is_none() && fixed.as_deref() != Some(BATTERY_ONLY);
    let groups = if unread {
        // Nothing was ever read: one list of dashes (`pageKit`, `unread`).
        vec![Group {
            title: SETTINGS_GROUP.to_owned(),
            rows: groups.into_iter().flat_map(|g| g.rows).collect(),
            note: None,
        }]
    } else {
        groups
    };
    let note = match fixed {
        Some(reason) if !unread => reason,
        Some(_) | None if s.state == HeadsetState::On && s.asked == Asked::Once => {
            CONFIRMED_ONCE.to_owned()
        }
        Some(_) | None if s.state == HeadsetState::On && s.special != SpecialMode::Never => {
            CONFIRMED_IN_ITS_MODE.to_owned()
        }
        Some(_) | None if s.state == HeadsetState::On && s.asked == Asked::SettingsOnce => {
            CONFIRMED_SETTINGS_ONCE.to_owned()
        }
        Some(_) | None if s.state == HeadsetState::On && s.asked == Asked::EveryFiveMinutes => {
            CONFIRMED_SELDOM.to_owned()
        }
        Some(_) | None if s.state == HeadsetState::On && has_a_note_of_its_own(&groups) => {
            CONFIRMED_ELSE.to_owned()
        }
        Some(_) | None => state_note(&s.state).to_owned(),
    };
    let has_case = s.peripheral.batteries.iter().any(|b| b.part == Part::Case);
    let note = if has_case {
        format!("{CASE_NOTE} {note}")
    } else {
        note
    };
    let note = match s.about_its_battery() {
        Some(more) if s.state == HeadsetState::On => format!("{note} {more}"),
        Some(_) | None => note,
    };
    let note = match s.about_its_base() {
        Some(more) if s.state == HeadsetState::On => format!("{note} {more}"),
        Some(_) | None => note,
    };
    let note = match s.settings_not_tried() {
        Some(more) => format!("{note} {more}"),
        None => note,
    };
    Page::Groups {
        groups,
        footnote: Some(match from {
            Some(at) => format!("Values from {}. {note}", day_time(at, now)),
            None => note,
        }),
    }
}

/// Whether a group says that it is read at another time than the rest.
fn has_a_note_of_its_own(groups: &[Group<HeadsetSetting>]) -> bool {
    let mut notes = groups.iter().filter_map(|g| g.note.as_deref());
    notes.any(|note| note.starts_with(READ_ONCE) || note.starts_with(READ_ONLY))
}

// ---- What can only be sent

/// The title of the group that keeps.
pub const KEEP_TITLE: &str = "Keep in the headset";

/// The rows of a headset that never says what it is set to (design/mock/try-it.js, `send-*`, approved 2026-12-26 by the coordinator, under
/// the owner's delegation); `None` for every other one, and for one that cannot be opened.
#[must_use]
pub fn unread_page(
    s: &HeadsetSnapshot,
    state: SendState<'_>,
    now: &Now,
) -> Option<UnreadPage<HeadsetUnread>> {
    let offers = s.sends.filter(|_| s.state != HeadsetState::NoAccess)?;
    let enabled = s.state == HeadsetState::On && state.waits.is_none();
    let levels = headset_levels(offers).into_iter();
    let levels: Vec<_> = levels.map(|(name, what)| (name.to_owned(), what)).collect();
    let times = offers.power_off.iter().map(|m| {
        let name = if *m == 0 { minutes(0) } else { m.to_string() };
        (name, HeadsetUnread::PowerOff(*m))
    });
    let sidetone = |w| matches!(w, HeadsetUnread::Sidetone(_));
    let power = |w| matches!(w, HeadsetUnread::PowerOff(_));
    let mut rows = Vec::new();
    let mut add = |(group, title, sub), values: Vec<(String, HeadsetUnread)>, line| {
        if !values.is_empty() {
            rows.push(UnreadRow {
                group,
                title,
                sub,
                waits: values.iter().position(|v| Some(v.1) == state.waits),
                values,
                enabled,
                line,
            });
        }
    };
    let line = send_line(offers, state, sidetone, now);
    add(("Microphone", SIDETONE, SIDETONE_SUB), levels, line);
    for (group, what) in SENT_EXTRAS {
        let Some(offer) = offers.extras.iter().find(|o| o.what == what) else {
            continue;
        };
        let ours = |w| matches!(w, HeadsetUnread::Extra(its, _) if its == what);
        let line = send_line(offers, state, ours, now);
        let named = |v: u8| {
            let level = matches!(offer.values, Values::Level { .. });
            let name = if level { v.to_string() } else { offer.words(v) };
            (name, HeadsetUnread::Extra(what, v))
        };
        let values = offer.all().into_iter().map(named).collect();
        let sub = extra_sub(what).unwrap_or_default();
        add((group, extra_title(what), sub), values, line);
    }
    let line = send_line(offers, state, power, now);
    add(("Power", POWER_OFF, POWER_OFF_SUB), times.collect(), line);
    let beside = offers.says_others;
    Some(UnreadPage {
        beside,
        banner: Banner {
            warn: false,
            title: if beside {
                "This headset does not say everything it is set to."
            } else {
                "This headset never says what it is set to."
            }
            .to_owned(),
            text: "Choose a value and send it. Device Center can't check whether the headset took it, and shows no value as the one it has."
                .to_owned(),
        },
        rows,
        footnote: "There is no old value to put back, because the headset does not tell it. Changes are sent only while the headset is on."
            .to_owned(),
    })
}

/// The further settings that can only be sent, in the order they are drawn, each with its group.
const SENT_EXTRAS: [(&str, Extra); 7] = [
    ("Microphone", Extra::EarSidetone),
    ("Microphone", Extra::MicrophoneLevel),
    ("Microphone", Extra::NoiseFilter),
    ("Microphone", Extra::MuteLight),
    ("Calls", Extra::CallSound),
    ("When it is switched on", Extra::StartBluetooth),
    ("Line-out", Extra::LineOut),
];

/// What was asked of such a headset here.
#[derive(Debug, Clone, Copy, Default)]
pub struct SendState<'a> {
    /// What is on its way.
    pub waits: Option<HeadsetUnread>,
    /// What could not be sent, and why.
    pub failed: Option<(HeadsetUnread, &'a ApiError)>,
    /// What was sent last.
    pub last: Option<HeadsetSent>,
}

fn send_line(
    offers: &HeadsetOffers,
    state: SendState<'_>,
    ours: impl Fn(HeadsetUnread) -> bool,
    now: &Now,
) -> UnreadLine {
    let words = |what| headset_unread_line(offers, what);
    if let Some(what) = state.waits.filter(|w| ours(*w)) {
        if let HeadsetUnread::Bands(_) = what {
            return UnreadLine::Waits("Sending ten bands\u{2026}".to_owned());
        }
        return UnreadLine::Waits(format!("Sending {}\u{2026}", words(what)));
    }
    if let Some((_, why)) = state.failed.filter(|(what, _)| ours(*what)) {
        return UnreadLine::Failed(sentence(&why.to_string()), true);
    }
    let Some(sent) = state.last.filter(|sent| ours(sent.what)) else {
        return UnreadLine::None;
    };
    let time = clock_time(sent.at, &now.tz);
    if let HeadsetUnread::Bands(_) = sent.what {
        let what = words(sent.what);
        let text =
            format!("Sent at {time}: {what}. The headset does not say whether it took them.");
        return UnreadLine::Sent(text);
    }
    UnreadLine::Sent(if sent.what == HeadsetUnread::Keep {
        format!("Sent at {time}. The headset does not say whether it kept them.")
    } else {
        let what = words(sent.what);
        format!("Sent at {time}: {what}. The headset does not say whether it took it.")
    })
}

/// The ten bands of a headset that never tells them (design/mock/try-it.js, `send-bands*`, approved 2026-12-29 by the coordinator, under
/// the owner's delegation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentBands {
    /// The frequency of each, the lowest first.
    pub titles: Vec<String>,
    /// Whether anything can be sent now.
    pub enabled: bool,
    /// What was sent of them.
    pub line: UnreadLine,
}

/// The title of their group.
pub const BANDS_GROUP: &str = "Equalizer in the headset";
/// The title of the row with the button.
pub const BANDS_TITLE: &str = "Ten bands, sent together";
/// The line under it.
pub const BANDS_SUB: &str = "They start at 0 dB here. That is not what the headset has: it can't tell. Sending replaces the equalizer it has now.";

/// The ten bands, where they can be sent.
#[must_use]
pub fn sent_bands(s: &HeadsetSnapshot, state: SendState<'_>, now: &Now) -> Option<SentBands> {
    let offers = s.sends.filter(|o| !o.bands.is_empty())?;
    let ours = |w| matches!(w, HeadsetUnread::Bands(_));
    Some(SentBands {
        titles: (0..)
            .zip(offers.bands)
            .map(|(n, hertz)| band_title(n, Some(*hertz)))
            .collect(),
        enabled: s.state == HeadsetState::On && state.waits.is_none(),
        line: send_line(offers, state, ours, now),
    })
}

/// Whether the headset can be told to keep what it has now, and the line about it; `None` where there is nothing to keep.
#[must_use]
pub fn keep_row(
    s: &HeadsetSnapshot,
    state: SendState<'_>,
    now: &Now,
) -> Option<(bool, UnreadLine)> {
    let offers = s.sends?;
    let line = send_line(offers, state, |w| w == HeadsetUnread::Keep, now);
    let can = s.can_keep && s.state == HeadsetState::On && state.waits.is_none();
    (s.can_keep || line != UnreadLine::None).then_some((can, line))
}

/// The line under "Keep these changes".
pub const KEEP_SUB: &str = "This headset can forget them when it is switched off. Everything it has now is kept, also what another program set.";

/// Only its own dial, for a headset whose settings are not read.
#[must_use]
pub fn dial(s: &HeadsetSnapshot, ask: Ask<'_>) -> Option<Page<HeadsetSetting>> {
    if refusal(&s.balance).is_some() {
        return None;
    }
    let rows = Rows {
        s,
        ask,
        name: name(s),
        enabled: false,
    };
    Some(Page::Groups {
        groups: vec![Group {
            title: "Game and chat".to_owned(),
            rows: vec![rows.balance(true)],
            note: None,
        }],
        footnote: None,
    })
}

/// The footnote: what the values are, or why nothing can be changed.
fn state_note(state: &HeadsetState) -> &'static str {
    match state {
        HeadsetState::On => CONFIRMED,
        HeadsetState::Off | HeadsetState::SeemsOff => "Changes are off while the headset is off.",
        HeadsetState::Unplugged => "Changes are off until the dongle is plugged in.",
        HeadsetState::NoAccess => "Changes are off until Device Center can open the dongle.",
        HeadsetState::NotReadYet | HeadsetState::NoAnswer | HeadsetState::Failed(_) => {
            UNTIL_IT_ANSWERS
        }
    }
}

fn skeleton(row: &Row<HeadsetSetting>) -> Option<Skeleton> {
    let title = match row {
        Row::Choice(c) => &c.title,
        Row::Slider(s) => &s.title,
        Row::Switch(s) => &s.title,
        Row::Value(v) => &v.title,
        Row::ModeStrip(m) => return Some(Skeleton::Strip(m.targets.len())),
        Row::Reason(_) => return None,
    };
    Some(Skeleton::Row(title.clone(), VALUE_SKELETON))
}

/// Why a setting is not offered, if it is not.
fn refusal<T>(reading: &Reading<T>) -> Option<&str> {
    match reading {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

/// A group without a note.
fn plain(title: &str, rows: Vec<Row<HeadsetSetting>>) -> Group<HeadsetSetting> {
    Group {
        title: title.to_owned(),
        rows,
        note: None,
    }
}

impl Rows<'_> {
    /// The page's groups, and the footnote of a model with nothing to change.
    fn groups(&self) -> (Vec<Group<HeadsetSetting>>, Option<String>) {
        let has_balance = refusal(&self.s.balance).is_none();
        let (side, timer) = (refusal(&self.s.sidetone), refusal(&self.s.power_off));
        let mut groups = Vec::new();
        // One reason for both is the footnote; the page then has only what is read.
        if let (Some(why), true, true) = (side, side == timer, has_balance) {
            groups.push(plain("Game and chat", vec![self.balance(false)]));
            let note = format!("{} Change it in the maker's app.", sentence(why));
            return (groups, Some(note));
        }
        if side.is_some() && timer.is_some() && !has_balance && self.s.extras.is_empty() {
            let rows = vec![self.sidetone(), self.power_off()];
            return (
                vec![plain(SETTINGS_GROUP, rows)],
                Some(BATTERY_ONLY.to_owned()),
            );
        }
        let noise = self.extras(&[
            Extra::NoiseControl,
            Extra::NoiseLevel,
            Extra::CancellingLevel,
            Extra::AmbientLevel,
            Extra::VoiceFocus,
        ]);
        if !noise.is_empty() {
            groups.push(plain("Noise control", noise));
        }
        let mut microphone = Vec::new();
        // What can only be sent is below the page.
        if !self.s.sends.is_some_and(|o| o.says_others) {
            microphone.push(self.sidetone());
        }
        microphone.extend(self.extras(&[
            Extra::MicrophoneLevel,
            Extra::NoiseFilter,
            Extra::NoiseGate,
            Extra::MuteLight,
        ]));
        if !microphone.is_empty() {
            groups.push(plain("Microphone", microphone));
        }
        if has_balance {
            groups.push(plain("Game and chat", vec![self.balance(true)]));
        }
        if let Some(balance) = self.extra(Extra::Balance) {
            groups.push(plain("Game and chat", vec![balance]));
        }
        if !self.s.equalizer_presets.is_empty() {
            let mut sound = vec![self.equalizer()];
            if refusal(&self.s.volume_limiter).is_none() {
                sound.push(self.limiter());
            }
            groups.push(plain("Sound", sound));
        }
        let sound = self.extras(&[Extra::Preset, Extra::Surround]);
        if !sound.is_empty() {
            groups.push(plain("Sound", sound));
        }
        groups.extend(self.middle_groups());
        let mut power = vec![self.power_off()];
        power.extend(self.extra(Extra::PowerSaving));
        power.extend(self.told(&[Told::SpareBattery, Told::SpareLevel]));
        groups.push(plain("Power", power));
        let told = self.told(&[Told::NoiseControl, Told::AmbientLevel, Told::Microphone]);
        if !told.is_empty() {
            groups.push(plain("Set on the headset", told));
        }
        // They are long, so they come last.
        groups.extend(self.equalizers());
        (groups, None)
    }

    /// The groups between "Sound" and "Power".
    fn middle_groups(&self) -> Vec<Group<HeadsetSetting>> {
        let mut groups = Vec::new();
        for (title, what) in [
            ("Calls", Extra::BlockCalls),
            ("Calls", Extra::CallSound),
            ("Buttons", Extra::FunctionKey),
            ("In the ear", Extra::WearSensor),
            ("Light on the dongle", Extra::DongleLight),
        ] {
            if let Some(row) = self.extra(what) {
                groups.push(plain(title, vec![row]));
            }
        }
        let has_line_out = self.has(Extra::LineOut);
        for (title, all) in LATER_GROUPS {
            let stream = all.contains(&Extra::StreamAux);
            let (title, all) = if stream && has_line_out {
                LINE_OUT
            } else {
                (title, all)
            };
            let rows = self.extras(all);
            if !rows.is_empty() {
                let switches = all.contains(&Extra::Tap(Tap::RightDouble));
                groups.push(Group {
                    note: switches
                        .then(|| SWITCHES.to_owned())
                        .or_else(|| self.read_once(all)),
                    ..plain(title, rows)
                });
            }
        }
        groups
    }

    fn has(&self, what: Extra) -> bool {
        self.s.extras.iter().any(|e| e.offer.what == what)
    }

    /// What must be said under settings that are not read every minute.
    fn read_once(&self, all: &[Extra]) -> Option<String> {
        let mut ours = self.s.extras.iter().filter(|e| all.contains(&e.offer.what));
        ours.any(|e| e.once).then(|| READ_ONCE.to_owned())
    }

    /// A group for each equalizer that the headset has: a slider for each band, or one line for one that is not known.
    fn equalizers(&self) -> Vec<Group<HeadsetSetting>> {
        let mut out = Vec::new();
        for (title, band) in EQUALIZERS {
            let bands: Vec<Extra> = (0..10).map(band).collect();
            let ours = self.s.extras.iter();
            let mut ours = ours.filter(|e| bands.contains(&e.offer.what)).peekable();
            let Some(first) = ours.peek().copied() else {
                continue;
            };
            let shown = first.only_shown;
            let known = ours.any(|e| e.reading.value().is_some());
            out.push(Group {
                title: title.to_owned(),
                rows: if known {
                    self.extras(&bands)
                } else {
                    vec![self.unknown_equalizer(title, first)]
                },
                note: match shown {
                    Some(why) => Some(format!("{READ_ONLY} {}", sentence(why))),
                    None => self.read_once(&bands),
                },
            });
        }
        // Said once, where the settings it speaks of end.
        if let (Some(last), Some(more)) = (out.last_mut(), self.s.some_not_tried()) {
            let read = last.note.take();
            last.note = Some(read.map_or_else(|| more.clone(), |read| format!("{read} {more}")));
        }
        out
    }

    /// One line for an equalizer that is not known, with what a change of it led to.
    fn unknown_equalizer(&self, title: &str, first: &ExtraReading) -> Row<HeadsetSetting> {
        if let Ask::Ended(HeadsetSetting::Extra(what, _), Err(error)) = self.ask
            && what.band().is_some()
            && std::mem::discriminant(&what) == std::mem::discriminant(&first.offer.what)
        {
            return Row::Value(Value {
                title: title.to_owned(),
                sub: Some(self.and_an_earlier_one(sentence(&error.to_string()))),
                value: None,
            });
        }
        self.dash(title, &first.reading)
    }

    /// The rows of what the headset only tells.
    fn told(&self, all: &[Told]) -> Vec<Row<HeadsetSetting>> {
        let ours = self.s.told.iter().filter(|t| all.contains(&t.what));
        ours.map(|t| match t.reading.value() {
            Some(value) => Row::Value(Value {
                title: t.what.title().to_owned(),
                sub: None,
                value: Some(t.what.words(*value)),
            }),
            None => self.dash(t.what.title(), &t.reading),
        })
        .collect()
    }

    /// The rows of those of `all` that the headset has.
    fn extras(&self, all: &[Extra]) -> Vec<Row<HeadsetSetting>> {
        all.iter().filter_map(|what| self.extra(*what)).collect()
    }

    /// The value of a setting that cannot be changed here.
    fn only_shown(&self, what: Extra) -> Option<Row<HeadsetSetting>> {
        let mut all = self.s.extras.iter();
        let e = all.find(|e| e.offer.what == what && e.why_only_shown().is_some())?;
        let value = *e.reading.value()?.shown();
        // The reason is under the equalizer, and in the row of anything else.
        let (title, sub) = match what.band() {
            Some(n) => (band_title(n, e.hertz), None),
            None => (
                extra_title(what).to_owned(),
                e.why_only_shown().map(sentence),
            ),
        };
        Some(Row::Value(Value {
            title,
            sub,
            value: Some(e.offer.words(value)),
        }))
    }

    fn dash<T>(&self, title: &str, reading: &Reading<T>) -> Row<HeadsetSetting> {
        let sub = match reading {
            Reading::Unsupported { reason } => sentence(reason),
            Reading::Error(error) if self.s.state == HeadsetState::On => {
                read_error_words(&self.name, error)
            }
            Reading::Error(_) | Reading::Value { .. } => NOT_READ.to_owned(),
        };
        Row::Value(Value {
            title: title.to_owned(),
            sub: Some(sub),
            value: None,
        })
    }

    fn balance(&self, dial: bool) -> Row<HeadsetSetting> {
        match self.s.balance.value() {
            Some(Balance { game, chat }) => Row::Value(Value {
                title: BALANCE.to_owned(),
                sub: dial.then(|| BALANCE_SUB.to_owned()),
                value: Some(format!("Game {game}% \u{b7} Chat {chat}%")),
            }),
            None => self.dash(BALANCE, &self.s.balance),
        }
    }

    fn sidetone(&self) -> Row<HeadsetSetting> {
        let reading = &self.s.sidetone;
        let unsaid = self.s.sidetone_said_on_change
            && self.s.state == HeadsetState::On
            && *reading == Reading::Error(ReadError::NotReported);
        if reading.value().is_none() && !unsaid {
            return self.dash(SIDETONE, reading);
        }
        let Some(options) = sidetone_names(self.s.sidetone_max) else {
            return self.sidetone_slider(self.s.sidetone_max);
        };
        let options: Vec<(u8, String)> = (0..).zip(options.iter().map(|&o| o.into())).collect();
        let words = |v: u8| sidetone_words(self.s.sidetone_max, v);
        self.choice(
            (SIDETONE, SIDETONE_SUB),
            reading,
            &options,
            &words,
            &HeadsetSetting::Sidetone,
        )
    }

    fn power_off(&self) -> Row<HeadsetSetting> {
        let reading = &self.s.power_off;
        if reading.value().is_none() {
            return self.dash(POWER_OFF, reading);
        }
        let options: Vec<(u8, String)> = self
            .s
            .power_off_choices
            .iter()
            .map(|&m| (m, if m == 0 { minutes(0) } else { m.to_string() }))
            .collect();
        self.choice(
            (POWER_OFF, POWER_OFF_SUB),
            reading,
            &options,
            &minutes,
            &HeadsetSetting::PowerOff,
        )
    }

    fn equalizer(&self) -> Row<HeadsetSetting> {
        let reading = &self.s.equalizer;
        if reading.value().is_none() {
            return self.dash(EQUALIZER, reading);
        }
        let names = self.s.equalizer_presets;
        let options: Vec<(u8, String)> = (1..).zip(names.iter().map(|&n| n.into())).collect();
        let words = |v| preset_words(names, v);
        self.choice(
            (EQUALIZER, EQUALIZER_SUB),
            reading,
            &options,
            &words,
            &HeadsetSetting::Equalizer,
        )
    }

    /// A further setting, if the headset has it.
    fn extra(&self, what: Extra) -> Option<Row<HeadsetSetting>> {
        self.only_shown(what).or_else(|| self.changed_here(what))
    }

    /// One that can be changed, or that was not read.
    fn changed_here(&self, what: Extra) -> Option<Row<HeadsetSetting>> {
        let ExtraReading {
            offer,
            reading,
            hertz,
            ..
        } = self.s.extras.iter().find(|e| e.offer.what == what)?;
        let title = &what
            .band()
            .map_or_else(|| extra_title(what).to_owned(), |n| band_title(n, *hertz));
        let Some(value) = reading.value().map(|v| *v.shown()) else {
            return Some(self.dash(title, reading));
        };
        let words = |v| offer.words(v);
        let to = |v| HeadsetSetting::Extra(what, v);
        let locked = self.is_locked(what);
        let sub = if locked {
            Some(why_locked(what))
        } else {
            extra_sub(what)
        };
        let row = match offer.values {
            Values::Named(names) if what == Extra::NoiseControl => {
                self.noise_control(names, reading)
            }
            Values::Named(names) => {
                let options: Vec<(u8, String)> = names
                    .iter()
                    .map(|&(v, name)| (v, name.to_owned()))
                    .collect();
                self.choice(
                    (title, sub.unwrap_or_default()),
                    reading,
                    &options,
                    &words,
                    &to,
                )
            }
            Values::Switch => {
                let stand = self.stand(reading, &words, &to, false);
                Row::Switch(Switch {
                    title: title.clone(),
                    sub: sub.map(str::to_owned),
                    on: value == 1,
                    pending: stand.waits.is_some(),
                    enabled: self.enabled && !locked,
                    notes: Vec::new(),
                    target: to(u8::from(value != 1)),
                    line: stand.line,
                    retry: stand.retry.filter(|_| !locked),
                })
            }
            Values::Level { .. } | Values::Balance { .. } | Values::Decibels { .. } => {
                let stand = self.stand(reading, &words, &to, true);
                let all = offer.all();
                let end = |v: Option<&u8>| v.map_or(0, |v| i32::from(*v));
                let step = match offer.values {
                    Values::Balance { step, .. } | Values::Decibels { every: step, .. } => {
                        i32::from(step)
                    }
                    Values::Named(_) | Values::Switch | Values::Level { .. } => 1,
                };
                Row::Slider(Slider {
                    title: title.clone(),
                    sub: sub.map(str::to_owned),
                    value: i32::from(self.chosen(&to).unwrap_or(value)),
                    words: words(self.chosen(&to).unwrap_or(value)),
                    range: Range::new(end(all.first()), end(all.last())).step(step),
                    enabled: self.enabled && !locked,
                    notes: Vec::new(),
                    targets: all.into_iter().map(to).collect(),
                    line: stand.line,
                    retry: stand.retry.filter(|_| !locked),
                })
            }
        };
        Some(row)
    }

    /// The level and the voices of ambient sound can only be changed while it is on.
    fn is_locked(&self, what: Extra) -> bool {
        let control = self.s.extras.iter();
        let mut control = control.filter(|e| e.offer.what == Extra::NoiseControl);
        let mode = control.next().and_then(|e| {
            let now = *e.reading.value()?.shown();
            Some((now, e.offer.words(now)))
        });
        let is = |name| mode.as_ref().is_some_and(|m| m.1 == name);
        match what {
            Extra::AmbientLevel | Extra::VoiceFocus => !is(AMBIENT_SOUND),
            Extra::CancellingLevel => !is(NOISE_CANCELLING),
            Extra::NoiseLevel => mode.is_none_or(|m| m.0 == 0),
            // Where there are presets, the own bands belong to one of them.
            Extra::Band(_) => {
                let preset = self.s.extras.iter().find(|e| e.offer.what == Extra::Preset);
                preset.is_some_and(|e| {
                    let now = e.reading.value().map(|v| e.offer.words(*v.shown()));
                    now.as_deref() != Some(CUSTOM)
                })
            }
            Extra::NoiseFilter
            | Extra::NoiseControl
            | Extra::Balance
            | Extra::StartNoise
            | Extra::StartBluetooth
            | Extra::VoicePrompts
            | Extra::VoiceLanguage
            | Extra::Preset
            | Extra::BlockCalls
            | Extra::DongleLight
            | Extra::CallSound
            | Extra::FunctionKey
            | Extra::PowerSaving
            | Extra::MicrophoneLevel
            | Extra::NoiseGate
            | Extra::StreamMicrophone
            | Extra::StreamChat
            | Extra::StreamGame
            | Extra::StreamAux
            | Extra::StreamMain
            | Extra::WearSensor
            | Extra::LineOut
            | Extra::MuteLight
            | Extra::ScreenBrightness
            | Extra::ScreenOff
            | Extra::HomeScreen
            | Extra::Surround
            | Extra::LogoLight
            | Extra::SideLight
            | Extra::EarSidetone
            | Extra::LightLevel
            | Extra::Tap(_)
            | Extra::BluetoothBand(_)
            | Extra::MicrophoneBand(_) => false,
        }
    }

    /// Noise control as the strip of the earbud pages.
    fn noise_control(
        &self,
        names: &'static [(u8, &'static str)],
        reading: &Reading<WriteState<u8>>,
    ) -> Row<HeadsetSetting> {
        let what = Extra::NoiseControl;
        let words = |v: u8| {
            names
                .iter()
                .find(|(value, _)| *value == v)
                .map_or_else(|| format!("Value {v}"), |(_, name)| (*name).to_owned())
        };
        let to = |v| HeadsetSetting::Extra(what, v);
        let stand = self.stand(reading, &words, &to, true);
        let buttons = names
            .iter()
            .map(|&(value, label)| {
                let on = stand.shown == Some(value);
                let (mode, face) = match value {
                    0 => Face::Off,
                    _ if label == AMBIENT_SOUND => Face::Transparency,
                    _ => Face::NoiseCancelling,
                }
                .drawn();
                ModeButton {
                    mode,
                    label,
                    short: None,
                    face,
                    on,
                    pending: stand.waits == Some(value) && !on,
                    enabled: self.enabled,
                }
            })
            .collect();
        let line = |text, failed| ModeStatus::Line { text, failed };
        let status = match stand.line {
            WriteLine::Waiting(text) => line(text, false),
            WriteLine::NotConfirmed { text } => line(text, true),
            WriteLine::Refused(text) => ModeStatus::Refused(text),
            WriteLine::NotOffered(text) => ModeStatus::Note(text),
            WriteLine::None => {
                let mode = stand.shown.map_or_else(String::new, words);
                line(
                    if self.s.state == HeadsetState::On {
                        format!("{mode} \u{b7} confirmed by the device")
                    } else {
                        format!("{mode} \u{b7} controls are off")
                    },
                    false,
                )
            }
        };
        Row::ModeStrip(ModeStrip {
            block: ModeBlock {
                buttons,
                status,
                retry_enabled: self.enabled,
                ambient: None,
            },
            notes: Vec::new(),
            targets: names.iter().map(|&(v, _)| to(v)).collect(),
            retry: stand.retry,
        })
    }

    /// Only read: switching it off would raise how loud the headset can get.
    fn limiter(&self) -> Row<HeadsetSetting> {
        match self.s.volume_limiter.value() {
            Some(on) => Row::Value(Value {
                title: LIMITER.to_owned(),
                sub: Some(LIMITER_SUB.to_owned()),
                value: Some(if *on { "On" } else { "Off" }.to_owned()),
            }),
            None => self.dash(LIMITER, &self.s.volume_limiter),
        }
    }

    fn choice(
        &self,
        (title, sub): (&str, &str),
        reading: &Reading<WriteState<u8>>,
        options: &[(u8, String)],
        words: &dyn Fn(u8) -> String,
        to: &dyn Fn(u8) -> HeadsetSetting,
    ) -> Row<HeadsetSetting> {
        let stand = self.stand(reading, words, to, false);
        let known = options.iter().any(|(value, _)| Some(*value) == stand.shown);
        let notes = if known {
            Vec::new()
        } else {
            let now = stand.shown.map_or_else(|| SAID_ON_CHANGE.to_owned(), words);
            vec![format!("{title}: {now}. No option is selected.")]
        };
        Row::Choice(Choice {
            title: title.to_owned(),
            sub: Some(sub.to_owned()).filter(|s| !s.is_empty()),
            options: options
                .iter()
                .map(|(value, label)| Opt {
                    label: label.clone(),
                    on: stand.shown == Some(*value),
                    pending: stand.waits == Some(*value) && stand.shown != Some(*value),
                    target: to(*value),
                })
                .collect(),
            enabled: self.enabled,
            notes,
            line: stand.line,
            retry: stand.retry,
        })
    }

    fn sidetone_slider(&self, max: u8) -> Row<HeadsetSetting> {
        let words = move |v: u8| sidetone_words(max, v);
        let stand = self.stand(&self.s.sidetone, &words, &HeadsetSetting::Sidetone, true);
        let value = stand.shown.unwrap_or(0);
        Row::Slider(Slider {
            title: SIDETONE.to_owned(),
            sub: Some(SIDETONE_SUB.to_owned()),
            value: i32::from(self.chosen(&HeadsetSetting::Sidetone).unwrap_or(value)),
            words: words(self.chosen(&HeadsetSetting::Sidetone).unwrap_or(value)),
            range: Range::new(0, i32::from(max)),
            enabled: self.enabled,
            notes: Vec::new(),
            targets: (0..=max).map(HeadsetSetting::Sidetone).collect(),
            line: stand.line,
            retry: stand.retry,
        })
    }

    /// Where the slider of this setting stands while it may still move, as when it is dragged.
    fn chosen(&self, to: &dyn Fn(u8) -> HeadsetSetting) -> Option<u8> {
        match self.ask {
            Ask::Choosing(setting) => same(setting, to),
            Ask::Nothing | Ask::Waiting(_) | Ask::Ended(..) => None,
        }
    }

    /// `text` about a change that failed, and that an earlier one may be lost with it, where that is so.
    fn and_an_earlier_one(&self, text: String) -> String {
        match self.s.about_an_earlier_change() {
            Some(more) => format!("{text} {more}"),
            None => text,
        }
    }

    /// How a setting stands. What was asked for here fills in what the reading cannot say yet: a
    /// request on its way, and the end of one on a headset that does not say what it is set to.
    fn stand(
        &self,
        reading: &Reading<WriteState<u8>>,
        words: &dyn Fn(u8) -> String,
        to: &dyn Fn(u8) -> HeadsetSetting,
        named: bool,
    ) -> Stand {
        let name = &self.name;
        let state = reading.value();
        let shown = state.map(|v| *v.shown());
        let asked = match self.ask {
            Ask::Waiting(setting) => same(setting, to),
            Ask::Nothing | Ask::Choosing(_) | Ask::Ended(..) => None,
        };
        let waits = match state {
            Some(WriteState::Pending { requested, .. }) => Some(*requested),
            Some(WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) | None => asked,
        };
        let stand = |line, retry: Option<u8>| Stand {
            shown,
            waits,
            line,
            retry: retry.filter(|_| self.enabled).map(to),
        };
        if let Some(value) = waits {
            let what = if named {
                format!(" {}", words(value))
            } else {
                String::new()
            };
            let text = if self.s.special == SpecialMode::Never {
                format!("Waiting for {name} to confirm{what}\u{2026}")
            } else {
                let value = words(value);
                format!(
                    "Waiting for {name} to confirm {value}, and to be back in its own mode\u{2026}"
                )
            };
            return stand(WriteLine::Waiting(text), None);
        }
        let ended = match self.ask {
            Ask::Ended(setting, answer) => same(setting, to).map(|value| (value, answer)),
            Ask::Nothing | Ask::Choosing(_) | Ask::Waiting(_) => None,
        };
        if let Some((_, Err(error))) = ended {
            return stand(
                WriteLine::Refused(self.and_an_earlier_one(sentence(&error.to_string()))),
                None,
            );
        }
        let failed = match (state, ended) {
            (Some(WriteState::NotConfirmed { requested, .. }), _) => Some(*requested),
            (None, Some((value, Ok(WriteOutcome::NotConfirmed)))) => Some(value),
            (Some(WriteState::Confirmed(_) | WriteState::Pending { .. }) | None, _) => None,
        };
        match failed {
            Some(value) => {
                let still = shown.map_or_else(String::new, |now| format!(" Still {}.", words(now)));
                let text = match self.s.special {
                    SpecialMode::Never => format!("{name} did not confirm the change.{still}"),
                    SpecialMode::Before | SpecialMode::Back => format!(
                        "{name} did not confirm {}.{still} It is back in its own mode.",
                        words(value)
                    ),
                    SpecialMode::Owed
                    | SpecialMode::StillOwed
                    | SpecialMode::AnotherProgram
                    | SpecialMode::JustWoke
                    | SpecialMode::NoNote => {
                        format!("{name} did not confirm {}.{still}", words(value))
                    }
                };
                let text = self.and_an_earlier_one(text);
                stand(WriteLine::NotConfirmed { text }, Some(value))
            }
            None => stand(WriteLine::None, None),
        }
    }
}

/// The names of the sidetone levels, on a headset with few of them.
fn sidetone_names(max: u8) -> Option<&'static [&'static str]> {
    match max {
        1 => Some(&["Off", "On"]),
        3 => Some(&["Off", "Low", "Medium", "High"]),
        _ => None,
    }
}

/// A sidetone level in words.
fn sidetone_words(max: u8, value: u8) -> String {
    match sidetone_names(max).and_then(|names| names.get(usize::from(value))) {
        Some(name) => (*name).to_owned(),
        None if value == 0 => "Off".to_owned(),
        // Another program can set more than is offered.
        None if value > max => value.to_string(),
        None => format!("{value} of {max}"),
    }
}

/// An equalizer preset in words.
fn preset_words(names: &[&str], value: u8) -> String {
    names
        .get(usize::from(value).wrapping_sub(1))
        .map_or_else(|| format!("Preset {value}"), |&n| n.to_owned())
}

/// Why this row can't be used now.
fn why_locked(what: Extra) -> &'static str {
    if what == Extra::NoiseLevel {
        ONLY_WITH_NOISE
    } else if what == Extra::CancellingLevel {
        ONLY_CANCELLING
    } else if what.band().is_some() {
        ONLY_CUSTOM
    } else {
        ONLY_AMBIENT
    }
}

/// The title of a further setting in its group.
fn extra_title(what: Extra) -> &'static str {
    match what {
        Extra::StartNoise => "Noise control",
        Extra::StartBluetooth => "Bluetooth",
        Extra::VoiceLanguage => "Language",
        Extra::DongleLight | Extra::HomeScreen => "Shows",
        Extra::NoiseFilter
        | Extra::NoiseControl
        | Extra::CancellingLevel
        | Extra::WearSensor
        | Extra::AmbientLevel
        | Extra::VoiceFocus
        | Extra::Balance
        | Extra::VoicePrompts
        | Extra::Preset
        | Extra::BlockCalls
        | Extra::NoiseLevel
        | Extra::CallSound
        | Extra::FunctionKey
        | Extra::PowerSaving
        | Extra::MicrophoneLevel
        | Extra::MuteLight
        | Extra::Surround
        | Extra::LogoLight
        | Extra::SideLight
        | Extra::EarSidetone
        | Extra::Tap(_)
        | Extra::Band(_)
        | Extra::BluetoothBand(_)
        | Extra::MicrophoneBand(_)
        | Extra::NoiseGate => what.title(),
        Extra::StreamMain => "Computer",
        Extra::LineOut => "Used for",
        Extra::ScreenBrightness | Extra::LightLevel => "Brightness",
        Extra::ScreenOff => "Goes dark after",
        Extra::StreamMicrophone => "Microphone",
        Extra::StreamChat => "Chat",
        Extra::StreamGame => "Game",
        Extra::StreamAux => "Aux",
    }
}

/// The title of band `n`: its frequency, once it is known.
fn band_title(n: u8, hertz: Option<u16>) -> String {
    let Some(hertz) = hertz else {
        return format!("Band {}", n.saturating_add(1));
    };
    match (hertz / 1000, hertz % 1000 / 100) {
        (0, _) => format!("{hertz} Hz"),
        (whole, 0) => format!("{whole} kHz"),
        (whole, tenth) => format!("{whole}.{tenth} kHz"),
    }
}

/// The line under the title of a further setting.
const fn extra_sub(what: Extra) -> Option<&'static str> {
    match what {
        Extra::NoiseFilter => Some("Keeps sounds around you out of your microphone"),
        Extra::VoiceFocus => Some("Lets voices through more than other sounds"),
        Extra::Preset => Some(EQUALIZER_SUB),
        Extra::BlockCalls => Some("Calls on your phone do not interrupt the game"),
        Extra::Balance => Some("Left is more game, right is more chat"),
        Extra::WearSensor => {
            Some("Over Bluetooth, what plays is paused when you take an earbud out")
        }
        Extra::NoiseControl
        | Extra::AmbientLevel
        | Extra::StartNoise
        | Extra::StartBluetooth
        | Extra::VoicePrompts
        | Extra::VoiceLanguage
        | Extra::DongleLight
        | Extra::NoiseLevel
        | Extra::FunctionKey
        | Extra::PowerSaving
        | Extra::MicrophoneLevel
        | Extra::StreamMicrophone
        | Extra::StreamChat
        | Extra::StreamGame
        | Extra::StreamAux
        | Extra::StreamMain
        | Extra::CancellingLevel
        | Extra::MuteLight
        | Extra::ScreenBrightness
        | Extra::ScreenOff
        | Extra::HomeScreen
        | Extra::Surround
        | Extra::LogoLight
        | Extra::SideLight
        | Extra::Tap(_)
        | Extra::Band(_)
        | Extra::BluetoothBand(_)
        | Extra::MicrophoneBand(_) => None,
        Extra::LightLevel => Some("Of the light on the headset"),
        Extra::EarSidetone => Some("This headset has one at the arm and one in the ear cup"),
        Extra::LineOut => Some("Speakers, or a mix for a stream"),
        Extra::NoiseGate => Some("How loud you must be before the microphone sends"),
        Extra::CallSound => Some("What the game does while a call over Bluetooth is on"),
    }
}

/// A power-off time in words.
fn minutes(value: u8) -> String {
    match value {
        0 => "Never".to_owned(),
        1 => "1 minute".to_owned(),
        _ => format!("{value} minutes"),
    }
}

// ---- The sidebar and Home

/// Its row in the sidebar: the charge while it is there, else what the freshness line says.
pub(super) fn nav_item(s: &HeadsetSnapshot, position: usize, now: &Now) -> NavItem {
    let (live, battery) = (is_live(s), battery(s));
    let sub = if live {
        NavSub::Battery(match (battery.percent, battery.word) {
            (Some(percent), _) if s.may_be_off() => format!("{percent}% \u{b7} {MAY_BE_OFF}"),
            (Some(percent), _) => format!("{percent}%"),
            (None, Some(word)) => word.to_owned(),
            (None, None) => "\u{2014}".to_owned(),
        })
    } else {
        NavSub::Seen(fresh(s, now, true).text)
    };
    NavItem {
        id: s.peripheral.id,
        name: name(s),
        sub,
        art: art(s),
        ring: ring(std::slice::from_ref(&battery), live),
        charging: battery.charging,
        dim: !live,
        tone: tone_at(s, position),
    }
}

/// What needs attention on it (`dongleAlerts` in design/mock/index.html): a low battery that is
/// current, and each change it did not confirm while it is on. One that is off or unplugged has
/// none: it was switched off.
pub(super) fn attention(s: &HeadsetSnapshot, ask: Ask<'_>, now: &Now) -> Attention {
    let (name, view, device) = (name(s), battery(s), s.peripheral.id);
    let row = |kind, title: String, sub: String, about, event| Alert {
        kind,
        title,
        sub: AlertSub::Text(sub),
        target: Some(Route::Device(device)),
        notice: Notice::new(device, about, event),
    };
    let mut out = Attention::default();
    let about = About::Battery(Part::Single);
    // The level of one that may be off can be old, until it goes down.
    if view.level == Level::Low
        && s.peripheral.presence != Presence::MayBeOff
        && let Some(reading @ Reading::Value { value, .. }) = s.battery()
        && let Some(at) = time_of(reading)
    {
        let low = match (view.percent, view.word) {
            (Some(percent), _) => format!("low ({percent}%)"),
            (None, word) => word.unwrap_or("low").to_lowercase(),
        };
        out.alerts.push(row(
            AlertKind::BatteryLow,
            format!("{name} battery is {low}"),
            format!("Read {}", at_phrase(at, now)),
            about,
            Event::Low(severity(value.charge)),
        ));
    } else if is_well(&view) {
        out.over.push(Key { device, about });
    }
    if s.state != HeadsetState::On {
        return out;
    }
    for (title, reading, words, to) in changeable(s) {
        let to = &*to;
        let about = About::Change(title.to_owned());
        let sub = match (reading.value(), ask) {
            (Some(WriteState::NotConfirmed { last_confirmed, .. }), _) => {
                format!("{title}: still {}", words(*last_confirmed))
            }
            // It does not say what it is set to, so there is no "still".
            (None, Ask::Ended(asked, Ok(WriteOutcome::NotConfirmed)))
                if same(asked, to).is_some() =>
            {
                title.to_owned()
            }
            (value, ask) => {
                let asked_again =
                    value.is_none() && matches!(ask, Ask::Waiting(a) if same(a, to).is_some());
                if asked_again || matches!(stand(reading), notices::Stand::Settled) {
                    out.over.push(Key { device, about });
                }
                continue;
            }
        };
        let asked = match (reading.value(), ask) {
            (Some(WriteState::NotConfirmed { requested, .. }), _) => Some(*requested),
            (_, Ask::Ended(asked, _)) => same(asked, to),
            (_, Ask::Nothing | Ask::Choosing(_) | Ask::Waiting(_)) => None,
        };
        out.alerts.push(row(
            AlertKind::NotConfirmed,
            format!("{name} did not confirm a change"),
            sub,
            about,
            Event::Asked(format!("{asked:?}")),
        ));
    }
    out
}

/// Every setting that can be changed, for [`attention`].
fn changeable(s: &HeadsetSnapshot) -> Vec<Setting<'_>> {
    let side = |v| sidetone_words(s.sidetone_max, v);
    let mut settings: Vec<Setting<'_>> = vec![
        (
            SIDETONE,
            &s.sidetone,
            Box::new(side),
            Box::new(HeadsetSetting::Sidetone),
        ),
        (
            POWER_OFF,
            &s.power_off,
            Box::new(minutes),
            Box::new(HeadsetSetting::PowerOff),
        ),
    ];
    if !s.equalizer_presets.is_empty() {
        let words = |v| preset_words(s.equalizer_presets, v);
        settings.push((
            EQUALIZER,
            &s.equalizer,
            Box::new(words),
            Box::new(HeadsetSetting::Equalizer),
        ));
    }
    settings.extend(s.extras.iter().map(|e| -> Setting<'_> {
        let what = e.offer.what;
        let words = |v| e.offer.words(v);
        (
            what.title(),
            &e.reading,
            Box::new(words),
            Box::new(move |v| HeadsetSetting::Extra(what, v)),
        )
    }));
    settings
}

/// A setting for [`attention`]: its title, its reading, its words and what sets it.
type Setting<'a> = (
    &'a str,
    &'a Reading<WriteState<u8>>,
    Box<dyn Fn(u8) -> String + 'a>,
    Box<dyn Fn(u8) -> HeadsetSetting + 'a>,
);

/// Its card on Home. There is nothing to connect, so it has no button.
pub(super) fn card(s: &HeadsetSnapshot, position: usize, now: &Now) -> Card {
    let live = is_live(s);
    Card {
        id: s.peripheral.id,
        name: name(s),
        mode_line: String::new(),
        batteries: if live { vec![battery(s)] } else { Vec::new() },
        several_parts: false,
        fresh: fresh(s, now, true),
        off: !live,
        tone: tone_at(s, position),
        loading: false,
        standing: if live {
            Standing::Up
        } else {
            Standing::NotConnected
        },
        request: None,
        via: Via::Usb(art(s)),
    }
}
