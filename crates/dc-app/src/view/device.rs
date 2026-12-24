//! The device header: link and freshness line, batteries, names.

use dc_api::{DeviceSnapshot, SettingsSupport, Silence};
use dc_core::{
    Battery, Brand, DeviceClass, Freshness, LinkState, Part, ReadError, Reading, Timestamp,
};

use super::time::{Now, ago, at_phrase, day_time};
use crate::paint::svg::Art;
use crate::route::SubPage;

/// Where a device's link and values stand, as one state a screen can name. Worked out from the
/// link and the newest value (plan, call 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkView {
    /// Connected, and the newest value was pushed by the device at `at`.
    Live {
        /// When the newest push arrived.
        at: Timestamp,
    },
    /// Connected, and the newest value was polled at `at`.
    Snapshot {
        /// When the newest poll answered.
        at: Timestamp,
    },
    /// Connected, and every value is from an earlier link (just reconnected, nothing read yet).
    /// G8: the values are shown as old, never as live. Not one of the brief's variants; the
    /// brief's list has nowhere to put these values' time.
    Earlier {
        /// When the earlier link dropped.
        at: Timestamp,
    },
    /// Connected and nothing read yet.
    NoValues,
    /// A connection attempt is in progress.
    Connecting {
        /// When the newest value kept from an earlier link is from, if any value is kept (dc-api
        /// keeps the values of a lost link while the user connects again). G41: those values are
        /// old, never current.
        earlier: Option<Timestamp>,
    },
    /// Connected, but another app or the computer's own Bluetooth service holds the control
    /// channel, or the device refused the connection to it, so nothing can be read (G8).
    Busy,
    /// The link dropped and nothing is reconnecting it.
    Lost {
        /// When the link dropped.
        at: Timestamp,
    },
    /// The link dropped and a reconnect is running.
    Reconnecting {
        /// When the values the page draws are from: the newest of them, but never later than the
        /// drop (a value kept from a link before is older than the drop). Not the drop time.
        values_from: Timestamp,
    },
    /// The link is up but the device stopped answering: nothing for 60 s and no reply to the one
    /// status request that followed. Nothing reconnects it and the link is not lost; the values
    /// are old, as of the last frame.
    NotResponding {
        /// When the values the page draws are from: the newest of them, never later than the
        /// last frame the device sent.
        values_from: Timestamp,
    },
    /// Not connected.
    NotConnected {
        /// When the device was last connected, if ever.
        last_seen: Option<Timestamp>,
    },
}

/// Which page's readings a time is worked out from. A time that says "values from ..." must not be
/// newer than the newest value the page draws, so each page names the readings it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The device page: the batteries, the listening mode and the readings behind the "More"
    /// rows.
    Device,
    /// A Home card and a sidebar row: the batteries, and the listening mode (a Galaxy device's
    /// noise control) on a link that is not connected (on a connected link neither draws an old
    /// mode).
    Summary,
    /// A sub page: the readings it draws.
    Sub(SubPage),
}

/// The freshness of every reading `scope` draws that has a value. Readings no page draws as a
/// value (`voice_notifications`, the Speak-to-Chat configuration) are not among them, and
/// `paired_hosts` only on the Connection page of a connected device (G123).
///
/// A Galaxy device's own readings ([`DeviceSnapshot::galaxy`]) count on the pages that draw them:
/// the device page its wear, mode, levels and the values of its "More" rows, each Galaxy sub page
/// the settings it shows. A Sony device has none, and a Galaxy device's Sony readings are
/// `Unsupported`, so neither brand's readings date the other's pages.
pub fn drawn_freshness(snapshot: &DeviceSnapshot, scope: Scope) -> Vec<Freshness> {
    let batteries = snapshot.battery.iter().map(|p| freshness_of(&p.reading));
    let galaxy = galaxy_drawn(snapshot, scope);
    let readings: Vec<Option<Freshness>> = match scope {
        Scope::Device => batteries
            .chain([
                freshness_of(&snapshot.listening),
                freshness_of(&snapshot.equalizer),
                freshness_of(&snapshot.dsee),
                freshness_of(&snapshot.speak_to_chat),
                freshness_of(&snapshot.auto_power_off),
                freshness_of(&snapshot.firmware),
                // The Touch Controls row's line (`view::sony_touch::row_sub`).
                freshness_of(&snapshot.touch_functions),
                freshness_of(&snapshot.nc_cycle),
            ])
            .chain(galaxy)
            .collect(),
        // A card and a row draw the mode only while no link is connected; on a connected link a
        // stale mode is "not read yet" (card) or absent (row), so it does not date the line.
        Scope::Summary if link_is_connected(snapshot) => batteries.collect(),
        // A Galaxy card's mode line is its noise control, by the same rule
        // (`view::galaxy::home::mode_line`).
        Scope::Summary => batteries
            .chain([freshness_of(&snapshot.listening)])
            .chain(galaxy)
            .collect(),
        Scope::Sub(SubPage::Sound) => vec![
            freshness_of(&snapshot.equalizer),
            freshness_of(&snapshot.dsee),
        ],
        Scope::Sub(SubPage::Controls) => vec![
            freshness_of(&snapshot.speak_to_chat),
            freshness_of(&snapshot.pause_when_taken_off),
        ],
        Scope::Sub(SubPage::Battery) => vec![freshness_of(&snapshot.auto_power_off)],
        Scope::Sub(SubPage::About) => vec![freshness_of(&snapshot.firmware)],
        // Connection draws the device's list of hosts, only while the link is connected
        // (`view::connection::devices`, G123).
        Scope::Sub(SubPage::Connection) if link_is_connected(snapshot) => {
            vec![freshness_of(&snapshot.paired_hosts)]
        }
        // Touch Controls draws its values only while the link is connected
        // (`view::sony_touch`, `stouch-nc`).
        Scope::Sub(SubPage::SonyTouch) if link_is_connected(snapshot) => vec![
            freshness_of(&snapshot.touch_functions),
            freshness_of(&snapshot.nc_cycle),
        ],
        // So does an OPPO-family device's (`view::oppo::touch`, `oppo-touch-nc`).
        Scope::Sub(SubPage::OppoTouch) if link_is_connected(snapshot) => {
            crate::view::oppo::touch::readings(snapshot)
                .into_iter()
                .flat_map(|g| g.all().map(|(_, _, r)| freshness_of(r)).collect::<Vec<_>>())
                .collect()
        }
        // The microphone, the codec and sound correction are read from this computer's sound system, not from
        // the device; Touch Controls on a link that is not connected draws no value.
        Scope::Sub(
            SubPage::Microphone
            | SubPage::SoundCorrection
            | SubPage::SoundPresets
            | SubPage::Connection
            | SubPage::SonyTouch
            | SubPage::OppoTouch,
        ) => Vec::new(),
        // The Galaxy pages draw only Galaxy readings (`galaxy_drawn`).
        Scope::Sub(
            SubPage::GalaxyNoise
            | SubPage::GalaxySound
            | SubPage::GalaxyAmbient
            | SubPage::GalaxyControls
            | SubPage::GalaxyEar,
        ) => galaxy,
    };
    readings.into_iter().flatten().collect()
}

/// The freshness of each Galaxy reading `scope` draws: the fields `view::galaxy`'s page models
/// read. Empty for a device that is not a Galaxy one.
fn galaxy_drawn(snapshot: &DeviceSnapshot, scope: Scope) -> Vec<Option<Freshness>> {
    let Some(g) = snapshot.galaxy.as_ref() else {
        return Vec::new();
    };
    match scope {
        // `view::galaxy::page`: the wear rows, the mode and its levels, and the More rows (voice
        // detection, one earbud, equalizer, balance, custom ambient, sidetone, touch and hold,
        // touch lock). It draws neither the timeout, the cycle nor the double tap.
        Scope::Device => g
            .wear
            .iter()
            .map(|w| freshness_of(&w.reading))
            .chain([
                freshness_of(&g.noise_control),
                freshness_of(&g.ambient_level),
                freshness_of(&g.anc_level),
                freshness_of(&g.detect_conversations),
                freshness_of(&g.one_earbud),
                freshness_of(&g.eq),
                freshness_of(&g.stereo_balance),
                freshness_of(&g.ambient_custom),
                freshness_of(&g.sidetone),
                freshness_of(&g.touch_and_hold),
                freshness_of(&g.touch_lock),
            ])
            .collect(),
        // `view::galaxy::noise::page`.
        Scope::Sub(SubPage::GalaxyNoise) => vec![
            freshness_of(&g.detect_conversations),
            freshness_of(&g.conversation_timeout),
            freshness_of(&g.one_earbud),
        ],
        // `view::galaxy::sound`.
        Scope::Sub(SubPage::GalaxySound) => {
            vec![
                freshness_of(&g.eq),
                freshness_of(&g.stereo_balance),
                freshness_of(&g.low_latency),
            ]
        }
        // `view::galaxy::ambient::page`.
        Scope::Sub(SubPage::GalaxyAmbient) => {
            vec![freshness_of(&g.ambient_custom), freshness_of(&g.sidetone)]
        }
        // `view::galaxy::controls::page`.
        Scope::Sub(SubPage::GalaxyControls) => vec![
            freshness_of(&g.touch_lock),
            freshness_of(&g.outside_double_tap),
            freshness_of(&g.touch_and_hold),
            freshness_of(&g.noise_cycle),
        ],
        // `view::galaxy::ear::ear_page`: where the earbuds are.
        Scope::Sub(SubPage::GalaxyEar) => g.wear.iter().map(|w| freshness_of(&w.reading)).collect(),
        // A card and a sidebar row draw the mode only while the link is not connected; on a
        // connected link an old mode is "Not read yet" (`view::galaxy::home::mode_line`).
        Scope::Summary if link_is_connected(snapshot) => Vec::new(),
        Scope::Summary => vec![freshness_of(&g.noise_control)],
        // About draws the firmware, a generic reading, and the Sony pages no Galaxy reading.
        Scope::Sub(
            SubPage::About
            | SubPage::Sound
            | SubPage::Controls
            | SubPage::Battery
            | SubPage::Microphone
            | SubPage::SoundCorrection
            | SubPage::SoundPresets
            | SubPage::Connection
            | SubPage::SonyTouch
            | SubPage::OppoTouch,
        ) => Vec::new(),
    }
}

/// When the newest value `scope` draws is from, whatever its freshness: a value kept from an
/// earlier link says when its link dropped. `None` when the page draws no value. This is the one
/// time a "values from ..." line may name (never newer than every value drawn).
pub fn drawn_since(snapshot: &DeviceSnapshot, scope: Scope) -> Option<Timestamp> {
    drawn_freshness(snapshot, scope)
        .iter()
        .map(|f| match f {
            Freshness::Live { received_at } => *received_at,
            Freshness::Snapshot { read_at } => *read_at,
            Freshness::Stale { since } => *since,
        })
        .max()
}

/// Whether the link is connected.
pub(super) fn link_is_connected(snapshot: &DeviceSnapshot) -> bool {
    match snapshot.link {
        LinkState::Connected { .. } => true,
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => false,
    }
}

/// The link and values of `snapshot` as one [`LinkView`] dated by what the device page draws.
/// Home and the sidebar use [`link_view_for`] with [`Scope::Summary`] for their lines; they call
/// this one only to group devices, where the scope makes no difference.
pub fn link_view(snapshot: &DeviceSnapshot) -> LinkView {
    link_view_for(snapshot, Scope::Device)
}

/// The link and values of `snapshot` as one [`LinkView`], with the times of "values from ..."
/// worked out from the readings `scope` draws ([`drawn_since`]).
pub fn link_view_for(snapshot: &DeviceSnapshot, scope: Scope) -> LinkView {
    match snapshot.link {
        // G41: the values kept from an earlier link, as the page draws them.
        LinkState::Connecting => LinkView::Connecting {
            earlier: drawn_since(snapshot, scope),
        },
        // The drop is when the link was lost; a drawn value older than that (kept from a link
        // before) is older than the line may say.
        // `drawn` shows a silent device (`Silence::Silent` on a live link) as Reconnecting from
        // its last frame and clears the verdict on any other link, so this pair is a device that
        // stopped answering, not a lost link being re-established.
        LinkState::Reconnecting { lost_at } => match snapshot.silence {
            Silence::Silent { last_frame } => LinkView::NotResponding {
                values_from: drawn_since(snapshot, scope).map_or(last_frame, |t| t.min(last_frame)),
            },
            Silence::Answering => LinkView::Reconnecting {
                values_from: drawn_since(snapshot, scope).map_or(lost_at, |t| t.min(lost_at)),
            },
        },
        LinkState::Lost { at } => LinkView::Lost { at },
        LinkState::NotConnected { last_seen } => LinkView::NotConnected { last_seen },
        LinkState::Connected { .. } => connected_view(snapshot, scope),
    }
}

/// What a connected link shows: its newest current value, else values from an earlier link,
/// else nothing (or a busy control channel).
fn connected_view(snapshot: &DeviceSnapshot, scope: Scope) -> LinkView {
    let freshness = value_freshness(snapshot);
    // The newest push or poll. Values from an earlier link never stand in for it.
    let current = freshness
        .iter()
        .filter_map(|f| match f {
            Freshness::Live { received_at } => Some((*received_at, true)),
            Freshness::Snapshot { read_at } => Some((*read_at, false)),
            Freshness::Stale { .. } => None,
        })
        .max_by_key(|(at, _)| *at);
    if let Some((at, live)) = current {
        return if live {
            LinkView::Live { at }
        } else {
            LinkView::Snapshot { at }
        };
    }
    let earlier = freshness
        .iter()
        .filter_map(|f| match f {
            Freshness::Stale { since } => Some(*since),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => None,
        })
        .max();
    // The time of the values the page draws. Values the page does not draw (the paired hosts,
    // anywhere but the Connection page) date nothing, so a page that draws none has no time to name (G41).
    if let (Some(_), Some(at)) = (earlier, drawn_since(snapshot, scope)) {
        return LinkView::Earlier { at };
    }
    if any_busy(snapshot).is_some() {
        LinkView::Busy
    } else {
        LinkView::NoValues
    }
}

fn freshness_of<T>(reading: &Reading<T>) -> Option<Freshness> {
    match reading {
        Reading::Value { freshness, .. } => Some(*freshness),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// Why the control channel is not ours, if `reading` says so.
fn holder<T>(reading: &Reading<T>) -> Option<&ReadError> {
    if let Reading::Error(error) = reading
        && matches!(
            error,
            ReadError::ControlChannelBusy | ReadError::HeldBySystem | ReadError::ConnectionRefused
        )
    {
        Some(error)
    } else {
        None
    }
}

/// The freshness of every reading that has a value, a Galaxy device's own readings included.
fn value_freshness(s: &DeviceSnapshot) -> Vec<Freshness> {
    let batteries = s.battery.iter().map(|p| freshness_of(&p.reading));
    batteries
        .chain(galaxy_values(s))
        .chain([
            freshness_of(&s.listening),
            freshness_of(&s.equalizer),
            freshness_of(&s.firmware),
            freshness_of(&s.speak_to_chat),
            freshness_of(&s.speak_to_chat_config),
            freshness_of(&s.dsee),
            freshness_of(&s.pause_when_taken_off),
            freshness_of(&s.auto_power_off),
            freshness_of(&s.voice_notifications),
            freshness_of(&s.paired_hosts),
        ])
        .flatten()
        .collect()
}

/// The freshness of every Galaxy-only reading of `s`, drawn or not. Empty for a device that is not
/// a Galaxy one.
fn galaxy_values(s: &DeviceSnapshot) -> Vec<Option<Freshness>> {
    let Some(g) = s.galaxy.as_ref() else {
        return Vec::new();
    };
    g.wear
        .iter()
        .map(|w| freshness_of(&w.reading))
        .chain([
            freshness_of(&g.noise_control),
            freshness_of(&g.ambient_level),
            freshness_of(&g.anc_level),
            freshness_of(&g.noise_cycle),
            freshness_of(&g.detect_conversations),
            freshness_of(&g.conversation_timeout),
            freshness_of(&g.eq),
            freshness_of(&g.stereo_balance),
            freshness_of(&g.touch_lock),
            freshness_of(&g.touch_and_hold),
            freshness_of(&g.sidetone),
            freshness_of(&g.one_earbud),
            freshness_of(&g.outside_double_tap),
            freshness_of(&g.ambient_custom),
            freshness_of(&g.low_latency),
        ])
        .collect()
}

fn any_busy(s: &DeviceSnapshot) -> Option<&ReadError> {
    s.battery
        .iter()
        .find_map(|p| holder(&p.reading))
        .or_else(|| holder(&s.listening))
        .or_else(|| holder(&s.equalizer))
        .or_else(|| holder(&s.firmware))
        .or_else(|| holder(&s.speak_to_chat))
        .or_else(|| holder(&s.speak_to_chat_config))
        .or_else(|| holder(&s.dsee))
        .or_else(|| holder(&s.pause_when_taken_off))
        .or_else(|| holder(&s.auto_power_off))
        .or_else(|| holder(&s.voice_notifications))
        .or_else(|| holder(&s.paired_hosts))
}

/// The text of the `.banner.err` that says who holds the control channel (G8): the
/// `ReadError` message, or `None` when no reading is blocked that way.
pub fn busy_note(snapshot: &DeviceSnapshot) -> Option<String> {
    any_busy(snapshot).map(ToString::to_string)
}

/// Whether nothing is read because the device refused the connection.
pub fn refused(snapshot: &DeviceSnapshot) -> bool {
    any_busy(snapshot) == Some(&ReadError::ConnectionRefused)
}

/// How a freshness line is styled (the mock's `.fresh`, `.live`, `.stale`, `.off`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreshKind {
    /// Connected and live (`.fresh.live`).
    Live,
    /// Connected, or in between (`.fresh`).
    Plain,
    /// Values from before a link loss (`.fresh.stale`).
    Stale,
    /// Not connected (`.fresh.off`).
    Off,
}

/// The freshness line under a device's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshLine {
    /// Its style.
    pub kind: FreshKind,
    /// Its text.
    pub text: String,
}

/// The freshness line for `link`: the mock's copy, `short` for a card.
pub fn fresh_line(link: &LinkView, now: &Now, short: bool) -> FreshLine {
    let fresh = |kind, text: String| FreshLine { kind, text };
    match *link {
        // design/mock/index.html:539
        LinkView::Live { .. } if short => fresh(FreshKind::Live, "Connected".to_owned()),
        LinkView::Live { at } => fresh(
            FreshKind::Live,
            format!("Connected · live, updated {}", ago(at, now)),
        ),
        // design/mock/index.html:540
        LinkView::Snapshot { at } if short => {
            fresh(FreshKind::Plain, format!("Read {}", ago(at, now)))
        }
        LinkView::Snapshot { at } => fresh(
            FreshKind::Plain,
            format!("Connected · last read {}", ago(at, now)),
        ),
        // G8: values from an earlier link on a live link are old, never live.
        LinkView::Earlier { at } => fresh(
            FreshKind::Stale,
            format!("Connected · values from {}", day_time(at, now)),
        ),
        // G8 has no freshness copy for these: the mock's plain "Connected". Each value says
        // for itself that it is not read; a busy channel is a banner (`busy_note`).
        LinkView::NoValues | LinkView::Busy => fresh(FreshKind::Plain, "Connected".to_owned()),
        // G41: over values from an earlier link the capsule is the mock's Reconnecting one.
        LinkView::Connecting { earlier: None } => fresh(FreshKind::Plain, "Connecting…".to_owned()),
        // design/mock/index.html:543
        LinkView::Connecting {
            earlier: Some(from),
        } => fresh(
            FreshKind::Stale,
            format!("Reconnecting… · values from {}", day_time(from, now)),
        ),
        // design/mock/index.html:542
        LinkView::Lost { at } if short => {
            fresh(FreshKind::Stale, format!("Link lost {}", day_time(at, now)))
        }
        LinkView::Lost { at } => fresh(
            FreshKind::Stale,
            format!(
                "Link lost {} · showing values from then",
                at_phrase(at, now)
            ),
        ),
        // design/mock/index.html:543
        LinkView::Reconnecting { values_from } => fresh(
            FreshKind::Stale,
            format!("Reconnecting… · values from {}", day_time(values_from, now)),
        ),
        // design/mock/index.html:612
        LinkView::NotResponding { values_from } => fresh(
            FreshKind::Stale,
            format!(
                "Not responding… · values from {}",
                day_time(values_from, now)
            ),
        ),
        // design/mock/index.html:544
        LinkView::NotConnected { last_seen: None } => {
            fresh(FreshKind::Off, "Not connected".to_owned())
        }
        LinkView::NotConnected {
            last_seen: Some(at),
        } if short => fresh(FreshKind::Off, format!("Last seen {}", ago(at, now))),
        LinkView::NotConnected {
            last_seen: Some(at),
        } => fresh(
            FreshKind::Off,
            format!("Not connected · last seen {}", ago(at, now)),
        ),
    }
}

/// The colour of a battery bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Above 30%.
    Ok,
    /// 30% or less.
    Mid,
    /// 15% or less.
    Low,
    /// Not current: the link is not connected, or the value is stale.
    Old,
}

/// One battery part as a screen draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryView {
    /// The part's name: "Left", "Right", "Case", or the class name for a single battery.
    pub label: String,
    /// The charge, or `None` when it is not known. Never 0 for unknown.
    pub percent: Option<u8>,
    /// The level in the device's own word ("Low"), when it gives no percentage.
    pub word: Option<&'static str>,
    /// Whether the device says it is charging.
    pub charging: bool,
    /// The bar colour.
    pub level: Level,
    /// What follows the label: "charging", "not reported", "not read yet", or the error that
    /// left no value.
    pub note: Option<String>,
}

/// One [`BatteryView`] per battery part the model has, in the model's order. A part not read on
/// this link yet is "not read yet", not missing and not 0%.
pub fn batteries(snapshot: &DeviceSnapshot) -> Vec<BatteryView> {
    snapshot
        .parts
        .iter()
        .map(|part| {
            let reading = snapshot
                .battery
                .iter()
                .find(|r| r.part == *part)
                .map(|r| &r.reading);
            battery_view(snapshot, *part, reading)
        })
        .collect()
}

fn battery_view(
    snapshot: &DeviceSnapshot,
    part: Part,
    reading: Option<&Reading<Battery>>,
) -> BatteryView {
    let label = part_label(part, snapshot.class);
    let link_up = is_connected(snapshot);
    let unknown = |note: String| BatteryView {
        label: label.clone(),
        percent: None,
        word: None,
        charging: false,
        // design/mock/index.html:557: no bar is drawn, so the level only says old or not.
        level: if link_up { Level::Ok } else { Level::Old },
        note: Some(note),
    };
    match reading {
        // A part the snapshot has not read on this link yet.
        None => unknown(ReadError::NotReadYet.to_string()),
        Some(Reading::Value { value, freshness }) => {
            let percent = value.percent.get();
            let old = !link_up || is_stale(*freshness);
            // An old value does not claim it is charging now.
            let charging = value.charging == Some(true) && !old;
            BatteryView {
                label,
                percent: Some(percent),
                word: None,
                charging,
                level: level(percent, old),
                note: charging.then(|| "charging".to_owned()),
            }
        }
        // The reason is dc-api's and too long for the note; the page has it where there is room.
        Some(Reading::Unsupported { .. }) => unknown(NOT_REPORTED.to_owned()),
        Some(Reading::Error(e)) => unknown(read_error_note(e)),
    }
}

/// design/mock/index.html:554: low at 15% or less, mid at 30% or less; old wins over both.
pub(super) fn level(percent: u8, old: bool) -> Level {
    if old {
        Level::Old
    } else if percent <= 15 {
        Level::Low
    } else if percent <= 30 {
        Level::Mid
    } else {
        Level::Ok
    }
}

/// A part whose level the device does not say, or this app cannot (design/mock/index.html,
/// `.batt-label`).
const NOT_REPORTED: &str = "not reported";

/// Why a battery has no value, in the words after the label. "Not reported" is the device not
/// saying (the mock's copy); "not read yet" is this app not having an answer yet; both are
/// different from 0%. Everything else is G8: the error's own message.
pub(super) fn read_error_note(error: &ReadError) -> String {
    match error {
        // design/mock/index.html:558
        ReadError::NotReported => NOT_REPORTED.to_owned(),
        // The mock has no copy for these: the error's own message.
        ReadError::NotReadYet
        | ReadError::NotConnected
        | ReadError::ModelNotRecognised
        | ReadError::FeatureNotOnModel
        | ReadError::NoReply
        | ReadError::LinkDropped
        | ReadError::ControlChannelBusy
        | ReadError::HeldBySystem
        | ReadError::ConnectionRefused
        | ReadError::InvalidValue { .. } => error.to_string(),
    }
}

/// A part's name: "Left", "Right", "Case", or, for a device without parts, its class.
fn part_label(part: Part, class: Option<DeviceClass>) -> String {
    let name = match part {
        Part::Left => "Left",
        Part::Right => "Right",
        Part::Case => "Case",
        Part::Single => match class {
            Some(DeviceClass::Headphones) => "Headphones",
            Some(DeviceClass::Watch) => "Watch",
            Some(DeviceClass::Band) => "Band",
            Some(DeviceClass::Ring) => "Ring",
            Some(DeviceClass::Earbuds | DeviceClass::Mic | DeviceClass::Other) | None => "Battery",
        },
    };
    name.to_owned()
}

fn is_connected(snapshot: &DeviceSnapshot) -> bool {
    match snapshot.link {
        LinkState::Connected { .. } => true,
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => false,
    }
}

fn is_stale(freshness: Freshness) -> bool {
    match freshness {
        Freshness::Stale { .. } => true,
        Freshness::Live { .. } | Freshness::Snapshot { .. } => false,
    }
}

/// Whether a control for `reading` can be used: the link is connected and the reading is a
/// value that is live or freshly read. Anything else is shown but disabled.
pub fn can_write<T>(snapshot: &DeviceSnapshot, reading: &Reading<T>) -> bool {
    is_connected(snapshot)
        && match reading {
            Reading::Value { freshness, .. } => !is_stale(*freshness),
            Reading::Unsupported { .. } | Reading::Error(_) => false,
        }
}

/// What a device page says for a model with a session and no page of its own: its settings
/// have no approved mock yet, but the `dcx` CLI reads, sets and confirms them.
pub const NOT_IN_APP_YET: &str = "Settings for this model aren't in the app yet; use the `dcx` CLI";

/// What a device page says for a model dc-api has no session for (a Soundcore model that is sent
/// nothing): neither the app nor the CLI can read or set it, so the page does not point at the CLI.
pub const NOT_SUPPORTED_YET: &str = "This model is recognised, but not supported yet";

/// What a device page says for a model whose session only reads (four of the Bose models): the CLI
/// has no setting for it either.
pub const NO_SETTINGS_YET: &str =
    "Settings for this model aren't supported yet; what it reports is shown";

/// What a device page says while the model is not known: the system has not read what identifies the
/// device, or it is being asked (design/mock/brands/soundcore.js, `soundcore-checking`).
pub const MODEL_NOT_KNOWN: &str = "Device Center shows no controls until it knows the model.";

/// What the page of OPPO-family earbuds says once their first read is over and they have not said which
/// model they are (gap G155).
pub const DID_NOT_NAME_THE_MODEL: &str =
    "The earbuds did not say which model they are, so Device Center shows no controls";

/// The same for earbuds that named a model the table does not have.
pub const NOT_IN_THE_LIST: &str =
    "Device Center does not know this model yet, so it shows no controls";

fn is_unnamed_oppo(s: &DeviceSnapshot) -> bool {
    s.oppo.is_some() && dc_api::oppo::model(s).is_none()
}

fn unnamed_oppo(s: &DeviceSnapshot) -> &'static str {
    let named_another = s
        .oppo
        .as_ref()
        .is_some_and(|o| matches!(o.noise_control, Reading::Unsupported { .. }));
    if named_another {
        NOT_IN_THE_LIST
    } else if is_connected(s) && !s.awaiting_first_read {
        DID_NOT_NAME_THE_MODEL
    } else {
        MODEL_NOT_KNOWN
    }
}

/// Whether the app draws the device's settings: the generic pages ([`generic_pages`]), or a brand's
/// page of the kit ([`super::brands`]).
pub fn settings_in_app(snapshot: &DeviceSnapshot) -> bool {
    generic_pages(snapshot) || super::brands::has_page(snapshot)
}

/// Whether the device's settings are the generic ones, drawn by the pages of the first approved
/// mock: only for Sony v1. A device without them shows the notice from [`settings_notice`] and no
/// control, unless a page of its own draws its settings: a brand's ([`super::brands`], Sony v2
/// among them) or the OPPO family's (`view::oppo`, G105).
pub fn generic_pages(snapshot: &DeviceSnapshot) -> bool {
    match snapshot.settings {
        // it is not known whose settings these would be
        SettingsSupport::Full => snapshot.identified,
        SettingsSupport::CliOnly
        | SettingsSupport::ReadingsOnly
        | SettingsSupport::NotSupported => false,
    }
}

/// The notice a device page shows in place of the settings, if it has none to draw.
pub fn settings_notice(snapshot: &DeviceSnapshot) -> Option<&'static str> {
    if settings_in_app(snapshot) {
        return None;
    }
    if !snapshot.identified {
        return Some(MODEL_NOT_KNOWN);
    }
    match snapshot.settings {
        SettingsSupport::Full => None,
        // The app has a page for every model of the family; this device has not named one.
        SettingsSupport::CliOnly if is_unnamed_oppo(snapshot) => Some(unnamed_oppo(snapshot)),
        SettingsSupport::CliOnly => Some(NOT_IN_APP_YET),
        SettingsSupport::ReadingsOnly => Some(NO_SETTINGS_YET),
        SettingsSupport::NotSupported => Some(NOT_SUPPORTED_YET),
    }
}

/// The drawing of a device class. The mock has four drawings (headphones, earbuds, watch, mic;
/// design/mock/index.html `ART`). A band is drawn as the watch; a ring, another class and a
/// device whose class is not known are drawn as the mic, the mock's drawing for a device without
/// controls. docs/m2-mock-gaps.md, G21.
pub fn art_for(class: Option<DeviceClass>) -> Art {
    match class {
        Some(DeviceClass::Headphones) => Art::Headphones,
        Some(DeviceClass::Earbuds) => Art::Earbuds,
        Some(DeviceClass::Watch | DeviceClass::Band) => Art::Watch,
        Some(DeviceClass::Mic | DeviceClass::Ring | DeviceClass::Other) | None => Art::Mic,
    }
}

/// The drawing of a device: its class's, and earbuds for one of no known class that has a left and a
/// right part, as an Edifier device whose model is not known (design/mock/brands/edifier.js).
pub fn art_of(s: &DeviceSnapshot) -> Art {
    let pair = [Part::Left, Part::Right];
    let earbuds = s.class.is_none() && pair.iter().all(|part| s.parts.contains(part));
    art_for(if earbuds {
        Some(DeviceClass::Earbuds)
    } else {
        s.class
    })
}

/// The brand's name as the mock writes it (`brand: "Sony"`, design/mock/index.html:500; Samsung, :516, commit ad7aa27).
pub fn brand_label(brand: Brand) -> &'static str {
    match brand {
        Brand::Sony => "Sony",
        Brand::Samsung => "Samsung",
        // A factual compatibility label (rule F5; design/mock/brands/pixel.js, G134).
        Brand::Google => "Google",
        Brand::OnePlus => "OnePlus",
        Brand::Realme => "Realme",
        Brand::CambridgeAudio => "Cambridge Audio",
        Brand::Xiaomi => "Xiaomi",
        Brand::Sennheiser => "Sennheiser",
        Brand::Apple => "Apple",
        Brand::Edifier => "Edifier",
        Brand::Oppo => "OPPO",
        Brand::Dizo => "DIZO",
        Brand::Vivo => "vivo",
        Brand::Iqoo => "iQOO",
        Brand::Jbl => "JBL",
        Brand::Huawei => "Huawei",
        Brand::Honor => "Honor",
        Brand::Jabra => "Jabra",
        Brand::Bose => "Bose",
        Brand::Soundcore => "Soundcore",
        Brand::Nothing => "Nothing",
    }
}

/// `"{brand} {model}"`, or the model alone when it already starts with the brand label and a
/// space (case-insensitive), so a Nothing model named "Nothing Ear (a)" is not shown as "Nothing
/// Nothing Ear (a)". CMF models do not start with the label and keep it ("Nothing CMF Buds 2").
pub fn brand_model_label(brand: Brand, model: &str) -> String {
    let label = brand_label(brand);
    let starts = model
        .get(..label.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(label))
        && model
            .get(label.len()..)
            .is_some_and(|rest| rest.starts_with(' '));
    if starts {
        model.to_owned()
    } else {
        format!("{label} {model}")
    }
}

/// The model label for the hero and About: "{brand} {model}" (G1), the model alone when the
/// brand is not known.
pub fn model_label(snapshot: &DeviceSnapshot) -> String {
    match (snapshot.brand, snapshot.model) {
        (Some(brand), Some(model)) => brand_model_label(brand, model),
        (None, Some(model)) => model.to_owned(),
        (Some(_) | None, None) if !snapshot.identified => "Model not known yet".to_owned(),
        (Some(_) | None, None) => "Unrecognised device".to_owned(),
    }
}

/// The name a device is listed by (G8): its name, or its model name when it has none.
pub fn display_name(snapshot: &DeviceSnapshot) -> String {
    match snapshot.name.as_deref().map(str::trim) {
        Some(name) if !name.is_empty() => name.to_owned(),
        Some(_) | None => model_label(snapshot),
    }
}

/// The accessible name of a button that stops the find-my-earbuds sound: "Stop" alone does not say
/// on which device.
pub fn stop_sound_name(snapshot: &DeviceSnapshot) -> String {
    format!("Stop the sound on {}", display_name(snapshot))
}

#[cfg(test)]
mod tests {
    use dc_api::DeviceSnapshot;
    use dc_core::{
        DeviceClass, DeviceId, Freshness, LinkState, Part, PartReading, ReadError, Reading,
        WriteState,
    };

    use super::*;
    use crate::view::fixtures::{
        at, commute_buds, gym_buds, live_at, now, percent, read_at, studio_cans,
    };

    // our rule A1 and plan call 9: a Fast Pair device has no brand and the fixed model label; its
    // settings are on its page (`view::brands::fastpair`, G140), so there is no notice; the class comes
    // from the first battery message (earbuds for three parts) and is drawn as the mic until then
    #[test]
    fn gfps_device_has_its_settings_and_no_notice() {
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([7; 16]),
            None,
            Some("Fast Pair device"),
            Some(DeviceClass::Earbuds),
        );
        s.settings = dc_api::SettingsSupport::CliOnly;
        s.parts = &[Part::Left, Part::Right, Part::Case];
        s.gfps = Some(dc_api::GfpsReadings {
            noise_control: Reading::Error(ReadError::NoReply),
            noise_modes: Reading::Error(ReadError::NoReply),
            noise_modes_now: Reading::Error(ReadError::NoReply),
            model_id: Reading::Error(ReadError::NotReported),
        });
        assert_eq!(model_label(&s), "Fast Pair device");
        assert_eq!(display_name(&s), "Fast Pair device");
        assert!(settings_in_app(&s));
        assert_eq!(settings_notice(&s), None);
        assert_eq!(art_for(s.class), Art::Earbuds);
        s.class = None;
        assert_eq!(art_for(s.class), Art::Mic);
    }

    // derived-doc: design/mock/index.html `ART` (headphones, earbuds, watch, mic); G21.
    #[test]
    fn art_for_draws_the_mocks_art_for_each_class() {
        let cases = [
            (Some(DeviceClass::Headphones), Art::Headphones),
            (Some(DeviceClass::Earbuds), Art::Earbuds),
            (Some(DeviceClass::Watch), Art::Watch),
            (Some(DeviceClass::Band), Art::Watch),
            (Some(DeviceClass::Mic), Art::Mic),
            (Some(DeviceClass::Ring), Art::Mic),
            (Some(DeviceClass::Other), Art::Mic),
            (None, Art::Mic),
        ];
        for (class, art) in cases {
            assert_eq!(art_for(class), art, "{class:?}");
        }
    }

    // Scene `edifier` (design/mock/brands/edifier.js): the model is not known, the earbuds are.
    #[test]
    fn a_left_and_a_right_part_are_earbuds_whatever_the_model() {
        let mut s = studio_cans(72);
        s.class = None;
        assert_eq!(art_of(&s), Art::Mic, "one battery says nothing");
        s.parts = &[Part::Left, Part::Right, Part::Case];
        assert_eq!(art_of(&s), Art::Earbuds);
        s.class = Some(DeviceClass::Headphones);
        assert_eq!(art_of(&s), Art::Headphones, "a known class decides");
    }

    /// `ReadError::NotReadYet`'s message (dc-core reading.rs).
    const NOT_READ_YET: &str = "not read from the device yet";

    fn line(link: LinkView, short: bool) -> String {
        fresh_line(&link, &now(), short).text
    }

    // derived-doc: design/mock/index.html:539-544, commit 2428585.
    #[test]
    fn fresh_lines_match_mock() {
        let live = LinkView::Live {
            at: at("2026-11-25T14:32:00Z"),
        };
        assert_eq!(line(live, false), "Connected · live, updated just now");
        assert_eq!(line(live, true), "Connected");
        let read = LinkView::Snapshot {
            at: at("2026-11-25T14:30:00Z"),
        };
        assert_eq!(line(read, false), "Connected · last read 2 min ago");
        assert_eq!(line(read, true), "Read 2 min ago");
        let lost = LinkView::Lost {
            at: at("2026-11-25T14:29:00Z"),
        };
        assert_eq!(
            line(lost, false),
            "Link lost at 14:29 · showing values from then"
        );
        assert_eq!(line(lost, true), "Link lost 14:29");
        let reconnecting = LinkView::Reconnecting {
            values_from: at("2026-11-25T14:29:00Z"),
        };
        assert_eq!(
            line(reconnecting, false),
            "Reconnecting… · values from 14:29"
        );
        assert_eq!(
            line(reconnecting, true),
            "Reconnecting… · values from 14:29"
        );
        // derived-doc: design/mock/index.html:612 (the `silent` capsule, this commit; owner
        // approval 2026-12-01 in design/mock/NOTES.md).
        let not_responding = LinkView::NotResponding {
            values_from: at("2026-11-25T14:29:00Z"),
        };
        assert_eq!(
            line(not_responding, false),
            "Not responding… · values from 14:29"
        );
        assert_eq!(
            line(not_responding, true),
            "Not responding… · values from 14:29"
        );
        let off = LinkView::NotConnected {
            last_seen: Some(at("2026-11-24T19:05:00Z")),
        };
        assert_eq!(
            line(off, false),
            "Not connected · last seen yesterday, 19:05"
        );
        assert_eq!(line(off, true), "Last seen yesterday, 19:05");
    }

    // derived-doc: design/mock/index.html:612 (the `silent` capsule, this commit; owner approval
    // 2026-12-01 in design/mock/NOTES.md) as the reconnect check's brief asks: a device connected
    // but silent for 60 s that did not answer its one status request draws "Not responding…",
    // dated from its last frame, and no reading is live.
    #[test]
    fn a_silent_device_is_drawn_not_responding_from_its_last_frame() {
        let mut s = studio_cans(80);
        let last = at("2026-11-25T14:29:00Z");
        assert!(matches!(
            link_view_for(&crate::core::drawn(&s), Scope::Device),
            LinkView::Live { .. }
        ));
        s.silence = dc_api::Silence::Silent { last_frame: last };
        let drawn = crate::core::drawn(&s);
        let view = link_view_for(&drawn, Scope::Device);
        assert_eq!(
            fresh_line(&view, &now(), false).text,
            "Not responding… · values from 14:29"
        );
        assert!(
            drawn.battery.iter().all(|b| matches!(
                b.reading,
                Reading::Value {
                    freshness: Freshness::Stale { since },
                    ..
                } if since == last
            )),
            "{:?}",
            drawn.battery
        );
    }

    // The reconnect check only ever shows a link that is up as Reconnecting: a link that is
    // Lost, connecting or not connected says what it says, whatever the silence field holds (the
    // session clears it when a link drops; this is the front end's own guard).
    #[test]
    fn only_a_connected_link_is_drawn_reconnecting() {
        let last = at("2026-11-25T14:29:00Z");
        for link in [
            LinkState::Lost { at: last },
            LinkState::Connecting,
            LinkState::NotConnected { last_seen: None },
            LinkState::Reconnecting { lost_at: last },
        ] {
            let mut s = studio_cans(80);
            s.link = link;
            s.silence = dc_api::Silence::Silent { last_frame: last };
            let drawn = crate::core::drawn(&s);
            assert_eq!(drawn.link, link, "{link:?}");
            // The verdict is dropped, so a real reconnect is never read as "not responding".
            assert_eq!(drawn.silence, dc_api::Silence::Answering, "{link:?}");
        }
    }

    // derived-doc: design/mock/index.html:611 (the `reconnecting` capsule, commit 2428585): a
    // lost link being re-established still reads "Reconnecting…", whatever the silence field held.
    #[test]
    fn a_real_reconnecting_link_still_reads_reconnecting() {
        let last = at("2026-11-25T14:29:00Z");
        for silence in [
            dc_api::Silence::Answering,
            dc_api::Silence::Silent { last_frame: last },
        ] {
            let mut s = studio_cans(80);
            s.link = LinkState::Reconnecting { lost_at: last };
            s.silence = silence;
            let view = link_view_for(&crate::core::drawn(&s), Scope::Device);
            assert!(matches!(view, LinkView::Reconnecting { .. }), "{view:?}");
            assert_eq!(
                fresh_line(&view, &now(), false).text,
                "Reconnecting… · values from 14:29"
            );
        }
    }

    // derived-doc: design/mock/index.html:543 (`Reconnecting… · values from 14:29`, `.fresh.stale`),
    // commit 2428585; G41: a connection attempt over kept values draws it, the card's short form
    // included (the mock's capsule has no short form), styled as stale; with none kept, G8's
    // "Connecting…" plain.
    #[test]
    fn connecting_over_kept_values_is_the_reconnecting_line_in_stale_style() {
        let t = at("2026-11-25T14:29:00Z");
        let kept = LinkView::Connecting { earlier: Some(t) };
        for short in [false, true] {
            let l = fresh_line(&kept, &now(), short);
            assert_eq!(l.text, "Reconnecting… · values from 14:29");
            assert_eq!(l.kind, FreshKind::Stale);
        }
        assert_eq!(
            fresh_line(&LinkView::Connecting { earlier: None }, &now(), true).kind,
            FreshKind::Plain
        );
    }

    // derived-doc: docs/m2-mock-gaps.md G41. A time that says "values from" is the newest of the
    // readings the scope draws; paired_hosts, pause_when_taken_off and voice_notifications are
    // drawn by no page, so a newer time on them is not the page's.
    #[test]
    fn drawn_since_counts_only_the_readings_a_scope_draws() {
        let old = |h: &str| Freshness::Stale {
            since: at(&format!("2026-11-25T{h}:00Z")),
        };
        let mut s = studio_cans(72);
        s.listening = Reading::Error(ReadError::NotReadYet);
        s.equalizer = Reading::Error(ReadError::NotReadYet);
        s.dsee = Reading::Error(ReadError::NotReadYet);
        s.auto_power_off = Reading::Error(ReadError::NotReadYet);
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: percent(72, Some(false)),
                freshness: old("14:00"),
            },
        }];
        s.firmware = Reading::Value {
            value: "2.5.0".to_owned(),
            freshness: old("14:05"),
        };
        s.speak_to_chat = Reading::Value {
            value: WriteState::Confirmed(true),
            freshness: old("14:20"),
        };
        s.paired_hosts = Reading::Value {
            value: Vec::new(),
            freshness: old("14:29"),
        };
        let time = |s: &DeviceSnapshot, scope| drawn_since(s, scope);
        assert_eq!(time(&s, Scope::Device), Some(at("2026-11-25T14:20:00Z")));
        assert_eq!(
            time(&s, Scope::Sub(SubPage::About)),
            Some(at("2026-11-25T14:05:00Z"))
        );
        assert_eq!(
            time(&s, Scope::Sub(SubPage::Controls)),
            Some(at("2026-11-25T14:20:00Z"))
        );
        // Nothing a page draws has a value: no time, however new the undrawn reading is.
        s.firmware = Reading::Error(ReadError::NotReadYet);
        assert_eq!(time(&s, Scope::Sub(SubPage::About)), None);
    }

    // N5: a scope that draws no value has no time. The values of an earlier link that only
    // undrawn readings hold must not date its "Earlier" line (G41).
    #[test]
    fn earlier_values_no_page_draws_date_nothing() {
        let mut s = studio_cans(72);
        s.battery = Vec::new();
        s.listening = Reading::Error(ReadError::NotReadYet);
        s.equalizer = Reading::Error(ReadError::NotReadYet);
        s.dsee = Reading::Error(ReadError::NotReadYet);
        s.auto_power_off = Reading::Error(ReadError::NotReadYet);
        s.speak_to_chat = Reading::Error(ReadError::NotReadYet);
        s.firmware = Reading::Error(ReadError::NotReadYet);
        s.paired_hosts = Reading::Value {
            value: Vec::new(),
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        };
        for scope in [Scope::Device, Scope::Summary, Scope::Sub(SubPage::Sound)] {
            assert_eq!(link_view_for(&s, scope), LinkView::NoValues, "{scope:?}");
        }
        // G123: the Connection page draws the list, so it dates that page's banner (G40 (h)).
        assert_eq!(
            link_view_for(&s, Scope::Sub(SubPage::Connection)),
            LinkView::Earlier {
                at: at("2026-11-25T14:29:00Z")
            }
        );
    }

    // derived-doc: design/mock/index.html:539-544 (the style class of each line), commit 2428585.
    #[test]
    fn fresh_kinds_match_mock() {
        let kind = |l: LinkView| fresh_line(&l, &now(), false).kind;
        let t = at("2026-11-25T14:29:00Z");
        assert_eq!(kind(LinkView::Live { at: t }), FreshKind::Live);
        assert_eq!(kind(LinkView::Snapshot { at: t }), FreshKind::Plain);
        assert_eq!(kind(LinkView::Lost { at: t }), FreshKind::Stale);
        assert_eq!(
            kind(LinkView::Reconnecting { values_from: t }),
            FreshKind::Stale
        );
        assert_eq!(
            kind(LinkView::NotConnected { last_seen: None }),
            FreshKind::Off
        );
    }

    // derived-doc: docs/m2-mock-gaps.md G8 ("Connecting: freshness 'Connecting…'"; "Stale values on
    // a live link: 'Connected · values from 14:29'"), G10 for the time.
    #[test]
    fn fresh_lines_for_undrawn_states_follow_g8() {
        let t = at("2026-11-25T14:29:00Z");
        let none = LinkView::Connecting { earlier: None };
        assert_eq!(line(none, false), "Connecting…");
        assert_eq!(line(none, true), "Connecting…");
        assert_eq!(
            line(LinkView::Earlier { at: t }, false),
            "Connected · values from 14:29"
        );
        assert_eq!(
            fresh_line(&LinkView::Earlier { at: t }, &now(), false).kind,
            FreshKind::Stale,
            "values from before are never styled as live"
        );
        assert_eq!(
            line(LinkView::NotConnected { last_seen: None }, false),
            "Not connected"
        );
    }

    // derived-doc: design/mock/index.html:539, commit 2428585 (the short live form is plain "Connected"). G8 has
    // no freshness copy for "connected, nothing read" or "control channel busy": the line is the
    // mock's plain "Connected" and each value says for itself that it is not read.
    #[test]
    fn nothing_read_and_busy_say_plain_connected() {
        for link in [LinkView::NoValues, LinkView::Busy] {
            for short in [false, true] {
                let l = fresh_line(&link, &now(), short);
                assert_eq!(l.text, "Connected");
                assert_eq!(l.kind, FreshKind::Plain);
            }
        }
    }

    // The sentence the coordinator asked for on 2026-12-21, in design/mock/NOTES.md.
    #[test]
    fn a_channel_the_computer_holds_is_not_blamed_on_another_app() {
        let mut s = studio_cans(72);
        s.battery = Vec::new();
        s.listening = Reading::Error(ReadError::HeldBySystem);
        assert_eq!(
            busy_note(&s).as_deref(),
            Some("the computer's own Bluetooth service is using the device's control channel")
        );
    }

    // derived-doc: docs/m2-mock-gaps.md G8 ("Busy: .banner.err with the ReadError message"); the
    // message is dc-core's `ReadError::ControlChannelBusy` Display.
    #[test]
    fn busy_note_carries_the_read_error_message() {
        let mut s = studio_cans(72);
        assert_eq!(busy_note(&s), None);
        s.battery = Vec::new();
        s.listening = Reading::Error(ReadError::ControlChannelBusy);
        assert_eq!(
            busy_note(&s).as_deref(),
            Some("another app is using the device's control channel")
        );
        assert_eq!(link_view(&s), LinkView::Busy);
    }

    #[test]
    fn link_view_follows_the_newest_value() {
        let mut s = studio_cans(72);
        assert_eq!(
            link_view(&s),
            LinkView::Live {
                at: at("2026-11-25T14:32:00Z")
            }
        );
        // A newer poll wins over an older push (plan, call 10: the newest value).
        s.firmware = Reading::Value {
            value: "2.0.2".to_owned(),
            freshness: read_at("2026-11-25T14:33:00Z"),
        };
        assert_eq!(
            link_view(&s),
            LinkView::Snapshot {
                at: at("2026-11-25T14:33:00Z")
            }
        );
    }

    #[test]
    fn link_view_of_each_link_state() {
        let t = at("2026-11-25T14:29:00Z");
        let mut s = studio_cans(72);
        s.link = LinkState::Connecting;
        // The XM4's values are from the link that was live at 14:32 (the fixture), kept.
        assert_eq!(
            link_view(&s),
            LinkView::Connecting {
                earlier: Some(at("2026-11-25T14:32:00Z"))
            }
        );
        s.link = LinkState::Lost { at: t };
        assert_eq!(link_view(&s), LinkView::Lost { at: t });
        s.link = LinkState::Reconnecting { lost_at: t };
        assert_eq!(link_view(&s), LinkView::Reconnecting { values_from: t });
        s.link = LinkState::NotConnected { last_seen: Some(t) };
        assert_eq!(link_view(&s), LinkView::NotConnected { last_seen: Some(t) });
    }

    // Plan "Review Focus" 2: a reconnected XM4 has only values from the earlier link.
    #[test]
    fn connected_with_only_stale_values_is_earlier_never_live() {
        let t = at("2026-11-25T14:29:00Z");
        let mut s = studio_cans(72);
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: percent(72, Some(false)),
                freshness: Freshness::Stale { since: t },
            },
        }];
        s.listening = Reading::Error(ReadError::NotReadYet);
        assert_eq!(link_view(&s), LinkView::Earlier { at: t });
    }

    #[test]
    fn connected_with_nothing_read_is_no_values_or_busy() {
        let mut s = studio_cans(72);
        s.battery = Vec::new();
        s.listening = Reading::Error(ReadError::NotReadYet);
        assert_eq!(link_view(&s), LinkView::NoValues);
        s.listening = Reading::Error(ReadError::ControlChannelBusy);
        assert_eq!(link_view(&s), LinkView::Busy);
    }

    // derived-doc: design/mock/index.html:516 and :531 (the Galaxy devices' `model: "Samsung ..."`),
    // commit ad7aa27.
    #[test]
    fn galaxy_devices_say_samsung_in_the_model_label() {
        assert_eq!(model_label(&gym_buds()), "Samsung Galaxy Buds FE");
        assert_eq!(model_label(&commute_buds()), "Samsung Galaxy Buds Pro");
        assert_eq!(brand_label(Brand::Samsung), "Samsung");
    }

    // derived-upstream: googleBuds/googleBudsDevice.js:92 (the device is named "Pixel Buds"), c7d169b.
    // "Google" is the maker's name as a factual compatibility label (rule F5), as the mock
    // has it (design/mock/brands/pixel.js, G134).
    #[test]
    fn brand_label_google() {
        assert_eq!(brand_label(Brand::Google), "Google");
    }

    // derived-doc: docs/superpowers/plans/2026-11-30-brand-bose.md Task 1 (a factual label, rule F5).
    #[test]
    fn brand_label_bose() {
        assert_eq!(brand_label(Brand::Bose), "Bose");
    }

    // derived-doc: docs/superpowers/plans/2026-11-30-brand-bose.md Task 1; the page uses the
    // existing CliOnly path.
    #[test]
    fn bose_cli_only_device_shows_not_in_app_yet() {
        let mut s = commute_buds();
        s.brand = Some(Brand::Bose);
        s.model = Some("QuietComfort Ultra Earbuds");
        s.settings = dc_api::SettingsSupport::CliOnly;
        assert!(!settings_in_app(&s));
        assert_eq!(settings_notice(&s), Some(NOT_IN_APP_YET));
        assert_eq!(model_label(&s), "Bose QuietComfort Ultra Earbuds");
    }

    // derived-doc: docs/superpowers/plans/2026-11-30-brand-nothing.md Task 1 and call 9 (the label
    // is "Nothing"; CMF is Nothing's sub-brand), 2026-11-30.
    #[test]
    fn brand_label_nothing() {
        assert_eq!(brand_label(Brand::Nothing), "Nothing");
    }

    // derived-doc: docs/superpowers/plans/2026-11-30-brand-nothing.md Task 1 (model_label_does_not_repeat_brand).
    #[test]
    fn model_label_does_not_repeat_brand() {
        assert_eq!(
            brand_model_label(Brand::Nothing, "Nothing Ear (a)"),
            "Nothing Ear (a)"
        );
        assert_eq!(
            brand_model_label(Brand::Nothing, "CMF Buds 2"),
            "Nothing CMF Buds 2"
        );
        assert_eq!(
            brand_model_label(Brand::Nothing, "nothing ear (1)"),
            "nothing ear (1)"
        );
        assert_eq!(
            brand_model_label(Brand::Sony, "WH-1000XM4"),
            "Sony WH-1000XM4"
        );
        // The label alone, or followed by something that is not a word, is not a prefix.
        assert_eq!(
            brand_model_label(Brand::Nothing, "Nothing"),
            "Nothing Nothing"
        );
        assert_eq!(
            brand_model_label(Brand::Nothing, "Nothingness"),
            "Nothing Nothingness"
        );
    }

    // derived-doc: docs/superpowers/plans/2026-11-30-brand-soundcore.md "Owner rulings" 3 (the label
    // is the product brand upstream uses, "Soundcore", not "Anker"), 2026-11-30.
    #[test]
    fn soundcore_brand_label() {
        assert_eq!(brand_label(Brand::Soundcore), "Soundcore");
    }

    // derived-upstream: opoBuds/deviceConfigs/RealmeBudsAir7.js `name: 'Realme Buds Air 7'` and
    // OnePlusBuds4.js `name: 'OnePlus Buds 4'`, c7d169b. Our table names carry no brand, so the
    // label is "{brand} {model}".
    #[test]
    fn brand_label_names_new_brands() {
        assert_eq!(brand_label(Brand::Realme), "Realme");
        assert_eq!(brand_label(Brand::OnePlus), "OnePlus");
        let mut s = studio_cans(72);
        s.brand = Some(Brand::Realme);
        s.model = Some("Buds Air 7");
        assert_eq!(model_label(&s), "Realme Buds Air 7");
        s.brand = Some(Brand::OnePlus);
        s.model = Some("Buds 4");
        assert_eq!(model_label(&s), "OnePlus Buds 4");
    }

    // derived-private: PN-OPPO-48 (the brand is written `OPPO`) and PN-OPPO-71 (`OPPO Enco X`).
    #[test]
    fn brand_label_names_oppo() {
        assert_eq!(brand_label(Brand::Oppo), "OPPO");
        let mut s = studio_cans(72);
        s.brand = Some(Brand::Oppo);
        s.model = Some("Enco X");
        assert_eq!(model_label(&s), "OPPO Enco X");
    }

    // derived-private: PN-OPPO-155 (the brand word is written `DIZO`, as in `DIZO GoPods`).
    #[test]
    fn brand_label_names_dizo() {
        assert_eq!(brand_label(Brand::Dizo), "DIZO");
        let mut s = studio_cans(72);
        s.brand = Some(Brand::Dizo);
        s.model = Some("GoPods");
        assert_eq!(model_label(&s), "DIZO GoPods");
    }

    #[test]
    fn name_and_model_labels() {
        let mut s = studio_cans(72);
        assert_eq!(display_name(&s), "Studio Cans");
        // G8: no name, or a blank one, shows the model label.
        s.name = None;
        assert_eq!(display_name(&s), "Sony WH-1000XM4");
        s.name = Some("  ".to_owned());
        assert_eq!(display_name(&s), "Sony WH-1000XM4");
        s.model = None;
        assert_eq!(display_name(&s), "Unrecognised device");
    }

    // derived-doc: design/mock/index.html:445 (the hero's model line), commit 2428585: brand then
    // model, "Sony WH-1000XM4" (G1).
    #[test]
    fn hero_model_reads_sony_wh_1000xm4() {
        let mut s = studio_cans(72);
        assert_eq!(model_label(&s), "Sony WH-1000XM4");
        // A model with no recognised brand shows the model name alone; no model, no guess.
        s.brand = None;
        assert_eq!(model_label(&s), "WH-1000XM4");
        s.model = None;
        assert_eq!(model_label(&s), "Unrecognised device");
    }

    fn only(s: &DeviceSnapshot) -> BatteryView {
        let mut all = batteries(s);
        assert_eq!(all.len(), 1);
        all.remove(0)
    }

    // derived-doc: design/mock/index.html:551-558, commit 2428585 ("—" and "not reported").
    // `NotReadYet` is the app's own state (Task 2); the mock has no copy for it, so its note is
    // dc-core's `ReadError::NotReadYet` message, distinct from the device's "not reported".
    #[test]
    fn battery_unknown_is_dash_not_zero() {
        let mut s = studio_cans(72);
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Error(ReadError::NotReadYet),
        }];
        let b = only(&s);
        assert_eq!(b.percent, None);
        assert_eq!(b.note.as_deref(), Some(NOT_READ_YET));
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Error(ReadError::NotReported),
        }];
        let b = only(&s);
        assert_eq!(b.percent, None);
        assert_eq!(b.note.as_deref(), Some("not reported"));
        assert_eq!(b.label, "Headphones");
    }

    // A part the snapshot has not read on this link yet (absent from `battery`) is not missing
    // and not 0%.
    #[test]
    fn battery_part_not_yet_in_the_snapshot_is_not_read_yet() {
        let mut s = studio_cans(72);
        s.parts = &[Part::Left, Part::Right, Part::Case];
        s.class = Some(DeviceClass::Earbuds);
        s.battery = vec![PartReading {
            part: Part::Left,
            reading: Reading::Value {
                value: percent(64, Some(false)),
                freshness: live_at("2026-11-25T14:32:00Z"),
            },
        }];
        let all = batteries(&s);
        let labels: Vec<_> = all.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["Left", "Right", "Case"]);
        assert_eq!(all[0].percent, Some(64));
        assert_eq!(all[1].percent, None);
        assert_eq!(all[1].note.as_deref(), Some(NOT_READ_YET));
        assert_eq!(all[2].percent, None);
    }

    // G8: other errors show "—" with the ReadError message as the note.
    #[test]
    fn battery_other_errors_carry_their_message() {
        let mut s = studio_cans(72);
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Error(ReadError::NoReply),
        }];
        let b = only(&s);
        assert_eq!(b.percent, None);
        assert_eq!(b.note.as_deref(), Some("the device did not reply"));
    }

    // The mock's word for every part without a level (`jabra-read`, `jabra-name`): the note is one line
    // beside the part's name, and dc-api's reason ran out of the card.
    #[test]
    fn a_battery_this_app_cannot_say_is_not_reported() {
        let mut s = studio_cans(72);
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Unsupported {
                reason: "this model reports the level of the earbud that holds the link".to_owned(),
            },
        }];
        let b = only(&s);
        assert_eq!(b.percent, None);
        assert_eq!(b.note.as_deref(), Some("not reported"));
    }

    // derived-doc: design/mock/index.html:554 (<= 15 low, <= 30 mid), commit 2428585.
    #[test]
    fn battery_low_and_mid() {
        assert_eq!(only(&studio_cans(12)).level, Level::Low);
        assert_eq!(only(&studio_cans(15)).level, Level::Low);
        assert_eq!(only(&studio_cans(16)).level, Level::Mid);
        assert_eq!(only(&studio_cans(30)).level, Level::Mid);
        assert_eq!(only(&studio_cans(31)).level, Level::Ok);
        assert_eq!(only(&studio_cans(72)).level, Level::Ok);
        assert_eq!(only(&studio_cans(72)).percent, Some(72));
        assert_eq!(only(&studio_cans(0)).percent, Some(0), "a real 0 stays 0");
    }

    // derived-doc: design/mock/index.html:552,554 (stale -> "old"), commit 2428585.
    #[test]
    fn stale_battery_is_old() {
        let mut s = studio_cans(72);
        s.link = LinkState::Lost {
            at: at("2026-11-25T14:29:00Z"),
        };
        assert_eq!(only(&s).level, Level::Old);
        assert_eq!(only(&s).percent, Some(72), "the value stays, drawn old");
        // A connected link with a value from an earlier link is old too.
        let mut s = studio_cans(72);
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: percent(72, None),
                freshness: Freshness::Stale {
                    since: at("2026-11-25T14:29:00Z"),
                },
            },
        }];
        assert_eq!(only(&s).level, Level::Old);
        // Low is not drawn low when it is old.
        let mut s = studio_cans(12);
        s.link = LinkState::NotConnected { last_seen: None };
        assert_eq!(only(&s).level, Level::Old);
    }

    // derived-doc: design/mock/index.html:558 (" · charging"), commit 2428585.
    #[test]
    fn charging_note() {
        let mut s = studio_cans(72);
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: percent(72, Some(true)),
                freshness: live_at("2026-11-25T14:32:00Z"),
            },
        }];
        let b = only(&s);
        assert!(b.charging);
        assert_eq!(b.note.as_deref(), Some("charging"));
        assert_eq!(only(&studio_cans(72)).note, None);
    }

    // A lost or stale value is not current, so it does not claim "charging" (the mock's template
    // would, design/mock/index.html:558; the truth rule outranks it).
    #[test]
    fn stale_or_lost_battery_does_not_claim_charging() {
        let charging = |freshness| PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: percent(72, Some(true)),
                freshness,
            },
        };
        let mut lost = studio_cans(72);
        lost.battery = vec![charging(live_at("2026-11-25T14:32:00Z"))];
        lost.link = LinkState::Lost {
            at: at("2026-11-25T14:29:00Z"),
        };
        let b = only(&lost);
        assert!(!b.charging);
        assert_eq!(b.note, None);
        let mut stale = studio_cans(72);
        stale.battery = vec![charging(Freshness::Stale {
            since: at("2026-11-25T14:29:00Z"),
        })];
        let b = only(&stale);
        assert!(!b.charging);
        assert_eq!(b.note, None);
        assert_eq!(b.percent, Some(72));
    }

    #[test]
    fn single_battery_is_named_by_class() {
        let name = |class: Option<DeviceClass>| {
            let mut s = studio_cans(72);
            s.class = class;
            only(&s).label
        };
        assert_eq!(name(Some(DeviceClass::Headphones)), "Headphones");
        assert_eq!(name(Some(DeviceClass::Watch)), "Watch");
        assert_eq!(name(Some(DeviceClass::Mic)), "Battery");
        assert_eq!(name(None), "Battery");
    }

    #[test]
    fn can_write_needs_a_connected_link_and_a_current_value() {
        let s = studio_cans(72);
        assert!(can_write(&s, &s.listening));
        let mut lost = s.clone();
        lost.link = LinkState::Lost {
            at: at("2026-11-25T14:29:00Z"),
        };
        assert!(!can_write(&lost, &lost.listening));
        let mut stale = s.clone();
        stale.listening = Reading::Value {
            value: WriteState::Confirmed(crate::view::fixtures::nc()),
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        };
        assert!(!can_write(&stale, &stale.listening));
        let polled = Reading::Value {
            value: WriteState::Confirmed(crate::view::fixtures::nc()),
            freshness: read_at("2026-11-25T14:30:00Z"),
        };
        assert!(can_write(&s, &polled));
        let unread: Reading<WriteState<bool>> = Reading::Error(ReadError::NotReadYet);
        assert!(!can_write(&s, &unread));
        let unsupported: Reading<WriteState<bool>> = Reading::Unsupported {
            reason: "x".to_owned(),
        };
        assert!(!can_write(&s, &unsupported));
    }

    #[test]
    fn a_device_with_no_name_and_no_model_is_unrecognised() {
        let s = DeviceSnapshot::not_connected(DeviceId::from_bytes([0; 16]), None, None, None);
        assert_eq!(display_name(&s), "Unrecognised device");
    }
}
