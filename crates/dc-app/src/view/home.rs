//! The Home screen: the head, Needs attention, and the cards of connected and not-connected
//! devices (design/mock/index.html:583-602).

use dc_api::{DeviceSnapshot, Silence};
use dc_core::{DeviceId, LinkState, Part, ReadError, Reading, WriteState};
use egui::Color32;

use super::device::{
    BatteryView, FreshKind, FreshLine, LinkView, Scope, batteries, display_name, fresh_line,
    link_is_connected, link_view, link_view_for, settings_in_app,
};
use super::galaxy::{home as galaxy_home, is_galaxy, tone_family};
use super::labels::mode_label;
use super::loading::first_read;
use super::time::{Now, at_phrase};
use crate::route::Route;
use crate::theme::tokens::{OFF_TONE, ToneFamily, device_tone};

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

/// The line under a link-lost alert when no reconnect is running: the mock's first sentence only
/// (design/mock/index.html:594). `LinkState::Lost` is "no reconnect is running" (dc-core
/// link.rs:20), so the second sentence would be false (owner decision 2026-11-30, gap G16).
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

/// The second line of a Needs attention row.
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

/// What a Needs attention row is about.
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

/// One Needs attention row.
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
}

/// One device card.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// The device.
    pub id: DeviceId,
    /// The name it is listed by.
    pub name: String,
    /// The line under the name: the listening mode, or why there is none ([`mode_line`]).
    pub mode_line: String,
    /// The mini batteries.
    pub batteries: Vec<BatteryView>,
    /// The short freshness line.
    pub fresh: FreshLine,
    /// The device is not live: the card is grey and dim (`.card.off`).
    pub off: bool,
    /// The card's tone: its own when live, grey when not.
    pub tone: Color32,
    /// Every battery part is still being read: the mode line and the mini batteries are blocks
    /// (design/mock/index.html:717, commit c447411). Never set for a card that is not connected.
    pub loading: bool,
}

/// A titled block of the Home page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Needs attention.
    NeedsAttention,
    /// Connected devices.
    Connected,
    /// Not-connected devices.
    NotConnected,
}

impl Group {
    /// The group title (design/mock/index.html:599-601).
    pub fn title(self) -> &'static str {
        match self {
            Group::NeedsAttention => "Needs attention",
            Group::Connected => "Connected",
            Group::NotConnected => "Not connected",
        }
    }
}

/// What the Home page shows.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeView {
    /// "1 connected · 0 not connected" (design/mock/index.html:598).
    pub head: String,
    /// Needs attention, in the mock's order.
    pub alerts: Vec<Alert>,
    /// Cards of devices with a link, including one that dropped.
    pub connected: Vec<Card>,
    /// Cards of devices without one.
    pub not_connected: Vec<Card>,
    /// Why the Bluetooth stack could not start (G8), when it could not. Set by the app, which
    /// owns the boot result, with [`HomeView::with_boot_error`].
    pub boot_error: Option<String>,
}

impl HomeView {
    /// The same page with the boot error (G8: the `ApiError` text).
    #[must_use]
    pub fn with_boot_error(mut self, error: Option<String>) -> Self {
        self.boot_error = error;
        self
    }

    /// The groups to draw, in order. An empty group and its title are hidden (G9).
    pub fn visible_groups(&self) -> Vec<Group> {
        [
            (Group::NeedsAttention, self.alerts.is_empty()),
            (Group::Connected, self.connected.is_empty()),
            (Group::NotConnected, self.not_connected.is_empty()),
        ]
        .into_iter()
        .filter_map(|(group, empty)| (!empty).then_some(group))
        .collect()
    }
}

/// The devices that are listed, each with its position among them (the position fixes its tone,
/// plan call 7). Only recognised devices count (plan call 8).
pub(super) fn recognised(devices: &[DeviceSnapshot]) -> Vec<(usize, &DeviceSnapshot)> {
    devices
        .iter()
        .filter(|d| d.model.is_some())
        .enumerate()
        .collect()
}

/// Whether the values are current: the link is up and the newest value was pushed or polled on
/// it. Everything else is drawn grey and dim.
pub(super) fn is_live(link: &LinkView) -> bool {
    match link {
        LinkView::Live { .. } | LinkView::Snapshot { .. } => true,
        LinkView::Earlier { .. }
        | LinkView::NoValues
        | LinkView::Connecting { .. }
        | LinkView::Busy
        | LinkView::Lost { .. }
        | LinkView::Reconnecting { .. }
        | LinkView::NotResponding { .. }
        | LinkView::NotConnected { .. } => false,
    }
}

/// Whether the device is listed under Connected. A link that dropped stays there, as in the mock
/// (design/mock/index.html:584, only `off` leaves it); a connection attempt has not connected.
pub(super) fn in_connected_group(link: &LinkView) -> bool {
    match link {
        LinkView::Live { .. }
        | LinkView::Snapshot { .. }
        | LinkView::Earlier { .. }
        | LinkView::NoValues
        | LinkView::Busy
        | LinkView::Lost { .. }
        | LinkView::Reconnecting { .. }
        | LinkView::NotResponding { .. } => true,
        LinkView::Connecting { .. } | LinkView::NotConnected { .. } => false,
    }
}

/// Whether the device is drawn live: its link says so ([`is_live`]), or it is a Galaxy device in
/// a state that replaces its settings on a link that is up (mock :654, the link "unsupported").
pub(super) fn is_live_for(snapshot: &DeviceSnapshot, link: &LinkView) -> bool {
    is_live(link) || galaxy_home::undimmed(snapshot)
}

/// Whether the device is listed under Connected ([`in_connected_group`], and a Galaxy device
/// whose link is coming up and says so, mock :650-651).
pub(super) fn is_listed_connected(snapshot: &DeviceSnapshot) -> bool {
    in_connected_group(&link_view(snapshot)) || galaxy_home::undimmed(snapshot)
}

/// The tone of the device at `position`: its own when live, the not-live grey otherwise
/// (design/mock/index.html:586, inline `--tone`).
pub(super) fn tone(family: ToneFamily, position: usize, live: bool) -> Color32 {
    if live {
        device_tone(family, position)
    } else {
        OFF_TONE
    }
}

/// The line that says what the device is set to, or why it says nothing.
///
/// - A listening mode the device reported: its name (design/mock/index.html:589), also the last
///   known one on a card that is not live.
/// - On a connected link, a mode left over from an earlier link is not shown: the device has not
///   said it again yet, so the line is the `ReadError::NotReadYet` message.
/// - A Galaxy device: [`galaxy_home::mode_line`] (mock :656), before the next rule.
/// - A device whose settings the app has no screens for yet (a Sony v2 device): empty.
/// - A model without the feature: the reason it gives (a V2 model has no controls and says so).
/// - A reading in error: the error's message (G8). A device that is not connected says that in
///   its freshness line, so its line is empty.
pub fn mode_line(snapshot: &DeviceSnapshot) -> String {
    // A Galaxy device is answered before `settings_in_app`: its screens draw the settings, and a
    // Sony v2 card keeps its empty line (no mock draws its mode).
    if is_galaxy(snapshot) {
        return galaxy_home::mode_line(snapshot);
    }
    // The app has no mode control for this model, and `listening` holds a reason written for the
    // generic snapshot, not a fact the card should state.
    if !settings_in_app(snapshot) {
        return String::new();
    }
    match &snapshot.listening {
        Reading::Value { value, freshness } => {
            let old = matches!(freshness, dc_core::Freshness::Stale { .. });
            if old && link_is_connected(snapshot) {
                ReadError::NotReadYet.to_string()
            } else {
                mode_label(value.shown().mode).to_owned()
            }
        }
        Reading::Unsupported { reason } => reason.clone(),
        Reading::Error(ReadError::NotConnected) => String::new(),
        Reading::Error(error) => error.to_string(),
    }
}

/// The card of one device at `position`.
pub(super) fn card(snapshot: &DeviceSnapshot, position: usize, now: &Now) -> Card {
    let link = link_view_for(snapshot, Scope::Summary);
    let live = is_live_for(snapshot, &link);
    // design/mock/index.html:590: the card uses the short freshness line, a Galaxy state that
    // replaces the settings has its own (:980-983).
    let fresh = match galaxy_home::card_fresh_text(snapshot) {
        Some(text) => FreshLine {
            kind: FreshKind::Plain,
            text: text.to_owned(),
        },
        None => fresh_line(&link, now, true),
    };
    Card {
        id: snapshot.id,
        name: display_name(snapshot),
        mode_line: mode_line(snapshot),
        // design/mock/index.html:718 (owner, 2026-12-01): a device that is not connected shows
        // no battery bars, only the status line.
        batteries: if matches!(link, LinkView::NotConnected { .. }) {
            Vec::new()
        } else {
            galaxy_home::card_batteries(snapshot, batteries(snapshot))
        },
        fresh,
        off: !live,
        tone: tone(tone_family(snapshot), position, live),
        loading: !matches!(link, LinkView::NotConnected { .. }) && first_read(snapshot, now),
    }
}

/// Needs attention for these devices: all the low batteries, then all the lost links, then all
/// the unconfirmed changes, then the cases that do not report (design/mock/index.html:593-596).
pub(super) fn alerts(devices: &[&DeviceSnapshot], now: &Now) -> Vec<Alert> {
    let mut out = Vec::new();
    // A Galaxy device raises its rows in `galaxy_home`, after the unconfirmed changes (mock
    // :993-997); its case that does not report is never a row (spec §3).
    let sony = || devices.iter().filter(|d| !is_galaxy(d));
    out.extend(sony().filter_map(|d| battery_low(d, now)));
    out.extend(sony().filter_map(|d| link_lost(d, now)));
    out.extend(devices.iter().flat_map(|d| {
        if is_galaxy(d) {
            galaxy_home::not_confirmed(d)
        } else {
            not_confirmed(d)
        }
    }));
    out.extend(devices.iter().flat_map(|d| galaxy_home::alerts(d, now)));
    out.extend(sony().filter_map(|d| part_not_reported(d)));
    out
}

/// The lowest battery that is current (pushed or polled on this link), when it is low.
fn battery_low(d: &DeviceSnapshot, now: &Now) -> Option<Alert> {
    if !link_is_connected(d) {
        return None;
    }
    // (percent, live, when)
    let lowest = d
        .battery
        .iter()
        .filter_map(|r| match &r.reading {
            Reading::Value { value, freshness } => match *freshness {
                dc_core::Freshness::Live { received_at } => {
                    Some((value.percent.get(), true, received_at))
                }
                dc_core::Freshness::Snapshot { read_at } => {
                    Some((value.percent.get(), false, read_at))
                }
                dc_core::Freshness::Stale { .. } => None,
            },
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        })
        .min_by_key(|(percent, _, _)| *percent)?;
    let (percent, live, when) = lowest;
    if percent > LOW_AT {
        return None;
    }
    Some(Alert {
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
    })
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
    })
}

/// Whether the device failed to confirm this write on the current link. A `NotConfirmed` held
/// over from before the link dropped is old (G8), not a failure now.
fn is_not_confirmed<T>(reading: &Reading<WriteState<T>>) -> bool {
    match reading {
        Reading::Value {
            value: WriteState::NotConfirmed { .. },
            freshness,
        } => !is_old(*freshness),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => false,
    }
}

fn is_old(freshness: dc_core::Freshness) -> bool {
    match freshness {
        dc_core::Freshness::Stale { .. } => true,
        dc_core::Freshness::Live { .. } | dc_core::Freshness::Snapshot { .. } => false,
    }
}

/// One row for each setting the device did not confirm, the listening mode first. Only on a
/// connected link, and only a failure seen on it: a device that dropped says so in its own row.
fn not_confirmed(d: &DeviceSnapshot) -> Vec<Alert> {
    if !link_is_connected(d) {
        return Vec::new();
    }
    let row = |sub: AlertSub| Alert {
        kind: AlertKind::NotConfirmed,
        // design/mock/index.html:595
        title: format!("{} did not confirm a change", display_name(d)),
        sub,
        target: Some(Route::Device(d.id)),
    };
    let mut out = Vec::new();
    if let Reading::Value {
        value: WriteState::NotConfirmed { last_confirmed, .. },
        freshness,
    } = &d.listening
        && !is_old(*freshness)
    {
        // design/mock/index.html:595: "Still on" and the label of the mode it was on.
        out.push(row(AlertSub::Text(format!(
            "Still on {}",
            mode_label(last_confirmed.mode)
        ))));
    }
    let others = [
        (Setting::Equalizer, is_not_confirmed(&d.equalizer)),
        (Setting::SpeakToChat, is_not_confirmed(&d.speak_to_chat)),
        (
            Setting::SpeakToChatConfig,
            is_not_confirmed(&d.speak_to_chat_config),
        ),
        (Setting::Dsee, is_not_confirmed(&d.dsee)),
        (
            Setting::PauseWhenTakenOff,
            is_not_confirmed(&d.pause_when_taken_off),
        ),
        (Setting::AutoPowerOff, is_not_confirmed(&d.auto_power_off)),
        (
            Setting::VoiceNotifications,
            is_not_confirmed(&d.voice_notifications),
        ),
    ];
    out.extend(
        others
            .into_iter()
            .filter(|&(_, unconfirmed)| unconfirmed)
            .map(|(setting, _)| row(AlertSub::Unworded(setting))),
    );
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
    })
}

/// The Home page for `devices`.
pub fn home(devices: &[DeviceSnapshot], now: &Now) -> HomeView {
    let listed = recognised(devices);
    let snapshots: Vec<&DeviceSnapshot> = listed.iter().map(|(_, d)| *d).collect();
    let (mut connected, mut not_connected) = (Vec::new(), Vec::new());
    for (position, snapshot) in listed {
        let card = card(snapshot, position, now);
        if is_listed_connected(snapshot) {
            connected.push(card);
        } else {
            not_connected.push(card);
        }
    }
    HomeView {
        // design/mock/index.html:598
        head: format!(
            "{} connected · {} not connected",
            connected.len(),
            not_connected.len()
        ),
        alerts: alerts(&snapshots, now),
        connected,
        not_connected,
        boot_error: None,
    }
}

#[cfg(test)]
mod tests {
    use dc_api::ListeningMode;
    use dc_core::{DeviceId, Freshness, LinkState, Reading, WriteState};

    use super::*;
    use crate::theme::tokens::tone_for;
    use crate::view::fixtures::{
        at, commute_buds, gym_buds, live_at, lost, now, percent, read_at, setting, studio_cans,
    };

    fn reconnecting(mut s: DeviceSnapshot) -> DeviceSnapshot {
        s = lost(s);
        s.link = LinkState::Reconnecting {
            lost_at: at("2026-11-25T14:29:00Z"),
        };
        s
    }

    /// A phone: paired, not a model we know.
    fn phone() -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([9; 16]),
            Some("Pixel".to_owned()),
            None,
            None,
        )
    }

    #[test]
    fn home_head_counts() {
        // derived-doc: design/mock/index.html:598, commit 2428585 `${live.length} connected · ${off.length} not
        // connected`; the mock's own default state has 4 connected and 1 not connected, the
        // lone XM4 here is 1 and 0.
        assert_eq!(
            home(&[studio_cans(72)], &now()).head,
            "1 connected · 0 not connected"
        );
        assert_eq!(
            home(&[studio_cans(72), commute_buds(), gym_buds()], &now()).head,
            "2 connected · 1 not connected"
        );
    }

    #[test]
    fn low_battery_alert() {
        // derived-doc: design/mock/index.html:593, commit 2428585 (title and the live sub line).
        let h = home(&[studio_cans(12)], &now());
        let a = &h.alerts[0];
        assert_eq!(a.kind, AlertKind::BatteryLow);
        assert_eq!(a.title, "Studio Cans battery is low (12%)");
        assert_eq!(a.sub.text(), Some("Reported live at 14:32"));
        assert_eq!(a.target, Some(Route::Device(DeviceId::from_bytes([2; 16]))));

        // derived-doc: docs/m2-mock-gaps.md G11: a polled value reads "Read at 14:32".
        let mut polled = studio_cans(12);
        polled.battery[0].reading = Reading::Value {
            value: percent(12, Some(false)),
            freshness: read_at("2026-11-25T14:32:00Z"),
        };
        assert_eq!(
            home(&[polled], &now()).alerts[0].sub.text(),
            Some("Read at 14:32")
        );
    }

    #[test]
    fn low_battery_threshold_is_15_and_current_only() {
        // derived-doc: design/mock/index.html:593, commit 2428585 `<= 15`; plan call 9 (live or snapshot only).
        assert_eq!(home(&[studio_cans(15)], &now()).alerts.len(), 1);
        assert_eq!(home(&[studio_cans(16)], &now()).alerts.len(), 0);
        // A low value from before the link dropped is not a low battery now.
        let mut dropped = lost(studio_cans(12));
        dropped.battery[0].reading = Reading::Value {
            value: percent(12, Some(false)),
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        };
        let kinds: Vec<AlertKind> = home(&[dropped], &now())
            .alerts
            .iter()
            .map(|a| a.kind)
            .collect();
        assert_eq!(kinds, [AlertKind::LinkLost]);
    }

    #[test]
    fn link_lost_alert() {
        // derived-doc: design/mock/index.html:594, commit 2428585 for `reconnecting`: the full sub line.
        let h = home(&[reconnecting(studio_cans(72))], &now());
        assert_eq!(h.alerts.len(), 1);
        assert_eq!(h.alerts[0].kind, AlertKind::LinkLost);
        assert_eq!(h.alerts[0].title, "Studio Cans lost connection at 14:29");
        assert_eq!(
            h.alerts[0].sub.text(),
            Some("Values are from before then. Reconnecting automatically.")
        );
        assert_eq!(
            h.alerts[0].target,
            Some(Route::Device(DeviceId::from_bytes([2; 16])))
        );
    }

    #[test]
    fn lost_alert_does_not_claim_reconnecting() {
        // The title is the mock's (:594). The sub is only the mock's first sentence
        // (derived-doc: design/mock/index.html:594, commit 2428585): dc-core link.rs:20 says `Lost` means "no
        // reconnect is running", so "Reconnecting automatically." is dropped (owner decision
        // 2026-11-30, gap G16).
        let h = home(&[lost(studio_cans(72))], &now());
        assert_eq!(h.alerts.len(), 1);
        assert_eq!(h.alerts[0].title, "Studio Cans lost connection at 14:29");
        assert_eq!(h.alerts[0].sub.text(), Some("Values are from before then."));
    }

    #[test]
    fn unconfirmed_alert() {
        // derived-doc: design/mock/index.html:595, commit 2428585 (`did not confirm a change`, `Still on` and
        // the label of the mode the device last confirmed).
        let mut s = studio_cans(72);
        s.listening = Reading::Value {
            value: WriteState::NotConfirmed {
                requested: setting(ListeningMode::Off),
                last_confirmed: setting(ListeningMode::NoiseCancelling),
            },
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        let h = home(&[s], &now());
        assert_eq!(h.alerts.len(), 1);
        assert_eq!(h.alerts[0].kind, AlertKind::NotConfirmed);
        assert_eq!(h.alerts[0].title, "Studio Cans did not confirm a change");
        assert_eq!(h.alerts[0].sub.text(), Some("Still on Noise Cancelling"));
    }

    #[test]
    fn unconfirmed_setting_with_no_label_is_a_typed_gap_not_made_up_copy() {
        // G8: "Switch ... not confirmed: the Home 'did not confirm a change' row"; no mock copy
        // names the value (gap G18), so the sub line is a typed placeholder that says which
        // setting failed, and two failures are not the same row.
        let unconfirmed = || Reading::Value {
            value: WriteState::NotConfirmed {
                requested: true,
                last_confirmed: false,
            },
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        let mut s = studio_cans(72);
        s.dsee = unconfirmed();
        s.speak_to_chat = unconfirmed();
        let h = home(&[s], &now());
        assert_eq!(h.alerts.len(), 2);
        assert_eq!(h.alerts[0].title, "Studio Cans did not confirm a change");
        assert_eq!(h.alerts[0].sub, AlertSub::Unworded(Setting::SpeakToChat));
        assert_eq!(h.alerts[1].sub, AlertSub::Unworded(Setting::Dsee));
        assert_eq!(h.alerts[0].sub.text(), None);
        assert_ne!(h.alerts[0], h.alerts[1]);
    }

    #[test]
    fn case_not_reported_alert() {
        // derived-doc: design/mock/index.html:596, commit 2428585; the row is not a link.
        let h = home(&[commute_buds()], &now());
        assert_eq!(h.alerts.len(), 1);
        assert_eq!(h.alerts[0].kind, AlertKind::PartNotReported);
        assert_eq!(h.alerts[0].title, "Commute Buds case: battery not reported");
        assert_eq!(
            h.alerts[0].sub.text(),
            Some("Open the case near the buds to read it")
        );
        assert_eq!(h.alerts[0].target, None);

        // Only the case: a bud that does not report is not this row.
        let mut bud = commute_buds();
        bud.battery[0].reading = Reading::Error(dc_core::ReadError::NotReported);
        bud.battery[2].reading = Reading::Value {
            value: percent(90, Some(false)),
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        assert_eq!(home(&[bud], &now()).alerts.len(), 0);
    }

    #[test]
    fn alert_order_follows_the_mock() {
        // derived-doc: design/mock/index.html:593-596, commit 2428585: battery, link, unconfirmed, case.
        let mut unconfirmed = studio_cans(72);
        unconfirmed.id = DeviceId::from_bytes([7; 16]);
        unconfirmed.listening = Reading::Value {
            value: WriteState::NotConfirmed {
                requested: setting(ListeningMode::Off),
                last_confirmed: setting(ListeningMode::Ambient),
            },
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        let mut gone = lost(studio_cans(72));
        gone.id = DeviceId::from_bytes([8; 16]);
        let devices = [commute_buds(), unconfirmed, gone, studio_cans(12)];
        let kinds: Vec<AlertKind> = home(&devices, &now())
            .alerts
            .iter()
            .map(|a| a.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                AlertKind::BatteryLow,
                AlertKind::LinkLost,
                AlertKind::NotConfirmed,
                AlertKind::PartNotReported
            ]
        );
    }

    #[test]
    fn cards_group_by_link_and_go_grey_when_not_live() {
        // derived-doc: design/mock/index.html:583-590, commit 2428585 (`off` = not live; stale and reconnecting
        // stay under Connected, only `off` is Not connected), NOTES.md ("a device that is not
        // live drops to grey"); tones by position (plan call 7).
        let devices = [
            studio_cans(72),
            lost(commute_buds()),
            gym_buds(),
            reconnecting(studio_cans(72)),
        ];
        let h = home(&devices, &now());
        assert_eq!(h.connected.len(), 3);
        assert_eq!(h.not_connected.len(), 1);
        assert!(!h.connected[0].off);
        assert_eq!(h.connected[0].tone, tone_for(0));
        assert!(h.connected[1].off);
        assert_eq!(h.connected[1].tone, OFF_TONE);
        assert!(h.not_connected[0].off);
        assert_eq!(h.not_connected[0].tone, OFF_TONE);
        assert_eq!(h.not_connected[0].name, "Gym Buds");
    }

    #[test]
    fn card_lines() {
        // derived-doc: design/mock/index.html:589, commit 2428585 (mode name), :539/:542/:544 (short freshness).
        let h = home(&[studio_cans(72), lost(commute_buds()), gym_buds()], &now());
        assert_eq!(h.connected[0].mode_line, "Noise Cancelling");
        assert_eq!(h.connected[0].fresh.text, "Connected");
        // The last known mode of a device that dropped is shown on a grey card.
        assert_eq!(h.connected[1].mode_line, "Ambient Sound");
        assert_eq!(h.connected[1].fresh.text, "Link lost 14:29");
        assert_eq!(h.not_connected[0].fresh.text, "Last seen yesterday, 19:05");
    }

    // derived-doc: design/mock/index.html:543 (the Reconnecting line), commit 2428585; G41: a card
    // connecting over kept values draws that full line (no short form), grey, with its batteries
    // old and not charging. It stays in Not connected and raises no lost-link alert.
    #[test]
    fn a_card_connecting_over_old_values_says_reconnecting_and_draws_batteries_old() {
        use crate::view::device::{FreshKind, Level};
        let mut s = lost(studio_cans(72));
        s.link = LinkState::Connecting;
        let h = home(&[s], &now());
        assert_eq!(h.connected, []);
        assert_eq!(h.alerts, []);
        let card = &h.not_connected[0];
        assert_eq!(card.fresh.text, "Reconnecting… · values from 14:29");
        assert_eq!(card.fresh.kind, FreshKind::Stale);
        assert!(card.off);
        assert!(
            card.batteries
                .iter()
                .all(|b| b.level == Level::Old && !b.charging && b.percent == Some(72)),
            "{:?}",
            card.batteries
        );
    }

    // derived-doc: design/mock/index.html:718, commit 21ee9f4 (owner's change of
    // 2026-12-01, NOTES.md "Home card of a device that is not connected"): a not-connected card
    // draws no battery bars, only the status line.
    #[test]
    fn a_not_connected_sony_card_draws_no_battery_pills() {
        let mut s = studio_cans(72);
        s.link = LinkState::NotConnected {
            last_seen: Some(at("2026-11-25T14:00:00Z")),
        };
        s.make_stale(at("2026-11-25T14:00:00Z"));
        let h = home(&[s], &now());
        let card = &h.not_connected[0];
        assert!(card.batteries.is_empty(), "{:?}", card.batteries);
        assert!(
            card.fresh.text.starts_with("Last seen"),
            "{}",
            card.fresh.text
        );
    }

    // derived-doc: design/mock/index.html:718 (see above), Galaxy earbuds.
    #[test]
    fn a_not_connected_galaxy_card_draws_no_battery_pills() {
        let h = home(&[crate::view::fixtures::gym_buds()], &now());
        let card = &h.not_connected[0];
        assert!(card.batteries.is_empty(), "{:?}", card.batteries);
        assert!(
            card.fresh.text.starts_with("Last seen"),
            "{}",
            card.fresh.text
        );
    }

    // derived-doc: design/mock/index.html:718 (see above), a Galaxy model the app does not port.
    #[test]
    fn a_not_connected_unsupported_galaxy_card_draws_no_battery_pills() {
        let mut s = crate::view::fixtures::gym_buds();
        s.model = Some("Galaxy Buds2");
        s.settings = dc_api::SettingsSupport::NotSupported;
        let h = home(&[s], &now());
        let card = &h.not_connected[0];
        assert!(card.batteries.is_empty(), "{:?}", card.batteries);
    }

    // The same cards connected keep their bars.
    #[test]
    fn a_connected_card_keeps_its_battery_pills() {
        let h = home(&[studio_cans(72)], &now());
        assert_ne!(h.connected[0].batteries, Vec::new());
    }


    // derived-doc: design/mock/index.html:612 (the `silent` capsule on the Home card, this commit;
    // owner approval 2026-12-01 in design/mock/NOTES.md): a silent device's card says "Not
    // responding…" in the stale style, in Connected, with its Not responding alert. A real
    // Reconnecting link on the same card still says "Reconnecting…".
    #[test]
    fn a_silent_card_says_not_responding_and_a_reconnecting_one_says_reconnecting() {
        use crate::view::device::FreshKind;
        let last = at("2026-11-25T14:29:00Z");
        let mut s = studio_cans(72);
        s.silence = Silence::Silent { last_frame: last };
        let h = home(&[crate::core::drawn(&s)], &now());
        let card = &h.connected[0];
        assert_eq!(card.fresh.text, "Not responding… · values from 14:29");
        assert_eq!(card.fresh.kind, FreshKind::Stale);
        assert_eq!(h.alerts.len(), 1);
        let mut real = lost(studio_cans(72));
        real.link = LinkState::Reconnecting { lost_at: last };
        let h = home(&[crate::core::drawn(&real)], &now());
        assert_eq!(
            h.connected[0].fresh.text,
            "Reconnecting… · values from 14:29"
        );
    }

    // I1 on the card: it draws the batteries and the mode, so its "values from" time is theirs,
    // never that of a reading only a page draws (here Speak-to-Chat, 2 minutes newer).
    #[test]
    fn a_card_dates_its_line_by_the_batteries_and_mode_it_draws() {
        let newer = Reading::Value {
            value: WriteState::Confirmed(true),
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:31:00Z"),
            },
        };
        let card_line = |link: LinkState| {
            let mut s = lost(studio_cans(72));
            s.speak_to_chat = newer.clone();
            s.link = link;
            let h = home(&[s], &now());
            h.not_connected
                .iter()
                .chain(&h.connected)
                .map(|c| c.fresh.text.clone())
                .next()
                .unwrap()
        };
        assert_eq!(
            card_line(LinkState::Connecting),
            "Reconnecting… · values from 14:29"
        );
        assert_eq!(
            card_line(LinkState::Reconnecting {
                lost_at: at("2026-11-25T14:31:00Z")
            }),
            "Reconnecting… · values from 14:29"
        );
        let connected = card_line(LinkState::Connected {
            since: at("2026-11-25T14:31:30Z"),
        });
        assert_eq!(connected, "Connected · values from 14:29");
    }

    // R1: on a connected link a card shows a stale mode as "not read yet", so the mode does not
    // date its line. The batteries are from 14:00, the mode from 14:20: the line says 14:00.
    #[test]
    fn a_connected_card_does_not_date_its_line_by_the_mode_it_hides() {
        let mut s = lost(studio_cans(72));
        for r in &mut s.battery {
            if let Reading::Value { freshness, .. } = &mut r.reading {
                *freshness = Freshness::Stale {
                    since: at("2026-11-25T14:00:00Z"),
                };
            }
        }
        if let Reading::Value { freshness, .. } = &mut s.listening {
            *freshness = Freshness::Stale {
                since: at("2026-11-25T14:20:00Z"),
            };
        }
        s.link = LinkState::Connected {
            since: at("2026-11-25T14:31:30Z"),
        };
        let h = home(&[s], &now());
        let card = h.connected.iter().chain(&h.not_connected).next().unwrap();
        assert_eq!(card.fresh.text, "Connected · values from 14:00");
    }

    #[test]
    fn unknown_battery_is_none_not_zero() {
        // derived-doc: NOTES.md, "Unknown battery shows — with not reported, never 0%".
        let h = home(&[commute_buds()], &now());
        let case = &h.connected[0].batteries[2];
        assert_eq!(case.percent, None);
    }

    #[test]
    fn unrecognised_devices_are_not_listed() {
        // derived-doc: plan call 8 (`snapshot.model.is_some()`).
        let devices = [phone(), studio_cans(72)];
        let h = home(&devices, &now());
        assert_eq!(h.head, "1 connected · 0 not connected");
        assert_eq!(h.connected.len(), 1);
        assert_eq!(h.not_connected.len(), 0);
        assert_eq!(h.connected[0].name, "Studio Cans");
        // The position that fixes a tone counts only listed devices: the first is indigo.
        assert_eq!(h.connected[0].tone, tone_for(0));
    }

    #[test]
    fn v2_model_has_no_controls_and_says_why() {
        // derived-doc: design/mock/index.html:589, commit 2428585 shows "No controls for this model" for a
        // device without a listening mode; the card carries the reason the reading gives
        // and no mode name.
        const REASON: &str = "No controls for this model";
        let mut s = studio_cans(80);
        s.listening = Reading::Unsupported {
            reason: REASON.to_owned(),
        };
        let h = home(&[s], &now());
        assert_eq!(h.connected[0].mode_line, REASON);
    }

    #[test]
    fn a_mode_from_an_earlier_link_is_not_shown_as_current() {
        // G8 (stale values on a live link). The mode is not said again yet, so the card says
        // so with the ReadError message instead of a mode.
        let mut s = studio_cans(72);
        s.listening = Reading::Value {
            value: WriteState::Confirmed(setting(ListeningMode::Ambient)),
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:20:00Z"),
            },
        };
        assert_eq!(
            home(&[s], &now()).connected[0].mode_line,
            "not read from the device yet"
        );
    }

    #[test]
    fn a_device_that_is_not_connected_has_an_empty_mode_line() {
        // The freshness line already says it; the mock's `off` card shows a last mode, which
        // dc-api does not hold for a device never read, so there is nothing to show.
        let h = home(&[gym_buds()], &now());
        assert_eq!(h.not_connected[0].mode_line, "");
    }

    #[test]
    fn empty_groups_are_hidden() {
        // derived-doc: docs/m2-mock-gaps.md G9; titles design/mock/index.html:599-601.
        let only = home(&[studio_cans(72)], &now());
        assert_eq!(only.visible_groups(), [Group::Connected]);
        assert_eq!(home(&[], &now()).visible_groups(), []);
        assert_eq!(home(&[], &now()).head, "0 connected · 0 not connected");
        let all = home(&[studio_cans(12), gym_buds()], &now());
        assert_eq!(
            all.visible_groups(),
            [Group::NeedsAttention, Group::Connected, Group::NotConnected]
        );
        assert_eq!(Group::NeedsAttention.title(), "Needs attention");
        assert_eq!(Group::Connected.title(), "Connected");
        assert_eq!(Group::NotConnected.title(), "Not connected");
    }

    #[test]
    fn boot_error_is_carried_not_invented() {
        // G8: BlueZ unavailable shows the ApiError text; home() has none until the app sets it.
        let h = home(&[], &now());
        assert_eq!(h.boot_error, None);
        let h = h.with_boot_error(Some("the Bluetooth service is not running".to_owned()));
        assert_eq!(
            h.boot_error.as_deref(),
            Some("the Bluetooth service is not running")
        );
    }

    #[test]
    fn a_stale_not_confirmed_is_not_current() {
        // G8 / rule A2: a reconnected link still holds a pre-drop NotConfirmed (Stale). The
        // device has not said anything on this link, so no "did not confirm" row and no
        // "Still on ..." (the mode_line refuses the same stale mode).
        let since = at("2026-11-25T14:20:00Z");
        let mut s = studio_cans(72);
        s.listening = Reading::Value {
            value: WriteState::NotConfirmed {
                requested: setting(ListeningMode::Off),
                last_confirmed: setting(ListeningMode::NoiseCancelling),
            },
            freshness: Freshness::Stale { since },
        };
        s.dsee = Reading::Value {
            value: WriteState::NotConfirmed {
                requested: true,
                last_confirmed: false,
            },
            freshness: Freshness::Stale { since },
        };
        let h = home(&[s], &now());
        assert_eq!(h.alerts.len(), 0);
    }
}
