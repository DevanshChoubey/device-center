//! The Galaxy device page's view model (Galaxy Task 4): what the page of a Galaxy Buds device
//! says, worked out from a [`DeviceSnapshot`], the writes in flight and the clock, with no egui.
//!
//! Every text is the approved mock's (`design/mock/index.html:925-1090`, commit ad7aa27) at the
//! line each item names. A reading with no value says why (rule A1); a value is the one the
//! device last confirmed (rule A5).

use dc_api::{
    ApiError, DeviceSnapshot, GalaxyEq, GalaxyReadings, GalaxySetting, ListeningMode, NoiseControl,
    Setting, TouchAction, WearState,
};
use dc_core::{Freshness, LinkState, ReadError, Reading, Timestamp, WriteState};

use super::{
    Adaptive, Cell, Field, GalaxyStatus, WriteLine, adaptive, can_change_field, cell, cell_enum,
    field_of, mode_label as mode_word, noise::stale_of, offered_modes, out_of_range, status,
    status_copy, top_level, touch_label, unrecognised, value_label, wear_cell, write_line,
};
use crate::link_requests::LinkRequest;
use crate::route::SubPage;
use crate::view::device::{
    BatteryView, FreshKind, FreshLine, Level, LinkView, Scope, batteries, can_write, display_name,
    fresh_line, link_view,
};
use crate::view::headphones::{
    BannerAction, BannerTone, LinkBanner, link_banner, request_link_banner,
};
use crate::view::kit::sentence;
use crate::view::labels::{Face, ModeBlock, ModeButton, ModeStatus, earlier_status, mode_label};
use crate::view::loading::battery_loading;
use crate::view::skeleton::device_in_flight;
use crate::view::time::{Now, clock_time};
use crate::writes::Writes;

/// The banner under the hero: the same banner as a headphones page's.
pub type PageBanner = LinkBanner;

/// The hero's freshness capsule and batteries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeroView {
    /// The capsule's line.
    pub fresh: FreshLine,
    /// One part per battery the model has.
    pub batteries: Vec<BatteryView>,
    /// The first read is in flight (Connecting, and the link is younger than the reply
    /// deadline): the page is the mock's skeleton page (design/mock/index.html:1117-1123,
    /// commit c447411).
    pub loading: bool,
    /// Per battery part: still being read, so the hero draws a block for it. Only the parts no
    /// reading answered yet; a part already read keeps its value. All false unless `loading`.
    pub batteries_loading: Vec<bool>,
}

/// One earbud's row of the "Earbuds" group (mock :1047-1048).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarbudRow {
    /// "Left earbud" or "Right earbud".
    pub title: &'static str,
    /// The wear state with its old suffix, or "—".
    pub value: String,
    /// Why the reading has no value, when it has none.
    pub sub: Option<String>,
}

/// The noise cancelling level, drawn only while Noise Cancelling is the confirmed mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AncView {
    /// The segmented control, "Level 0" and up (mock :1050).
    Segments {
        /// The highest level, the last segment: the model's own, from dc-api ([`top_level`]).
        top: u8,
        /// The segment the device confirmed: 0 for "Level 0", 1 for "Level 1".
        on: Option<usize>,
        /// The segment whose write waits for the device.
        pending: Option<usize>,
        /// Whether a segment can be used.
        enabled: bool,
    },
    /// No value: the row says why, with "—" (mock :1049).
    Missing(String),
}

/// The ambient level, drawn only while Ambient Sound is the confirmed mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmbView {
    /// The slider, 0 to 3 (mock :1035) or to the model's own highest, if that is lower.
    Slider {
        /// The highest level ([`top_level`]).
        top: u8,
        /// The confirmed level.
        value: u8,
        /// Whether the slider can be used.
        enabled: bool,
    },
    /// No value: the row says why, with "—" (mock :1034).
    Missing(String),
}

/// The "Listening mode" group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeGroup {
    /// The segments and the status line under them.
    pub block: ModeBlock,
    /// Why there is no Adaptive segment, on a model where a source lists it and dc-api refuses it
    /// (the mock's `gxModeNote`, G127).
    pub adaptive_note: Option<String>,
    /// The mode a "Try again" of the status line writes: `None` while the mode cannot be
    /// changed (the link is not live or a write waits, plan :727).
    pub mode_retry: Option<NoiseControl>,
    /// The noise cancelling level, in Noise Cancelling.
    pub anc: Option<AncView>,
    /// The ambient level, in Ambient Sound.
    pub amb: Option<AmbView>,
    /// The line about the write of the level shown.
    pub line: WriteLine,
    /// The setting a "Try again" of `line` writes: `None` while the level cannot be changed.
    pub line_retry: Option<GalaxySetting>,
    /// Whether the "Try again" of `line` can be used: the level can be changed (plan :727).
    pub line_enabled: bool,
}

/// One row of "More" (mock :1059-1065).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoreRow {
    /// The sub page it opens.
    pub page: SubPage,
    /// Its title.
    pub title: &'static str,
    /// The line under the title.
    pub sub: String,
}

/// The page of a Galaxy device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalaxyPage {
    /// Which state the page is in.
    pub status: GalaxyStatus,
    /// The hero.
    pub hero: HeroView,
    /// The banner under the hero.
    pub banner: Option<PageBanner>,
    /// The "Earbuds" group: empty in a state that replaces the settings.
    pub earbuds: Vec<EarbudRow>,
    /// The "Listening mode" group: `None` in a state that replaces the settings.
    pub mode: Option<ModeGroup>,
    /// The rows of "More": empty in a state that replaces the settings.
    pub more: Vec<MoreRow>,
    /// The footnote: `None` in a state that replaces the settings.
    pub footnote: Option<String>,
}

/// `text` with its first letter in lower case, for a message that follows "Noise control: ".
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Whether the link is up with current values.
fn is_live(link: &LinkView) -> bool {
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

/// What follows a value that is not current (mock :1045): " · last known" for every value while
/// the device is not connected (none is current then, rule A1), else " · as of HH:MM" for a value
/// that went stale. On a link that is up, the mark comes from the reading's own freshness, never
/// from the link alone, so a value kept from before a drop is marked even once the link is up
/// again (rule A2).
fn old_suffix(link: LinkState, stale: Option<Timestamp>, now: &Now) -> String {
    match (link, stale) {
        (LinkState::NotConnected { .. }, _) => " \u{b7} last known".to_owned(),
        (_, Some(at)) => format!(" \u{b7} as of {}", clock_time(at, &now.tz)),
        (
            LinkState::Connecting
            | LinkState::Connected { .. }
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. },
            None,
        ) => String::new(),
    }
}

/// How a reading dates the line that tells it.
#[derive(Clone, Copy)]
enum Dated {
    /// The reading has no value: the line tells none of it.
    NoValue,
    /// The value is current.
    Current,
    /// The value went stale at this time.
    StaleSince(Timestamp),
}

/// How `r` dates the line that tells it.
fn dating<T>(r: &Reading<T>) -> Dated {
    match r {
        Reading::Value { .. } => stale_of(r).map_or(Dated::Current, Dated::StaleSince),
        Reading::Unsupported { .. } | Reading::Error(_) => Dated::NoValue,
    }
}

/// `sub` followed by the mark of the values it tells (see [`old_suffix`]): the oldest time one
/// of them went stale. A line that tells no value has no mark.
fn marked(link: LinkState, sub: String, values: &[Dated], now: &Now) -> String {
    let mut told = false;
    let mut stale: Option<Timestamp> = None;
    for value in values {
        match value {
            Dated::NoValue => {}
            Dated::Current => told = true,
            Dated::StaleSince(at) => {
                told = true;
                stale = Some(stale.map_or(*at, |s| s.min(*at)));
            }
        }
    }
    if !told {
        return sub;
    }
    format!("{sub}{}", old_suffix(link, stale, now))
}

/// The mock's `WEAR` (:942).
fn wear_word(w: WearState) -> String {
    match w {
        WearState::Wearing => "In ear".to_owned(),
        WearState::Idle => "Out of the case, not worn".to_owned(),
        WearState::Case => "In the case".to_owned(),
        WearState::ClosedCase => "In the closed case".to_owned(),
        WearState::Disconnected => "Not connected".to_owned(),
        // The 2019 Buds send this one code for an earbud that is not worn; see `wear_cell`.
        WearState::Unknown(0) => "Not worn".to_owned(),
        WearState::Unknown(n) => unrecognised(n),
    }
}

/// The line under a wear value that does not say everything: the one code of the 2019 Buds for an
/// earbud that is not worn does not say whether it is in the case or out of it.
fn wear_sub(w: WearState) -> Option<String> {
    match w {
        WearState::Unknown(0) => Some("Not known whether it is in the case".to_owned()),
        WearState::Unknown(_)
        | WearState::Disconnected
        | WearState::Wearing
        | WearState::Idle
        | WearState::Case
        | WearState::ClosedCase => None,
    }
}

/// The "Earbuds" group (mock :1047-1048).
fn earbuds(s: &DeviceSnapshot, g: &GalaxyReadings, now: &Now) -> Vec<EarbudRow> {
    let dash = || "\u{2014}".to_owned();
    [("Left earbud", 0), ("Right earbud", 1)]
        .into_iter()
        .map(|(title, index)| {
            let reading = g.wear.get(index).map(|p| &p.reading);
            let old = reading.map_or_else(String::new, |r| old_suffix(s.link, stale_of(r), now));
            let (value, sub) = match reading.map(wear_cell) {
                Some(Cell::Value(w)) => (format!("{}{old}", wear_word(w)), wear_sub(w)),
                Some(Cell::Unrecognised(n)) => (format!("{}{old}", unrecognised(n)), None),
                Some(Cell::OutOfRange(n)) => (dash(), Some(out_of_range(n))),
                Some(Cell::Missing(why)) => (dash(), Some(why.to_owned())),
                Some(Cell::Unsupported(why) | Cell::Error(why)) => (dash(), Some(why)),
                None => (dash(), Some("Not read yet".to_owned())),
            };
            EarbudRow { title, value, sub }
        })
        .collect()
}

/// The list mode a Galaxy mode is drawn as; Adaptive is none of them.
fn listening_of(m: NoiseControl) -> Option<ListeningMode> {
    match m {
        NoiseControl::NoiseReduction => Some(ListeningMode::NoiseCancelling),
        NoiseControl::Ambient => Some(ListeningMode::Ambient),
        NoiseControl::Off => Some(ListeningMode::Off),
        NoiseControl::Adaptive | NoiseControl::Unknown(_) => None,
    }
}

/// The segment that sets Adaptive. It is none of the listening modes, so Wind, which no Galaxy
/// model has, only names the segment for the click (as an OPPO-family Adaptive segment), and
/// [`Face::Adaptive`] draws it.
pub const ADAPTIVE_SEGMENT: ListeningMode = ListeningMode::Wind;

/// The segment of a mode: its name for the click, its label and its face.
fn segment_of(mode: NoiseControl) -> Option<(ListeningMode, &'static str, Face)> {
    match mode {
        NoiseControl::Adaptive => Some((ADAPTIVE_SEGMENT, "Adaptive", Face::Adaptive)),
        NoiseControl::NoiseReduction
        | NoiseControl::Ambient
        | NoiseControl::Off
        | NoiseControl::Unknown(_) => listening_of(mode).map(|m| (m, mode_label(m), Face::Mode)),
    }
}

/// Why the strip has no Adaptive segment, where the model may have it (the mock's `gxModeNote`).
fn adaptive_note(s: &DeviceSnapshot) -> Option<String> {
    match adaptive(s) {
        Adaptive::NotChecked { model } => Some(format!(
            "Device Center cannot set Adaptive on the {model} yet, because it has not been checked on this model. Use the Galaxy Wearable app."
        )),
        Adaptive::Offered | Adaptive::NotOnModel => None,
    }
}

/// The note under the mode buttons when the mode is not one the model has (mock :974-975, :681).
fn mode_note(s: &DeviceSnapshot, g: &GalaxyReadings) -> Option<String> {
    let unknown = |m: &NoiseControl| match m {
        NoiseControl::Unknown(n) => Some(*n),
        NoiseControl::Off
        | NoiseControl::NoiseReduction
        | NoiseControl::Ambient
        | NoiseControl::Adaptive => None,
    };
    match cell_enum(&g.noise_control, unknown) {
        Cell::Value(NoiseControl::Adaptive) => match adaptive(s) {
            // The status line tells it by name, whether or not the strip has a segment for it.
            Adaptive::Offered | Adaptive::NotChecked { .. } => None,
            Adaptive::NotOnModel => Some(
                "Noise control: Adaptive, which this model does not offer. Device Center does not know this mode."
                    .to_owned(),
            ),
        },
        Cell::Value(NoiseControl::Off | NoiseControl::NoiseReduction | NoiseControl::Ambient) => {
            None
        }
        Cell::Value(NoiseControl::Unknown(n)) | Cell::Unrecognised(n) => Some(format!(
            "Noise control: unrecognised value ({n}). Device Center does not know this mode."
        )),
        Cell::OutOfRange(n) => Some(format!("Noise control: out of range ({n})")),
        Cell::Missing(why) => Some(format!("Noise control: {}", lower_first(why))),
        Cell::Unsupported(why) | Cell::Error(why) => {
            Some(format!("Noise control: {}", lower_first(&why)))
        }
    }
}

/// The refusal of the device's last request, when it was for one of `fields`.
fn refusal_for<'a>(
    s: &DeviceSnapshot,
    writes: &'a Writes,
    fields: &[Field],
) -> Option<&'a ApiError> {
    let (setting, error) = writes.refusal_of(s.id)?;
    match setting {
        Setting::Galaxy(g) if fields.contains(&field_of(g)) => Some(error),
        Setting::Galaxy(_)
        | Setting::Pixel(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_)
        | Setting::Sennheiser(_)
        | Setting::Airpods(_)
        | Setting::Edifier(_)
        | Setting::Vivo(_)
        | Setting::Earbuds(_)
        | Setting::Jbl(_)
        | Setting::Huawei(_)
        | Setting::Jabra(_)
        | Setting::Listening(_)
        | Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::TenBandEqBands(_)
        | Setting::TenBandEqPreset(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Listed(..)
        | Setting::Dsee(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_)
        | Setting::Bose(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Gfps(_) => None,
    }
}

/// The mode line while the link is connected but the mode is not yet read again (gap G84).
const MODE_CONNECTED_STALE: &str = "Last known mode. Waiting for the earbuds to report it.";

/// The line of a mode that cannot be changed: when it is from and why the controls are off
/// (design/mock/index.html `modesBlock`), as every other brand's.
fn dated_mode(
    s: &DeviceSnapshot,
    mode: &Reading<WriteState<NoiseControl>>,
    now: &Now,
) -> ModeStatus {
    match mode {
        Reading::Value { freshness, .. } => earlier_status(s, freshness, now),
        Reading::Unsupported { .. } | Reading::Error(_) => ModeStatus::LastKnown,
    }
}

/// The line of a mode that can be changed, in the mock's order: waiting, not confirmed, refused,
/// confirmed (`modesBlock`). A line that names Adaptive, which is none of the listening modes, has
/// the same words (G127).
fn live_mode_status(
    s: &DeviceSnapshot,
    state: Option<&WriteState<NoiseControl>>,
    refusal: Option<&ApiError>,
) -> ModeStatus {
    let line = |text: String, failed| ModeStatus::Line { text, failed };
    match state {
        Some(WriteState::Pending { requested, .. }) => match listening_of(*requested) {
            Some(mode) => ModeStatus::Waiting { mode },
            None => line(
                format!(
                    "Waiting for {} to confirm {}\u{2026}",
                    display_name(s),
                    mode_word(*requested)
                ),
                false,
            ),
        },
        Some(WriteState::NotConfirmed {
            requested,
            last_confirmed,
        }) => match (listening_of(*requested), listening_of(*last_confirmed)) {
            (Some(requested), Some(still)) => ModeStatus::Failed { requested, still },
            (None, _) | (_, None) => line(
                format!(
                    "{} did not confirm {}. Still on {}.",
                    display_name(s),
                    mode_word(*requested),
                    mode_word(*last_confirmed)
                ),
                true,
            ),
        },
        Some(WriteState::Confirmed(mode)) => match (refusal, listening_of(*mode)) {
            (Some(error), _) => ModeStatus::Refused(sentence(&error.to_string())),
            (None, Some(mode)) => ModeStatus::Confirmed { mode },
            (None, None) => line(
                format!("{} \u{b7} confirmed by the device", mode_word(*mode)),
                false,
            ),
        },
        None => ModeStatus::LastKnown,
    }
}

/// The mode block: the buttons and the status line under them (mock :671-685), and the mode a
/// "Try again" writes.
fn mode_block(
    s: &DeviceSnapshot,
    g: &GalaxyReadings,
    writes: &Writes,
    now: &Now,
) -> (ModeBlock, Option<NoiseControl>) {
    let can = can_change_field(s, Field::Mode, &g.noise_control, writes);
    let live = can_write(s, &g.noise_control);
    let state = g.noise_control.value();
    let shown = state.map(|w| *w.shown());
    let requested = match state {
        Some(WriteState::Pending { requested, .. }) => Some(*requested),
        Some(WriteState::Confirmed(_) | WriteState::NotConfirmed { .. }) | None => None,
    };
    // Only the modes the model takes (dc-api: the protocol's own gate) get a button.
    let buttons = offered_modes(s)
        .into_iter()
        .filter_map(|mode| segment_of(mode).map(|segment| (mode, segment)))
        .map(|(mode, (segment, label, face))| ModeButton {
            mode: segment,
            label,
            short: None,
            face,
            on: shown == Some(mode),
            pending: requested == Some(mode) && shown != Some(mode),
            enabled: can,
        })
        .collect();
    let refusal = refusal_for(s, writes, &[Field::Mode]);
    let status = if let Some(note) = mode_note(s, g) {
        ModeStatus::Note(note)
    } else if !live && matches!(s.link, LinkState::Connected { .. }) {
        // The link is up but the mode is still the value from before (the capsule says
        // "Connected"), so "Connect the device" would be wrong. No mock copy: gap G84.
        ModeStatus::Note(MODE_CONNECTED_STALE.to_owned())
    } else if !live {
        dated_mode(s, &g.noise_control, now)
    } else {
        live_mode_status(s, state, refusal)
    };
    let retry = match state {
        Some(WriteState::NotConfirmed { requested, .. }) => Some(*requested),
        Some(WriteState::Confirmed(_) | WriteState::Pending { .. }) | None => None,
    };
    (
        ModeBlock {
            buttons,
            status,
            retry_enabled: can,
            ambient: None,
        },
        retry,
    )
}

/// The noise cancelling level (mock :1049-1050).
fn anc_view(s: &DeviceSnapshot, g: &GalaxyReadings, writes: &Writes, top: u8) -> AncView {
    let enabled = can_change_field(s, Field::Anc, &g.anc_level, writes);
    match cell(&g.anc_level) {
        Cell::Value(level) if level > top => AncView::Missing(out_of_range(u32::from(level))),
        Cell::Value(level) => {
            let pending = match g.anc_level.value() {
                Some(WriteState::Pending { requested, .. }) if *requested != level => {
                    Some(usize::from(*requested)).filter(|p| *p <= usize::from(top))
                }
                Some(
                    WriteState::Pending { .. }
                    | WriteState::Confirmed(_)
                    | WriteState::NotConfirmed { .. },
                )
                | None => None,
            };
            AncView::Segments {
                top,
                on: Some(usize::from(level)),
                pending,
                enabled,
            }
        }
        Cell::Unrecognised(n) => AncView::Missing(unrecognised(n)),
        Cell::OutOfRange(n) => AncView::Missing(out_of_range(n)),
        Cell::Missing(why) => AncView::Missing(why.to_owned()),
        Cell::Unsupported(why) | Cell::Error(why) => AncView::Missing(why),
    }
}

/// The model whose [`EXTRA_LOUD`] level is told by its number.
const BUDS2: &str = "Galaxy Buds2";
/// The ambient level of the extra-loud setting, one above the highest the Buds2 is asked for, so dc-api
/// reports it as out of range. derived-upstream: BudsLink `GalaxyBuds2.js:13` (`ambientExtraLoud`) and
/// `GalaxyBudsPlus.js:13` ("3 if `ExtraLoud` is set"), c7d169b.
const EXTRA_LOUD: u32 = 3;

/// The ambient level (mock :1034-1035; the Buds2: scenes `galaxy-ambient`, `-wait`, `-loud`).
fn amb_view(s: &DeviceSnapshot, g: &GalaxyReadings, writes: &Writes, top: u8) -> AmbView {
    let enabled = can_change_field(s, Field::Amb, &g.ambient_level, writes);
    match cell(&g.ambient_level) {
        Cell::Value(value) if value <= top => AmbView::Slider {
            top,
            value,
            enabled,
        },
        // A level above the slider's top is a real one: dc-protocol reads a level above the model's
        // own highest as out of range. The slider cannot show it, so the row says it.
        Cell::Value(value) => AmbView::Missing(format!("Level {value}")),
        Cell::OutOfRange(EXTRA_LOUD) if s.model == Some(BUDS2) => {
            AmbView::Missing(format!("Level {EXTRA_LOUD}"))
        }
        Cell::Unrecognised(n) => AmbView::Missing(unrecognised(n)),
        Cell::OutOfRange(n) => AmbView::Missing(out_of_range(n)),
        Cell::Missing(why) => AmbView::Missing(why.to_owned()),
        Cell::Unsupported(why) | Cell::Error(why) => AmbView::Missing(why),
    }
}

/// The retry of a level write that was not confirmed: the setting asked for.
fn level_retry(g: &GalaxyReadings, field: Option<Field>) -> Option<GalaxySetting> {
    match field? {
        Field::Anc => match g.anc_level.value() {
            Some(WriteState::NotConfirmed { requested, .. }) => {
                Some(GalaxySetting::AncLevel(*requested))
            }
            Some(WriteState::Confirmed(_) | WriteState::Pending { .. }) | None => None,
        },
        Field::Amb => match g.ambient_level.value() {
            Some(WriteState::NotConfirmed { requested, .. }) => {
                Some(GalaxySetting::AmbientLevel(*requested))
            }
            Some(WriteState::Confirmed(_) | WriteState::Pending { .. }) | None => None,
        },
        Field::Mode
        | Field::Eq
        | Field::Detect
        | Field::Tmo
        | Field::OneBud
        | Field::Lock
        | Field::Dtap
        | Field::Sidetone
        | Field::Bal
        | Field::Touch
        | Field::Cycle
        | Field::Custom
        | Field::LowLatency
        | Field::Switch(_)
        | Field::Curve
        | Field::Find => None,
    }
}

/// The "Listening mode" group.
fn mode_group(s: &DeviceSnapshot, g: &GalaxyReadings, writes: &Writes, now: &Now) -> ModeGroup {
    let (block, mode_retry) = mode_block(s, g, writes, now);
    let confirmed = g.noise_control.value().map(|w| *w.shown());
    // A model whose level dc-api refuses has no level row: the sources disagree on its levels or it
    // has none (design/mock/NOTES.md "Galaxy settings not in the app yet", 1, G127).
    let (anc, amb, field) = match confirmed {
        Some(NoiseControl::NoiseReduction) => {
            let anc = top_level(s, Field::Anc).map(|top| anc_view(s, g, writes, top));
            let field = anc.as_ref().map(|_| Field::Anc);
            (anc, None, field)
        }
        Some(NoiseControl::Ambient) => {
            let amb = top_level(s, Field::Amb).map(|top| amb_view(s, g, writes, top));
            let field = amb.as_ref().map(|_| Field::Amb);
            (None, amb, field)
        }
        Some(NoiseControl::Off | NoiseControl::Adaptive | NoiseControl::Unknown(_)) | None => {
            (None, None, None)
        }
    };
    let fields: Vec<Field> = field.into_iter().collect();
    let refusal = refusal_for(s, writes, &fields);
    let mode_can = can_change_field(s, Field::Mode, &g.noise_control, writes);
    let line_enabled = match field {
        Some(Field::Anc) => can_change_field(s, Field::Anc, &g.anc_level, writes),
        Some(Field::Amb) => can_change_field(s, Field::Amb, &g.ambient_level, writes),
        Some(
            Field::Mode
            | Field::Eq
            | Field::Detect
            | Field::Tmo
            | Field::OneBud
            | Field::Lock
            | Field::Dtap
            | Field::Sidetone
            | Field::Bal
            | Field::Touch
            | Field::Cycle
            | Field::Custom
            | Field::LowLatency
            | Field::Switch(_)
            | Field::Curve
            | Field::Find,
        )
        | None => false,
    };
    ModeGroup {
        block,
        adaptive_note: adaptive_note(s),
        mode_retry: mode_retry.filter(|_| mode_can),
        anc,
        amb,
        line: write_line(s, g, refusal, &fields),
        line_retry: level_retry(g, field).filter(|_| line_enabled),
        line_enabled,
    }
}

/// How a setting that is on or off is told in a sub line (mock `gOnOff`, :1038).
fn on_off_word(c: &Cell<bool>) -> String {
    match c {
        Cell::Value(true) => "on".to_owned(),
        Cell::Value(false) => "off".to_owned(),
        Cell::Missing(why) => match *why {
            "The earbuds did not answer" => "no answer".to_owned(),
            "Not reported by this firmware" => "not reported".to_owned(),
            other => lower_first(other),
        },
        Cell::Unsupported(why) => lower_first(why.trim_end_matches('.')),
        Cell::Error(why) => lower_first(why),
        Cell::Unrecognised(n) => unrecognised(*n).to_lowercase(),
        Cell::OutOfRange(n) => out_of_range(*n).to_lowercase(),
    }
}

/// A touch action inside the sub line (mock `tn`, :1052).
fn touch_word(a: TouchAction) -> String {
    match a {
        TouchAction::Unknown(n) => format!("unrecognised ({n})"),
        TouchAction::VoiceAssistant
        | TouchAction::NoiseControl
        | TouchAction::Volume
        | TouchAction::SpotifySpotOn
        | TouchAction::OtherLeft
        | TouchAction::OtherRight => touch_label(a),
    }
}

/// The Touch and hold sub line.
fn touch_text(g: &GalaxyReadings) -> String {
    let dash = || "\u{2014}".to_owned();
    match cell(&g.touch_and_hold) {
        Cell::Value(h) => {
            let (left, right) = (touch_word(h.left), touch_word(h.right));
            if left == right {
                left
            } else {
                format!("left {left}, right {right}")
            }
        }
        Cell::Unrecognised(n) => format!("unrecognised ({n})"),
        Cell::OutOfRange(n) => format!("out of range ({n})"),
        Cell::Missing(_) | Cell::Unsupported(_) | Cell::Error(_) => dash(),
    }
}

/// The About row's sub line.
fn firmware_text(s: &DeviceSnapshot) -> String {
    match &s.firmware {
        Reading::Value { value, .. } => format!("Firmware {value}"),
        Reading::Error(ReadError::NotReadYet | ReadError::NotReported) => {
            "Firmware: not reported yet".to_owned()
        }
        Reading::Unsupported { reason } => format!("Firmware: {reason}"),
        Reading::Error(
            e @ (ReadError::NotConnected
            | ReadError::ModelNotRecognised
            | ReadError::FeatureNotOnModel
            | ReadError::LinkDropped
            | ReadError::ControlChannelBusy
            | ReadError::HeldBySystem
            | ReadError::ConnectionRefused
            | ReadError::NoReply
            | ReadError::InvalidValue { .. }),
        ) => format!("Firmware: {}", lower_first(&e.to_string())),
    }
}

/// The equalizer and balance words of the Sound row of "More".
fn sound_words(g: &GalaxyReadings) -> (String, String) {
    let dash = || "\u{2014}".to_owned();
    let eq = match cell_enum(&g.eq, |e| match e {
        GalaxyEq::Unknown(n) => Some(*n),
        GalaxyEq::Off
        | GalaxyEq::BassBoost
        | GalaxyEq::Soft
        | GalaxyEq::Dynamic
        | GalaxyEq::Clear
        | GalaxyEq::TrebleBoost
        | GalaxyEq::Custom => None,
    }) {
        Cell::Value(e) => value_label(&GalaxySetting::Eq(e)),
        Cell::Unrecognised(n) => unrecognised(n),
        Cell::OutOfRange(n) => out_of_range(n),
        Cell::Missing(_) | Cell::Unsupported(_) | Cell::Error(_) => dash(),
    };
    let balance = match cell(&g.stereo_balance) {
        Cell::Value(n) => format!("Balance {n} of 32"),
        Cell::OutOfRange(n) => format!("Balance {}", out_of_range(n).to_lowercase()),
        Cell::Unrecognised(n) => format!("Balance {}", unrecognised(n).to_lowercase()),
        Cell::Missing(_) | Cell::Unsupported(_) | Cell::Error(_) => "Balance \u{2014}".to_owned(),
    };
    (eq, balance)
}

/// The rows of "More" (mock :1059-1065).
fn more_rows(s: &DeviceSnapshot, g: &GalaxyReadings, now: &Now) -> Vec<MoreRow> {
    let mark = |sub: String, values: &[Dated]| marked(s.link, sub, values, now);
    let (eq, balance) = sound_words(g);
    let touch = touch_text(g);
    let custom = on_off_word(&match cell(&g.ambient_custom) {
        Cell::Value(c) => Cell::Value(c.enabled),
        Cell::Unrecognised(n) => Cell::Unrecognised(n),
        Cell::OutOfRange(n) => Cell::OutOfRange(n),
        Cell::Missing(w) => Cell::Missing(w),
        Cell::Unsupported(w) => Cell::Unsupported(w),
        Cell::Error(w) => Cell::Error(w),
    });
    let firmware = firmware_text(s);
    let word = |c: Cell<bool>| on_off_word(&c);
    vec![
        MoreRow {
            page: SubPage::GalaxyNoise,
            title: "Noise Control",
            sub: mark(
                format!(
                    "Voice detection: {} \u{b7} One earbud: {}",
                    word(cell(&g.detect_conversations)),
                    word(cell(&g.one_earbud))
                ),
                &[dating(&g.detect_conversations), dating(&g.one_earbud)],
            ),
        },
        MoreRow {
            page: SubPage::GalaxySound,
            title: "Sound",
            sub: mark(
                format!("Equalizer: {eq} \u{b7} {balance}"),
                &[dating(&g.eq), dating(&g.stereo_balance)],
            ),
        },
        MoreRow {
            page: SubPage::GalaxyAmbient,
            title: "Ambient Sound",
            sub: mark(
                format!(
                    "Custom: {custom} \u{b7} Sidetone: {}",
                    word(cell(&g.sidetone))
                ),
                &[dating(&g.ambient_custom), dating(&g.sidetone)],
            ),
        },
        MoreRow {
            page: SubPage::GalaxyControls,
            title: "Controls & Gestures",
            sub: mark(
                format!(
                    "Touch and hold: {touch} \u{b7} Touch lock: {}",
                    word(cell(&g.touch_lock))
                ),
                &[dating(&g.touch_and_hold), dating(&g.touch_lock)],
            ),
        },
        // design/mock/index.html `fRows` (New features 3): its line is not a reading, so it is
        // never marked old.
        MoreRow {
            page: SubPage::GalaxyEar,
            title: super::ear::ROW_TITLE,
            sub: super::ear::row_sub(s).to_owned(),
        },
        // design/mock/index.html `fRows` (New features 6): its line is the sound system's,
        // filled in by the screen (`AppCore::codec_row_sub`).
        MoreRow {
            page: SubPage::Connection,
            title: crate::view::connection::ROW_TITLE,
            sub: String::new(),
        },
        // design/mock/index.html `fRows` (New features 2): its line is the sound system's,
        // filled in by the screen (`AppCore::mic_row_sub`).
        MoreRow {
            page: SubPage::Microphone,
            title: crate::view::microphone::ROW_TITLE,
            sub: String::new(),
        },
        MoreRow {
            page: SubPage::About,
            title: "About",
            sub: mark(firmware, &[dating(&s.firmware)]),
        },
    ]
}

/// The banner of a state that replaces the settings (mock :998-1001), drawn on the device page
/// and on every sub page (mock :913 `gBanner(d) + pageGSub(d)`). `None` for
/// [`GalaxyStatus::Ready`].
///
/// `request` is the device's connect or disconnect asked for here, if any: while the earbuds are
/// unread it speaks first (design/mock/index.html `fBanner`, New features).
pub fn gs_banner(
    s: &DeviceSnapshot,
    st: GalaxyStatus,
    now: &Now,
    request: Option<LinkRequest>,
) -> Option<PageBanner> {
    let banner = |tone, bold: String, rest: &str| PageBanner {
        tone,
        bold,
        rest: rest.to_owned(),
        actions: Vec::new(),
        retry_without_settings: false,
    };
    match st {
        GalaxyStatus::Ready => None,
        GalaxyStatus::Busy => Some(banner(
            BannerTone::Err,
            "Another app is using the control channel.".to_owned(),
            "The earbuds are connected for audio, but Device Center cannot read or change them. Device Center keeps trying and reads them as soon as the other app lets go.",
        )),
        // design/mock/index.html `fBanner` (New features, approved 2026-12-05): a refused or
        // failed connect speaks first; otherwise Connect is the way forward (G6 closed).
        GalaxyStatus::Unread => request
            .and_then(|r| request_link_banner(s, now, Scope::Device, r))
            .or_else(|| {
                Some(PageBanner {
                    actions: vec![BannerAction::Connect],
                    ..banner(
                        BannerTone::Info,
                        "Not connected.".to_owned(),
                        "Nothing has been read from the earbuds since Device Center started, so no battery or settings are shown.",
                    )
                })
            }),
        GalaxyStatus::Connecting => Some(banner(
            BannerTone::Info,
            "Connecting\u{2026}".to_owned(),
            "Battery and settings appear when the earbuds answer.",
        )),
    }
}

/// The batteries of the hero. A state that replaces the settings draws no percentage, with its
/// note (mock :984). A model that does not report charging (the Buds Pro, design spec section
/// 4.1) has no bolt and no "charging"; one that does (dc-api: its capability table) shows the
/// bolt and the note every other brand's battery shows, only for a current value (`batteries`).
fn hero_batteries(s: &DeviceSnapshot, st: GalaxyStatus) -> Vec<BatteryView> {
    let copy = status_copy(st);
    let reports_charging = dc_api::galaxy_reports_charging(s);
    batteries(s)
        .into_iter()
        .map(|b| match copy {
            Some(copy) => BatteryView {
                percent: None,
                charging: false,
                level: Level::Old,
                note: Some(copy.part_note.to_owned()),
                ..b
            },
            None if reports_charging => b,
            None => BatteryView {
                charging: false,
                note: b.note.filter(|n| n != "charging"),
                ..b
            },
        })
        .collect()
}

/// When the oldest of the Galaxy readings that were polled (read once, in answer to our request)
/// was read, if any was: the device page and its sub pages draw them.
fn oldest_poll(s: &DeviceSnapshot, g: &GalaxyReadings) -> Option<Timestamp> {
    fn read_at<T>(r: &Reading<T>) -> Option<Timestamp> {
        match r {
            Reading::Value {
                freshness: Freshness::Snapshot { read_at },
                ..
            } => Some(*read_at),
            Reading::Value {
                freshness: Freshness::Live { .. } | Freshness::Stale { .. },
                ..
            }
            | Reading::Unsupported { .. }
            | Reading::Error(_) => None,
        }
    }
    g.wear
        .iter()
        .map(|p| read_at(&p.reading))
        .chain([
            read_at(&s.firmware),
            read_at(&g.noise_control),
            read_at(&g.ambient_level),
            read_at(&g.anc_level),
            read_at(&g.noise_cycle),
            read_at(&g.detect_conversations),
            read_at(&g.conversation_timeout),
            read_at(&g.eq),
            read_at(&g.stereo_balance),
            read_at(&g.touch_lock),
            read_at(&g.touch_and_hold),
            read_at(&g.sidetone),
            read_at(&g.one_earbud),
            read_at(&g.outside_double_tap),
            read_at(&g.ambient_custom),
            read_at(&g.low_latency),
        ])
        .chain(g.more.switches.values().map(read_at))
        .flatten()
        .min()
}

/// The link as the hero tells it. A live link whose page draws a value that was only polled is
/// not live: the capsule says when that value was read (mock :607, "Connected · last read …",
/// the grey dot), never "live" (rule A2). A battery push does not make a polled setting live.
fn hero_link(s: &DeviceSnapshot, g: &GalaxyReadings) -> LinkView {
    let link = link_view(s);
    match (link, oldest_poll(s, g)) {
        (LinkView::Live { .. }, Some(at)) => LinkView::Snapshot { at },
        (
            LinkView::Live { .. }
            | LinkView::Snapshot { .. }
            | LinkView::Earlier { .. }
            | LinkView::NoValues
            | LinkView::Connecting { .. }
            | LinkView::Busy
            | LinkView::Lost { .. }
            | LinkView::Reconnecting { .. }
            | LinkView::NotResponding { .. }
            | LinkView::NotConnected { .. },
            _,
        ) => link,
    }
}

/// The page of the Galaxy device `s`, or `None` when it is not a Galaxy device.
///
/// `request` is the device's connect or disconnect asked for here, if any.
pub fn page(
    s: &DeviceSnapshot,
    writes: &Writes,
    now: &Now,
    request: Option<LinkRequest>,
) -> Option<GalaxyPage> {
    let g = s.galaxy.as_ref()?;
    let st = status(s)?;
    let link = hero_link(s, g);
    let fresh = match status_copy(st).and_then(|c| c.fresh_text) {
        Some(text) => FreshLine {
            kind: FreshKind::Plain,
            text: text.to_owned(),
        },
        None => fresh_line(&link, now, false),
    };
    let loading = st == GalaxyStatus::Connecting && device_in_flight(s, now);
    let hero = HeroView {
        fresh,
        batteries: hero_batteries(s, st),
        loading,
        batteries_loading: if loading {
            battery_loading(s, now)
        } else {
            vec![false; s.parts.len()]
        },
    };
    if st != GalaxyStatus::Ready {
        return Some(GalaxyPage {
            status: st,
            hero,
            banner: gs_banner(s, st, now, request),
            earbuds: Vec::new(),
            mode: None,
            more: Vec::new(),
            footnote: None,
        });
    }
    let banner = link_banner(s, now, Scope::Device, request);
    let mut footnote = "Every setting shows what the earbuds last confirmed.".to_owned();
    if !is_live(&link) {
        footnote.push_str(" Changes are off while not connected.");
    } else if let Some(more) = s.settings_not_tried() {
        footnote = format!("{footnote} {more}");
    }
    Some(GalaxyPage {
        status: st,
        hero,
        banner,
        earbuds: earbuds(s, g, now),
        mode: Some(mode_group(s, g, writes, now)),
        more: more_rows(s, g, now),
        footnote: Some(footnote),
    })
}
