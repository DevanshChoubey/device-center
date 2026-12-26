//! What needs attention: the notices behind the bell button (design/mock/index.html `noticesHtml`,
//! NOTES.md "Notifications button"), worked out from the devices as every other view model is.
//!
//! [`Attention`] holds every condition that lasts now, and those that a current reading says are over.
//! What the person cleared is kept apart, in [`Cleared`]: it hides rows of this list and nothing
//! else. The device pages, the battery colours and the count on Batteries never ask it.

use dc_api::alerts::THRESHOLDS;
use dc_api::headsets::HeadsetSnapshot;
use dc_api::peripherals::{Charge, Level as Word};
use dc_api::{DeviceSnapshot, Silence};
use dc_core::{DeviceId, LinkState, Part, ReadError, Reading, Timestamp, WriteState};

use super::device::{BatteryView, Level, display_name, link_is_connected};
use super::galaxy::{home as galaxy_home, is_galaxy};
use super::headset::{self, Ask};
use super::home::recognised;
use super::input::{self, Shown};
use super::labels::mode_label;
use super::time::{Now, at_phrase};
use crate::input_macros::Missed;
use crate::route::Route;

mod cleared;

pub use cleared::Cleared;

/// A battery at or below this percentage is low (design/mock/index.html:593, `<= 15`).
pub(super) const LOW_AT: u8 = 15;

/// The line under a link-lost alert while a reconnect runs: the mock's full sub line
/// (design/mock/index.html:594).
pub(super) const RECONNECTING_SUB: &str =
    "Values are from before then. Reconnecting automatically.";

/// The line under the alert of a connected device that stopped answering (design/mock/index.html,
/// Link control "Not responding"): the link is not lost and nothing reconnects, so neither claim
/// is made.
pub(super) const NOT_RESPONDING_SUB: &str = "Not responding. Waiting for the device.";

/// The line under a link-lost alert when no reconnect is running (design/mock/index.html:881,
/// `FX()`: with Connect on the card and the page, the row no longer points to the Bluetooth
/// settings; New features, approved 2026-12-05). `LinkState::Lost` is "no reconnect is running"
/// (dc-core link.rs:20), so "Reconnecting automatically." would be false (gap G16).
pub(super) const LOST_SUB: &str = "Values are from before then.";

/// The line under a case that does not report its battery (design/mock/index.html:596).
const CASE_NOT_REPORTED_SUB: &str = "Open the case near the buds to read it";

/// A setting other than the listening mode that can fail to confirm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// The equalizer.
    Equalizer,
    /// Speak-to-chat on or off.
    SpeakToChat,
    /// Speak-to-chat sensitivity and timeout.
    SpeakToChatConfig,
    /// DSEE.
    Dsee,
    /// Pause when taken off.
    PauseWhenTakenOff,
    /// Automatic power off.
    AutoPowerOff,
    /// Voice notifications.
    VoiceNotifications,
}

/// The second line of a notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertSub {
    /// Text the mock, NOTES or a gap row fixes.
    Text(String),
    /// A "did not confirm a change" row for a setting that no source gives a label for (the mock
    /// has "Still on" only for the listening mode, :595). The text is the owner's to give (gap
    /// G18); the row says which setting it is, so two such rows are not identical.
    Unworded(Setting),
}

impl AlertSub {
    /// The line to draw, or `None` while its wording is open.
    pub fn text(&self) -> Option<&str> {
        match self {
            AlertSub::Text(text) => Some(text),
            AlertSub::Unworded(_) => None,
        }
    }
}

/// What a notice is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    /// A battery at 15% or less, read live or by polling.
    BatteryLow,
    /// The link dropped (and may be reconnecting).
    LinkLost,
    /// Another app holds the device's control channel: it is connected for audio, but nothing
    /// can be read or changed (design/mock/index.html:990, the red warning triangle).
    ChannelBusy,
    /// A change was sent and the device did not confirm it.
    NotConfirmed,
    /// The charging case does not report its battery.
    PartNotReported,
}

/// One notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    /// What it is about.
    pub kind: AlertKind,
    /// The row title.
    pub title: String,
    /// The row's second line.
    pub sub: AlertSub,
    /// Where a click goes; `None` for a row that is not a link (design/mock/index.html:596).
    pub target: Option<Route>,
    /// Which condition it tells of, so that it can be cleared.
    pub notice: Notice,
}

/// What a notice is about, on one device. Two notices with the same key are the same condition.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum About {
    /// The battery of a part.
    Battery(Part),
    /// The link.
    Link,
    /// The control channel that another app holds.
    Channel,
    /// A change of this setting, by its name in the code.
    Change(String),
    /// The case that does not report its battery.
    Case,
}

/// The condition a notice tells of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    /// The device.
    pub device: DeviceId,
    /// What of it.
    pub about: About,
}

/// What tells one event from the next while the condition is the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// How low the battery is, as the steps the low-battery alerts know: 1 is low, more is worse.
    Low(u8),
    /// When the link was lost, or the device last answered.
    At(Timestamp),
    /// What was asked for and not confirmed.
    Asked(String),
    /// Nothing: it lasts until it is over.
    Lasting,
}

impl Event {
    /// Whether this is another event than `cleared`, one the person has not seen. A battery that is less
    /// low than when its notice was cleared is not.
    fn is_new_since(&self, cleared: &Event) -> bool {
        match (self, cleared) {
            (Event::Low(now), Event::Low(then)) => now > then,
            (Event::Low(_) | Event::At(_) | Event::Asked(_) | Event::Lasting, _) => self != cleared,
        }
    }
}

/// The condition and the event of an [`Alert`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The condition.
    pub key: Key,
    /// The event.
    pub event: Event,
}

impl Notice {
    /// The notice of `about` on `device`.
    pub(super) fn new(device: DeviceId, about: About, event: Event) -> Self {
        Self {
            key: Key { device, about },
            event,
        }
    }
}

/// Where a change of a setting stands, for its notice.
pub(super) enum Stand {
    /// The device did not confirm it on this link; what was asked for.
    Failed(String),
    /// The device confirmed it, or another change was sent.
    Settled,
    /// Nothing current says.
    Unknown,
}

/// Where the write of `reading` stands. A `NotConfirmed` held over from before the link dropped is old
/// (G8), not a failure now, and an old value settles nothing.
pub(super) fn stand<T: std::fmt::Debug>(reading: &Reading<WriteState<T>>) -> Stand {
    match reading {
        Reading::Value { value, freshness } => match value {
            WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } if is_old(*freshness) => {
                Stand::Unknown
            }
            WriteState::Pending { .. } | WriteState::Confirmed(_) => Stand::Settled,
            WriteState::NotConfirmed { requested, .. } => Stand::Failed(format!("{requested:?}")),
        },
        Reading::Unsupported { .. } | Reading::Error(_) => Stand::Unknown,
    }
}

/// How low a charge is: how many of the steps of the low-battery alerts it has reached. A device that
/// says only a word knows two.
pub(super) fn severity(charge: Charge) -> u8 {
    match charge {
        Charge::Percent(p) => severity_of(p.get()),
        Charge::Level(Word::Critical) => 2,
        Charge::Level(Word::Low) => 1,
        Charge::Level(Word::Normal | Word::High | Word::Full) => 0,
    }
}

/// [`severity`] of a percentage.
pub(super) fn severity_of(percent: u8) -> u8 {
    THRESHOLDS
        .iter()
        .fold(0, |n, step| n.saturating_add(u8::from(percent <= *step)))
}

/// Whether a percentage is above every step of the low-battery alerts. Just above [`LOW_AT`] is not enough:
/// a battery between two values would bring back a cleared notice again and again.
pub(super) fn recovered(percent: u8) -> bool {
    percent > LOW_AT && severity_of(percent) == 0
}

/// Whether a battery is known now and has recovered, or never was low.
pub(super) fn is_well(view: &BatteryView) -> bool {
    let known = view.percent.map_or(view.word.is_some(), recovered);
    match view.level {
        Level::Ok | Level::Mid => known,
        Level::Low | Level::Old => false,
    }
}

/// Everything that needs attention now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attention {
    /// Every condition that lasts, in the order it is listed in. Each low part of a device has its own, the
    /// one to show first; [`Attention::rows`] shows one of them.
    pub(super) alerts: Vec<Alert>,
    /// The conditions that a current reading says are over. One that is not in either list is not known: the
    /// device is away, or has not said it yet.
    pub(super) over: Vec<Key>,
}

impl Attention {
    /// With what needs attention on the headsets with a USB dongle (gap G152).
    #[must_use]
    pub fn with_headsets<'a>(
        mut self,
        headsets: &[HeadsetSnapshot],
        ask: impl Fn(DeviceId) -> Ask<'a>,
        now: &Now,
    ) -> Self {
        let told = headsets
            .iter()
            .map(|s| headset::attention(s, ask(s.peripheral.id), now));
        self.put_in(told);
        self
    }

    /// With what needs attention on the mice and keyboards on USB.
    #[must_use]
    pub fn with_inputs(mut self, inputs: &[Shown], now: &Now) -> Self {
        self.put_in(inputs.iter().map(|s| input::attention(s, now)));
        self
    }

    /// With the macro that could not be stored in a mouse after its page was left.
    #[must_use]
    pub fn with_macros(mut self, inputs: &[Shown], missed: Option<&Missed>) -> Self {
        self.put_in(std::iter::once(input::macros::attention(inputs, missed)));
        self
    }

    /// After the Bluetooth devices' rows, before the cases that do not report (the mock's order).
    fn put_in(&mut self, told: impl Iterator<Item = Attention>) {
        let cases = |a: &&Alert| a.kind == AlertKind::PartNotReported;
        let last = self.alerts.iter().rev().take_while(cases).count();
        let mut cases = self
            .alerts
            .split_off(self.alerts.len().saturating_sub(last));
        for mut one in told {
            self.alerts.append(&mut one.alerts);
            self.over.append(&mut one.over);
        }
        self.alerts.append(&mut cases);
    }

    /// The rows, with nothing cleared.
    #[must_use]
    pub fn rows(&self) -> Vec<Alert> {
        one_battery_each(self.alerts.iter())
    }
}

/// `alerts` with only the first low battery of each device.
fn one_battery_each<'a>(alerts: impl Iterator<Item = &'a Alert>) -> Vec<Alert> {
    let mut rows: Vec<Alert> = Vec::new();
    for alert in alerts {
        let device = alert.notice.key.device;
        let again = alert.kind == AlertKind::BatteryLow
            && rows
                .iter()
                .any(|r| r.kind == AlertKind::BatteryLow && r.notice.key.device == device);
        if !again {
            rows.push(alert.clone());
        }
    }
    rows
}

/// What needs attention on these Bluetooth devices: all the low batteries, then all the lost links, then
/// all the unconfirmed changes, then the cases that do not report (design/mock/index.html:593-596).
#[must_use]
pub fn attention(devices: &[DeviceSnapshot], now: &Now) -> Attention {
    let listed = recognised(devices);
    let devices: Vec<&DeviceSnapshot> = listed.iter().map(|(_, d)| *d).collect();
    // A Galaxy device raises its rows in `galaxy_home`, after the unconfirmed changes (mock
    // :993-997); its case that does not report is never a row (spec §3).
    let sony = || devices.iter().filter(|d| !is_galaxy(d));
    let mut out = Attention::default();
    out.alerts
        .extend(sony().flat_map(|d| low_batteries(d, now)));
    out.alerts.extend(sony().filter_map(|d| link_lost(d, now)));
    for d in &devices {
        let changes = if is_galaxy(d) {
            galaxy_home::changes(d)
        } else {
            changes(d)
        };
        out.alerts.extend(changes.alerts);
        out.over.extend(changes.over);
    }
    out.alerts
        .extend(devices.iter().flat_map(|d| galaxy_home::alerts(d, now)));
    out.alerts
        .extend(sony().filter_map(|d| part_not_reported(d)));
    out.over.extend(devices.iter().flat_map(|d| well(d)));
    out
}

/// What the readings of this link say is all right: the link, the channel, and each battery that is not
/// low. Nothing for a device that is not there or does not answer.
fn well(d: &DeviceSnapshot) -> Vec<Key> {
    if !link_is_connected(d) || matches!(d.silence, Silence::Silent { .. }) {
        return Vec::new();
    }
    let mut over = vec![About::Link];
    if galaxy_home::is_ready(d) {
        over.push(About::Channel);
    }
    for r in &d.battery {
        let Some((percent, _, _)) = current(&r.reading) else {
            continue;
        };
        if recovered(percent) {
            over.push(About::Battery(r.part));
        }
        if r.part == Part::Case {
            over.push(About::Case);
        }
    }
    let device = d.id;
    over.into_iter()
        .map(|about| Key { device, about })
        .collect()
}

/// A battery value that is current (pushed or polled on this link): the percentage, whether it was
/// pushed, and when.
fn current(reading: &Reading<dc_core::Battery>) -> Option<(u8, bool, Timestamp)> {
    match reading {
        Reading::Value { value, freshness } => match *freshness {
            dc_core::Freshness::Live { received_at } => {
                Some((value.percent.get(), true, received_at))
            }
            dc_core::Freshness::Snapshot { read_at } => Some((value.percent.get(), false, read_at)),
            dc_core::Freshness::Stale { .. } => None,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// Each battery that is current and low, the lowest first.
fn low_batteries(d: &DeviceSnapshot, now: &Now) -> Vec<Alert> {
    if !link_is_connected(d) {
        return Vec::new();
    }
    let mut low: Vec<(Part, u8, bool, Timestamp)> = d
        .battery
        .iter()
        .filter_map(|r| current(&r.reading).map(|(p, live, when)| (r.part, p, live, when)))
        .filter(|(_, percent, _, _)| *percent <= LOW_AT)
        .collect();
    low.sort_by_key(|(_, percent, _, _)| *percent);
    low.into_iter()
        .map(|(part, percent, live, when)| Alert {
            kind: AlertKind::BatteryLow,
            // design/mock/index.html:593
            title: format!("{} battery is low ({percent}%)", display_name(d)),
            // design/mock/index.html:593; G11 for a polled value.
            sub: AlertSub::Text(if live {
                format!("Reported live {}", at_phrase(when, now))
            } else {
                format!("Read {}", at_phrase(when, now))
            }),
            target: Some(Route::Device(d.id)),
            notice: Notice::new(d.id, About::Battery(part), Event::Low(severity_of(percent))),
        })
        .collect()
}

fn link_lost(d: &DeviceSnapshot, now: &Now) -> Option<Alert> {
    if let (Silence::Silent { last_frame }, LinkState::Reconnecting { .. }) = (d.silence, d.link) {
        return Some(Alert {
            kind: AlertKind::LinkLost,
            // design/mock/index.html (the "Not responding" link state)
            title: format!(
                "{} stopped responding {}",
                display_name(d),
                at_phrase(last_frame, now)
            ),
            sub: AlertSub::Text(NOT_RESPONDING_SUB.to_owned()),
            target: Some(Route::Device(d.id)),
            notice: Notice::new(d.id, About::Link, Event::At(last_frame)),
        });
    }
    let (at, sub) = match d.link {
        LinkState::Lost { at } => (at, LOST_SUB),
        LinkState::Reconnecting { lost_at } => (lost_at, RECONNECTING_SUB),
        LinkState::Connecting | LinkState::Connected { .. } | LinkState::NotConnected { .. } => {
            return None;
        }
    };
    Some(Alert {
        kind: AlertKind::LinkLost,
        // design/mock/index.html:594
        title: format!("{} lost connection {}", display_name(d), at_phrase(at, now)),
        sub: AlertSub::Text(sub.to_owned()),
        target: Some(Route::Device(d.id)),
        notice: Notice::new(d.id, About::Link, Event::At(at)),
    })
}

fn is_old(freshness: dc_core::Freshness) -> bool {
    match freshness {
        dc_core::Freshness::Stale { .. } => true,
        dc_core::Freshness::Live { .. } | dc_core::Freshness::Snapshot { .. } => false,
    }
}

/// One row for each setting the device did not confirm, the listening mode first, and the settings that
/// are settled. Only on a connected link, and only a failure seen on it: a device that dropped says so in
/// its own row.
fn changes(d: &DeviceSnapshot) -> Attention {
    let mut out = Attention::default();
    if !link_is_connected(d) {
        return out;
    }
    let mut tell = |name: String, stand: Stand, sub: &dyn Fn() -> AlertSub| {
        let about = About::Change(name);
        match stand {
            Stand::Failed(asked) => out.alerts.push(Alert {
                kind: AlertKind::NotConfirmed,
                // design/mock/index.html:595
                title: format!("{} did not confirm a change", display_name(d)),
                sub: sub(),
                target: Some(Route::Device(d.id)),
                notice: Notice::new(d.id, about, Event::Asked(asked)),
            }),
            Stand::Settled => out.over.push(Key {
                device: d.id,
                about,
            }),
            Stand::Unknown => {}
        }
    };
    // design/mock/index.html:595: "Still on" and the label of the mode it was on.
    let mode = d.listening.value().map(|w| w.shown().mode);
    tell("Listening".to_owned(), stand(&d.listening), &|| {
        AlertSub::Text(format!("Still on {}", mode.map_or("", mode_label)))
    });
    let others = [
        (Setting::Equalizer, stand(&d.equalizer)),
        (Setting::SpeakToChat, stand(&d.speak_to_chat)),
        (Setting::SpeakToChatConfig, stand(&d.speak_to_chat_config)),
        (Setting::Dsee, stand(&d.dsee)),
        (Setting::PauseWhenTakenOff, stand(&d.pause_when_taken_off)),
        (Setting::AutoPowerOff, stand(&d.auto_power_off)),
        (Setting::VoiceNotifications, stand(&d.voice_notifications)),
    ];
    for (setting, stand) in others {
        tell(format!("{setting:?}"), stand, &|| {
            AlertSub::Unworded(setting)
        });
    }
    out
}

fn part_not_reported(d: &DeviceSnapshot) -> Option<Alert> {
    if !link_is_connected(d) {
        return None;
    }
    let case_silent = d.battery.iter().any(|r| {
        r.part == Part::Case && matches!(r.reading, Reading::Error(ReadError::NotReported))
    });
    case_silent.then(|| Alert {
        kind: AlertKind::PartNotReported,
        // design/mock/index.html:596
        title: format!("{} case: battery not reported", display_name(d)),
        sub: AlertSub::Text(CASE_NOT_REPORTED_SUB.to_owned()),
        target: None,
        notice: Notice::new(d.id, About::Case, Event::Lasting),
    })
}

#[cfg(test)]
mod tests;
