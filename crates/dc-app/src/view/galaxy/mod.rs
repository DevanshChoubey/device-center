//! A Galaxy device's view models: pure functions of a [`DeviceSnapshot`], no egui.
//!
//! This file is the view core every Galaxy page shares (Galaxy Task 16): which state the device
//! is in ([`status`]), the words each state has ([`status_copy`]), what a reading says when it has
//! no value ([`Cell`]), the line under a group while a write waits ([`write_line`]) and the check
//! of a noise control cycle ([`cycle_toggle`]). The pages' own models are in the child modules,
//! each owned by the task its doc line names.
//!
//! Every text here is the approved mock's (`design/mock/index.html`, commit ad7aa27) at the line
//! each item names.

use dc_api::{
    AmbientCustom, ApiError, ConversationTimeout, DeviceSnapshot, GalaxyEq, GalaxyFeature,
    GalaxyReadings, GalaxyRefusal, GalaxySetting, GalaxySwitch, NoiseControl, NoiseCycle,
    TouchAction, WearState, galaxy_can_set, galaxy_can_set_feature, oppo::FindAction,
};
use dc_core::{LinkState, ReadError, Reading, WriteState};

use crate::theme::tokens::ToneFamily;
use crate::view::device::display_name;
use crate::view::kit::sentence;
use crate::writes::Writes;

pub mod about;
pub mod ambient;
pub mod controls;
pub mod ear;
pub mod find;
pub mod home;
pub mod more;
pub mod noise;
pub mod page;
pub mod sound;

/// Whether the device is a Galaxy device the app can read: dc-api reports Galaxy readings for it.
pub fn is_galaxy(s: &DeviceSnapshot) -> bool {
    s.galaxy.is_some()
}

/// Which of the device's states a Galaxy page draws instead of its settings (the mock's `gs`,
/// :976-986). [`GalaxyStatus::Ready`] is every other case: the settings are drawn, each with the
/// reason it has none if it has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalaxyStatus {
    /// Settings are drawn.
    Ready,
    /// Another app holds the control channel (mock :981).
    Busy,
    /// The link is coming up, or is up and nothing has been read on it yet (mock :982).
    Connecting,
    /// Not connected, and nothing has been read since the app started (mock :983).
    Unread,
}

/// How many readings of the device are a value, and whether any is blocked by another app.
struct Tally {
    values: bool,
    busy: bool,
    no_reply: bool,
}

impl Tally {
    fn add<T>(&mut self, r: &Reading<T>) {
        match r {
            Reading::Value { .. } => self.values = true,
            Reading::Error(ReadError::ControlChannelBusy) => self.busy = true,
            // Held by the system is not `busy`, whose copy names another app: as with no reply, the
            // readings say why themselves.
            Reading::Error(
                ReadError::NoReply | ReadError::HeldBySystem | ReadError::ConnectionRefused,
            ) => self.no_reply = true,
            // A new `ReadError` must be placed here: it may mean busy or no answer.
            Reading::Unsupported { .. }
            | Reading::Error(
                ReadError::NotReadYet
                | ReadError::NotConnected
                | ReadError::ModelNotRecognised
                | ReadError::FeatureNotOnModel
                | ReadError::LinkDropped
                | ReadError::NotReported
                | ReadError::InvalidValue { .. },
            ) => {}
        }
    }
}

/// Every reading the Galaxy pages draw: the batteries, the firmware, the wear and the settings.
fn tally(s: &DeviceSnapshot, g: &GalaxyReadings) -> Tally {
    let mut t = Tally {
        values: false,
        busy: false,
        no_reply: false,
    };
    for b in &s.battery {
        t.add(&b.reading);
    }
    t.add(&s.firmware);
    for w in &g.wear {
        t.add(&w.reading);
    }
    t.add(&g.noise_control);
    t.add(&g.ambient_level);
    t.add(&g.anc_level);
    t.add(&g.noise_cycle);
    t.add(&g.detect_conversations);
    t.add(&g.conversation_timeout);
    t.add(&g.eq);
    t.add(&g.stereo_balance);
    t.add(&g.touch_lock);
    t.add(&g.touch_and_hold);
    t.add(&g.sidetone);
    t.add(&g.one_earbud);
    t.add(&g.outside_double_tap);
    t.add(&g.ambient_custom);
    t.add(&g.low_latency);
    for reading in g.more.switches.values() {
        t.add(reading);
    }
    t
}

/// The state of a Galaxy device, or `None` when the device is not a Galaxy one. The first rule
/// that holds wins (the order of the mock's `gs`, :976-986):
///
/// 1. [`GalaxyStatus::Busy`]: a reading says another app holds the control channel.
/// 2. [`GalaxyStatus::Connecting`]: the link is coming up, or it is up and the first read is in
///    flight (ruling 15: no reading is a value, and none says the earbuds did not answer).
/// 3. [`GalaxyStatus::Unread`]: never connected on this run and no reading is a value.
///
/// Every Galaxy model has a session, so no model is drawn as one whose protocol is not ported.
pub fn status(s: &DeviceSnapshot) -> Option<GalaxyStatus> {
    let g = s.galaxy.as_ref()?;
    let t = tally(s, g);
    Some(if t.busy {
        GalaxyStatus::Busy
    } else if t.values {
        GalaxyStatus::Ready
    } else {
        match s.link {
            LinkState::Connecting => GalaxyStatus::Connecting,
            LinkState::Connected { .. } if !t.no_reply => GalaxyStatus::Connecting,
            LinkState::NotConnected { last_seen: None } => GalaxyStatus::Unread,
            LinkState::Connected { .. }
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { last_seen: Some(_) } => GalaxyStatus::Ready,
        }
    })
}

/// The words of a state that replaces the settings: one row of the mock's table (:980-983).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusCopy {
    /// The note under each battery part instead of a percentage.
    pub part_note: &'static str,
    /// The freshness line of the hero. `None` where the screen draws the normal link line.
    pub fresh_text: Option<&'static str>,
    /// The short freshness line of a list card. `None` as for `fresh_text`.
    pub fresh_short: Option<&'static str>,
    /// The note in the navigation (the sidebar row and the card's mode line).
    pub nav_note: &'static str,
}

/// The copy of a state, or `None` for [`GalaxyStatus::Ready`].
///
/// For [`GalaxyStatus::Unread`] the mock's freshness texts are empty, so there is none to draw.
pub fn status_copy(st: GalaxyStatus) -> Option<StatusCopy> {
    match st {
        GalaxyStatus::Ready => None,
        GalaxyStatus::Busy => Some(StatusCopy {
            part_note: "not read",
            fresh_text: Some("Connected for audio \u{b7} control channel in use"),
            fresh_short: Some("Controls in use elsewhere"),
            nav_note: "Control channel in use",
        }),
        GalaxyStatus::Connecting => Some(StatusCopy {
            part_note: "not read yet",
            fresh_text: Some("Connecting\u{2026}"),
            fresh_short: Some("Connecting\u{2026}"),
            nav_note: "Connecting\u{2026}",
        }),
        GalaxyStatus::Unread => Some(StatusCopy {
            part_note: "not read yet",
            fresh_text: None,
            fresh_short: None,
            nav_note: "Not read yet",
        }),
    }
}

/// The line under the Firmware row of the About group of a state that replaces the settings
/// (mock :1042). The value is "—" in each of them. `None` for [`GalaxyStatus::Ready`].
pub fn about_firmware_sub(st: GalaxyStatus) -> Option<String> {
    match st {
        GalaxyStatus::Ready => None,
        GalaxyStatus::Busy => Some("Another app has the control channel".to_owned()),
        GalaxyStatus::Connecting | GalaxyStatus::Unread => Some("Not read yet".to_owned()),
    }
}

/// One setting of the Galaxy pages (the keys of the mock's `GN`, :943-945).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Noise control mode.
    Mode,
    /// Noise cancelling level.
    Anc,
    /// Ambient level.
    Amb,
    /// Equalizer.
    Eq,
    /// Voice detection.
    Detect,
    /// How long voice detection waits.
    Tmo,
    /// Noise control with one earbud.
    OneBud,
    /// Touch lock.
    Lock,
    /// Double tap for volume.
    Dtap,
    /// Sidetone.
    Sidetone,
    /// Stereo balance.
    Bal,
    /// Touch and hold.
    Touch,
    /// The touch and hold noise control cycle.
    Cycle,
    /// Custom ambient sound.
    Custom,
    /// Low latency (the mock's `gxLatency`, G128), on the Sound page.
    LowLatency,
    /// A setting of the newer models ([`more`]).
    Switch(GalaxySwitch),
    /// The own equalizer curve.
    Curve,
    /// Find my earbuds. It has no reading; its row and banner are [`find`]'s.
    Find,
}

/// The setting's name inside a sentence (the mock's `GN`, :943-945).
pub fn field_name(f: Field) -> &'static str {
    match f {
        Field::Mode => "noise control",
        Field::Anc => "noise cancelling level",
        Field::Amb => "ambient level",
        Field::Eq => "equalizer",
        Field::Detect => "voice detection",
        Field::Tmo => "voice detection wait",
        Field::OneBud => "noise control with one earbud",
        Field::Lock => "touch lock",
        Field::Dtap => "double tap for volume",
        Field::Sidetone => "sidetone",
        Field::Bal => "stereo balance",
        Field::Touch => "touch and hold",
        Field::Cycle => "noise control cycle",
        Field::Custom => "custom ambient sound",
        Field::LowLatency => "low latency",
        Field::Switch(switch) => switch.name(),
        Field::Curve => "own equalizer curve",
        Field::Find => "find my earbuds",
    }
}

/// The field a setting is for.
pub fn field_of(setting: &GalaxySetting) -> Field {
    match setting {
        GalaxySetting::NoiseControl(_) => Field::Mode,
        GalaxySetting::AmbientLevel(_) => Field::Amb,
        GalaxySetting::AncLevel(_) => Field::Anc,
        GalaxySetting::NoiseCycle(_) => Field::Cycle,
        GalaxySetting::DetectConversations(_) => Field::Detect,
        GalaxySetting::ConversationTimeout(_) => Field::Tmo,
        GalaxySetting::Eq(_) => Field::Eq,
        GalaxySetting::StereoBalance(_) => Field::Bal,
        GalaxySetting::TouchLock(_) => Field::Lock,
        GalaxySetting::TouchAndHold { .. } => Field::Touch,
        GalaxySetting::Sidetone(_) => Field::Sidetone,
        GalaxySetting::OneEarbud(_) => Field::OneBud,
        GalaxySetting::OutsideDoubleTap(_) => Field::Dtap,
        GalaxySetting::AmbientCustom(_) => Field::Custom,
        GalaxySetting::LowLatency(_) => Field::LowLatency,
        GalaxySetting::Switch(switch, _) => Field::Switch(*switch),
        GalaxySetting::Curve(_) => Field::Curve,
        GalaxySetting::Find(_) => Field::Find,
    }
}

fn on_off(on: bool) -> String {
    if on { "on" } else { "off" }.to_owned()
}

fn unrecognised_lower(n: u8) -> String {
    format!("unrecognised value ({n})")
}

fn mode_label(m: NoiseControl) -> String {
    match m {
        NoiseControl::Off => "Off".to_owned(),
        NoiseControl::NoiseReduction => "Noise Cancelling".to_owned(),
        NoiseControl::Ambient => "Ambient Sound".to_owned(),
        NoiseControl::Adaptive => "Adaptive".to_owned(),
        NoiseControl::Unknown(n) => unrecognised_lower(n),
    }
}

fn eq_label(e: GalaxyEq) -> String {
    match e {
        GalaxyEq::Off => "Off (flat)".to_owned(),
        GalaxyEq::BassBoost => "Bass boost".to_owned(),
        GalaxyEq::Soft => "Soft".to_owned(),
        GalaxyEq::Dynamic => "Dynamic".to_owned(),
        GalaxyEq::Clear => "Clear".to_owned(),
        GalaxyEq::TrebleBoost => "Treble boost".to_owned(),
        GalaxyEq::Custom => "Custom".to_owned(),
        GalaxyEq::Unknown(n) => unrecognised_lower(n),
    }
}

fn timeout_label(t: ConversationTimeout) -> String {
    match t {
        ConversationTimeout::Seconds5 => "5 seconds".to_owned(),
        ConversationTimeout::Seconds10 => "10 seconds".to_owned(),
        ConversationTimeout::Seconds15 => "15 seconds".to_owned(),
        ConversationTimeout::Unknown(n) => unrecognised_lower(n),
    }
}

/// The mock's `TLN` (:934): a touch action inside a sentence.
fn touch_label(a: TouchAction) -> String {
    match a {
        TouchAction::VoiceAssistant => "voice assistant".to_owned(),
        TouchAction::NoiseControl => "noise control".to_owned(),
        TouchAction::Volume => "volume".to_owned(),
        TouchAction::SpotifySpotOn => "Spotify".to_owned(),
        TouchAction::OtherLeft => "other (left action)".to_owned(),
        TouchAction::OtherRight => "other (right action)".to_owned(),
        TouchAction::Unknown(n) => unrecognised_lower(n),
    }
}

/// The mock's `cyc` (:947): the modes of one side, joined, or "none" for a side with no mode.
fn cycle_side_label(c: dc_api::CycleSet) -> String {
    let mut names = Vec::new();
    if c.off {
        names.push("Off");
    }
    if c.ambient {
        names.push("Ambient Sound");
    }
    if c.anc {
        names.push("Noise Cancelling");
    }
    if c.adaptive {
        names.push("Adaptive");
    }
    if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(", ")
    }
}

/// A setting's value inside a sentence (the mock's `gval`, :948-961).
pub fn value_label(setting: &GalaxySetting) -> String {
    match setting {
        GalaxySetting::NoiseControl(m) => mode_label(*m),
        GalaxySetting::AncLevel(n) => format!("level {n}"),
        GalaxySetting::AmbientLevel(n) => n.to_string(),
        GalaxySetting::Eq(e) => eq_label(*e),
        GalaxySetting::ConversationTimeout(t) => timeout_label(*t),
        GalaxySetting::StereoBalance(n) => format!("{n} of 32"),
        GalaxySetting::TouchAndHold { left, right } => {
            let side =
                |a: &Option<TouchAction>| a.map_or_else(|| "not read yet".to_owned(), touch_label);
            format!("left {}, right {}", side(left), side(right))
        }
        GalaxySetting::NoiseCycle(c) => format!(
            "left {}; right {}",
            cycle_side_label(c.left),
            cycle_side_label(c.right)
        ),
        GalaxySetting::AmbientCustom(AmbientCustom {
            enabled,
            left,
            right,
            tone,
        }) => format!(
            "{}, left {left}, right {right}, tone {tone}",
            on_off(*enabled)
        ),
        GalaxySetting::DetectConversations(on)
        | GalaxySetting::TouchLock(on)
        | GalaxySetting::Sidetone(on)
        | GalaxySetting::OneEarbud(on)
        | GalaxySetting::OutsideDoubleTap(on)
        | GalaxySetting::Switch(_, on)
        | GalaxySetting::LowLatency(on) => on_off(*on),
        GalaxySetting::Curve(curve) => curve
            .0
            .iter()
            .map(|gain| crate::view::kit::signed(&i32::from(*gain)))
            .collect::<Vec<_>>()
            .join(", "),
        GalaxySetting::Find(FindAction::Start) => "start".to_owned(),
        GalaxySetting::Find(FindAction::Stop) => "stop".to_owned(),
    }
}

/// Where a write of a reading stands, and the value the reading shows.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    Confirmed,
    Pending,
    NotConfirmed { asked: GalaxySetting },
}

fn phase_of<T: Clone>(
    r: &Reading<WriteState<T>>,
    make: impl Fn(T) -> GalaxySetting,
) -> Option<(Phase, GalaxySetting)> {
    let w = r.value()?;
    let phase = match w {
        WriteState::Confirmed(_) => Phase::Confirmed,
        WriteState::Pending { .. } => Phase::Pending,
        WriteState::NotConfirmed { requested, .. } => Phase::NotConfirmed {
            asked: make(requested.clone()),
        },
    };
    Some((phase, make(w.shown().clone())))
}

/// The reading of `f`, as its phase and shown value.
fn phase(g: &GalaxyReadings, f: Field) -> Option<(Phase, GalaxySetting)> {
    match f {
        Field::Mode => phase_of(&g.noise_control, GalaxySetting::NoiseControl),
        Field::Anc => phase_of(&g.anc_level, GalaxySetting::AncLevel),
        Field::Amb => phase_of(&g.ambient_level, GalaxySetting::AmbientLevel),
        Field::Eq => phase_of(&g.eq, GalaxySetting::Eq),
        Field::Detect => phase_of(&g.detect_conversations, GalaxySetting::DetectConversations),
        Field::Tmo => phase_of(&g.conversation_timeout, GalaxySetting::ConversationTimeout),
        Field::OneBud => phase_of(&g.one_earbud, GalaxySetting::OneEarbud),
        Field::Lock => phase_of(&g.touch_lock, GalaxySetting::TouchLock),
        Field::Dtap => phase_of(&g.outside_double_tap, GalaxySetting::OutsideDoubleTap),
        Field::Sidetone => phase_of(&g.sidetone, GalaxySetting::Sidetone),
        Field::Bal => phase_of(&g.stereo_balance, GalaxySetting::StereoBalance),
        Field::Touch => phase_of(&g.touch_and_hold, |h| GalaxySetting::TouchAndHold {
            left: Some(h.left),
            right: Some(h.right),
        }),
        Field::Cycle => phase_of(&g.noise_cycle, GalaxySetting::NoiseCycle),
        Field::Custom => phase_of(&g.ambient_custom, GalaxySetting::AmbientCustom),
        Field::LowLatency => phase_of(&g.low_latency, GalaxySetting::LowLatency),
        Field::Switch(switch) => phase_of(g.more.switches.get(&switch)?, |on| {
            GalaxySetting::Switch(switch, on)
        }),
        Field::Curve => phase_of(g.more.curve.as_ref()?, GalaxySetting::Curve),
        Field::Find => None,
    }
}

/// Every field with a reading: those of [`FIELDS`], then the settings of the newer models.
pub fn fields() -> impl Iterator<Item = Field> {
    FIELDS
        .into_iter()
        .chain(GalaxySwitch::ALL.into_iter().map(Field::Switch))
        .chain([Field::Curve])
}

/// Every field the mock has with a reading, in the order of its `GN`, then low latency (`gxLatency`).
pub const FIELDS: [Field; 15] = [
    Field::Mode,
    Field::Anc,
    Field::Amb,
    Field::Eq,
    Field::Detect,
    Field::Tmo,
    Field::OneBud,
    Field::Lock,
    Field::Dtap,
    Field::Sidetone,
    Field::Bal,
    Field::Touch,
    Field::Cycle,
    Field::Custom,
    Field::LowLatency,
];

/// The value `f` shows: the last one the device confirmed, never the one asked for. `None` when
/// the reading has no value.
pub fn shown_setting(g: &GalaxyReadings, f: Field) -> Option<GalaxySetting> {
    phase(g, f).map(|(_, setting)| setting)
}

/// Whether any setting waits for the device to confirm it (a write in flight).
pub fn write_waiting(g: &GalaxyReadings) -> bool {
    fields().any(|f| matches!(phase(g, f), Some((Phase::Pending, _))))
}

/// What a control draws for a reading (rule A1: a reading with no value says why).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell<T> {
    /// A value the app knows.
    Value(T),
    /// The earbuds sent a value outside the app's table (the raw value).
    Unrecognised(u8),
    /// The earbuds sent a value outside the allowed range (the raw value).
    OutOfRange(u32),
    /// No value, and this is why, in the mock's words (:1005-1011).
    Missing(&'static str),
    /// No value, because dc-api says the app does not handle it: its `Unsupported { reason }`,
    /// the same words as a sentence (rule A1; "not supported yet" is not "not on this model").
    /// Inside a line that goes on, it is drawn without its full stop.
    Unsupported(String),
    /// No value, because the read failed: the error's own message, as the device page shows it
    /// (G8, `view/device.rs` `read_error_note`).
    Error(String),
}

/// What a reading with no value says: the mock's words where it has them (:1005-1011, :983),
/// dc-api's own sentence for the rest.
fn missing<T, U>(r: &Reading<T>) -> Option<Cell<U>> {
    match r {
        Reading::Value { .. } => None,
        // design/mock/index.html:1007
        Reading::Unsupported { reason } if reason == "not reported by this firmware" => {
            Some(Cell::Missing("Not reported by this firmware"))
        }
        Reading::Unsupported { reason } => Some(Cell::Unsupported(sentence(reason))),
        Reading::Error(ReadError::InvalidValue { raw, .. }) => Some(Cell::OutOfRange(*raw)),
        // design/mock/index.html:1009, :1008
        Reading::Error(ReadError::NoReply) => Some(Cell::Missing("The earbuds did not answer")),
        Reading::Error(ReadError::NotReadYet) => Some(Cell::Missing("Not read yet")),
        Reading::Error(
            e @ (ReadError::NotConnected
            | ReadError::ModelNotRecognised
            | ReadError::FeatureNotOnModel
            | ReadError::LinkDropped
            | ReadError::ControlChannelBusy
            | ReadError::HeldBySystem
            | ReadError::ConnectionRefused
            | ReadError::NotReported),
        ) => Some(Cell::Error(e.to_string())),
    }
}

/// The cell of a setting whose values are all known.
pub fn cell<T: Clone>(r: &Reading<WriteState<T>>) -> Cell<T> {
    match r {
        Reading::Value { value, .. } => Cell::Value(value.shown().clone()),
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => {
            missing(other).unwrap_or(Cell::Missing("Not read yet"))
        }
    }
}

/// The cell of a setting with an `Unknown(n)` value: `unknown` names that raw value.
pub fn cell_enum<T: Clone>(
    r: &Reading<WriteState<T>>,
    unknown: impl Fn(&T) -> Option<u8>,
) -> Cell<T> {
    match cell(r) {
        Cell::Value(v) => match unknown(&v) {
            Some(n) => Cell::Unrecognised(n),
            None => Cell::Value(v),
        },
        other @ (Cell::Unrecognised(_)
        | Cell::OutOfRange(_)
        | Cell::Missing(_)
        | Cell::Unsupported(_)
        | Cell::Error(_)) => other,
    }
}

/// The cell of an earbud's wear state.
pub fn wear_cell(r: &Reading<WearState>) -> Cell<WearState> {
    match r {
        Reading::Value { value, .. } => match value {
            // The 2019 Buds send this one code for an earbud that is not worn (it may be in the case
            // or out); it is a value with a meaning, not an unrecognised code.
            WearState::Unknown(n) if *n != 0 => Cell::Unrecognised(*n),
            WearState::Unknown(_)
            | WearState::Disconnected
            | WearState::Wearing
            | WearState::Idle
            | WearState::Case
            | WearState::ClosedCase => Cell::Value(*value),
        },
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => {
            missing(other).unwrap_or(Cell::Missing("Not read yet"))
        }
    }
}

/// "Unrecognised value (n)": a value outside the app's table (mock :938).
pub fn unrecognised(n: u8) -> String {
    format!("Unrecognised value ({n})")
}

/// "Out of range (n)": a value outside the allowed range (mock :938).
pub fn out_of_range(n: u32) -> String {
    format!("Out of range ({n})")
}

/// The line under a group about the write of one of its fields (the mock's `gMsg`, :1019-1027).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteLine {
    /// Nothing to say.
    None,
    /// A write waits for the device (a spinner and this text).
    Waiting(String),
    /// The device did not confirm: this text, and a "Try again" button the screen draws.
    NotConfirmed {
        /// The text, ending with what the setting still is.
        text: String,
    },
    /// The manager refused the request before it reached the device: its own sentence.
    Refused(String),
    /// The model does not take a change of it: why, which is no error (`.status-line` without `.err`,
    /// design/mock/index.html `gxLatency`).
    NotOffered(String),
}

/// The write line of a group whose fields are `fields`. [`Field::Mode`] has none: the mode uses
/// the existing mode status (mock :1022). A write that waits comes first, then one that was not
/// confirmed, then a refusal.
pub fn write_line(
    s: &DeviceSnapshot,
    g: &GalaxyReadings,
    refusal: Option<&ApiError>,
    fields: &[Field],
) -> WriteLine {
    let name = display_name(s);
    let mut not_confirmed = None;
    for f in fields.iter().filter(|f| **f != Field::Mode) {
        match phase(g, *f) {
            Some((Phase::Pending, _)) => {
                return WriteLine::Waiting(format!(
                    "Waiting for {name} to confirm {}\u{2026}",
                    field_name(*f)
                ));
            }
            Some((Phase::NotConfirmed { .. }, shown)) if not_confirmed.is_none() => {
                not_confirmed = Some(format!(
                    "{name} did not confirm {}. Still {}.",
                    field_name(*f),
                    value_label(&shown)
                ));
            }
            Some((Phase::NotConfirmed { .. } | Phase::Confirmed, _)) | None => {}
        }
    }
    if let Some(text) = not_confirmed {
        return WriteLine::NotConfirmed { text };
    }
    refusal
        .map(|e| WriteLine::Refused(sentence(&e.to_string())))
        .or_else(|| not_offered(s, g, fields))
        .unwrap_or(WriteLine::None)
}

/// The line that says why a setting of `fields` that has a value is shown and not offered: the
/// model does not take a change of it ([`refused_text`]). A setting with no value already says why
/// in its row, the mode and the equalizer have their own status lines and low latency its own
/// reason (`sound::low_latency`), so none of those has a line here.
fn not_offered(s: &DeviceSnapshot, g: &GalaxyReadings, fields: &[Field]) -> Option<WriteLine> {
    fields
        .iter()
        .filter(|f| !matches!(**f, Field::Mode | Field::Eq | Field::LowLatency))
        .find_map(|f| phase(g, *f).and_then(|_| refused_text(s, *f)))
        .map(WriteLine::NotOffered)
}

/// The refusal of a noise control cycle that would leave an earbud with no mode (mock :1266).
pub const CYCLE_REFUSED: &str =
    "Each earbud needs at least one mode. Device Center did not send this change.";

/// One earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The left earbud.
    Left,
    /// The right earbud.
    Right,
}

/// A mode of the noise control cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleMode {
    /// Off.
    Off,
    /// Ambient Sound.
    Ambient,
    /// Noise Cancelling.
    Anc,
    /// Adaptive, on the models whose cycle can hold it.
    Adaptive,
}

/// The cycle with one chip flipped, or [`CYCLE_REFUSED`] when that leaves a side with no mode:
/// nothing is sent then (ruling 19).
///
/// # Errors
/// [`CYCLE_REFUSED`] when the flipped side has no mode left.
pub fn cycle_toggle(
    shown: NoiseCycle,
    side: Side,
    mode: CycleMode,
) -> Result<NoiseCycle, &'static str> {
    let mut next = shown;
    let set = match side {
        Side::Left => &mut next.left,
        Side::Right => &mut next.right,
    };
    let bit = match mode {
        CycleMode::Off => &mut set.off,
        CycleMode::Ambient => &mut set.ambient,
        CycleMode::Anc => &mut set.anc,
        CycleMode::Adaptive => &mut set.adaptive,
    };
    *bit = !*bit;
    if set.off || set.ambient || set.anc || set.adaptive {
        Ok(next)
    } else {
        Err(CYCLE_REFUSED)
    }
}

/// The highest ambient level the page's slider can set (mock :1035 `max="3"`).
pub const AMBIENT_TOP: u8 = 3;
/// No Galaxy model has a level this high: it only ends the search of [`top_level`].
const LEVEL_SEARCH_END: u8 = 16;

/// The highest level the page's control for `f` can set on the device's model: the highest dc-api
/// takes, counted up from 0, and for the ambient slider never above [`AMBIENT_TOP`]. `None` for a
/// model whose level dc-api refuses and for a setting that is not a level.
pub fn top_level(s: &DeviceSnapshot, f: Field) -> Option<u8> {
    let make: fn(u8) -> GalaxySetting = match f {
        Field::Amb => GalaxySetting::AmbientLevel,
        Field::Anc => GalaxySetting::AncLevel,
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
        | Field::Find => return None,
    };
    let top = (0..LEVEL_SEARCH_END)
        .take_while(|level| galaxy_can_set(s, &make(*level)).is_ok())
        .last()?;
    Some(if f == Field::Amb {
        top.min(AMBIENT_TOP)
    } else {
        top
    })
}

/// The kind of setting `f` is, for dc-api's question whether a model takes a change of it.
pub fn feature_of(f: Field) -> GalaxyFeature {
    match f {
        Field::Mode => GalaxyFeature::NoiseControl,
        Field::Anc => GalaxyFeature::AncLevel,
        Field::Amb => GalaxyFeature::AmbientLevel,
        Field::Eq => GalaxyFeature::Eq,
        Field::Detect => GalaxyFeature::DetectConversations,
        Field::Tmo => GalaxyFeature::ConversationTimeout,
        Field::OneBud => GalaxyFeature::OneEarbud,
        Field::Lock => GalaxyFeature::TouchLock,
        Field::Dtap => GalaxyFeature::OutsideDoubleTap,
        Field::Sidetone => GalaxyFeature::Sidetone,
        Field::Bal => GalaxyFeature::StereoBalance,
        Field::Touch => GalaxyFeature::TouchAndHold,
        Field::Cycle => GalaxyFeature::NoiseCycle,
        Field::Custom => GalaxyFeature::AmbientCustom,
        Field::LowLatency => GalaxyFeature::LowLatency,
        Field::Switch(switch) => GalaxyFeature::Switch(switch),
        Field::Curve => GalaxyFeature::Curve,
        Field::Find => GalaxyFeature::Find,
    }
}

/// Why the device's model takes no change of `f` as the page draws its control, as a sentence for
/// a line under the group; `None` when it takes it (dc-api's answer, which is the protocol's own
/// gate). The controls of the two levels stop at [`top_level`], so no model is offered a value it
/// would refuse.
pub fn refused_text(s: &DeviceSnapshot, f: Field) -> Option<String> {
    galaxy_can_set_feature(s, feature_of(f))
        .err()
        .map(|refusal| refusal.reason())
}

/// What the app says about the Adaptive mode of a model (G127), by dc-api's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adaptive {
    /// The model takes it: the strip has a segment for it.
    Offered,
    /// A source lists it for the model and dc-api refuses it: no segment, and a line says why.
    NotChecked {
        /// The model's name.
        model: &'static str,
    },
    /// The model does not have it: no segment and no line.
    NotOnModel,
}

/// Whether the device's model has Adaptive, from the protocol's gate alone.
pub fn adaptive(s: &DeviceSnapshot) -> Adaptive {
    match galaxy_can_set(s, &GalaxySetting::NoiseControl(NoiseControl::Adaptive)) {
        Ok(()) => Adaptive::Offered,
        Err(GalaxyRefusal::NotSupportedYet { model }) => Adaptive::NotChecked { model },
        Err(
            GalaxyRefusal::UnknownModel
            | GalaxyRefusal::NotOnModel { .. }
            | GalaxyRefusal::EqualizerOff
            | GalaxyRefusal::Unproven { .. }
            | GalaxyRefusal::NoSuchValue { .. },
        ) => Adaptive::NotOnModel,
    }
}

/// [`can_change`] for the control of `f`: also the device's model takes a change of it
/// ([`refused_text`]). A setting that is not taken is shown with its value and no control.
pub fn can_change_field<T>(s: &DeviceSnapshot, f: Field, r: &Reading<T>, writes: &Writes) -> bool {
    can_change(s, r, writes) && refused_text(s, f).is_none()
}

/// The noise control modes the device's model takes and the Listening mode strip has a button
/// for, in the strip's order (the mock's `gxView`: Adaptive after Noise Cancelling).
pub fn offered_modes(s: &DeviceSnapshot) -> Vec<NoiseControl> {
    let taken = dc_api::galaxy_noise_modes(s);
    [
        NoiseControl::NoiseReduction,
        NoiseControl::Adaptive,
        NoiseControl::Ambient,
        NoiseControl::Off,
    ]
    .into_iter()
    .filter(|mode| taken.contains(mode))
    .collect()
}

/// Whether a control for `reading` can be used: the device can be written
/// ([`crate::view::device::can_write`]), no request of this app waits for an answer, and no
/// setting of the device waits for its confirmation. While any write waits **every** control of
/// every Galaxy page is off, the mode buttons included (mock :1012, :1032, :1236); the pending
/// control keeps full opacity (mock :373).
pub fn can_change<T>(s: &DeviceSnapshot, r: &Reading<T>, writes: &Writes) -> bool {
    crate::view::device::can_write(s, r)
        && !writes.pending(s.id)
        && !s.galaxy.as_deref().is_some_and(write_waiting)
}

/// Where the device's tone comes from: [`ToneFamily::Galaxy`] for a Galaxy device, otherwise its
/// list position.
pub fn tone_family(s: &DeviceSnapshot) -> ToneFamily {
    if is_galaxy(s) {
        ToneFamily::Galaxy
    } else {
        ToneFamily::Positional
    }
}
