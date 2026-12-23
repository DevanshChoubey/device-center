//! The sidebar: the Home badge and one row per device (design/mock/index.html:767-798).

use dc_api::DeviceSnapshot;
use dc_api::headsets::HeadsetSnapshot;
use dc_api::input_devices::InputSnapshot;
use dc_core::DeviceId;
use egui::Color32;

use crate::paint::svg::Art;

use super::device::LinkView;
use super::device::{
    BatteryView, Level, Scope, art_of, batteries, display_name, fresh_line, link_view_for,
};
use super::galaxy::home as galaxy_home;
use super::galaxy::{GalaxyStatus, status, tone_family};
use super::headset::{self, Ask};
use super::home::{alerts, device_standing, is_live_for, mode_line, recognised, tone};
use super::input::{self, ReadEnd};
use super::loading::first_read;
use super::time::{Now, at_phrase};

/// The colour of a battery ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingColor {
    /// Above 30%.
    Green,
    /// 30% or less.
    Orange,
    /// 15% or less.
    Red,
    /// The device is not live, or its lowest part is an old value.
    Grey,
}

/// The battery ring around a device's icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingView {
    /// The lowest known part's charge, or `None` when no part is known. Never 0 for unknown.
    pub percent: Option<u8>,
    /// Its colour.
    pub color: RingColor,
    /// No part is known: the track is dashed and has no arc (design/mock/index.html:772, :774, commit 2428585).
    pub dashed: bool,
}

/// The one status line of a sidebar row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavSub {
    /// A current charge and what the device is set to: "72% · Noise Cancelling".
    Status {
        /// The lowest current part, `None` when none is current (drawn as a dash).
        percent: Option<u8>,
        /// The mode, or why there is none.
        what: String,
    },
    /// Only the charge, in bold: "72%", the device's own word, or a dash.
    Battery(String),
    /// An orange line: the link dropped, or the values are old.
    Warn(String),
    /// A line for a device that is not connected: "Last seen …".
    Seen(String),
    /// The charge is being read: a block where the charge goes, then `what` after " · "
    /// (design/mock/index.html:915, commit c447411: a 24x9 block, then " · Connecting…").
    Reading {
        /// What follows the block: "Connecting…" while the link comes up.
        what: String,
    },
}

/// The line of a Galaxy device that was never read on this run (design/mock/index.html:845).
const UNREAD_SUB: &str = "Not connected \u{b7} not read yet";

/// The unknown charge in a sidebar row (design/mock/index.html:782, commit 2428585).
const UNKNOWN_PERCENT: &str = "—";

impl NavSub {
    /// The text of the line.
    pub fn text(&self) -> String {
        let (lead, rest) = self.parts();
        format!("{}{rest}", lead.unwrap_or_default())
    }

    /// The line as the mock sets it: the charge in `<b>` (`lead`, "72%" or "—") and the rest of
    /// the line, with its " · " (design/mock/index.html:786). A warning or last-seen line has no
    /// `lead`.
    pub fn parts(&self) -> (Option<String>, String) {
        match self {
            NavSub::Status { percent, what } => {
                let shown = percent.map_or_else(|| UNKNOWN_PERCENT.to_owned(), |p| format!("{p}%"));
                if what.is_empty() {
                    (Some(shown), String::new())
                } else {
                    // design/mock/index.html:786
                    (Some(shown), format!(" · {what}"))
                }
            }
            NavSub::Battery(charge) => (Some(charge.clone()), String::new()),
            NavSub::Warn(text) | NavSub::Seen(text) => (None, text.clone()),
            // The block is drawn where the lead goes (and spoken as "Battery: not read yet").
            NavSub::Reading { what } => (None, format!(" · {what}")),
        }
    }
}

/// One device in the sidebar.
#[derive(Debug, Clone, PartialEq)]
pub struct NavItem {
    /// The device.
    pub id: DeviceId,
    /// The name it is listed by.
    pub name: String,
    /// The status line.
    pub sub: NavSub,
    /// The device's drawing in the chip (G21).
    pub art: Art,
    /// The battery ring.
    pub ring: RingView,
    /// The green bolt: a live device that says it is charging.
    pub charging: bool,
    /// The device is not live: the row is dimmed (`.nav-item.dim`).
    pub dim: bool,
    /// The chip's tone: its own when live, grey when not.
    pub tone: Color32,
}

/// The sidebar.
#[derive(Debug, Clone, PartialEq)]
pub struct Nav {
    /// Devices whose link is up now.
    pub connected: Vec<NavItem>,
    /// Devices whose link is not up (lost, reconnecting, connecting, not connected), in that order.
    pub not_connected: Vec<NavItem>,
    /// The Needs attention count on Home. The same list as the Home page's.
    pub badge: usize,
    /// How many devices have a low battery now: the badge on Batteries, that page's count.
    pub low: usize,
}

impl Nav {
    /// With `low` devices whose battery is low (`AppCore::batteries_page`).
    #[must_use]
    pub fn with_low(mut self, low: usize) -> Self {
        self.low = low;
        self
    }

    /// The note of each device whose earbuds may ring after a stop that could not be sent
    /// (`AppCore::find_note`), in place of what the snapshot alone says.
    #[must_use]
    pub fn with_find_notes(mut self, note: impl Fn(DeviceId) -> Option<&'static str>) -> Self {
        for item in &mut self.connected {
            if let (NavSub::Status { what, .. }, Some(note)) = (&mut item.sub, note(item.id)) {
                note.clone_into(what);
            }
        }
        self
    }

    /// The same sidebar with the headsets with a USB dongle (gap G152), each after the Bluetooth
    /// devices of its group.
    #[must_use]
    pub fn with_headsets<'a>(
        mut self,
        headsets: &[HeadsetSnapshot],
        ask: impl Fn(DeviceId) -> Ask<'a>,
        now: &Now,
    ) -> Self {
        let first = self
            .connected
            .len()
            .saturating_add(self.not_connected.len());
        for (position, s) in (first..).zip(headsets) {
            self.badge = self
                .badge
                .saturating_add(headset::alerts(s, ask(s.peripheral.id), now).len());
            let row = headset::nav_item(s, position, now);
            if headset::is_live(s) {
                self.connected.push(row);
            } else {
                self.not_connected.push(row);
            }
        }
        self
    }
}

impl Nav {
    /// The same sidebar with the mice and keyboards on USB, each after the other devices of its group.
    /// `read` says how the last reading of a device's settings ended.
    #[must_use]
    pub fn with_inputs<'a>(
        mut self,
        inputs: &[&InputSnapshot],
        read: impl Fn(DeviceId) -> ReadEnd<'a>,
        now: &Now,
    ) -> Self {
        let first = self
            .connected
            .len()
            .saturating_add(self.not_connected.len());
        for (position, s) in (first..).zip(inputs) {
            self.badge = self.badge.saturating_add(input::alerts(s, now).len());
            let row = input::nav_item(s, read(s.peripheral.id), position, now);
            if input::is_live(s) {
                self.connected.push(row);
            } else {
                self.not_connected.push(row);
            }
        }
        self
    }
}

/// The lowest known part: the one the ring and the status line report.
fn lowest(parts: &[BatteryView]) -> Option<&BatteryView> {
    parts
        .iter()
        .filter(|p| p.percent.is_some())
        .min_by_key(|p| p.percent)
}

/// The lowest part whose value is current (not from before a drop).
fn lowest_current(parts: &[BatteryView]) -> Option<&BatteryView> {
    parts
        .iter()
        .filter(|p| p.percent.is_some() && p.level != Level::Old)
        .min_by_key(|p| p.percent)
}

/// design/mock/index.html:767-776: the lowest known part; dashed when none is known; grey when
/// not live; green, orange at 30% or less, red at 15% or less.
pub(super) fn ring(parts: &[BatteryView], live: bool) -> RingView {
    let Some(part) = lowest(parts) else {
        return RingView {
            percent: None,
            color: RingColor::Grey,
            dashed: true,
        };
    };
    let color = if live {
        match part.level {
            Level::Ok => RingColor::Green,
            Level::Mid => RingColor::Orange,
            Level::Low => RingColor::Red,
            Level::Old => RingColor::Grey,
        }
    } else {
        RingColor::Grey
    };
    RingView {
        percent: part.percent,
        color,
        dashed: false,
    }
}

/// The line of a row: the mock's skeleton line while every battery part is still being read
/// (`reading(d)`, design/mock/index.html:915), else [`line`].
fn sub(snapshot: &DeviceSnapshot, link: &LinkView, parts: &[BatteryView], now: &Now) -> NavSub {
    match (first_read(snapshot, now), line(snapshot, link, parts, now)) {
        (
            true,
            NavSub::Status {
                percent: None,
                what,
            },
        ) => NavSub::Reading { what },
        (true, NavSub::Seen(what)) if matches!(link, LinkView::Connecting { earlier: None }) => {
            NavSub::Reading { what }
        }
        (
            _,
            plain @ (NavSub::Status { .. }
            | NavSub::Battery(_)
            | NavSub::Warn(_)
            | NavSub::Seen(_)
            | NavSub::Reading { .. }),
        ) => plain,
    }
}

fn line(snapshot: &DeviceSnapshot, link: &LinkView, parts: &[BatteryView], now: &Now) -> NavSub {
    // design/mock/index.html:846: a Galaxy state that replaces the settings is "<charge> · <note>"
    // (:849), also while the link is coming up.
    if galaxy_home::undimmed(snapshot) {
        return NavSub::Status {
            percent: lowest_current(parts).and_then(|p| p.percent),
            what: mode_line(snapshot),
        };
    }
    // design/mock/index.html:845: nothing read since the app started.
    if status(snapshot) == Some(GalaxyStatus::Unread) {
        return NavSub::Seen(UNREAD_SUB.to_owned());
    }
    match *link {
        LinkView::Live { .. } | LinkView::Snapshot { .. } => NavSub::Status {
            // An old part is not a charge to show next to the mode.
            percent: lowest_current(parts).and_then(|p| p.percent),
            what: mode_line(snapshot),
        },
        // Connected, nothing current read: no charge, and the mode line says why.
        LinkView::NoValues | LinkView::Busy => NavSub::Status {
            percent: None,
            what: mode_line(snapshot),
        },
        // G8: values from an earlier link, never a percentage that looks current.
        LinkView::Earlier { .. } => NavSub::Warn(fresh_line(link, now, true).text),
        // design/mock/index.html:786
        LinkView::Lost { at } => NavSub::Warn(format!("Link lost {}", at_phrase(at, now))),
        // design/mock/index.html:854 (`Not responding…`): the link is up and nothing reconnects.
        LinkView::NotResponding { .. } => NavSub::Warn("Not responding…".to_owned()),
        // design/mock/index.html:786 (`Reconnecting…`); G41: a connection attempt over values
        // kept from an earlier link says the same, as the page does.
        LinkView::Reconnecting { .. } | LinkView::Connecting { earlier: Some(_) } => {
            NavSub::Warn("Reconnecting…".to_owned())
        }
        // design/mock/index.html:786 ("Last seen …"), G8 ("Connecting…").
        LinkView::Connecting { earlier: None } | LinkView::NotConnected { .. } => {
            NavSub::Seen(fresh_line(link, now, true).text)
        }
    }
}

fn item(snapshot: &DeviceSnapshot, position: usize, now: &Now) -> NavItem {
    let link = link_view_for(snapshot, Scope::Summary);
    let live = is_live_for(snapshot, &link);
    let parts = batteries(snapshot);
    NavItem {
        id: snapshot.id,
        name: display_name(snapshot),
        sub: sub(snapshot, &link, &parts, now),
        art: art_of(snapshot),
        ring: ring(&parts, live),
        charging: live && parts.iter().any(|p| p.charging),
        dim: !live,
        tone: tone(tone_family(snapshot), position, live),
    }
}

/// The sidebar for `devices`: only recognised devices, tones by position.
pub fn nav(devices: &[DeviceSnapshot], now: &Now) -> Nav {
    let listed = recognised(devices);
    let snapshots: Vec<&DeviceSnapshot> = listed.iter().map(|(_, d)| *d).collect();
    let (mut connected, mut not_connected) = (Vec::new(), Vec::new());
    for (position, snapshot) in listed {
        let row = item(snapshot, position, now);
        let standing = device_standing(snapshot);
        if standing.is_up() {
            connected.push(row);
        } else {
            not_connected.push((standing.rank(), row));
        }
    }
    // Lost first, then Reconnecting and Connecting, then Not connected; stable within a rank.
    not_connected.sort_by_key(|(rank, _)| *rank);
    let not_connected = not_connected.into_iter().map(|(_, row)| row).collect();
    Nav {
        connected,
        not_connected,
        badge: alerts(&snapshots, now).len(),
        low: 0,
    }
}

#[cfg(test)]
mod tests {
    use dc_api::ListeningMode;
    use dc_core::{DeviceId, LinkState, Part, PartReading, Reading, WriteState};

    use super::*;
    use crate::theme::tokens::{OFF_TONE, tone_for};
    use crate::view::fixtures::{
        at, commute_buds, gym_buds, live_at, lost, now, percent, read_at, setting, studio_cans,
    };

    // derived-doc: design/mock/index.html:786, commit 2428585 (`<b>72%</b> · what`).
    #[test]
    fn sub_parts_split_the_bold_charge_from_the_rest() {
        let status = |percent, what: &str| NavSub::Status {
            percent,
            what: what.to_owned(),
        };
        assert_eq!(
            status(Some(72), "Noise Cancelling").parts(),
            (Some("72%".to_owned()), " · Noise Cancelling".to_owned())
        );
        assert_eq!(
            status(None, "Noise Cancelling").parts(),
            (
                Some(UNKNOWN_PERCENT.to_owned()),
                " · Noise Cancelling".to_owned()
            )
        );
        assert_eq!(
            status(Some(5), "").parts(),
            (Some("5%".to_owned()), String::new())
        );
        assert_eq!(
            NavSub::Warn("Link lost at 14:29".to_owned()).parts(),
            (None, "Link lost at 14:29".to_owned())
        );
        assert_eq!(
            NavSub::Seen("Last seen 19:05".to_owned()).parts(),
            (None, "Last seen 19:05".to_owned())
        );
    }

    fn phone() -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([9; 16]),
            Some("Pixel".to_owned()),
            None,
            None,
        )
    }

    fn first(devices: &[DeviceSnapshot]) -> NavItem {
        let n = nav(devices, &now());
        n.connected
            .into_iter()
            .chain(n.not_connected)
            .next()
            .unwrap()
    }

    #[test]
    fn nav_sub_forms() {
        // derived-doc: design/mock/index.html:786, commit 2428585 (`${pct} · ${what}`, "Link lost at 14:29",
        // "Reconnecting…"); "Last seen …" for a device that is not connected (:786, :544).
        let live = first(&[studio_cans(72)]);
        assert_eq!(
            live.sub,
            NavSub::Status {
                percent: Some(72),
                what: "Noise Cancelling".to_owned()
            }
        );
        assert_eq!(live.sub.text(), "72% · Noise Cancelling");

        let gone = first(&[lost(studio_cans(72))]);
        assert_eq!(gone.sub, NavSub::Warn("Link lost at 14:29".to_owned()));

        let mut back = lost(studio_cans(72));
        back.link = LinkState::Reconnecting {
            lost_at: at("2026-11-25T14:29:00Z"),
        };
        assert_eq!(first(&[back]).sub, NavSub::Warn("Reconnecting…".to_owned()));

        // derived-doc: design/mock/index.html:854 (`silent`: "Not responding…", this commit; owner
        // approval 2026-12-01 in design/mock/NOTES.md).
        let mut silent = studio_cans(72);
        silent.silence = dc_api::Silence::Silent {
            last_frame: at("2026-11-25T14:29:00Z"),
        };
        assert_eq!(
            first(&[crate::core::drawn(&silent)]).sub,
            NavSub::Warn("Not responding…".to_owned())
        );

        let off = first(&[gym_buds()]);
        assert_eq!(
            off.sub,
            NavSub::Seen("Last seen yesterday, 19:05".to_owned())
        );
    }

    #[test]
    fn nav_sub_takes_the_lowest_part_and_dashes_the_unknown() {
        // derived-doc: design/mock/index.html:782-785, commit 2428585 (`Math.min(...known)`, `<b>—</b>`).
        let buds = first(&[commute_buds()]);
        assert_eq!(buds.sub.text(), "61% · Ambient Sound");
        let mut none = studio_cans(72);
        none.battery.clear();
        let item = first(&[none]);
        assert_eq!(item.sub.text(), "— · Noise Cancelling");
        assert_eq!(item.ring.percent, None);
    }

    #[test]
    fn values_from_an_earlier_link_do_not_look_current() {
        // G8: "Connected · values from 14:29", never a percentage next to the mode.
        let mut s = studio_cans(72);
        let since = at("2026-11-25T14:29:00Z");
        for r in &mut s.battery {
            if let Reading::Value { freshness, .. } = &mut r.reading {
                *freshness = dc_core::Freshness::Stale { since };
            }
        }
        s.listening = Reading::Value {
            value: WriteState::Confirmed(setting(ListeningMode::NoiseCancelling)),
            freshness: dc_core::Freshness::Stale { since },
        };
        let item = first(&[s]);
        assert_eq!(
            item.sub,
            NavSub::Warn("Connected · values from 14:29".to_owned())
        );
        assert!(item.dim);
        assert_eq!(item.ring.color, RingColor::Grey);
    }

    // derived-doc: design/mock/index.html:786 (`Reconnecting…` on the sidebar row), commit 2428585;
    // G41: a connection attempt over kept values says the same, stays in Not connected (it has not
    // connected), is dimmed and grey, and shows no percentage that looks current.
    #[test]
    fn connecting_over_old_values_says_reconnecting_and_is_not_current() {
        let mut s = lost(studio_cans(72));
        s.link = LinkState::Connecting;
        let n = nav(&[s], &now());
        assert_eq!(n.connected, []);
        let item = &n.not_connected[0];
        assert_eq!(item.sub, NavSub::Warn("Reconnecting…".to_owned()));
        assert!(item.dim);
        assert!(!item.charging);
        assert_eq!(item.ring.color, RingColor::Grey);
        // With nothing kept the row says what it said before.
        let mut empty =
            DeviceSnapshot::not_connected(studio_cans(72).id, None, Some("WH-1000XM4"), None);
        empty.link = LinkState::Connecting;
        assert_eq!(first(&[empty]).sub, NavSub::Seen("Connecting…".to_owned()));
    }

    // I1 on the sidebar row: it draws the battery and the mode, so the time of its line is theirs,
    // never that of a reading only a page draws (here Speak-to-Chat, 2 minutes newer).
    #[test]
    fn a_row_dates_its_line_by_the_batteries_and_mode_it_draws() {
        let mut s = lost(studio_cans(72));
        s.speak_to_chat = Reading::Value {
            value: WriteState::Confirmed(true),
            freshness: dc_core::Freshness::Stale {
                since: at("2026-11-25T14:31:00Z"),
            },
        };
        s.link = LinkState::Connected {
            since: at("2026-11-25T14:31:30Z"),
        };
        assert_eq!(
            first(&[s]).sub,
            NavSub::Warn("Connected · values from 14:29".to_owned())
        );
    }

    // R1: the Earlier row draws no mode, so the mode does not date it (batteries 14:00, mode
    // 14:20).
    #[test]
    fn an_earlier_row_does_not_date_its_line_by_a_mode_it_does_not_draw() {
        let mut s = lost(studio_cans(72));
        for r in &mut s.battery {
            if let Reading::Value { freshness, .. } = &mut r.reading {
                *freshness = dc_core::Freshness::Stale {
                    since: at("2026-11-25T14:00:00Z"),
                };
            }
        }
        if let Reading::Value { freshness, .. } = &mut s.listening {
            *freshness = dc_core::Freshness::Stale {
                since: at("2026-11-25T14:20:00Z"),
            };
        }
        s.link = LinkState::Connected {
            since: at("2026-11-25T14:31:30Z"),
        };
        assert_eq!(
            first(&[s]).sub,
            NavSub::Warn("Connected · values from 14:00".to_owned())
        );
    }

    #[test]
    fn ring_rules() {
        // derived-doc: design/mock/index.html:773-776, commit 2428585 (red at <= 15, orange at <= 30, else
        // green; grey when not live; dashed when nothing is known) and NOTES.md sidebar.
        let ring = |s: DeviceSnapshot| first(&[s]).ring;
        assert_eq!(
            ring(studio_cans(12)),
            RingView {
                percent: Some(12),
                color: RingColor::Red,
                dashed: false
            }
        );
        assert_eq!(ring(studio_cans(15)).color, RingColor::Red);
        assert_eq!(ring(studio_cans(16)).color, RingColor::Orange);
        assert_eq!(ring(studio_cans(30)).color, RingColor::Orange);
        assert_eq!(ring(studio_cans(31)).color, RingColor::Green);

        let mut unknown = studio_cans(72);
        unknown.battery[0].reading = Reading::Error(dc_core::ReadError::NotReported);
        let r = ring(unknown);
        assert!(r.dashed);
        assert_eq!(r.percent, None);

        // Not live: grey, and the old value is the arc (the mock draws it grey).
        let r = ring(lost(studio_cans(72)));
        assert_eq!(r.color, RingColor::Grey);
        assert!(!r.dashed);

        // The lowest part decides, not the first.
        assert_eq!(ring(commute_buds()).percent, Some(61));
    }

    #[test]
    fn a_polled_value_is_still_live() {
        // derived-doc: design/mock/index.html:548, commit 2428585 `isLiveish` includes `snapshot`.
        let mut s = studio_cans(72);
        s.battery[0].reading = Reading::Value {
            value: percent(72, Some(false)),
            freshness: read_at("2026-11-25T14:30:00Z"),
        };
        let item = first(&[s]);
        assert!(!item.dim);
        assert_eq!(item.ring.color, RingColor::Green);
    }

    #[test]
    fn charging_bolt_only_when_live() {
        // derived-doc: design/mock/index.html:787, commit 2428585 (`charging = some part charging && live`).
        let charging = |mut s: DeviceSnapshot| {
            s.battery[0].reading = Reading::Value {
                value: percent(40, Some(true)),
                freshness: live_at("2026-11-25T14:32:00Z"),
            };
            s
        };
        assert!(first(&[charging(studio_cans(40))]).charging);
        assert!(!first(&[lost(charging(studio_cans(40)))]).charging);
        assert!(!first(&[studio_cans(40)]).charging);
    }

    #[test]
    fn dim_and_tones_by_position() {
        // derived-doc: design/mock/index.html:788, commit 2428585 (`dim` and the inline `--tone`; `.nav-item.dim` :122), plan call 7:
        // the tone is the position among listed devices; grey when not live.
        let n = nav(
            &vec![studio_cans(72), commute_buds(), gym_buds(), phone()].into_boxed_slice(),
            &now(),
        );
        assert_eq!(n.connected.len(), 2);
        assert_eq!(n.not_connected.len(), 1);
        assert_eq!(n.connected[0].tone, tone_for(0));
        assert_eq!(n.connected[1].tone, tone_for(1));
        assert!(!n.connected[0].dim);
        assert_eq!(n.not_connected[0].tone, OFF_TONE);
        assert!(n.not_connected[0].dim);
        assert!(n.not_connected[0].ring.dashed);
    }

    #[test]
    fn badge_counts_alerts() {
        // derived-doc: design/mock/index.html:799-805, commit 2428585 (`homeAlertCount`: the case, plus low
        // battery, plus lost link, plus unconfirmed), the same list the Home page draws.
        let devices = [commute_buds(), studio_cans(12)];
        assert_eq!(nav(&devices, &now()).badge, 2);
        assert_eq!(crate::view::home::home(&devices, &now()).alerts.len(), 2);
        assert_eq!(nav(&[studio_cans(72)], &now()).badge, 0);
        let mut unconfirmed = studio_cans(72);
        unconfirmed.listening = Reading::Value {
            value: WriteState::NotConfirmed {
                requested: setting(ListeningMode::Off),
                last_confirmed: setting(ListeningMode::NoiseCancelling),
            },
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        assert_eq!(nav(&[unconfirmed], &now()).badge, 1);
    }

    #[test]
    fn unrecognised_devices_are_not_listed() {
        // derived-doc: plan call 8: a paired phone is neither listed nor counted.
        let n = nav(&[phone(), studio_cans(12)], &now());
        assert_eq!(n.connected.len(), 1);
        assert_eq!(n.not_connected.len(), 0);
        assert_eq!(n.badge, 1);
        assert_eq!(n.connected[0].tone, tone_for(0));
        let none = nav(&[phone()], &now());
        assert_eq!(none.connected.len() + none.not_connected.len(), 0);
        assert_eq!(none.badge, 0);
    }

    #[test]
    fn v2_model_has_no_controls_and_says_why() {
        // derived-doc: design/mock/index.html:784, commit 2428585 shows a short reason where a mode would be
        // ("Audio only"); here the status line carries the reason the reading gives.
        const REASON: &str = "No controls for this model";
        let mut s = studio_cans(80);
        s.listening = Reading::Unsupported {
            reason: REASON.to_owned(),
        };
        let item = first(&[s]);
        assert_eq!(item.sub.text(), format!("80% · {REASON}"));
    }

    #[test]
    fn an_unread_part_is_not_a_percentage() {
        // The model lists Left, Right and Case; only Left has been read. The ring reports the
        // part that is known and never a zero for the others.
        let mut s = commute_buds();
        s.battery = vec![PartReading {
            part: Part::Left,
            reading: Reading::Value {
                value: percent(64, Some(false)),
                freshness: live_at("2026-11-25T14:32:00Z"),
            },
        }];
        assert_eq!(first(&[s]).ring.percent, Some(64));
    }

    #[test]
    fn no_dangling_separator_without_a_mode_line() {
        // A connected link whose listening reading is `Error(NotConnected)` has an empty line;
        // the text is the charge alone (design/mock/index.html:786 joins the two with " · ").
        let mut s = studio_cans(72);
        s.listening = Reading::Error(dc_core::ReadError::NotConnected);
        assert_eq!(first(&[s]).sub.text(), "72%");
    }

    #[test]
    fn the_sub_reports_the_lowest_current_part() {
        // The lowest part (Left, 40%) is an old value from before a drop; Right (61%) is
        // current. The status line names the current one, not a dash.
        let mut s = commute_buds();
        s.battery[0].reading = Reading::Value {
            value: percent(40, Some(false)),
            freshness: dc_core::Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        };
        assert_eq!(first(&[s]).sub.text(), "61% · Ambient Sound");
    }
}
