//! Every connected device with a battery, as the tray shows it: the popover, the native menu's
//! lines, the hover text and whether the icon is marked (design/mock/tray-batteries.js, approved
//! 2026-12-24 by the coordinator, under the owner's delegation).
//!
//! One list for all four, so they never disagree. Its order is by name, the app's own headphones and
//! earbuds first, and never by level: a row stays where it was.

use dc_api::DeviceSnapshot;
use dc_api::desktop::press::{answering, is_up};
use dc_api::peripherals::Peripheral;
use dc_core::DeviceId;

use super::batteries::{
    BatteryRow, ChargeView, MAY_BE_OFF, Place, Tone, UNKNOWN, other_row, own_row,
};
use super::home::recognised;
use super::nav::{RingColor, RingView};
use super::time::Now;
use crate::core::drawn;
use crate::paint::svg::Icon;

/// The most devices the popover and the menu list; the rest are counted.
const MOST: usize = 8;
/// The most lines of the hover text; the rest are counted.
const HOVER_MOST: usize = 3;
/// The part whose level is not the device's own.
const CASE: &str = "Case";
/// After the level of a headset whose base does not say whether it is on.
const MAY_BE_OFF_AFTER: &str = " \u{b7} may be off";

/// One device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayBattery {
    /// The device.
    pub id: DeviceId,
    /// Its name, or its kind when it gives none.
    pub name: String,
    /// The drawing of its kind.
    pub icon: Icon,
    /// "Mouse · low", or "From 14:05" beside several batteries, which leave no room for the kind.
    pub sub: String,
    /// Its batteries. A case that says nothing is left out while an earbud says something.
    pub charges: Vec<ChargeView>,
    /// The ring: the lowest battery that is not the case.
    pub ring: RingView,
    /// Connected now, not only known from before its source stopped answering.
    connected: bool,
    /// Its base does not say whether it is on.
    may_be_off: bool,
}

/// The list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayList {
    rows: Vec<TrayBattery>,
}

impl TrayBattery {
    fn new(row: BatteryRow) -> Self {
        let connected = row.is_up();
        let ring = ring(&row.charges);
        let known = row.charges.iter().any(|c| c.why.is_none());
        let charges: Vec<ChargeView> = row
            .charges
            .into_iter()
            .filter(|c| !(known && c.why.is_some() && c.part == Some(CASE)))
            .collect();
        Self {
            id: row.id,
            name: row.name,
            icon: row.icon,
            sub: sub(row.kind, &charges, row.may_be_off),
            may_be_off: row.may_be_off,
            charges,
            ring,
            connected,
        }
    }

    /// Whether one of its batteries is low now.
    pub fn is_low(&self) -> bool {
        self.charges.iter().any(|c| c.tone == Tone::Low)
    }

    /// Whether none of its values is current.
    pub fn is_old(&self) -> bool {
        let current = |c: &ChargeView| match c.tone {
            Tone::Plain | Tone::Mid | Tone::Low => true,
            Tone::Old | Tone::Unknown => false,
        };
        !self.charges.iter().any(current)
    }

    /// Its line in the native menu, and the row's accessible name: "Desk Mouse: 12%, low",
    /// "Commute Buds: L 64% · R 61% (14:05)" when only the right one is old, "Commute Buds (14:05): L 64% · R 61%" when both are.
    pub fn line(&self) -> String {
        // One time for all parts is said once, after the name, where it cannot be read as the last one's.
        let first = self.charges.first().filter(|_| self.charges.len() > 1);
        let first = first.and_then(|c| c.since.as_deref());
        let once = first.filter(|t| self.charges.iter().all(|c| c.since.as_deref() == Some(t)));
        let charge = |c: &ChargeView| {
            let mut text = match c.part {
                Some("Left") => "L ".to_owned(),
                Some("Right") => "R ".to_owned(),
                Some(part) => format!("{part} "),
                None => String::new(),
            };
            text.push_str(&c.text);
            match c.since.as_deref() {
                Some(since) if once.is_none() => {
                    text.push_str(" (");
                    text.push_str(since);
                    text.push(')');
                }
                Some(_) | None => {}
            }
            if c.charging {
                text.push_str(", charging");
            } else if c.tone == Tone::Low && c.percent.is_some() {
                // The words "Low" and "Critical" say it themselves.
                text.push_str(", low");
            }
            text
        };
        let charges: Vec<String> = self.charges.iter().map(charge).collect();
        let charges = if charges.is_empty() {
            UNKNOWN.to_owned()
        } else {
            charges.join(" \u{b7} ")
        };
        let since = once.map_or_else(String::new, |t| format!(" ({t})"));
        let state = if self.may_be_off {
            MAY_BE_OFF_AFTER
        } else {
            ""
        };
        format!("{}{since}: {charges}{state}", self.name)
    }

    /// Its line in the hover text, of its lowest battery that is known now, and where it stands.
    fn hover(&self) -> Option<(Rank, String)> {
        let lowest = self
            .charges
            .iter()
            .filter_map(|c| Some((rank(c)?, c)))
            .min_by_key(|(rank, _)| *rank);
        let (rank, charge) = lowest?;
        let part = charge
            .part
            .map_or_else(String::new, |p| format!("{} ", p.to_lowercase()));
        let charging = if charge.charging { ", charging" } else { "" };
        let state = if self.may_be_off {
            MAY_BE_OFF_AFTER
        } else {
            ""
        };
        Some((
            rank,
            format!("{}: {part}{}{charging}{state}", self.name, charge.text),
        ))
    }
}

/// Where a battery stands in the hover text: what needs charging first. A word is never turned into a
/// percentage (rule A1), so the words have places of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Critical,
    LowPercent(u8),
    LowWord,
    Percent(u8),
    Word,
}

/// `None` for a battery that is not known now.
fn rank(c: &ChargeView) -> Option<Rank> {
    match (c.tone, c.percent) {
        (Tone::Old | Tone::Unknown, _) => None,
        (Tone::Low, Some(p)) => Some(Rank::LowPercent(p)),
        (Tone::Low, None) if c.text == "Critical" => Some(Rank::Critical),
        (Tone::Low, None) => Some(Rank::LowWord),
        (Tone::Plain | Tone::Mid, Some(p)) => Some(Rank::Percent(p)),
        (Tone::Plain | Tone::Mid, None) => Some(Rank::Word),
    }
}

fn sub(kind: &str, charges: &[ChargeView], may_be_off: bool) -> String {
    let mut state = Vec::new();
    if may_be_off {
        state.push(MAY_BE_OFF.to_owned());
    }
    if charges.iter().any(|c| c.tone == Tone::Low) {
        state.push("low".to_owned());
    }
    if charges.iter().any(|c| c.charging) {
        state.push("charging".to_owned());
    }
    if let Some(since) = charges.iter().find_map(|c| c.since.as_deref()) {
        state.push(format!("from {since}"));
    }
    if charges.iter().all(|c| c.why.is_some())
        && let Some(why) = charges.first().and_then(|c| c.why)
    {
        state.push(why.to_owned());
    }
    let state = state.join(" \u{b7} ");
    let mut letters = state.chars();
    match letters.next() {
        None => kind.to_owned(),
        Some(first) if charges.len() > 1 => {
            format!("{}{}", first.to_uppercase(), letters.as_str())
        }
        Some(_) => format!("{kind} \u{b7} {state}"),
    }
}

/// The lowest battery that is not the case, a current one before an old one. A word has no arc; with
/// nothing known the track is dashed.
fn ring(charges: &[ChargeView]) -> RingView {
    let own = || {
        charges
            .iter()
            .filter(|c| c.why.is_none() && c.part != Some(CASE))
    };
    let lowest = own()
        .filter_map(|c| Some((c.tone == Tone::Old, c.percent?, c.tone)))
        .min_by_key(|(old, percent, _)| (*old, *percent));
    RingView {
        percent: lowest.map(|(_, percent, _)| percent),
        color: match lowest.map(|(_, _, tone)| tone) {
            Some(Tone::Plain) => RingColor::Green,
            Some(Tone::Mid) => RingColor::Orange,
            Some(Tone::Low) => RingColor::Red,
            Some(Tone::Old | Tone::Unknown) | None => RingColor::Grey,
        },
        dashed: own().next().is_none(),
    }
}

impl TrayList {
    /// The list of the app's own `devices` and the `others`, which name each device once.
    pub fn new(devices: &[DeviceSnapshot], others: &[Peripheral], now: &Now) -> Self {
        // One that stopped answering has no current value (`drawn`; the core gives them drawn already).
        let own = recognised(devices).into_iter().map(|(_, d)| {
            if is_up(d) && !answering(d) {
                own_row(&drawn(d), now)
            } else {
                own_row(d, now)
            }
        });
        let others = others.iter().map(|p| other_row(p, now));
        let sorted = |rows: &mut dyn Iterator<Item = BatteryRow>| {
            let mut rows: Vec<BatteryRow> = rows.filter(|r| r.place != Place::Gone).collect();
            rows.sort_by_cached_key(|r| (r.name.to_lowercase(), r.id));
            rows
        };
        let mut rows = sorted(&mut own.into_iter());
        rows.extend(sorted(&mut others.into_iter()));
        Self {
            rows: rows.into_iter().map(TrayBattery::new).collect(),
        }
    }

    /// The devices it shows.
    pub fn shown(&self) -> &[TrayBattery] {
        self.rows.get(..MOST).unwrap_or(&self.rows)
    }

    /// "2 more, 1 low", for the devices it does not show.
    pub fn more(&self) -> Option<String> {
        let rest = self.rows.get(MOST..).filter(|r| !r.is_empty())?;
        let low = rest.iter().filter(|r| r.is_low()).count();
        Some(if low > 0 {
            format!("{} more, {low} low", rest.len())
        } else {
            format!("{} more", rest.len())
        })
    }

    /// "3 connected · 1 low".
    pub fn head(&self) -> String {
        let up = self.rows.iter().filter(|r| r.connected).count();
        let low = self.rows.iter().filter(|r| r.is_low()).count();
        let counts = [(up, "connected"), (low, "low")];
        let said: Vec<String> = counts
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, what)| format!("{n} {what}"))
            .collect();
        said.join(" \u{b7} ")
    }

    /// Whether a battery is low now.
    pub fn any_low(&self) -> bool {
        self.rows.iter().any(TrayBattery::is_low)
    }

    /// Whether the list shows this device.
    pub fn shows(&self, id: DeviceId) -> bool {
        self.shown().iter().any(|r| r.id == id)
    }

    /// The hover text: the lowest first, three at most, then "2 more". Empty when no level is known
    /// now. No time is in it, so a level read again and found the same changes nothing.
    pub fn hover(&self) -> Vec<String> {
        let mut lines: Vec<(Rank, String)> =
            self.rows.iter().filter_map(TrayBattery::hover).collect();
        lines.sort_by_key(|(rank, _)| *rank);
        let more = lines.len().saturating_sub(HOVER_MOST);
        lines.truncate(HOVER_MOST);
        let mut lines: Vec<String> = lines.into_iter().map(|(_, line)| line).collect();
        if more > 0 {
            lines.push(format!("{more} more"));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use dc_api::peripherals::{
        Charge, Kind, Peripheral, PeripheralBattery, Presence, Source, SystemStatus,
    };
    use dc_core::{DeviceId, Freshness, LinkState, Part, PartReading, Percent, Reading, Timestamp};

    use super::super::batteries::tray_others;
    use super::*;

    // The base of some headsets answers the same while its headset is off (docs/headset-id-audit.md, "Astro").
    #[test]
    fn a_headset_that_may_be_off_says_so_beside_its_level() {
        let at = Timestamp::from_millis(1_797_900_000_000);
        let now = Now {
            at,
            tz: jiff::tz::TimeZone::UTC,
        };
        let headset = Peripheral {
            id: DeviceId::from_bytes([9; 16]),
            name: Some("Astro A50".to_owned()),
            kind: Kind::Headset,
            source: Source::HeadsetDongle,
            link: LinkState::Connected { since: at },
            presence: Presence::MayBeOff,
            batteries: vec![PartReading {
                part: Part::Single,
                reading: Reading::Value {
                    value: PeripheralBattery {
                        charge: Charge::Percent(Percent::new(88).unwrap()),
                        charging: Some(false),
                    },
                    freshness: Freshness::Snapshot { read_at: at },
                },
            }],
        };
        let others = [headset];
        let list = TrayList::new(&[], &others, &now);
        let row = &list.shown()[0];
        assert_eq!(row.line(), "Astro A50: 88% \u{b7} may be off");
        assert!(row.sub.contains("may be off"), "{}", row.sub);
        assert_eq!(list.hover(), ["Astro A50: 88% \u{b7} may be off"]);
        let page = tray_others(&others, SystemStatus::Listed, &now).unwrap();
        assert!(
            page.rows[0].sub.ends_with("may be off"),
            "{}",
            page.rows[0].sub
        );
    }
}
