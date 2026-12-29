//! Galaxy lines on Home and in the sidebar (Galaxy Task 5): the line under a device's name, the
//! Needs attention rows a Galaxy device raises, and which devices count as listed and live.
//!
//! Every text is the approved mock's (`design/mock/index.html`, commit ad7aa27) at the line each
//! item names.

use dc_api::{DeviceSnapshot, GalaxyReadings, NoiseControl, Silence};
use dc_core::{Freshness, LinkState, Part, ReadError, Reading};

use super::{
    Cell, Field, GalaxyStatus, Phase, cell_enum, field_name, fields, out_of_range, phase, status,
    status_copy, value_label,
};
use crate::route::Route;
use crate::view::device::{BatteryView, display_name, link_is_connected};
use crate::view::notices::{
    About, Alert, AlertKind, AlertSub, Attention, Event, Key, LOST_SUB, LOW_AT, NOT_RESPONDING_SUB,
    Notice, RECONNECTING_SUB, severity_of,
};
use crate::view::time::{Now, at_phrase};

/// What the card and the sidebar say when the earbuds sent a mode the app does not know (mock
/// :974).
const UNRECOGNISED_MODE: &str = "Unrecognised mode";

/// What the card and the sidebar say when the earbuds did not answer the mode read (mock :975).
const MODE_NO_ANSWER: &str = "Noise control: no answer";

/// The reading's own words for "the earbuds did not answer" (mock :1009), which `cell` gives.
const NO_ANSWER: &str = "The earbuds did not answer";

/// What the card says for a mode left over from an earlier link on a link that is up: the device
/// has not said it again yet (mock :1008).
const NOT_READ_YET: &str = "Not read yet";

/// The sub line of a busy row (mock :990).
const BUSY_SUB: &str = "Device Center keeps trying";

/// The sub line of a low earbud row (mock :993).
const LOW_SUB: &str = "Reported by the earbuds";

fn label(m: NoiseControl) -> &'static str {
    match m {
        NoiseControl::Off => "Off",
        NoiseControl::NoiseReduction => "Noise Cancelling",
        NoiseControl::Ambient => "Ambient Sound",
        NoiseControl::Adaptive => "Adaptive",
        NoiseControl::Unknown(_) => UNRECOGNISED_MODE,
    }
}

/// The line under the name of a Galaxy device on a card, and after the charge in the sidebar:
/// the note of a state that replaces the settings (mock :980-983), else the mode, else why there
/// is none (mock :656, :846, :974, :975). While the earbuds may ring (find my earbuds, G129) it says
/// that instead. Empty for a device that is not a Galaxy one.
pub fn mode_line(s: &DeviceSnapshot) -> String {
    let Some(st) = status(s) else {
        return String::new();
    };
    if let Some(note) = super::find::find_note(s) {
        return note.to_owned();
    }
    if let Some(copy) = status_copy(st) {
        return copy.nav_note.to_owned();
    }
    let Some(g) = s.galaxy.as_ref() else {
        return String::new();
    };
    if let Reading::Value {
        freshness: Freshness::Stale { .. },
        ..
    } = g.noise_control
        && link_is_connected(s)
    {
        return NOT_READ_YET.to_owned();
    }
    if let Reading::Error(ReadError::NotConnected) = g.noise_control {
        return String::new();
    }
    match cell_enum(&g.noise_control, |m| match m {
        NoiseControl::Unknown(n) => Some(*n),
        NoiseControl::Off
        | NoiseControl::NoiseReduction
        | NoiseControl::Ambient
        | NoiseControl::Adaptive => None,
    }) {
        Cell::Value(m) => label(m).to_owned(),
        Cell::Unrecognised(_) => UNRECOGNISED_MODE.to_owned(),
        Cell::OutOfRange(n) => out_of_range(n),
        Cell::Missing(NO_ANSWER) => MODE_NO_ANSWER.to_owned(),
        Cell::Missing(text) => text.to_owned(),
        Cell::Unsupported(text) => text.trim_end_matches('.').to_owned(),
        Cell::Error(text) => text,
    }
}

/// Whether the device is a Galaxy one whose state replaces the settings (busy, connecting) on a
/// link that is up or coming up. The mock gives it the link "unsupported": it is
/// listed under Connected and drawn in its own tone, not dimmed (mock :654, :849).
pub fn undimmed(s: &DeviceSnapshot) -> bool {
    let replaces = match status(s) {
        Some(GalaxyStatus::Busy | GalaxyStatus::Connecting) => true,
        Some(GalaxyStatus::Ready | GalaxyStatus::Unread) | None => false,
    };
    replaces
        && match s.link {
            LinkState::Connected { .. } | LinkState::Connecting => true,
            LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { .. } => false,
        }
}

/// The batteries of a card with the part note of the state in place of the reason of a part that
/// has no value (mock :980-983, spec §3), when the state replaces the settings.
pub fn card_batteries(s: &DeviceSnapshot, mut parts: Vec<BatteryView>) -> Vec<BatteryView> {
    if let Some(copy) = status(s).and_then(status_copy) {
        for part in parts.iter_mut().filter(|p| p.percent.is_none()) {
            part.note = Some(copy.part_note.to_owned());
        }
    }
    parts
}

/// The short freshness line of a card in a state that replaces the settings (mock :980-983).
pub fn card_fresh_text(s: &DeviceSnapshot) -> Option<&'static str> {
    status(s)
        .and_then(status_copy)
        .and_then(|copy| copy.fresh_short)
}

/// Whether the control channel of a Galaxy device answers.
pub(in crate::view) fn is_ready(s: &DeviceSnapshot) -> bool {
    status(s) == Some(GalaxyStatus::Ready)
}

/// The notices of a Galaxy device, in the order of the mock's `galaxyAlerts`
/// (:988-996): in use by another app, lost connection, each low earbud. A case that does not report
/// is never a row (spec §3). Empty for a device that is not a Galaxy one.
pub fn alerts(s: &DeviceSnapshot, now: &Now) -> Vec<Alert> {
    let Some(st) = status(s) else {
        return Vec::new();
    };
    let name = display_name(s);
    let row = |kind, title: String, sub: &str, about, event| Alert {
        kind,
        title,
        sub: AlertSub::Text(sub.to_owned()),
        target: Some(Route::Device(s.id)),
        notice: Notice::new(s.id, about, event),
    };
    let mut out = Vec::new();
    if st == GalaxyStatus::Busy {
        // design/mock/index.html:990 (`I.warn`, `var(--red)`)
        out.push(row(
            AlertKind::ChannelBusy,
            format!("{name} is in use by another app"),
            BUSY_SUB,
            About::Channel,
            Event::Lasting,
        ));
    }
    let silent = match (s.silence, s.link) {
        (Silence::Silent { last_frame }, LinkState::Reconnecting { .. }) => Some(last_frame),
        (Silence::Answering | Silence::Silent { .. }, _) => None,
    };
    if let Some(last_frame) = silent {
        // design/mock/index.html (the "Not responding" link state): not lost, nothing reconnects
        out.push(row(
            AlertKind::LinkLost,
            format!("{name} stopped responding {}", at_phrase(last_frame, now)),
            NOT_RESPONDING_SUB,
            About::Link,
            Event::At(last_frame),
        ));
    }
    let lost = match s.link {
        LinkState::Lost { at } => Some((at, LOST_SUB)),
        LinkState::Reconnecting { lost_at } if silent.is_none() => {
            Some((lost_at, RECONNECTING_SUB))
        }
        LinkState::Reconnecting { .. }
        | LinkState::Connecting
        | LinkState::Connected { .. }
        | LinkState::NotConnected { .. } => None,
    };
    if let Some((at, sub)) = lost {
        // design/mock/index.html:991
        out.push(row(
            AlertKind::LinkLost,
            format!("{name} lost connection {}", at_phrase(at, now)),
            sub,
            About::Link,
            Event::At(at),
        ));
    }
    if st == GalaxyStatus::Ready && link_is_connected(s) {
        // design/mock/index.html:993
        out.extend(low_buds(s).map(|(part, side, percent)| {
            row(
                AlertKind::BatteryLow,
                format!("{name} {side} earbud battery is low ({percent}%)"),
                LOW_SUB,
                About::Battery(part),
                Event::Low(severity_of(percent)),
            )
        }));
    }
    out
}

/// The earbuds, left then right, with a current value of 15% or less (mock :992-993, which shows the
/// first).
fn low_buds(s: &DeviceSnapshot) -> impl Iterator<Item = (Part, &'static str, u8)> {
    [(Part::Left, "left"), (Part::Right, "right")]
        .into_iter()
        .filter_map(|(part, side)| {
            let reading = s.battery.iter().find(|r| r.part == part)?;
            match &reading.reading {
                Reading::Value { value, freshness } => {
                    let current = match freshness {
                        Freshness::Live { .. } | Freshness::Snapshot { .. } => true,
                        Freshness::Stale { .. } => false,
                    };
                    let percent = value.percent.get();
                    (current && percent <= LOW_AT).then_some((part, side, percent))
                }
                Reading::Unsupported { .. } | Reading::Error(_) => None,
            }
        })
}

fn freshness_of<T>(r: &Reading<T>) -> Option<Freshness> {
    match r {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// The freshness of the reading of `f`.
fn field_freshness(g: &GalaxyReadings, f: Field) -> Option<Freshness> {
    match f {
        Field::Mode => freshness_of(&g.noise_control),
        Field::Anc => freshness_of(&g.anc_level),
        Field::Amb => freshness_of(&g.ambient_level),
        Field::Eq => freshness_of(&g.eq),
        Field::Detect => freshness_of(&g.detect_conversations),
        Field::Tmo => freshness_of(&g.conversation_timeout),
        Field::OneBud => freshness_of(&g.one_earbud),
        Field::Lock => freshness_of(&g.touch_lock),
        Field::Dtap => freshness_of(&g.outside_double_tap),
        Field::Sidetone => freshness_of(&g.sidetone),
        Field::Bal => freshness_of(&g.stereo_balance),
        Field::Touch => freshness_of(&g.touch_and_hold),
        Field::Cycle => freshness_of(&g.noise_cycle),
        Field::Custom => freshness_of(&g.ambient_custom),
        Field::LowLatency => freshness_of(&g.low_latency),
        Field::Switch(switch) => g.more.switches.get(&switch).and_then(freshness_of),
        Field::Curve => g.more.curve.as_ref().and_then(freshness_of),
        Field::Find => None,
    }
}

/// One row for each setting the device did not confirm, in the order of the mock's `GN`: "<setting>:
/// still <value>" with the value the device confirmed, read now (mock :662, rule A5); and the settings
/// that are settled. Only on a connected link, and only what was seen on it. Empty for a device that is
/// not a Galaxy one.
pub(in crate::view) fn changes(s: &DeviceSnapshot) -> Attention {
    let mut out = Attention::default();
    let Some(g) = s.galaxy.as_ref().filter(|_| link_is_connected(s)) else {
        return out;
    };
    for f in fields() {
        let Some((phase, shown)) = phase(g, f) else {
            continue;
        };
        let old = matches!(field_freshness(g, f), Some(Freshness::Stale { .. }));
        let about = About::Change(format!("{f:?}"));
        match phase {
            Phase::NotConfirmed { asked } if !old => out.alerts.push(Alert {
                kind: AlertKind::NotConfirmed,
                // design/mock/index.html:662
                title: format!("{} did not confirm a change", display_name(s)),
                sub: AlertSub::Text(format!("{}: still {}", field_name(f), value_label(&shown))),
                target: Some(Route::Device(s.id)),
                notice: Notice::new(s.id, about, Event::Asked(format!("{asked:?}"))),
            }),
            Phase::Confirmed if !old => out.over.push(Key {
                device: s.id,
                about,
            }),
            Phase::Pending => out.over.push(Key {
                device: s.id,
                about,
            }),
            Phase::NotConfirmed { .. } | Phase::Confirmed => {}
        }
    }
    out
}
