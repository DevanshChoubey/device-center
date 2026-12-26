//! A gaming headset with a USB dongle: its hero, banner, settings page, sidebar row and Home card
//! (design/mock/brands/headsets.js and `dongle` in design/mock/index.html, gap G152). No egui.
//!
//! It is no Bluetooth device, so nothing here connects, disconnects or forgets it. What each model has
//! comes from the snapshot: `Unsupported` with dc-api's reason where a setting is not offered.

use dc_api::headsets::{
    Balance, HeadsetOffers, HeadsetSent, HeadsetSetting, HeadsetSnapshot, HeadsetState,
    HeadsetUnread, LEVEL_WHILE_CHARGING, NO_ACCESS, headset_levels, headset_unread_line,
};
use dc_api::peripherals::{Charge, Level as Word, PeripheralBattery};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{Freshness, LinkState, Part, ReadError, Reading, Timestamp, WriteState};
use egui::Color32;

use super::device::{BatteryView, FreshKind, FreshLine, Level, level, read_error_note};
use super::galaxy::WriteLine;
use super::home::{Card, Standing, Via, tone};
use super::input::unread::{UnreadLine, UnreadPage, UnreadRow};
use super::kit::{
    Choice, Group, Opt, Page, Range, Row, SETTINGS_GROUP, Skeleton, Slider, VALUE_SKELETON, Value,
    read_error_words, sentence,
};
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
pub const MODEL_LINE: &str = "Headset with a USB dongle";
const SIDETONE: &str = "Hear your own voice";
const SIDETONE_SUB: &str = "Also called sidetone or microphone monitoring";
const BALANCE: &str = "Balance";
const BALANCE_SUB: &str = "Turn the dial on the headset to change it";
const POWER_OFF: &str = "Turn off when not used";
const POWER_OFF_SUB: &str = "Minutes until an unused headset switches itself off";
const SAID_ON_CHANGE: &str = "the headset says it only after a change";
const CONFIRMED: &str =
    "Every setting shows what the headset last confirmed. It is read once a minute.";
const BATTERY_ONLY: &str = "Device Center only reads the battery of this model.";
const UNTIL_IT_ANSWERS: &str = "Changes are off until the headset answers.";
/// A setting that was never read.
const NOT_READ: &str = "Not read";

/// What was last asked of a headset here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask<'a> {
    /// Nothing, or its end no longer matters.
    Nothing,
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
    [
        time_of(&s.sidetone),
        time_of(&s.power_off),
        time_of(&s.balance),
    ]
    .into_iter()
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
        HeadsetState::On => "On",
        HeadsetState::Off => "Off",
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
    let live = is_live(s);
    let view = |level: Level, note: Option<String>| BatteryView {
        label: "Headset".to_owned(),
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
    match s.battery() {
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
        HeadsetState::NotReadYet | HeadsetState::On => None,
        HeadsetState::Off => banner(
            false,
            "The headset is off or out of reach.",
            format!("{from}Switch it on; this page fills in when it answers."),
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
            let (title, todo) = NO_ACCESS.split_once(". ").unwrap_or((NO_ACCESS, ""));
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
fn same(asked: HeadsetSetting, to: fn(u8) -> HeadsetSetting) -> Option<u8> {
    let (HeadsetSetting::Sidetone(value) | HeadsetSetting::PowerOff(value)) = asked;
    (to(value) == asked).then_some(value)
}

/// The settings part of the page.
#[must_use]
pub fn page(s: &HeadsetSnapshot, ask: Ask<'_>, now: &Now) -> Page<HeadsetSetting> {
    let pending = |r: &Reading<WriteState<u8>>| {
        matches!(
            r,
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        )
    };
    let waits = matches!(ask, Ask::Waiting(_)) || pending(&s.sidetone) || pending(&s.power_off);
    let rows = Rows {
        s,
        ask,
        name: name(s),
        enabled: s.state == HeadsetState::On && !waits,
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
        Some(_) | None => state_note(&s.state).to_owned(),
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
    let row = |group, title, sub, values: Vec<(String, HeadsetUnread)>, ours| UnreadRow {
        group,
        title,
        sub,
        waits: values.iter().position(|v| Some(v.1) == state.waits),
        values,
        enabled,
        line: send_line(offers, state, ours, now),
    };
    let levels = headset_levels(offers).into_iter();
    let levels: Vec<_> = levels.map(|(name, what)| (name.to_owned(), what)).collect();
    let times = offers.power_off.iter().map(|m| {
        let name = if *m == 0 { minutes(0) } else { m.to_string() };
        (name, HeadsetUnread::PowerOff(*m))
    });
    let sidetone: fn(HeadsetUnread) -> bool = |w| matches!(w, HeadsetUnread::Sidetone(_));
    let power: fn(HeadsetUnread) -> bool = |w| matches!(w, HeadsetUnread::PowerOff(_));
    let mut rows = Vec::new();
    if !levels.is_empty() {
        rows.push(row("Microphone", SIDETONE, SIDETONE_SUB, levels, sidetone));
    }
    rows.push(row(
        "Power",
        POWER_OFF,
        POWER_OFF_SUB,
        times.collect(),
        power,
    ));
    Some(UnreadPage {
        banner: Banner {
            warn: false,
            title: "This headset never says what it is set to.".to_owned(),
            text: "Choose a value and send it. Device Center can't check whether the headset took it, and shows no value as the one it has."
                .to_owned(),
        },
        rows,
        footnote: "There is no old value to put back, because the headset does not tell it. Changes are sent only while the headset is on."
            .to_owned(),
    })
}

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
    ours: fn(HeadsetUnread) -> bool,
    now: &Now,
) -> UnreadLine {
    let words = |what| headset_unread_line(offers, what);
    if let Some(what) = state.waits.filter(|w| ours(*w)) {
        return UnreadLine::Waits(format!("Sending {}\u{2026}", words(what)));
    }
    if let Some((_, why)) = state.failed.filter(|(what, _)| ours(*what)) {
        return UnreadLine::Failed(sentence(&why.to_string()), true);
    }
    let Some(sent) = state.last.filter(|sent| ours(sent.what)) else {
        return UnreadLine::None;
    };
    let time = clock_time(sent.at, &now.tz);
    UnreadLine::Sent(if sent.what == HeadsetUnread::Keep {
        format!("Sent at {time}. The headset does not say whether it kept them.")
    } else {
        let what = words(sent.what);
        format!("Sent at {time}: {what}. The headset does not say whether it took it.")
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
        HeadsetState::Off => "Changes are off while the headset is off.",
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
        Row::ModeStrip(_) | Row::Reason(_) => return None,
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

impl Rows<'_> {
    /// The page's groups, and the footnote of a model with nothing to change.
    fn groups(&self) -> (Vec<Group<HeadsetSetting>>, Option<String>) {
        let group = |title: &str, rows| Group {
            title: title.to_owned(),
            rows,
            note: None,
        };
        let has_balance = refusal(&self.s.balance).is_none();
        let (side, timer) = (refusal(&self.s.sidetone), refusal(&self.s.power_off));
        let mut groups = Vec::new();
        // One reason for both is the footnote; the page then has only what is read.
        if let (Some(why), true, true) = (side, side == timer, has_balance) {
            groups.push(group("Game and chat", vec![self.balance(false)]));
            let note = format!("{} Change it in the maker's app.", sentence(why));
            return (groups, Some(note));
        }
        if side.is_some() && timer.is_some() && !has_balance {
            let rows = vec![self.sidetone(), self.power_off()];
            return (
                vec![group(SETTINGS_GROUP, rows)],
                Some(BATTERY_ONLY.to_owned()),
            );
        }
        groups.push(group("Microphone", vec![self.sidetone()]));
        if has_balance {
            groups.push(group("Game and chat", vec![self.balance(true)]));
        }
        groups.push(group("Power", vec![self.power_off()]));
        (groups, None)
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
            HeadsetSetting::Sidetone,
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
            HeadsetSetting::PowerOff,
        )
    }

    fn choice(
        &self,
        (title, sub): (&str, &str),
        reading: &Reading<WriteState<u8>>,
        options: &[(u8, String)],
        words: &dyn Fn(u8) -> String,
        to: fn(u8) -> HeadsetSetting,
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
            sub: Some(sub.to_owned()),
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
        let stand = self.stand(&self.s.sidetone, &words, HeadsetSetting::Sidetone, true);
        let value = stand.shown.unwrap_or(0);
        Row::Slider(Slider {
            title: SIDETONE.to_owned(),
            sub: Some(SIDETONE_SUB.to_owned()),
            value: i32::from(value),
            words: words(value),
            range: Range::new(0, i32::from(max)),
            enabled: self.enabled,
            notes: Vec::new(),
            targets: (0..=max).map(HeadsetSetting::Sidetone).collect(),
            line: stand.line,
            retry: stand.retry,
        })
    }

    /// How a setting stands. What was asked for here fills in what the reading cannot say yet: a
    /// request on its way, and the end of one on a headset that does not say what it is set to.
    fn stand(
        &self,
        reading: &Reading<WriteState<u8>>,
        words: &dyn Fn(u8) -> String,
        to: fn(u8) -> HeadsetSetting,
        named: bool,
    ) -> Stand {
        let name = &self.name;
        let state = reading.value();
        let shown = state.map(|v| *v.shown());
        let asked = match self.ask {
            Ask::Waiting(setting) => same(setting, to),
            Ask::Nothing | Ask::Ended(..) => None,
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
            let text = format!("Waiting for {name} to confirm{what}\u{2026}");
            return stand(WriteLine::Waiting(text), None);
        }
        let ended = match self.ask {
            Ask::Ended(setting, answer) => same(setting, to).map(|value| (value, answer)),
            Ask::Nothing | Ask::Waiting(_) => None,
        };
        if let Some((_, Err(error))) = ended {
            return stand(WriteLine::Refused(sentence(&error.to_string())), None);
        }
        let failed = match (state, ended) {
            (Some(WriteState::NotConfirmed { requested, .. }), _) => Some(*requested),
            (None, Some((value, Ok(WriteOutcome::NotConfirmed)))) => Some(value),
            (Some(WriteState::Confirmed(_) | WriteState::Pending { .. }) | None, _) => None,
        };
        match failed {
            Some(value) => {
                let still = shown.map_or_else(String::new, |now| format!(" Still {}.", words(now)));
                let text = format!("{name} did not confirm the change.{still}");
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
        None => format!("{value} of {max}"),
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
        art: Art::Headphones,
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
    if view.level == Level::Low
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
    let side = |v| sidetone_words(s.sidetone_max, v);
    let settings: [Setting<'_>; 2] = [
        (SIDETONE, &s.sidetone, &side, HeadsetSetting::Sidetone),
        (POWER_OFF, &s.power_off, &minutes, HeadsetSetting::PowerOff),
    ];
    for (title, reading, words, to) in settings {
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
            (_, Ask::Nothing | Ask::Waiting(_)) => None,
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

/// A setting for [`attention`]: its title, its reading, its words and what sets it.
type Setting<'a> = (
    &'a str,
    &'a Reading<WriteState<u8>>,
    &'a dyn Fn(u8) -> String,
    fn(u8) -> HeadsetSetting,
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
        via: Via::Usb(Art::Headphones),
    }
}
