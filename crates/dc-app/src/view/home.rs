//! The Home screen: the head and the cards of connected and not-connected devices
//! (design/mock/index.html:583-602). What needs attention is behind the bell ([`super::notices`]).

use std::collections::BTreeMap;

use dc_api::headsets::HeadsetSnapshot;

use dc_api::DeviceSnapshot;
use dc_core::{DeviceId, Part, ReadError, Reading};
use egui::Color32;

use super::device::{
    BatteryView, FreshKind, FreshLine, LinkView, Scope, batteries, display_name, fresh_line,
    generic_pages, link_is_connected, link_view, link_view_for,
};
use super::galaxy::{home as galaxy_home, is_galaxy, tone_family};
use super::headset;
use super::input::{self, ReadEnd, Shown};
use super::labels::mode_label;
use super::loading::first_read;
use super::music::Call;
use super::time::Now;
use crate::link_requests::LinkRequest;
use crate::paint::svg::Art;
use crate::theme::tokens::{OFF_TONE, ToneFamily, device_tone};

/// How this computer reaches a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// Over Bluetooth.
    Bluetooth,
    /// Over USB, by a dongle, receiver or cable: there is nothing to connect. With its drawing.
    Usb(Art),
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
    /// The mini batteries, without a case that does not report (`without_unknown_case`).
    pub batteries: Vec<BatteryView>,
    /// The device has several battery parts. A card that leaves the unknown case out still draws
    /// its pills with their letters.
    pub several_parts: bool,
    /// The short freshness line.
    pub fresh: FreshLine,
    /// The device is not live: the card is grey and dim (`.card.off`).
    pub off: bool,
    /// The card's tone: its own when live, grey when not.
    pub tone: Color32,
    /// Every battery part is still being read: the mode line and the mini batteries are blocks
    /// (design/mock/index.html:717, commit c447411). Never set for a card that is not connected.
    pub loading: bool,
    /// Where the link stands (P0-2): it fixes the group, the order in it and whether the card
    /// offers the Bluetooth settings (P0-3).
    pub standing: Standing,
    /// The connect or disconnect asked for here, if any ([`HomeView::with_link_requests`]).
    pub request: Option<LinkRequest>,
    /// How this computer reaches it.
    pub via: Via,
}

impl Card {
    /// The button the card carries: only when the link is lost or the device is not connected,
    /// and the user has to connect it (design/mock/index.html:870 `cBtn` on `off` and `stale`).
    /// A card that is reconnecting or connecting has an attempt running and no button. Connect,
    /// "Try again" after a connect that failed, and the Bluetooth settings after a connect this
    /// system refused (`cBtn`, New features, approved 2026-12-05).
    pub fn action(&self) -> Option<CardAction> {
        if matches!(self.via, Via::Usb(_)) || !self.standing.needs_the_user() {
            return None;
        }
        match self.request {
            // An attempt is running: no button (`fView` draws the card as reconnecting).
            Some(LinkRequest::Connecting | LinkRequest::Disconnecting) => None,
            Some(LinkRequest::ConnectFailed) => Some(CardAction::TryAgain),
            Some(
                LinkRequest::BluetoothOff
                | LinkRequest::NoAdapter
                | LinkRequest::NotOnSystem
                | LinkRequest::AudioOnly,
            ) => Some(CardAction::OpenBluetoothSettings),
            // `cBtn` keeps Connect after Bluetooth was not allowed; the page's banner says why
            // (gap G119). So it is while the Bluetooth service does not run.
            Some(
                LinkRequest::DisconnectFailed
                | LinkRequest::Disconnected
                | LinkRequest::NotAllowed
                | LinkRequest::ServiceGone,
            )
            | None => Some(CardAction::Connect),
        }
    }
}

impl Card {
    /// [`Card::action`] on a system with no settings panel to open (G56): "Try again" stands in
    /// for "Open Bluetooth settings" after Bluetooth was off or missing (gap G111), and a card
    /// that this system cannot connect has no button.
    pub fn action_without_settings(&self) -> Option<CardAction> {
        match self.action()? {
            CardAction::OpenBluetoothSettings => match self.request {
                Some(LinkRequest::BluetoothOff | LinkRequest::NoAdapter) => {
                    Some(CardAction::TryAgain)
                }
                Some(
                    LinkRequest::NotOnSystem
                    | LinkRequest::AudioOnly
                    | LinkRequest::NotAllowed
                    | LinkRequest::ServiceGone
                    | LinkRequest::Connecting
                    | LinkRequest::Disconnecting
                    | LinkRequest::ConnectFailed
                    | LinkRequest::DisconnectFailed
                    | LinkRequest::Disconnected,
                )
                | None => None,
            },
            other @ (CardAction::Connect | CardAction::TryAgain) => Some(other),
        }
    }
}

/// The button on a card that is not connected (design/mock/index.html `cBtn`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    /// "Connect" (`.btn.primary`).
    Connect,
    /// "Try again" after a connect that failed (`.btn.primary`).
    TryAgain,
    /// "Open Bluetooth settings": this system cannot connect it, or Bluetooth is off.
    OpenBluetoothSettings,
}

impl CardAction {
    /// The button's words.
    pub fn label(self) -> &'static str {
        match self {
            CardAction::Connect => "Connect",
            CardAction::TryAgain => "Try again",
            CardAction::OpenBluetoothSettings => "Open Bluetooth settings",
        }
    }
}

/// A titled block of the Home page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Connected devices.
    Connected,
    /// Not-connected devices.
    NotConnected,
}

impl Group {
    /// The group title (design/mock/index.html:599-601).
    pub fn title(self) -> &'static str {
        match self {
            Group::Connected => "Connected",
            Group::NotConnected => "Not connected",
        }
    }
}

/// What the Home page shows.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeView {
    /// "1 connected · 1 link lost": only the non-zero parts (`head_line`); empty with no
    /// devices, where the first-run state is drawn instead (design/mock/index.html `headLine()`).
    pub head: String,
    /// Cards of devices whose link is up now.
    pub connected: Vec<Card>,
    /// Cards of devices whose link is not up: Lost first, then Reconnecting and Connecting, then
    /// Not connected. A Lost or Reconnecting card keeps its dated values and bars.
    pub not_connected: Vec<Card>,
    /// Why the Bluetooth stack could not start (G8), when it could not. Set by the app, which
    /// owns the boot result, with [`HomeView::with_boot_error`].
    pub boot_error: Option<String>,
    /// The headsets whose sound is in call quality now, and what their cards say
    /// ([`HomeView::with_calls`]).
    pub calls: BTreeMap<DeviceId, Call>,
}

impl HomeView {
    /// The same page with the boot error (G8: the `ApiError` text).
    #[must_use]
    pub fn with_boot_error(mut self, error: Option<String>) -> Self {
        self.boot_error = error;
        self
    }

    /// The same page with the headsets with a USB dongle (gap G152), each after the Bluetooth devices
    /// of its group, and counted.
    #[must_use]
    pub fn with_headsets(mut self, headsets: &[HeadsetSnapshot], now: &Now) -> Self {
        if headsets.is_empty() {
            return self;
        }
        let first = self
            .connected
            .len()
            .saturating_add(self.not_connected.len());
        for (position, s) in (first..).zip(headsets) {
            let card = headset::card(s, position, now);
            if card.standing.is_up() {
                self.connected.push(card);
            } else {
                self.not_connected.push(card);
            }
        }
        self.counted()
    }

    /// The same page with the mice and keyboards on USB, each after the other devices of its group, and
    /// counted. `read` says how the last reading of a device's settings ended.
    #[must_use]
    pub fn with_inputs<'a>(
        mut self,
        inputs: &[Shown],
        read: impl Fn(DeviceId) -> ReadEnd<'a>,
        now: &Now,
    ) -> Self {
        if inputs.is_empty() {
            return self;
        }
        let first = self
            .connected
            .len()
            .saturating_add(self.not_connected.len());
        for (position, s) in (first..).zip(inputs) {
            let card = input::card(s, read(s.peripheral.id), position, now);
            if card.standing.is_up() {
                self.connected.push(card);
            } else {
                self.not_connected.push(card);
            }
        }
        self.counted()
    }

    /// Counts every card again.
    fn counted(mut self) -> Self {
        let cards = self.connected.iter().chain(&self.not_connected);
        self.head = head_line(&cards.map(|c| c.standing).collect::<Vec<_>>());
        self
    }

    /// The note of each card whose earbuds may ring after a stop that could not be sent
    /// (`AppCore::find_note`), in place of what the snapshot alone says.
    #[must_use]
    pub fn with_find_notes(mut self, note: impl Fn(DeviceId) -> Option<&'static str>) -> Self {
        for card in &mut self.connected {
            if let Some(note) = note(card.id) {
                note.clone_into(&mut card.mode_line);
            }
        }
        self
    }

    /// The same page with each card's connect or disconnect asked for here (`request`). A card
    /// waiting for its connect draws a short "Reconnecting…" and no old batteries; one whose
    /// connect failed says "Could not connect" (design/mock/index.html `freshness` and `mini`,
    /// New features, approved 2026-12-05).
    #[must_use]
    pub fn with_link_requests(mut self, request: impl Fn(DeviceId) -> Option<LinkRequest>) -> Self {
        for card in self.connected.iter_mut().chain(&mut self.not_connected) {
            card.request = request(card.id);
            if card.standing.is_up() {
                continue;
            }
            match card.request {
                Some(LinkRequest::Connecting) => {
                    card.fresh = FreshLine {
                        kind: FreshKind::Stale,
                        text: "Reconnecting\u{2026}".to_owned(),
                    };
                    card.batteries.clear();
                    card.loading = false;
                }
                // `fView` draws a refused or failed connect as `off`, which has no batteries
                // (:870): the card keeps no undated value.
                Some(LinkRequest::ConnectFailed) if card.standing.needs_the_user() => {
                    card.fresh = FreshLine {
                        kind: FreshKind::Stale,
                        text: "Could not connect".to_owned(),
                    };
                    card.batteries.clear();
                }
                Some(
                    LinkRequest::BluetoothOff
                    | LinkRequest::NoAdapter
                    | LinkRequest::NotOnSystem
                    | LinkRequest::AudioOnly
                    | LinkRequest::NotAllowed
                    | LinkRequest::ServiceGone,
                ) if card.standing.needs_the_user() => {
                    card.batteries.clear();
                }
                Some(
                    LinkRequest::ConnectFailed
                    | LinkRequest::Disconnecting
                    | LinkRequest::BluetoothOff
                    | LinkRequest::NoAdapter
                    | LinkRequest::NotOnSystem
                    | LinkRequest::AudioOnly
                    | LinkRequest::NotAllowed
                    | LinkRequest::ServiceGone
                    | LinkRequest::DisconnectFailed
                    | LinkRequest::Disconnected,
                )
                | None => {}
            }
        }
        self
    }

    /// Whether there is nothing to list: no recognised device and so no cards. The
    /// first-run state is drawn for it (P0-6), but only once the manager has listed devices: while
    /// it starts, or after it failed, an empty list is not known.
    pub fn is_first_run(&self) -> bool {
        self.connected.is_empty() && self.not_connected.is_empty()
    }

    /// The same page with what the card of each headset in call quality says.
    #[must_use]
    pub fn with_calls(mut self, calls: impl Iterator<Item = (DeviceId, Call)>) -> Self {
        self.calls = calls.collect();
        self
    }

    /// The groups to draw, in order. An empty group and its title are hidden (G9).
    pub fn visible_groups(&self) -> Vec<Group> {
        [
            (Group::Connected, self.connected.is_empty()),
            (Group::NotConnected, self.not_connected.is_empty()),
        ]
        .into_iter()
        .filter_map(|(group, empty)| (!empty).then_some(group))
        .collect()
    }
}

/// The devices that are listed, each with its position among them (the position fixes its tone,
/// plan call 7). Only recognised devices count (plan call 8), and those tried by their name
/// ([`DeviceSnapshot::listed`]).
pub(crate) fn recognised(devices: &[DeviceSnapshot]) -> Vec<(usize, &DeviceSnapshot)> {
    devices.iter().filter(|d| d.listed()).enumerate().collect()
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

/// Where a device stands on the link right now, for grouping, sorting and the head line (UX review
/// P0-2, design/mock/index.html `linkUp()`, `downRank()` and `headLine()`, commit 49b3c2b). One
/// match over [`LinkView`] decides all four, so Home and the sidebar cannot disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The link is up: Live, Snapshot, Earlier, `NoValues` or Busy.
    Up,
    /// The link is up but the device stopped answering. Still Connected: the link is up.
    NotResponding,
    /// The link dropped and nothing reconnects it.
    Lost,
    /// A reconnect is running, or a connection attempt over values kept from an earlier link (G41).
    Reconnecting,
    /// A first connection attempt, with no values kept.
    Connecting,
    /// Not connected.
    NotConnected,
}

impl Standing {
    /// Whether the link is up now: the device is listed under Connected.
    pub fn is_up(self) -> bool {
        match self {
            Standing::Up | Standing::NotResponding => true,
            Standing::Lost
            | Standing::Reconnecting
            | Standing::Connecting
            | Standing::NotConnected => false,
        }
    }

    /// The place in the Not connected group: Lost first, then Reconnecting and Connecting, then
    /// Not connected. A device whose link is up has rank 0 and is never sorted.
    pub fn rank(self) -> u8 {
        match self {
            Standing::Up | Standing::NotResponding | Standing::Lost => 0,
            Standing::Reconnecting | Standing::Connecting => 1,
            Standing::NotConnected => 2,
        }
    }

    /// Whether the user has to connect the device themselves: a Bluetooth settings hand-off is
    /// offered (P0-3). No attempt is running, so nothing here claims one is.
    pub fn needs_the_user(self) -> bool {
        match self {
            Standing::Lost | Standing::NotConnected => true,
            Standing::Up
            | Standing::NotResponding
            | Standing::Reconnecting
            | Standing::Connecting => false,
        }
    }
}

/// The standing of a link (see [`Standing`]).
pub(super) fn standing(link: &LinkView) -> Standing {
    match link {
        LinkView::Live { .. }
        | LinkView::Snapshot { .. }
        | LinkView::Earlier { .. }
        | LinkView::NoValues
        | LinkView::Busy => Standing::Up,
        LinkView::NotResponding { .. } => Standing::NotResponding,
        LinkView::Lost { .. } => Standing::Lost,
        LinkView::Reconnecting { .. } | LinkView::Connecting { earlier: Some(_) } => {
            Standing::Reconnecting
        }
        LinkView::Connecting { earlier: None } => Standing::Connecting,
        LinkView::NotConnected { .. } => Standing::NotConnected,
    }
}

/// The Home head line from the standing of every listed device: only the non-zero parts, the
/// problems named apart from plain "not connected", a device counted once. "4 connected · 1 link
/// lost · 1 not connected", "2 connected", "3 connected (1 not responding)"; never "0 not
/// connected". Empty for no devices (design/mock/index.html `headLine()`).
pub(super) fn head_line(standings: &[Standing]) -> String {
    let count = |want: Standing| standings.iter().filter(|s| **s == want).count();
    let up = standings.iter().filter(|s| s.is_up()).count();
    let silent = count(Standing::NotResponding);
    let connected = if silent > 0 {
        format!("{up} connected ({silent} not responding)")
    } else {
        format!("{up} connected")
    };
    [
        (up, connected),
        (
            count(Standing::Lost),
            format!("{} link lost", count(Standing::Lost)),
        ),
        (
            count(Standing::Reconnecting),
            format!("{} reconnecting", count(Standing::Reconnecting)),
        ),
        (
            count(Standing::Connecting),
            format!("{} connecting", count(Standing::Connecting)),
        ),
        (
            count(Standing::NotConnected),
            format!("{} not connected", count(Standing::NotConnected)),
        ),
    ]
    .into_iter()
    .filter_map(|(n, text)| (n > 0).then_some(text))
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

/// Whether the device is drawn live: its link says so ([`is_live`]), or it is a Galaxy device in
/// a state that replaces its settings on a link that is up (mock :654, the link "unsupported").
pub(super) fn is_live_for(snapshot: &DeviceSnapshot, link: &LinkView) -> bool {
    is_live(link) || galaxy_home::undimmed(snapshot)
}

/// The standing of the device on the link it is drawn with ([`Standing`]).
pub(super) fn device_standing(snapshot: &DeviceSnapshot) -> Standing {
    standing(&link_view(snapshot))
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
    // A Galaxy device is answered before `generic_pages`: its screens draw the settings, and a
    // Sony v2 card keeps its empty line (no mock draws its mode).
    if is_galaxy(snapshot) {
        return galaxy_home::mode_line(snapshot);
    }
    // The app has no mode control for this model, and `listening` holds a reason written for the
    // generic snapshot, not a fact the card should state.
    if !generic_pages(snapshot) {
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
    let loading = !matches!(link, LinkView::NotConnected { .. }) && first_read(snapshot, now);
    // design/mock/index.html:718 (owner, 2026-12-01): a device that is not connected shows no
    // battery bars, only the status line.
    let all = if matches!(link, LinkView::NotConnected { .. }) {
        Vec::new()
    } else {
        galaxy_home::card_batteries(snapshot, batteries(snapshot))
    };
    let several_parts = all.len() > 1;
    Card {
        id: snapshot.id,
        name: display_name(snapshot),
        mode_line: mode_line(snapshot),
        batteries: if loading {
            all
        } else {
            without_unknown_case(snapshot.parts, all)
        },
        several_parts,
        fresh,
        off: !live,
        tone: tone(tone_family(snapshot), position, live),
        loading,
        standing: device_standing(snapshot),
        request: None,
        via: Via::Bluetooth,
    }
}

/// The mini batteries of a card without the case when it does not report (design/mock/index.html
/// `mini()`, commit 49b3c2b, NOTES.md "Unknown parts"): nothing is shown as a value, and Needs
/// attention already says "case: battery not reported". Only for a device with several parts; a
/// lone unknown part stays, as "Battery —". The case is found by its part, not by its label.
fn without_unknown_case(parts: &[Part], views: Vec<BatteryView>) -> Vec<BatteryView> {
    let several = views.len() > 1;
    parts
        .iter()
        .zip(views)
        .filter(|(part, view)| !(several && **part == Part::Case && view.percent.is_none()))
        .map(|(_, view)| view)
        .collect()
}

/// The Home page for `devices`.
pub fn home(devices: &[DeviceSnapshot], now: &Now) -> HomeView {
    let listed = recognised(devices);
    let snapshots: Vec<&DeviceSnapshot> = listed.iter().map(|(_, d)| *d).collect();
    let standings: Vec<Standing> = snapshots.iter().map(|d| device_standing(d)).collect();
    let (mut connected, mut not_connected) = (Vec::new(), Vec::new());
    for (position, snapshot) in listed {
        let card = card(snapshot, position, now);
        if card.standing.is_up() {
            connected.push(card);
        } else {
            not_connected.push(card);
        }
    }
    // Stable: devices of one rank keep the manager's order, and each keeps the tone of its
    // position in the whole list.
    not_connected.sort_by_key(|c| c.standing.rank());
    HomeView {
        head: head_line(&standings),
        connected,
        not_connected,
        boot_error: None,
        calls: BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use dc_api::{ListeningMode, Silence};
    use dc_core::{DeviceId, Freshness, LinkState, Reading, WriteState};

    use super::*;
    use crate::theme::tokens::tone_for;
    use crate::view::fixtures::{
        at, commute_buds, gym_buds, live_at, lost, now, percent, setting, studio_cans,
    };
    use crate::view::notices::attention;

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
        // derived-doc: design/mock/index.html `headLine()`, commit 49b3c2b (UX review P0-2): only
        // the non-zero parts, "never 0 not connected". Replaces design/mock/index.html:598 of
        // commit 2428585 (`${live.length} connected · ${off.length} not connected`).
        assert_eq!(home(&[studio_cans(72)], &now()).head, "1 connected");
        let devices = vec![studio_cans(72), commute_buds(), gym_buds()];
        assert_eq!(
            home(&devices, &now()).head,
            "2 connected \u{b7} 1 not connected"
        );
    }

    #[test]
    fn the_head_line_names_each_problem_once() {
        // derived-doc: design/mock/index.html `headLine()`, commit 49b3c2b, and NOTES.md
        // "Sidebar groups": "4 connected · 1 link lost · 1 not connected", "2 connected",
        // "3 connected (1 not responding)".
        use Standing::{Connecting, Lost, NotConnected, NotResponding, Reconnecting, Up};
        let head = |s: &[Standing]| head_line(s);
        assert_eq!(
            head(&[Up, Up, Up, Up, Lost, NotConnected]),
            "4 connected \u{b7} 1 link lost \u{b7} 1 not connected"
        );
        assert_eq!(head(&[Up, Up]), "2 connected");
        assert_eq!(
            head(&[Up, Up, NotResponding]),
            "3 connected (1 not responding)"
        );
        assert_eq!(
            head(&[Lost, Reconnecting, Connecting, NotConnected]),
            "1 link lost \u{b7} 1 reconnecting \u{b7} 1 connecting \u{b7} 1 not connected"
        );
        assert_eq!(head(&[Lost]), "1 link lost", "no 0 connected");
        assert_eq!(head(&[]), "");
    }

    #[test]
    fn a_lost_link_is_counted_under_link_lost_not_connected() {
        // derived-doc: docs/reviews/2026-12-01-ux-review.md P0-2, the screenshot
        // `galaxy_home_stale_dark.png` read "1 connected · 0 not connected" over a "Link lost" card.
        let h = home(&[lost(studio_cans(72))], &now());
        assert_eq!(h.head, "1 link lost");
        assert_eq!(h.connected, []);
        assert_eq!(h.not_connected.len(), 1);
    }

    #[test]
    fn not_connected_cards_sort_lost_then_reconnecting_then_not_connected() {
        // derived-doc: design/mock/index.html `downRank()`, commit 49b3c2b; NOTES.md "Sidebar
        // groups". Each card keeps its tone by position in the whole list.
        let mut connecting = studio_cans(72);
        connecting.link = LinkState::Connecting;
        connecting.make_stale(at("2026-11-25T14:29:00Z"));
        let devices = vec![
            gym_buds(),
            reconnecting(studio_cans(72)),
            lost(commute_buds()),
            connecting,
        ]
        .into_boxed_slice();
        let h = home(&devices, &now());
        let standings: Vec<Standing> = h.not_connected.iter().map(|c| c.standing).collect();
        assert_eq!(
            standings,
            [
                Standing::Lost,
                Standing::Reconnecting,
                Standing::Reconnecting,
                Standing::NotConnected
            ]
        );
        assert_eq!(h.not_connected[0].name, "Commute Buds");
        assert_eq!(h.not_connected[3].name, "Gym Buds");
    }

    #[test]
    fn not_responding_stays_connected_because_the_link_is_up() {
        // derived-doc: design/mock/index.html `linkUp()`, commit 49b3c2b; NOTES.md "Not responding
        // stays in Connected because the link is up".
        let mut s = studio_cans(72);
        s.silence = Silence::Silent {
            last_frame: at("2026-11-25T14:29:00Z"),
        };
        let h = home(&[crate::core::drawn(&s)], &now());
        assert_eq!(h.connected.len(), 1);
        assert_eq!(h.head, "1 connected (1 not responding)");
    }

    #[test]
    fn only_lost_and_not_connected_cards_offer_connect() {
        // derived-doc: design/mock/index.html:870 `cBtn` on `off` and `stale` only (New features,
        // approved 2026-12-05); NOTES.md P0-3 "Reconnecting and Connecting have no button".
        let h = home(
            &vec![
                studio_cans(72),
                lost(commute_buds()),
                reconnecting(studio_cans(72)),
                gym_buds(),
            ]
            .into_boxed_slice(),
            &now(),
        );
        let offers: Vec<(Standing, Option<CardAction>)> = h
            .connected
            .iter()
            .chain(&h.not_connected)
            .map(|c| (c.standing, c.action()))
            .collect();
        assert_eq!(
            offers,
            [
                (Standing::Up, None),
                (Standing::Lost, Some(CardAction::Connect)),
                (Standing::Reconnecting, None),
                (Standing::NotConnected, Some(CardAction::Connect))
            ]
        );
    }

    #[test]
    fn a_card_follows_its_connect_request() {
        // derived-doc: design/mock/index.html `cBtn`, `freshness` ("Reconnecting…", "Could not
        // connect") and `mini` (no batteries while connecting, nor for `off`, which `fView`
        // makes of a failed or refused connect), New features, approved 2026-12-05.
        let cards = |request: Option<LinkRequest>| {
            let h =
                home(&[lost(commute_buds()), gym_buds()], &now()).with_link_requests(|_| request);
            h.not_connected
                .iter()
                .map(|c| (c.action(), c.fresh.text.clone(), c.batteries.is_empty()))
                .collect::<Vec<_>>()
        };
        let waiting = cards(Some(LinkRequest::Connecting));
        assert!(
            waiting
                .iter()
                .all(|(a, t, b)| a.is_none() && t == "Reconnecting\u{2026}" && *b)
        );
        let failed = cards(Some(LinkRequest::ConnectFailed));
        assert!(
            failed
                .iter()
                .all(|(a, t, b)| *a == Some(CardAction::TryAgain)
                    && t == "Could not connect"
                    && *b)
        );
        for refused in [
            LinkRequest::BluetoothOff,
            LinkRequest::NoAdapter,
            LinkRequest::NotOnSystem,
            LinkRequest::AudioOnly,
        ] {
            assert!(
                cards(Some(refused))
                    .iter()
                    .all(|(a, _, b)| *a == Some(CardAction::OpenBluetoothSettings) && *b)
            );
        }
        // G56 and G111: with no settings panel, "Try again" stands in after Bluetooth was off or
        // missing; a system that cannot connect has no button.
        let without = |request: LinkRequest| {
            home(&[gym_buds()], &now())
                .with_link_requests(|_| Some(request))
                .not_connected
                .iter()
                .map(Card::action_without_settings)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            without(LinkRequest::BluetoothOff),
            [Some(CardAction::TryAgain)]
        );
        assert_eq!(
            without(LinkRequest::NoAdapter),
            [Some(CardAction::TryAgain)]
        );
        assert_eq!(without(LinkRequest::NotOnSystem), [None]);
        assert_eq!(without(LinkRequest::AudioOnly), [None]);
        // G119: after Bluetooth was not allowed the card keeps Connect (`cBtn`) and no old
        // batteries; the page's banner says why.
        assert!(
            cards(Some(LinkRequest::NotAllowed))
                .iter()
                .all(|(a, _, b)| *a == Some(CardAction::Connect) && *b)
        );
        assert_eq!(
            without(LinkRequest::NotAllowed),
            [Some(CardAction::Connect)]
        );
        assert_eq!(
            without(LinkRequest::ConnectFailed),
            [Some(CardAction::TryAgain)]
        );
        let plain = cards(None);
        assert!(
            plain
                .iter()
                .all(|(a, t, _)| *a == Some(CardAction::Connect) && t != "Could not connect")
        );
    }

    #[test]
    fn cards_group_by_link_and_go_grey_when_not_live() {
        // derived-doc: design/mock/index.html `linkUp()` and `groups()`, commit 49b3c2b (UX review
        // P0-2: Lost and Reconnecting are Not connected, sorted Lost first), NOTES.md ("a device
        // that is not live drops to grey"); tones by position (plan call 7).
        let devices = vec![
            studio_cans(72),
            lost(commute_buds()),
            gym_buds(),
            reconnecting(studio_cans(72)),
        ]
        .into_boxed_slice();
        let h = home(&devices, &now());
        assert_eq!(h.connected.len(), 1);
        assert_eq!(h.not_connected.len(), 3);
        assert!(!h.connected[0].off);
        assert_eq!(h.connected[0].tone, tone_for(0));
        assert!(h.not_connected.iter().all(|c| c.off));
        assert!(h.not_connected.iter().all(|c| c.tone == OFF_TONE));
        assert_eq!(h.not_connected[0].name, "Commute Buds", "Lost first");
        assert_eq!(h.not_connected[2].name, "Gym Buds", "Not connected last");
    }

    #[test]
    fn card_lines() {
        // derived-doc: design/mock/index.html:589, commit 2428585 (mode name), :539/:542/:544 (short freshness).
        let devices = vec![studio_cans(72), lost(commute_buds()), gym_buds()];
        let h = home(&devices, &now());
        assert_eq!(h.connected[0].mode_line, "Noise Cancelling");
        assert_eq!(h.connected[0].fresh.text, "Connected");
        // The last known mode of a device that dropped is shown on a grey card.
        assert_eq!(h.not_connected[0].mode_line, "Ambient Sound");
        assert_eq!(h.not_connected[0].fresh.text, "Link lost 14:29");
        assert_eq!(h.not_connected[1].fresh.text, "Last seen yesterday, 19:05");
    }

    // derived-doc: design/mock/index.html:543 (the Reconnecting line), commit 2428585; G41: a card
    // connecting over kept values draws that full line (no short form), grey, with its batteries
    // old and not charging. It stays in Not connected and raises no lost-link alert.
    #[test]
    fn a_card_connecting_over_old_values_says_reconnecting_and_draws_batteries_old() {
        use crate::view::device::{FreshKind, Level};
        let mut s = lost(studio_cans(72));
        s.link = LinkState::Connecting;
        let h = home(std::slice::from_ref(&s), &now());
        assert_eq!(h.connected, []);
        assert_eq!(attention(&[s], &now()).rows(), []);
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

    // derived-doc: design/mock/index.html:718 (see above), another Galaxy model. Every Galaxy
    // model has a session, so its card is the same as the Buds Pro's (it was a model with no
    // session, `SettingsSupport::NotSupported`, before).
    #[test]
    fn a_not_connected_card_of_another_galaxy_model_draws_no_battery_pills() {
        let mut s = crate::view::fixtures::gym_buds();
        s.model = Some("Galaxy Buds2");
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
        let drawn = [crate::core::drawn(&s)];
        let h = home(&drawn, &now());
        let card = &h.connected[0];
        assert_eq!(card.fresh.text, "Not responding… · values from 14:29");
        assert_eq!(card.fresh.kind, FreshKind::Stale);
        assert_eq!(attention(&drawn, &now()).rows().len(), 1);
        let mut real = lost(studio_cans(72));
        real.link = LinkState::Reconnecting { lost_at: last };
        let h = home(&[crate::core::drawn(&real)], &now());
        assert_eq!(
            h.not_connected[0].fresh.text,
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
        // derived-doc: NOTES.md, "Unknown battery shows — with not reported, never 0%": the device
        // page's hero still has the case, as an unknown value.
        let hero = batteries(&commute_buds());
        assert_eq!(hero[2].percent, None);
        assert_eq!(hero[2].note.as_deref(), Some("not reported"));
    }

    #[test]
    fn a_card_leaves_an_unknown_case_out_and_keeps_the_letters() {
        // derived-doc: design/mock/index.html `mini()`, commit 49b3c2b, and NOTES.md "Unknown
        // parts on cards and the tray": "the mini battery row leaves the case out; Needs
        // attention already says case: battery not reported. Nothing is shown as a value."
        let buds = [commute_buds()];
        let h = home(&buds, &now());
        let card = &h.connected[0];
        let labels: Vec<&str> = card.batteries.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["Left", "Right"]);
        assert!(card.several_parts, "two pills keep their L and R");
        let notice = &attention(&buds, &now()).rows()[0];
        assert_eq!(notice.title, "Commute Buds case: battery not reported");
    }

    #[test]
    fn a_card_keeps_an_unknown_bud_as_an_unknown_value() {
        // derived-doc: the same mock rule: "Unknown bud (L or R): a muted R — on the same
        // baseline"; the case that does report stays.
        let mut s = commute_buds();
        s.battery[1].reading = Reading::Error(ReadError::NotReported);
        s.battery[2].reading = Reading::Value {
            value: percent(82, Some(false)),
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        let h = home(&[s], &now());
        let card = &h.connected[0];
        let seen: Vec<(&str, Option<u8>)> = card
            .batteries
            .iter()
            .map(|b| (b.label.as_str(), b.percent))
            .collect();
        assert_eq!(
            seen,
            [("Left", Some(64)), ("Right", None), ("Case", Some(82))]
        );
    }

    #[test]
    fn a_lone_unknown_part_stays_on_the_card() {
        // derived-doc: the same mock rule: "or a single unknown part: Battery —". Only the case
        // of a device with several parts is left out.
        let mut s = studio_cans(72);
        s.battery[0].reading = Reading::Error(ReadError::NotReported);
        let h = home(&[s], &now());
        let card = &h.connected[0];
        assert_eq!(card.batteries.len(), 1);
        assert_eq!(card.batteries[0].percent, None);
        assert!(!card.several_parts);
    }

    #[test]
    fn unrecognised_devices_are_not_listed() {
        // derived-doc: plan call 8 (`snapshot.model.is_some()`).
        let devices = [phone(), studio_cans(72)];
        let h = home(&devices, &now());
        assert_eq!(h.head, "1 connected");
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
        assert_eq!(home(&[], &now()).head, "", "no devices, no count line");
        let all = home(&[studio_cans(12), gym_buds()], &now());
        assert_eq!(
            all.visible_groups(),
            [Group::Connected, Group::NotConnected],
            "what needs attention is behind the bell (NOTES.md \"Notifications button\")"
        );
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
}
