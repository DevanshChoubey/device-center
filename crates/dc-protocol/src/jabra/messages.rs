// The commands, layouts and values are facts read in Kindleshard/unofficial-jabra-elite-8-active
// (commit cb19218), pLum0/JabraLibre (0abedd6), undone37/EarCtl (8ea6751) and
// Omega-Destroyer/PairFree (0ebba78) on 2026-12-21; `docs/jabra-id-audit.md` says which project
// shows what, and which saw it on real earbuds. The code is ours.

//! What this app asks Jabra earbuds, and what it reads in their answers and events.
//!
//! An answer to a noise question does not say which question it answers, so an answer is read
//! together with its request ([`answer`]); the session matches the two by sequence number.

use super::bands::Bands;
use super::extra::{Extra, Unknown};
use super::frame::{Frame, Kind};
use super::guard::{Refusal, encode};

/// The command of questions about the earbuds themselves.
pub(super) const IDENT: u8 = 0x02;
/// The command of connection matters, and of the event subscription.
pub(super) const DEVICE: u8 = 0x0D;
/// The command of the batteries.
pub(super) const STATUS: u8 = 0x12;
/// The command of the settings.
pub(super) const CONFIG: u8 = 0x13;
/// The command of an answer that takes a request.
const ACK: u8 = 0xFF;
/// The command of an answer that refuses a request.
const NACK: u8 = 0xFE;

/// `IDENT`: the firmware version.
pub(super) const FIRMWARE: u8 = 0x03;
/// `IDENT`: the product id.
pub(super) const PRODUCT: u8 = 0x11;
/// `DEVICE`: the event subscription, and every event about the earbuds.
pub(super) const EVENTS: u8 = 0x4C;
/// `STATUS`: the battery levels.
pub(super) const BATTERY: u8 = 0x02;
/// `CONFIG`: the noise controls; the next byte says which.
pub(super) const NOISE: u8 = 0xBE;
/// `NOISE`: the mode.
pub(super) const MODE: u8 = 0x01;
/// `NOISE`: the `HearThrough` level.
pub(super) const LEVEL: u8 = 0x02;
/// `CONFIG`: the music equalizer curve.
pub(super) const CURVE: u8 = 0x7D;
/// `CONFIG`: whether the music equalizer is on.
pub(super) const CURVE_ON: u8 = 0x7E;

/// `CONFIG`: whether an earbud that is taken out is noticed.
pub(super) const WEAR: u8 = 0x92;
/// `CONFIG`: less wind noise. The next byte is 0, in the question too: without it no answer comes.
pub(super) const WIND: u8 = 0xEF;
/// `CONFIG`: whether music pauses when an earbud is taken out. The byte before the value is 0.
pub(super) const AUTO_PAUSE: u8 = 0x8E;

/// The events asked for: the mask the vendor's app ends up with on an Elite 8 Active and an Elite
/// 10. It includes a changed setting (4), the link between the earbuds (7) and the noise mode (9).
pub(super) const EVENT_MASK: [u8; 4] = [0x00, 0x00, 0x02, 0x96];

/// The noise mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Neither.
    Off,
    /// Outside sound is let through.
    HearThrough,
    /// Active noise cancelling.
    Anc,
}

impl NoiseMode {
    const fn byte(self) -> u8 {
        match self {
            Self::Off => 1,
            Self::HearThrough => 2,
            Self::Anc => 4,
        }
    }

    const fn of(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Off),
            2 => Some(Self::HearThrough),
            4 => Some(Self::Anc),
            _ => None,
        }
    }
}

/// How much outside sound `HearThrough` lets in: 0 (least) to 4 (most), as in Jabra's app.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct HearThroughLevel(u8);

impl HearThroughLevel {
    /// The highest level.
    pub const MAX: u8 = 4;
    /// The level that lets in the least sound.
    pub const LEAST: Self = Self(0);

    /// The level, if it is one.
    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level <= Self::MAX {
            Some(Self(level))
        } else {
            None
        }
    }

    /// The level, 0 to 4.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// The earbuds count the other way round: 0 is the most.
    const fn byte(self) -> u8 {
        Self::MAX.saturating_sub(self.0)
    }

    const fn of(byte: u8) -> Option<Self> {
        match Self::MAX.checked_sub(byte) {
            Some(level) => Some(Self(level)),
            None => None,
        }
    }
}

impl From<HearThroughLevel> for u8 {
    fn from(level: HearThroughLevel) -> Self {
        level.0
    }
}

impl TryFrom<u8> for HearThroughLevel {
    type Error = String;

    fn try_from(level: u8) -> Result<Self, String> {
        Self::new(level).ok_or_else(|| format!("{level} is not a HearThrough level"))
    }
}

/// The equalizer curves of Jabra's app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// Every band at 0.
    Neutral,
    /// More bass.
    BassBoost,
    /// Softer highs.
    Smooth,
    /// Clearer voices.
    Speech,
    /// More treble.
    TrebleBoost,
    /// More bass and treble.
    Energize,
}

impl EqPreset {
    /// Every preset, in the order of Jabra's app.
    pub const ALL: [Self; 6] = [
        Self::Neutral,
        Self::BassBoost,
        Self::Smooth,
        Self::Speech,
        Self::TrebleBoost,
        Self::Energize,
    ];

    /// The gain of each band, low to high, in sixtieths of a decibel.
    #[must_use]
    pub const fn gains(self) -> [i16; 5] {
        match self {
            Self::Neutral => [0, 0, 0, 0, 0],
            Self::BassBoost => [270, -118, 0, 0, 0],
            Self::Smooth => [0, 118, 0, -118, 0],
            Self::Speech => [-270, 0, 0, 61, -120],
            Self::TrebleBoost => [-90, -118, 0, 118, 240],
            Self::Energize => [180, 0, -118, -61, 180],
        }
    }
}

/// The equalizer curve the earbuds hold. They keep the gains, not the name of a preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Equalizer {
    /// The gains of a preset.
    Preset(EqPreset),
    /// Other gains, low band to high, in sixtieths of a decibel.
    Custom([i16; 5]),
}

/// The most each band can be raised or lowered, low band to high, in sixtieths of a decibel.
///
/// The lower of two limits: what the band itself reports as its highest gain (quarter decibels, the first number of `BANDS`), and
/// what the widget "Music equalizer" of Jabra's app wrote at both ends of its slider on a real Elite 8 Active, 450 (one band
/// was moved; notes L358). Sixtieths fit both: 7.5 decibels are 30 quarters and 450 sixtieths.
// provenance: observed, kindleshard/unofficial-jabra-elite-8-active cb19218 jabra-protocol-notes.md L159-L181, L358.
pub const GAIN_LIMITS: [i16; 5] = [450, 360, 360, 360, 450];

/// Whether every gain is inside [`GAIN_LIMITS`].
#[must_use]
pub fn gains_fit(gains: [i16; 5]) -> bool {
    gains
        .into_iter()
        .zip(GAIN_LIMITS)
        .all(|(gain, limit)| gain.unsigned_abs() <= limit.unsigned_abs())
}

impl Equalizer {
    /// The gain of each band, low to high, in sixtieths of a decibel.
    #[must_use]
    pub const fn gains(self) -> [i16; 5] {
        match self {
            Self::Preset(preset) => preset.gains(),
            Self::Custom(gains) => gains,
        }
    }

    /// The preset with these gains, or the gains.
    #[must_use]
    pub fn of(gains: [i16; 5]) -> Self {
        EqPreset::ALL
            .into_iter()
            .find(|p| p.gains() == gains)
            .map_or(Self::Custom(gains), Self::Preset)
    }
}

/// An on/off setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Switch {
    /// Whether an earbud that is taken out is noticed.
    InEarDetection,
    /// Whether music pauses when an earbud is taken out. It needs [`Self::InEarDetection`].
    AutoPause,
    /// Less wind noise.
    ReduceWind,
}

impl Switch {
    /// Every one, in the order this app shows them.
    pub const ALL: [Self; 3] = [Self::InEarDetection, Self::AutoPause, Self::ReduceWind];

    /// The setting byte.
    pub(super) const fn byte(self) -> u8 {
        match self {
            Self::InEarDetection => WEAR,
            Self::AutoPause => AUTO_PAUSE,
            Self::ReduceWind => WIND,
        }
    }

    /// The question, as it was asked of a real Elite 8 Active.
    fn question(self) -> Vec<u8> {
        match self {
            Self::InEarDetection => vec![WEAR],
            Self::AutoPause => vec![AUTO_PAUSE],
            Self::ReduceWind => vec![WIND, 0],
        }
    }

    fn change(self, on: bool) -> Vec<u8> {
        match self {
            Self::InEarDetection => vec![WEAR, u8::from(on)],
            Self::AutoPause => vec![AUTO_PAUSE, 0, u8::from(on)],
            Self::ReduceWind => vec![WIND, 0, u8::from(on)],
        }
    }

    /// What an answer says after the setting byte: whether it is on, or a value we do not know.
    fn value(self, rest: &[u8]) -> Value {
        let value = match (self, rest) {
            (Self::InEarDetection, [value]) | (Self::AutoPause | Self::ReduceWind, [0, value]) => {
                *value
            }
            _ => return Value::Malformed(rest.len()),
        };
        Value::Switch(
            self,
            match value {
                0 => Ok(false),
                1 => Ok(true),
                other => Err(other),
            },
        )
    }
}

/// Whether `setting` is the byte of one of the [`Switch`]es.
#[must_use]
pub fn is_switch(setting: u8) -> bool {
    Switch::ALL.iter().any(|s| s.byte() == setting)
}

/// The highest gain (quarter decibels), centre and width of each band, as four real models report
/// them. A curve is only read, and only written, for exactly these.
const BANDS: [(u8, u16, u16); 5] = [
    (0x1E, 180, 1730),
    (0x18, 750, 1654),
    (0x18, 3000, 1577),
    (0x18, 12_000, 1597),
    (0x28, 22_800, 2088),
];

/// What is asked or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask the product id.
    ProductId,
    /// Ask the firmware version.
    Firmware,
    /// Ask to be told about changes. The earbuds then also say which of them holds the link.
    Subscribe,
    /// Ask the battery levels.
    Battery,
    /// Ask the noise mode.
    Mode,
    /// Ask the `HearThrough` level.
    Level,
    /// Ask the equalizer curve.
    Equalizer,
    /// Ask an on/off setting.
    Switch(Switch),
    /// Change an on/off setting.
    SetSwitch(Switch, bool),
    /// Ask a setting with a few fixed values.
    Extra(Extra),
    /// Change it to the value at this place.
    SetExtra {
        /// The setting.
        extra: Extra,
        /// The place of the value.
        place: u8,
        /// The second byte of its value as last reported, for a setting that keeps it ([`Extra::keeps_a_byte`]).
        kept: Option<u8>,
    },
    /// Change the noise mode.
    SetMode(NoiseMode),
    /// Change the `HearThrough` level.
    SetLevel(HearThroughLevel),
    /// Turn the equalizer on, so that a curve is heard. Whether it is on cannot be read.
    EqualizerOn,
    /// Change the equalizer curve.
    SetEqualizer(EqPreset),
    /// Change the equalizer to own gains, inside [`GAIN_LIMITS`].
    SetCurve([i16; 5]),
    /// Ask which features there are. This and the next two are only for the models of `super::gaia`.
    Features,
    /// Ask to be told about changes of this feature.
    Reports(u8),
    /// Ask for the highest `HearThrough` level.
    HighestLevel,
    /// Ask how far each band of the equalizer goes.
    HighestGains,
    /// Change the equalizer to these gains, inside the limits of these bands.
    SetGains(Bands, [i16; 5]),
}

impl Request {
    /// The frame, with this sequence number.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not let it out.
    pub fn encode(self, sequence: u8) -> Result<Vec<u8>, Refusal> {
        let (kind, command, payload) = self.parts();
        encode(sequence, kind, command, &payload)
    }

    fn parts(self) -> (Kind, u8, Vec<u8>) {
        match self {
            Self::ProductId => (Kind::Read, IDENT, vec![PRODUCT]),
            Self::Firmware => (Kind::Read, IDENT, vec![FIRMWARE]),
            Self::Subscribe => (
                Kind::Write,
                DEVICE,
                [&[EVENTS][..], &EVENT_MASK[..]].concat(),
            ),
            Self::Battery => (Kind::Read, STATUS, vec![BATTERY]),
            Self::Mode => (Kind::Read, CONFIG, vec![NOISE, MODE]),
            Self::Level => (Kind::Read, CONFIG, vec![NOISE, LEVEL]),
            Self::Equalizer => (Kind::Read, CONFIG, vec![CURVE, 0]),
            Self::Switch(switch) => (Kind::Read, CONFIG, switch.question()),
            Self::SetSwitch(switch, on) => (Kind::Write, CONFIG, switch.change(on)),
            Self::Extra(extra) => (Kind::Read, CONFIG, extra.question().to_vec()),
            // Without the bytes it needs the payload is empty, which the guard refuses.
            Self::SetExtra { extra, place, kept } => {
                let kept = kept.map_or_else(Vec::new, |byte| vec![0, byte]);
                let payload = extra.change(place, &kept).unwrap_or_default();
                (Kind::Write, CONFIG, payload)
            }
            Self::SetMode(mode) => (Kind::Write, CONFIG, vec![NOISE, MODE, mode.byte()]),
            Self::SetLevel(level) => (Kind::Write, CONFIG, vec![NOISE, LEVEL, level.byte()]),
            Self::EqualizerOn => (Kind::Write, CONFIG, vec![CURVE_ON, 1]),
            Self::SetEqualizer(preset) => (Kind::Write, CONFIG, curve(preset.gains())),
            // Outside the limits the payload is empty, which the guard refuses.
            Self::SetCurve(gains) => {
                let payload = if gains_fit(gains) {
                    curve(gains)
                } else {
                    Vec::new()
                };
                (Kind::Write, CONFIG, payload)
            }
            // Not in this protocol: the payload is empty, which the guard refuses.
            Self::Features
            | Self::Reports(_)
            | Self::HighestLevel
            | Self::HighestGains
            | Self::SetGains(..) => (Kind::Read, IDENT, Vec::new()),
        }
    }
}

/// The payload that writes a curve: five bands, all of them, no overall gain, then the centre,
/// gain and width of each.
pub(super) fn curve(gains: [i16; 5]) -> Vec<u8> {
    let mut out = vec![CURVE, 5, 0, 0, 0];
    for ((_, centre, width), gain) in BANDS.into_iter().zip(gains) {
        out.extend(centre.to_be_bytes());
        out.extend(gain.to_be_bytes());
        out.extend(width.to_be_bytes());
    }
    out
}

/// The battery levels, as sent: 0 is "not reported".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// The earbud that holds the link to this computer.
    pub holder: u8,
    /// The other earbud, if the earbuds named it.
    pub other: Option<u8>,
    /// The case, if the earbuds named it.
    pub case: Option<u8>,
}

/// One earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

/// The link between the earbuds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EarbudLink {
    /// Whether they reach each other. While they do not, one is in the case or out of range, and
    /// its battery level is an old one.
    pub together: bool,
    /// The earbud that holds the link to this computer.
    pub holder: Side,
}

/// A value in an answer; `Err` holds a value we do not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// The product id.
    ProductId(u16),
    /// The firmware version.
    Firmware(String),
    /// The battery levels.
    Battery(Battery),
    /// The noise mode.
    Mode(Result<NoiseMode, u8>),
    /// The `HearThrough` level.
    Level(Result<HearThroughLevel, u8>),
    /// The equalizer curve.
    Equalizer(Equalizer),
    /// An equalizer with other bands than the five this app knows, or with an overall gain.
    OtherCurve,
    /// An on/off setting.
    Switch(Switch, Result<bool, u8>),
    /// A setting with a few fixed values.
    Extra {
        /// Which one.
        extra: Extra,
        /// The place of its value, or what the answer had instead.
        place: Result<u8, Unknown>,
        /// The last byte of the answer: what [`Extra::keeps_a_byte`] keeps.
        last: Option<u8>,
    },
    /// The features there are.
    Features(Vec<u8>),
    /// The highest `HearThrough` level.
    HighestLevel(u8),
    /// How far each band of the equalizer goes, in decibels.
    HighestGains([u8; 5]),
    /// The bands of the equalizer: the centre of each in hertz, and its gain in sixtieths of a decibel.
    Gains([u16; 5], [i16; 5]),
    /// The earbuds do not have this setting.
    Missing,
    /// An answer of another length or layout; the length of its payload.
    Malformed(usize),
}

/// What a reply says to the request it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The earbuds took the change. That does not show that they made it.
    Acknowledged,
    /// The earbuds refused, with this code.
    Refused(u8),
    /// The value asked for.
    Value(Value),
    /// Not an answer to this request.
    Unrelated,
}

/// What `reply` says to `request`, which was sent with the same sequence number.
#[must_use]
pub fn answer(request: Request, reply: &Frame) -> Answer {
    if reply.kind != Kind::Reply {
        return Answer::Unrelated;
    }
    let (kind, command, asked) = request.parts();
    match (reply.command, reply.payload.as_slice()) {
        // An acknowledgement repeats the head of the request.
        (ACK, head) => {
            let sent = request.encode(reply.sequence).unwrap_or_default();
            if kind == Kind::Write && sent.get(..5) == Some(head) {
                Answer::Acknowledged
            } else {
                Answer::Unrelated
            }
        }
        (NACK, [code, ..]) => Answer::Refused(*code),
        (_, [setting, rest @ ..])
            if kind == Kind::Read && reply.command == command && Some(setting) == asked.first() =>
        {
            Answer::Value(value(request, rest))
        }
        _ => Answer::Unrelated,
    }
}

/// The value in the answer to a question; `rest` follows the setting byte.
fn value(request: Request, rest: &[u8]) -> Value {
    let malformed = Value::Malformed(rest.len());
    match (request, rest) {
        (Request::ProductId, [low, high]) => Value::ProductId(u16::from_le_bytes([*low, *high])),
        (Request::Firmware, [len, text @ ..]) if usize::from(*len) == text.len() => {
            version(text).map_or(malformed, Value::Firmware)
        }
        (Request::Battery, _) => battery(rest).map_or(malformed, Value::Battery),
        (Request::Mode, [byte]) => Value::Mode(NoiseMode::of(*byte).ok_or(*byte)),
        (Request::Level, [byte]) => Value::Level(HearThroughLevel::of(*byte).ok_or(*byte)),
        (Request::Switch(switch), _) => switch.value(rest),
        (Request::Extra(extra), _) => Value::Extra {
            extra,
            place: extra.place(rest),
            last: rest.last().copied(),
        },
        (Request::Equalizer, _) => match gains(rest) {
            Some(g) => Value::Equalizer(Equalizer::of(g)),
            None if is_a_curve(rest) => Value::OtherCurve,
            None => malformed,
        },
        (
            Request::ProductId
            | Request::Firmware
            | Request::Subscribe
            | Request::Mode
            | Request::Level
            | Request::SetSwitch(..)
            | Request::SetExtra { .. }
            | Request::SetMode(_)
            | Request::SetLevel(_)
            | Request::EqualizerOn
            | Request::SetEqualizer(_)
            | Request::SetCurve(_)
            | Request::Features
            | Request::Reports(_)
            | Request::HighestLevel
            | Request::HighestGains
            | Request::SetGains(..),
            _,
        ) => malformed,
    }
}

/// A version such as `4.6.0`: digits and dots only.
fn version(text: &[u8]) -> Option<String> {
    let fits = !text.is_empty() && text.iter().all(|b| b.is_ascii_digit() || *b == b'.');
    fits.then(|| text.iter().copied().map(char::from).collect())
}

/// Flags, the level of the earbud that holds the link, two bytes of a raw measurement, then a
/// count and that many units: id, flags, level. The flags are not read: no source shows them
/// change on real earbuds.
fn battery(rest: &[u8]) -> Option<Battery> {
    // A headset has no count: bit 7 of the flags says whether there is one (Gadgetbridge JabraEvolve255Support.kt:147, a96c488, a real Evolve2 55;
    // hush docs/JABRA.md, 6c6eadd).
    if let [0..=0x7F, holder, _, _] = rest {
        return Some(Battery {
            holder: *holder,
            other: None,
            case: None,
        });
    }
    let [_, holder, _, _, count, units @ ..] = rest else {
        return None;
    };
    let (units, []) = units.as_chunks::<3>() else {
        return None;
    };
    if units.len() != usize::from(*count) {
        return None;
    }
    let mut out = Battery {
        holder: *holder,
        other: None,
        case: None,
    };
    for [id, _, level] in units {
        let place = match id {
            0x15 => &mut out.case,
            0x04 | 0x05 => &mut out.other,
            _ => continue,
        };
        // The same unit twice, or two "other" earbuds: which level is whose is not known.
        if place.replace(*level).is_some() {
            return None;
        }
    }
    Some(out)
}

/// The gains of a curve whose bands are exactly [`BANDS`], with no overall gain.
fn gains(rest: &[u8]) -> Option<[i16; 5]> {
    let [5, 0, 0, bands @ ..] = rest else {
        return None;
    };
    let (bands, []) = bands.as_chunks::<7>() else {
        return None;
    };
    let bands: &[[u8; 7]; 5] = bands.try_into().ok()?;
    let mut out = [0; 5];
    for ((slot, want), [max, c1, c0, g1, g0, w1, w0]) in out.iter_mut().zip(BANDS).zip(bands) {
        let band = (
            *max,
            u16::from_be_bytes([*c1, *c0]),
            u16::from_be_bytes([*w1, *w0]),
        );
        if band != want {
            return None;
        }
        *slot = i16::from_be_bytes([*g1, *g0]);
    }
    Some(out)
}

/// Whether this is a curve at all: a count, the overall gain, and that many bands.
fn is_a_curve(rest: &[u8]) -> bool {
    let [count, _, _, bands @ ..] = rest else {
        return false;
    };
    *count > 0 && bands.len() == usize::from(*count).saturating_mul(7)
}

/// Something the earbuds said without being asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// New battery levels.
    Battery(Battery),
    /// The link between the earbuds. It is also sent after every subscription.
    Link(EarbudLink),
    /// The noise mode may have changed. The event can still name the old mode, so the mode has to
    /// be asked for.
    ModeChanged,
    /// The setting with this byte changed; the event does not say to what.
    SettingChanged(u8),
}

/// What an event says; `None` for one this app does not read, and for a reply.
#[must_use]
pub fn event(frame: &Frame) -> Option<Event> {
    if frame.kind != Kind::Event {
        return None;
    }
    match (frame.command, frame.payload.as_slice()) {
        (STATUS, [BATTERY, rest @ ..]) => battery(rest).map(Event::Battery),
        (DEVICE, [EVENTS, 7, together @ (0 | 1), holder @ (0 | 1)]) => {
            Some(Event::Link(EarbudLink {
                together: *together == 1,
                holder: if *holder == 1 {
                    Side::Right
                } else {
                    Side::Left
                },
            }))
        }
        (DEVICE, [EVENTS, 9, ..]) => Some(Event::ModeChanged),
        (DEVICE, [EVENTS, 4, setting]) => Some(Event::SettingChanged(*setting)),
        _ => None,
    }
}

/// Whether a changed setting with this byte is a noise setting (mode or level).
#[must_use]
pub const fn is_noise(setting: u8) -> bool {
    setting == NOISE
}

/// Whether a changed setting with this byte is the equalizer.
#[must_use]
pub const fn is_equalizer(setting: u8) -> bool {
    setting == CURVE || setting == CURVE_ON
}

#[cfg(test)]
mod tests;
