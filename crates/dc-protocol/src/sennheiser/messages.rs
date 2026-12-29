// The numbers are facts from BudsLink (https://github.com/maniacx/BudsLink),
// senhBuds/senhBudsConfig.js (:31-205) and senhBuds/senhBudsSocket.js (the answer
// and error offsets :97, the payload layouts :501-760), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Each layout has a second source that saw it on a real
// device; see `docs/sennheiser-id-audit.md`. The code is ours.
// The switches, dials, auto power off, equalizer and paired devices: BudsLink a7fce99 and the
// captures of real devices named in the same audit, read 2026-12-21.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The requests this app sends to Sennheiser devices and the messages it reads.
//!
//! The answer to a request has the request's number plus `0100`, an error plus `0180`; a report
//! the device sends on its own has the number of the question plus `0080`.

pub use super::extras::{Codec, Prompts, TapSensitivity};
use super::frame::{Frame, VENDOR};
use super::guard::{Refusal, encode};
use super::models::{ModelId, model_id};
pub use super::picks::Pick;
pub use super::taps::{Press, Tap, TapAction};

const ANSWER: u16 = 0x0100;
const ERROR: u16 = 0x0180;
const REPORT: u16 = 0x0080;

/// The reports a device can be asked to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reports {
    /// Battery levels and charging.
    Battery,
    /// Noise control.
    NoiseControl,
    /// The transparency switch.
    Transparency,
    /// The equalizer and bass boost.
    Equalizer,
}

/// A setting that is on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Switch {
    /// Transparency: outside sound comes through.
    Transparency,
    /// Playback pauses while transparency is on.
    PauseInTransparency,
    /// The device notices whether it is worn.
    OnHead,
    /// Playback pauses when the device is taken off.
    SmartPause,
    /// Calls are answered when the device is put on.
    AutoAnswer,
    /// Comfort call: some outside sound comes through during calls.
    ComfortCall,
    /// Bass boost.
    BassBoost,
    /// The touch controls take taps. The device keeps the opposite, "locked".
    Touch,
    /// The battery is charged more slowly and not to the full, so that it lasts longer.
    BatteryProtection,
    /// Less delay between picture and sound.
    LowLatency,
    /// Sound comes from around you.
    Immersive,
    /// That sound stays in its place when you turn your head.
    HeadTracking,
}

impl Switch {
    /// Every switch.
    pub const ALL: [Self; 12] = [
        Self::Transparency,
        Self::PauseInTransparency,
        Self::OnHead,
        Self::SmartPause,
        Self::AutoAnswer,
        Self::ComfortCall,
        Self::BassBoost,
        Self::Touch,
        Self::BatteryProtection,
        Self::LowLatency,
        Self::Immersive,
        Self::HeadTracking,
    ];

    /// What it is called in a message.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Transparency => "transparency",
            Self::PauseInTransparency => "pause in transparency",
            Self::OnHead => "on-head detection",
            Self::SmartPause => "smart pause",
            Self::AutoAnswer => "auto answer",
            Self::ComfortCall => "comfort call",
            Self::BassBoost => "bass boost",
            Self::Touch => "touch controls",
            Self::BatteryProtection => "battery protection",
            Self::LowLatency => "low latency",
            Self::Immersive => "immersive audio",
            Self::HeadTracking => "head tracking",
        }
    }

    /// The command that changes it.
    #[must_use]
    pub const fn change(self) -> u16 {
        match self {
            Self::Transparency => 0x1804,
            Self::PauseInTransparency => 0x1800,
            Self::OnHead => 0x0400,
            Self::SmartPause => 0x080C,
            Self::AutoAnswer => 0x080A,
            Self::ComfortCall => 0x0814,
            Self::BassBoost => 0x1008,
            Self::Touch => 0x1606,
            Self::BatteryProtection => 0x060A,
            Self::LowLatency => 0x0817,
            Self::Immersive => 0x3604,
            Self::HeadTracking => 0x3602,
        }
    }

    /// The command that asks for it.
    #[must_use]
    pub const fn question(self) -> u16 {
        match self {
            Self::Transparency => 0x1805,
            Self::PauseInTransparency => 0x1801,
            Self::OnHead => 0x0401,
            Self::SmartPause => 0x080D,
            Self::AutoAnswer => 0x080B,
            Self::ComfortCall => 0x0815,
            Self::BassBoost => 0x1009,
            Self::Touch => 0x1607,
            Self::BatteryProtection => 0x060B,
            Self::LowLatency => 0x0818,
            Self::Immersive => 0x3605,
            Self::HeadTracking => 0x3603,
        }
    }

    /// Whether the device says 1 for "off".
    const fn inverted(self) -> bool {
        matches!(self, Self::Touch)
    }
}

/// A dial from 0 to 100 that says how much outside sound comes through. Models have one or the
/// other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dial {
    /// One dial for noise cancelling and transparency: 0 cancels the most, 100 lets the most in.
    NoiseControl,
    /// A dial for transparency alone.
    Transparency,
}

impl Dial {
    const fn change(self) -> u16 {
        match self {
            Self::NoiseControl => 0x1A02,
            Self::Transparency => 0x1802,
        }
    }

    const fn question(self) -> u16 {
        match self {
            Self::NoiseControl => 0x1A03,
            Self::Transparency => 0x1803,
        }
    }
}

/// When the device turns itself off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PowerOff {
    /// Never.
    Never,
    /// After 15 minutes.
    Minutes15,
    /// After 30 minutes.
    Minutes30,
    /// After an hour.
    Minutes60,
}

impl PowerOff {
    const ALL: [Self; 4] = [
        Self::Never,
        Self::Minutes15,
        Self::Minutes30,
        Self::Minutes60,
    ];

    /// The minutes; 0 for never.
    #[must_use]
    pub const fn minutes(self) -> u8 {
        match self {
            Self::Never => 0,
            Self::Minutes15 => 15,
            Self::Minutes30 => 30,
            Self::Minutes60 => 60,
        }
    }

    pub(super) const fn seconds(self) -> [u8; 2] {
        match self {
            Self::Never => [0, 0],
            Self::Minutes15 => [0x03, 0x84],
            Self::Minutes30 => [0x07, 0x08],
            Self::Minutes60 => [0x0E, 0x10],
        }
    }
}

/// The highest sidetone level any model has. 0 is off.
pub const SIDETONE_MAX: u8 = 4;

/// What the device does to the sound of music.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SoundMode {
    /// Nothing. Only read: one owner alone set it.
    Off,
    /// The equalizer, with bass boost.
    Equalizer,
    /// Voices made clearer, for podcasts. The equalizer is not heard.
    SpeechClarity,
    /// A profile made with the maker's app. Only read: that app sets more than the mode for it.
    Personal,
}

impl SoundMode {
    const ALL: [Self; 4] = [
        Self::Off,
        Self::Equalizer,
        Self::SpeechClarity,
        Self::Personal,
    ];

    pub(super) const fn raw(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Equalizer => 1,
            Self::SpeechClarity => 2,
            Self::Personal => 3,
        }
    }

    /// Whether this app chooses it.
    #[must_use]
    pub const fn is_offered(self) -> bool {
        match self {
            Self::Equalizer | Self::SpeechClarity => true,
            Self::Off | Self::Personal => false,
        }
    }
}

/// How many bands an equalizer has: five, or eight on the Momentum 5.
pub const EQ_BANDS: [usize; 2] = [5, 8];
/// The furthest a band goes up or down, in tenths of a decibel.
pub const EQ_LIMIT: i8 = 60;
/// The gain of each band, lowest first, in tenths of a decibel.
pub type Gains = Vec<i8>;

/// The most paired devices that are read.
pub const MAX_PAIRED: u8 = 16;

/// A phone or computer the device is paired with. Its name is personal, so [`std::fmt::Debug`]
/// leaves it out.
#[derive(Clone, PartialEq, Eq)]
pub struct Paired {
    /// Its place in the device's list.
    pub index: u8,
    /// Its name; empty when the device has none.
    pub name: String,
    /// Whether it is connected to the device now.
    pub connected: bool,
}

impl std::fmt::Debug for Paired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Paired")
            .field("index", &self.index)
            .field("name", &"<redacted>")
            .field("connected", &self.connected)
            .finish()
    }
}

/// A request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask which model it is.
    ModelId,
    /// Ask the device to report changes.
    Subscribe(Reports),
    /// Ask for the battery levels.
    Battery,
    /// Ask which batteries are charging.
    Charging,
    /// Ask whether noise cancelling is on.
    NoiseCancelling,
    /// Turn noise cancelling on or off.
    SetNoiseCancelling(bool),
    /// Ask for the noise control modes (anti-wind and adaptive).
    Modes,
    /// Turn adaptive noise cancelling on or off.
    SetAdaptive(bool),
    /// Change the anti-wind setting.
    SetAntiWind(AntiWind),
    /// Ask whether a switch is on.
    Switch(Switch),
    /// Turn a switch on or off.
    SetSwitch(Switch, bool),
    /// Ask where a dial is.
    Dial(Dial),
    /// Turn a dial, 0 to 100.
    SetDial(Dial, u8),
    /// Ask when the device turns itself off.
    PowerOff,
    /// Change when the device turns itself off.
    SetPowerOff(PowerOff),
    /// Ask how loud your own voice is on calls.
    Sidetone,
    /// Change how loud your own voice is on calls, 0 (off) to [`SIDETONE_MAX`].
    SetSidetone(u8),
    /// Ask for the sound mode.
    SoundMode,
    /// Change the sound mode, to one that [`SoundMode::is_offered`].
    SetSoundMode(SoundMode),
    /// Ask for the gains of the equalizer.
    Equalizer,
    /// Change the gain of one equalizer band.
    SetBand {
        /// The band, 0 the lowest.
        band: u8,
        /// The gain in tenths of a decibel.
        gain: i8,
    },
    /// Ask how the equalizer is built. Older firmware has another equalizer and does not answer.
    EqConfig,
    /// Ask what the device says and plays by itself.
    Prompts,
    /// Change what the device says and plays by itself.
    SetPrompts(Prompts),
    /// Ask how light a tap may be.
    TapSensitivity,
    /// Change how light a tap may be.
    SetTapSensitivity(TapSensitivity),
    /// Ask what a tap does.
    Press(Press),
    /// Change what a tap does.
    SetPress(Press, TapAction),
    /// Ask for a setting that only the headphones of [`super::nautilus`] have.
    Pick(Pick),
    /// Change it to the value at this place.
    SetPick(Pick, u8),
    /// Ask which codec is in use.
    Codec,
    /// Ask how many devices it is paired with.
    PairedCount,
    /// Ask about one paired device.
    Paired(u8),
}

impl Request {
    /// Its command number.
    #[must_use]
    pub const fn command(self) -> u16 {
        match self {
            Self::ModelId => 0x1206,
            Self::Subscribe(_) => 0x0007,
            Self::Battery => 0x0603,
            Self::Charging => 0x0602,
            Self::NoiseCancelling => 0x1A05,
            Self::SetNoiseCancelling(_) => 0x1A04,
            Self::Modes => 0x1A01,
            Self::SetAdaptive(_) | Self::SetAntiWind(_) => 0x1A00,
            Self::Switch(switch) => switch.question(),
            Self::SetSwitch(switch, _) => switch.change(),
            Self::Dial(dial) => dial.question(),
            Self::SetDial(dial, _) => dial.change(),
            Self::PowerOff => 0x0601,
            Self::SetPowerOff(_) => 0x0600,
            Self::Sidetone => 0x0806,
            Self::SetSidetone(_) => 0x0805,
            Self::SoundMode => 0x0804,
            Self::SetSoundMode(_) => 0x0803,
            Self::Equalizer => 0x1003,
            Self::SetBand { .. } => 0x1001,
            Self::EqConfig => 0x1000,
            Self::Prompts => 0x0802,
            Self::SetPrompts(_) => 0x0801,
            Self::TapSensitivity => 0x2601,
            Self::SetTapSensitivity(_) => 0x2600,
            Self::Press(_) => 0x1601,
            Self::SetPress(..) => 0x1600,
            Self::Pick(pick) => pick.question(),
            Self::SetPick(pick, _) => pick.question() | 1,
            Self::Codec => 0x0800,
            Self::PairedCount => 0x1400,
            Self::Paired(_) => 0x1401,
        }
    }

    /// The bytes to send.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not let the request pass.
    pub fn encode(self) -> Result<Vec<u8>, Refusal> {
        let command = self.command();
        match self {
            // The picks have no number of the newer headphones: the guard refuses them.
            Self::Pick(_)
            | Self::SetPick(..)
            | Self::ModelId
            | Self::Battery
            | Self::Charging
            | Self::NoiseCancelling
            | Self::Modes
            | Self::Switch(_)
            | Self::Dial(_)
            | Self::Sidetone
            | Self::SoundMode
            | Self::EqConfig
            | Self::Prompts
            | Self::TapSensitivity
            | Self::Codec
            | Self::PairedCount => encode(command, &[]),
            // The first timer; and "any byte" for the equalizer, which refuses an empty question.
            Self::PowerOff | Self::Equalizer => encode(command, &[0]),
            Self::Subscribe(Reports::Battery) => encode(command, &[0x03]),
            Self::Subscribe(Reports::NoiseControl) => encode(command, &[0x0D]),
            Self::Subscribe(Reports::Transparency) => encode(command, &[0x0C]),
            Self::Subscribe(Reports::Equalizer) => encode(command, &[0x08]),
            Self::SetAdaptive(on) => encode(command, &[ADAPTIVE, u8::from(on)]),
            Self::SetAntiWind(wind) => encode(command, &[ANTI_WIND, wind.raw()]),
            Self::SetNoiseCancelling(on) => encode(command, &[u8::from(on)]),
            Self::SetSwitch(switch, on) => encode(command, &[u8::from(on != switch.inverted())]),
            Self::SetPrompts(prompts) => encode(command, &[prompts.raw()]),
            Self::SetTapSensitivity(tap) => encode(command, &[tap.raw()]),
            Self::Press(press) => encode(command, &press.raw()),
            Self::SetPress(press, action) => {
                let [button, tap] = press.raw();
                encode(command, &[button, tap, action.raw()])
            }
            Self::SetDial(_, level) | Self::SetSidetone(level) => encode(command, &[level]),
            Self::SetSoundMode(mode) => encode(command, &[0, mode.raw()]),
            Self::SetPowerOff(after) => {
                let [high, low] = after.seconds();
                encode(command, &[0, high, low])
            }
            Self::SetBand { band, gain } => encode(command, &[band, gain.to_be_bytes()[0]]),
            Self::Paired(index) => encode(command, &[index]),
        }
    }
}

/// The mode number of anti-wind in the noise control modes.
const ANTI_WIND: u8 = 0x01;
/// The mode number of adaptive noise cancelling.
const ADAPTIVE: u8 = 0x03;

/// The anti-wind setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AntiWind {
    /// Off.
    Off,
    /// Always at its strongest.
    Max,
    /// Automatic.
    Auto,
}

impl AntiWind {
    const fn raw(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Max => 1,
            Self::Auto => 2,
        }
    }
}

/// The level of one battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A percentage, 1 to 100.
    Percent(u8),
    /// The device has no level for it (`FF`, or `00`).
    NotReported,
    /// Not a percentage.
    Invalid(u8),
}

/// A value that may not be one we know.
pub type Raw<T> = Result<T, u8>;

/// The noise control modes, by mode number. A mode the message does not hold is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modes {
    /// Anti-wind (mode 1).
    pub anti_wind: Option<Raw<AntiWind>>,
    /// Adaptive noise cancelling (mode 3).
    pub adaptive: Option<Raw<bool>>,
}

/// Where a message came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// It answers a question.
    Answer,
    /// The device sent it on its own.
    Report,
}

/// Why the gains of the equalizer could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadGains {
    /// Not as many bands as an equalizer has ([`EQ_BANDS`]), but this many.
    Bands(usize),
    /// A gain further than [`EQ_LIMIT`].
    Gain(i8),
}

/// A message from the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The model id.
    ModelId(ModelId),
    /// The device will send the reports asked for.
    Subscribed,
    /// Battery levels, in the order the device sends them.
    Battery(Origin, Vec<Level>),
    /// Whether each battery is charging, in the order the device sends them; `None` for a value we do
    /// not know.
    Charging(Origin, Vec<Option<bool>>),
    /// Whether noise cancelling is on.
    NoiseCancelling(Origin, Raw<bool>),
    /// The noise control modes; `Err` with the length when the pairs do not add up.
    Modes(Origin, Result<Modes, usize>),
    /// Whether a switch is on.
    Switch(Origin, Switch, Raw<bool>),
    /// Where a dial is, 0 to 100.
    Dial(Origin, Dial, Raw<u8>),
    /// When the device turns itself off; `Err` with the seconds when it is no time we know.
    PowerOff(Result<PowerOff, u16>),
    /// How loud your own voice is on calls, 0 (off) to [`SIDETONE_MAX`].
    Sidetone(Origin, Raw<u8>),
    /// The sound mode; `Err` with the number when it is no mode we know.
    SoundMode(Origin, Result<SoundMode, u16>),
    /// The gains of the equalizer; `Err` with the number of bands, or a gain out of range.
    Equalizer(Origin, Result<Gains, BadGains>),
    /// How many bands the equalizer has; `None` when it is not one this app can change: another range than
    /// [`EQ_LIMIT`] either way, or another layout.
    EqConfig(Option<usize>),
    /// What the device says and plays by itself.
    Prompts(Raw<Prompts>),
    /// How light a tap may be.
    TapSensitivity(Raw<TapSensitivity>),
    /// What a tap does.
    Press(Press, Raw<TapAction>),
    /// A setting of the headphones of [`super::nautilus`]: the place of its value, or the number when it is none we know.
    Pick(Pick, Result<u8, u16>),
    /// The codec in use.
    Codec(Origin, Raw<Codec>),
    /// How many devices it is paired with.
    PairedCount(u16),
    /// One paired device; `Err` with the length when the answer cannot be read.
    Paired(Result<Paired, usize>),
    /// The device took the change with this command number (which does not say that it made it).
    Acknowledged(u16),
    /// The device refused the request with this command number.
    Failed(u16),
    /// Anything else.
    Other,
}

/// What `frame` says.
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    if frame.vendor != VENDOR {
        return Message::Other;
    }
    let payload = frame.payload.as_slice();
    let (origin, question) = match frame.command & ERROR {
        ANSWER => (Origin::Answer, frame.command ^ ANSWER),
        REPORT => (Origin::Report, frame.command ^ REPORT),
        ERROR => return failed(frame.command ^ ERROR),
        _ => return Message::Other,
    };
    match (origin, question, payload) {
        (Origin::Answer, 0x1206, _) => Message::ModelId(model_id(payload)),
        (Origin::Answer, 0x0007, []) => Message::Subscribed,
        (_, 0x0603, _) => Message::Battery(origin, payload.iter().map(|b| level(*b)).collect()),
        (_, 0x0602, _) => Message::Charging(origin, payload.iter().map(|b| charging(*b)).collect()),
        (_, 0x1A05, [raw]) => Message::NoiseCancelling(origin, flag(*raw)),
        (_, 0x1A01, _) => Message::Modes(origin, modes(payload)),
        (_, 0x1A03, [raw]) => Message::Dial(origin, Dial::NoiseControl, percent(*raw)),
        (_, 0x1803, [raw]) => Message::Dial(origin, Dial::Transparency, percent(*raw)),
        (Origin::Answer, 0x0601, [0, high, low]) => {
            Message::PowerOff(power_off(u16::from_be_bytes([*high, *low])))
        }
        (_, 0x0806, [raw]) => Message::Sidetone(origin, sidetone(*raw)),
        (_, 0x0804, [high, low]) => {
            Message::SoundMode(origin, sound_mode(u16::from_be_bytes([*high, *low])))
        }
        // The report has a number of its own, `1082`.
        (Origin::Answer, 0x1003, _) | (Origin::Report, 0x1002, _) => {
            Message::Equalizer(origin, gains(payload))
        }
        (Origin::Answer, 0x1000, _) => Message::EqConfig(eq_bands(payload)),
        (Origin::Answer, 0x0802, [raw]) => Message::Prompts(Prompts::read(*raw)),
        (Origin::Answer, 0x2601, [raw]) => Message::TapSensitivity(TapSensitivity::read(*raw)),
        (Origin::Answer, 0x1601, [button, tap, raw]) => Press::read([*button, *tap])
            .map_or(Message::Other, |press| {
                Message::Press(press, TapAction::read(*raw))
            }),
        (_, 0x0800, [raw]) => Message::Codec(origin, Codec::read(*raw)),
        (Origin::Answer, 0x1400, [high, low]) => {
            Message::PairedCount(u16::from_be_bytes([*high, *low]))
        }
        (Origin::Answer, 0x1401, _) => Message::Paired(paired(payload)),
        (
            Origin::Answer,
            0x1A04 | 0x1A00 | 0x1A02 | 0x1802 | 0x0600 | 0x1001 | 0x0805 | 0x0803 | 0x0801 | 0x2600
            | 0x1600,
            [],
        ) => Message::Acknowledged(question),
        (_, _, _) => switch(origin, question, payload),
    }
}

/// A switch, or the acknowledgement of a change to one.
fn switch(origin: Origin, question: u16, payload: &[u8]) -> Message {
    for s in Switch::ALL {
        if question == s.question()
            && let [raw] = payload
        {
            let on = flag(*raw).map(|on| on != s.inverted());
            return Message::Switch(origin, s, on);
        }
        if question == s.change() && origin == Origin::Answer && payload.is_empty() {
            return Message::Acknowledged(question);
        }
    }
    Message::Other
}

const fn percent(raw: u8) -> Raw<u8> {
    match raw {
        0..=100 => Ok(raw),
        other => Err(other),
    }
}

const fn sidetone(raw: u8) -> Raw<u8> {
    match raw {
        0..=SIDETONE_MAX => Ok(raw),
        other => Err(other),
    }
}

fn sound_mode(raw: u16) -> Result<SoundMode, u16> {
    SoundMode::ALL
        .into_iter()
        .find(|m| u16::from(m.raw()) == raw)
        .ok_or(raw)
}

fn power_off(seconds: u16) -> Result<PowerOff, u16> {
    PowerOff::ALL
        .into_iter()
        .find(|p| p.seconds() == seconds.to_be_bytes())
        .ok_or(seconds)
}

/// The bands, the lowest and the highest gain, and two numbers of presets.
const fn eq_bands(payload: &[u8]) -> Option<usize> {
    let [bands, low, high, _, _] = payload else {
        return None;
    };
    if i8::from_be_bytes([*low]) == -EQ_LIMIT && i8::from_be_bytes([*high]) == EQ_LIMIT {
        Some(*bands as usize)
    } else {
        None
    }
}

fn gains(payload: &[u8]) -> Result<Gains, BadGains> {
    if !EQ_BANDS.contains(&payload.len()) {
        return Err(BadGains::Bands(payload.len()));
    }
    let gains: Gains = payload.iter().map(|b| i8::from_be_bytes([*b])).collect();
    match gains
        .iter()
        .find(|g| g.unsigned_abs() > EQ_LIMIT.unsigned_abs())
    {
        Some(far) => Err(BadGains::Gain(*far)),
        None => Ok(gains),
    }
}

/// Index, priority, whether it is connected, and the name up to a NUL. Control characters in the
/// name are dropped.
fn paired(payload: &[u8]) -> Result<Paired, usize> {
    let bad = payload.len();
    let [index, _, connected, name @ ..] = payload else {
        return Err(bad);
    };
    let connected = flag(*connected).map_err(|_| bad)?;
    let name = name.split(|b| *b == 0).next().unwrap_or_default();
    Ok(Paired {
        index: *index,
        name: String::from_utf8_lossy(name)
            .chars()
            .filter(|c| !c.is_control())
            .collect(),
        connected,
    })
}

/// An error answer, if it is to a command we send.
fn failed(question: u16) -> Message {
    if super::guard::SENT.iter().any(|s| s.command == question) {
        Message::Failed(question)
    } else {
        Message::Other
    }
}

pub(super) const fn level(raw: u8) -> Level {
    match raw {
        // 00 is taken for "no level" too, to be safe: a device that reports 0% is off.
        0 | 0xFF => Level::NotReported,
        1..=100 => Level::Percent(raw),
        _ => Level::Invalid(raw),
    }
}

const fn charging(raw: u8) -> Option<bool> {
    match raw {
        0 => Some(false),
        1 => Some(true),
        // 02 is "charged" in one vendor-derived source only; anything else is unknown
        _ => None,
    }
}

const fn flag(raw: u8) -> Raw<bool> {
    match raw {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(other),
    }
}

fn modes(payload: &[u8]) -> Result<Modes, usize> {
    let (pairs, rest) = payload.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(payload.len());
    }
    let mut out = Modes::default();
    for [mode, state] in pairs {
        match *mode {
            ANTI_WIND => {
                out.anti_wind = Some(match state {
                    0 => Ok(AntiWind::Off),
                    1 => Ok(AntiWind::Max),
                    2 => Ok(AntiWind::Auto),
                    other => Err(*other),
                });
            }
            ADAPTIVE => out.adaptive = Some(flag(*state)),
            // Mode 2 means something different in each source, so it is not read.
            _ => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(command: u16, payload: &[u8]) -> Frame {
        Frame {
            vendor: VENDOR,
            command,
            payload: payload.to_vec(),
        }
    }

    // provenance: observed, Ariazonaa/momentum-control d838ebb tests/CapturedPackets, real ones, read 2026-12-29:
    // 2026-09-19_fw3.37.3_prompts-set.json L13-L57 and _touch-wear-podcast.json L29-L58, _fw3.38.3_codec.json L13-L18 and
    // _stage4-state.json L62 (a Momentum 4); M5/m5-6.21.5-battery-protection.json and _immersive.json (a Momentum 5).
    #[test]
    fn the_smaller_settings_are_built_and_read_as_captured() {
        let sent = |r: Request| r.encode().unwrap().get(4..).unwrap().to_vec();
        for (request, bytes) in [
            (Request::SetPrompts(Prompts::Tones), &[4, 0x95, 8, 1, 1][..]),
            (Request::SetPrompts(Prompts::Off), &[4, 0x95, 8, 1, 0]),
            (Request::SetPrompts(Prompts::Voice), &[4, 0x95, 8, 1, 2]),
            // Off is a lock that is on.
            (
                Request::SetSwitch(Switch::Touch, false),
                &[4, 0x95, 0x16, 6, 1],
            ),
            (
                Request::SetSwitch(Switch::Touch, true),
                &[4, 0x95, 0x16, 6, 0],
            ),
            (
                Request::SetSwitch(Switch::BatteryProtection, true),
                &[4, 0x95, 6, 0x0A, 1],
            ),
            (
                Request::SetSwitch(Switch::Immersive, true),
                &[4, 0x95, 0x36, 4, 1],
            ),
            (
                Request::SetSwitch(Switch::HeadTracking, true),
                &[4, 0x95, 0x36, 2, 1],
            ),
            (Request::EqConfig, &[4, 0x95, 0x10, 0]),
            (Request::Codec, &[4, 0x95, 8, 0]),
        ] {
            assert_eq!(sent(request), bytes, "{request:?}");
        }
        let answer = Origin::Answer;
        for (command, payload, message) in [
            (0x0902, &[1][..], Message::Prompts(Ok(Prompts::Tones))),
            (0x0902, &[3], Message::Prompts(Err(3))),
            (
                0x1707,
                &[1],
                Message::Switch(answer, Switch::Touch, Ok(false)),
            ),
            (
                0x1687,
                &[0],
                Message::Switch(Origin::Report, Switch::Touch, Ok(true)),
            ),
            (0x1707, &[2], Message::Switch(answer, Switch::Touch, Err(2))),
            (0x0900, &[5], Message::Codec(answer, Ok(Codec::AptXHd))),
            // No codec has the number 4.
            (0x0900, &[4], Message::Codec(answer, Err(4))),
            (0x0900, &[0xFF], Message::Codec(answer, Ok(Codec::None))),
            (
                0x070B,
                &[1],
                Message::Switch(answer, Switch::BatteryProtection, Ok(true)),
            ),
            (
                0x3705,
                &[1],
                Message::Switch(answer, Switch::Immersive, Ok(true)),
            ),
            (
                0x3703,
                &[0],
                Message::Switch(answer, Switch::HeadTracking, Ok(false)),
            ),
            (0x1706, &[], Message::Acknowledged(0x1606)),
            (0x0901, &[], Message::Acknowledged(0x0801)),
            (0x1100, &[5, 0xC4, 0x3C, 0, 0], Message::EqConfig(Some(5))),
            // Another range, or another layout: not an equalizer this app changes.
            (0x1100, &[5, 0xE2, 0x1E, 0, 0], Message::EqConfig(None)),
            (0x1100, &[5], Message::EqConfig(None)),
        ] {
            assert_eq!(decode(&frame(command, payload)), message, "{command:#x}");
        }
    }

    // derived-doc: skurtz97/momentum-anc docs/protocol.md L72-L76 (a real Momentum 4), read
    // 2026-12-05
    #[test]
    fn momentum_4_answers() {
        assert_eq!(
            decode(&frame(0x0703, &[0x5A])),
            Message::Battery(Origin::Answer, vec![Level::Percent(90)])
        );
        assert_eq!(decode(&frame(0x1B04, &[])), Message::Acknowledged(0x1A04));
        assert_eq!(
            decode(&frame(0x1B05, &[1])),
            Message::NoiseCancelling(Origin::Answer, Ok(true))
        );
        let modes = Modes {
            anti_wind: Some(Ok(AntiWind::Auto)),
            adaptive: Some(Ok(true)),
        };
        assert_eq!(
            decode(&frame(0x1B01, &[1, 2, 2, 0, 3, 1])),
            Message::Modes(Origin::Answer, Ok(modes))
        );
    }

    // derived-doc: sandrolucy/Sennheiser-MOMENTUM-TW4-widget-gaia-protocol README.md L121-L145 and
    // L241-L243 (captures of a real Momentum True Wireless 4), read 2026-12-05
    #[test]
    fn true_wireless_4_reports() {
        assert_eq!(
            decode(&frame(0x0683, &[0x50, 0xFF, 0x3C])),
            Message::Battery(
                Origin::Report,
                vec![Level::Percent(80), Level::NotReported, Level::Percent(60)]
            )
        );
        assert_eq!(
            decode(&frame(0x0682, &[1, 0])),
            Message::Charging(Origin::Report, vec![Some(true), Some(false)])
        );
        assert_eq!(
            decode(&frame(0x1A85, &[0])),
            Message::NoiseCancelling(Origin::Report, Ok(false))
        );
        assert_eq!(decode(&frame(0x0107, &[])), Message::Subscribed);
    }

    // derived-upstream: senhBudsSocket.js:97, c7d169b; derived-doc:
    // skurtz97/momentum-anc docs/protocol.md L45, read 2026-12-05
    #[test]
    fn errors_name_the_request() {
        assert_eq!(decode(&frame(0x1B84, &[])), Message::Failed(0x1A04));
        assert_eq!(decode(&frame(0x1386, &[])), Message::Failed(0x1206));
        // an error to a command we never send is nothing to us
        assert_eq!(decode(&frame(0x2D82, &[])), Message::Other);
    }

    // provenance: observed, Ariazonaa/momentum-control tests/CapturedPackets at dee4ab1 (a real
    // Momentum 4, firmware 3.37.3): 2026-09-18_fw3.37.3_stage4-state.json,
    // 2026-09-19_fw3.37.3_auto-power-off.json, 2026-09-19_fw3.37.3_eq-band-bass-boost.json,
    // 2026-09-18_fw3.37.3_stage5-notifications.json; read 2026-12-21. The computer's name is the
    // capture's own placeholder.
    #[test]
    fn captured_settings_of_a_momentum_4() {
        let answer = Origin::Answer;
        for (command, payload, message) in [
            (
                0x1B03,
                &[0x64][..],
                Message::Dial(answer, Dial::NoiseControl, Ok(100)),
            ),
            (
                0x1905,
                &[1],
                Message::Switch(answer, Switch::Transparency, Ok(true)),
            ),
            (
                0x0501,
                &[1],
                Message::Switch(answer, Switch::OnHead, Ok(true)),
            ),
            (
                0x090B,
                &[0],
                Message::Switch(answer, Switch::AutoAnswer, Ok(false)),
            ),
            (
                0x090D,
                &[0],
                Message::Switch(answer, Switch::SmartPause, Ok(false)),
            ),
            (
                0x0915,
                &[1],
                Message::Switch(answer, Switch::ComfortCall, Ok(true)),
            ),
            (
                0x1109,
                &[1],
                Message::Switch(answer, Switch::BassBoost, Ok(true)),
            ),
            (
                0x1089,
                &[1],
                Message::Switch(Origin::Report, Switch::BassBoost, Ok(true)),
            ),
            (
                0x0701,
                &[0, 0x03, 0x84],
                Message::PowerOff(Ok(PowerOff::Minutes15)),
            ),
            (
                0x0701,
                &[0, 0x0E, 0x10],
                Message::PowerOff(Ok(PowerOff::Minutes60)),
            ),
            (0x0701, &[0, 0, 0], Message::PowerOff(Ok(PowerOff::Never))),
            (
                0x1103,
                &[0x3C, 0x3C, 0x16, 0x16, 0x0A],
                Message::Equalizer(answer, Ok(vec![60, 60, 22, 22, 10])),
            ),
            (
                0x1082,
                &[0xE2, 0xF6, 0x16, 0x16, 0],
                Message::Equalizer(Origin::Report, Ok(vec![-30, -10, 22, 22, 0])),
            ),
            (0x1500, &[0, 4], Message::PairedCount(4)),
            (
                0x1501,
                &[0, 0, 1, 0x50, 0x43, 0x2D, 0x41, 0],
                Message::Paired(Ok(Paired {
                    index: 0,
                    name: "PC-A".to_owned(),
                    connected: true,
                })),
            ),
            (0x1101, &[], Message::Acknowledged(0x1001)),
            (0x0700, &[], Message::Acknowledged(0x0600)),
            (0x0500, &[], Message::Acknowledged(0x0400)),
        ] {
            assert_eq!(decode(&frame(command, payload)), message, "{command:#x}");
        }
    }

    // provenance: observed, the requests of the same captures, and stage6-8-anc-writes.json (1A00
    // with one pair, 1A02, 1804) and th-tw-level.json (1803)
    #[test]
    fn captured_changes_of_a_momentum_4() {
        for (request, bytes) in [
            (Request::SetAntiWind(AntiWind::Max), &[0x1A, 0x00, 1, 1][..]),
            (
                Request::SetDial(Dial::NoiseControl, 100),
                &[0x1A, 0x02, 0x64],
            ),
            (
                Request::SetSwitch(Switch::Transparency, true),
                &[0x18, 0x04, 1],
            ),
            (
                Request::SetSwitch(Switch::PauseInTransparency, false),
                &[0x18, 0x00, 0],
            ),
            (Request::SetSwitch(Switch::OnHead, false), &[0x04, 0x00, 0]),
            (
                Request::SetSwitch(Switch::SmartPause, true),
                &[0x08, 0x0C, 1],
            ),
            (
                Request::SetSwitch(Switch::AutoAnswer, true),
                &[0x08, 0x0A, 1],
            ),
            (
                Request::SetSwitch(Switch::ComfortCall, false),
                &[0x08, 0x14, 0],
            ),
            (
                Request::SetSwitch(Switch::BassBoost, false),
                &[0x10, 0x08, 0],
            ),
            (
                Request::SetPowerOff(PowerOff::Minutes30),
                &[0x06, 0x00, 0, 0x07, 0x08],
            ),
            (Request::PowerOff, &[0x06, 0x01, 0]),
            (Request::Equalizer, &[0x10, 0x03, 0]),
            (
                Request::SetBand { band: 4, gain: 10 },
                &[0x10, 0x01, 4, 0x0A],
            ),
            (
                Request::SetBand { band: 0, gain: -30 },
                &[0x10, 0x01, 0, 0xE2],
            ),
            (Request::Dial(Dial::Transparency), &[0x18, 0x03]),
            (Request::PairedCount, &[0x14, 0x00]),
            (Request::Paired(3), &[0x14, 0x01, 3]),
        ] {
            let frame = request.encode().unwrap();
            assert_eq!(frame.get(6..).unwrap(), bytes, "{request:?}");
        }
    }

    #[test]
    fn settings_out_of_range_are_not_taken() {
        assert_eq!(
            decode(&frame(0x1B03, &[101])),
            Message::Dial(Origin::Answer, Dial::NoiseControl, Err(101))
        );
        assert_eq!(
            decode(&frame(0x0701, &[0, 0, 1])),
            Message::PowerOff(Err(1))
        );
        // a number of bands no model has, and a gain no band has
        for n in [0, 4, 6, 7, 9] {
            assert_eq!(
                decode(&frame(0x1103, &vec![0; n])),
                Message::Equalizer(Origin::Answer, Err(BadGains::Bands(n)))
            );
        }
        assert_eq!(
            decode(&frame(0x1103, &[0, 0, 0, 0, 0x80])),
            Message::Equalizer(Origin::Answer, Err(BadGains::Gain(-128)))
        );
        assert_eq!(decode(&frame(0x1501, &[0, 0])), Message::Paired(Err(2)));
        assert_eq!(decode(&frame(0x1905, &[1, 1])), Message::Other);
        assert!(Request::SetDial(Dial::NoiseControl, 101).encode().is_err());
        assert!(Request::SetBand { band: 8, gain: 0 }.encode().is_err());
        assert!(Request::SetBand { band: 0, gain: 61 }.encode().is_err());
        assert!(Request::Paired(MAX_PAIRED).encode().is_err());
    }

    // A paired device's name never reaches a log.
    #[test]
    fn a_paired_name_is_not_in_debug() {
        let message = decode(&frame(0x1501, b"\0\0\x01Alice\0"));
        assert!(!format!("{message:?}").contains("Alice"));
    }

    #[test]
    fn requests_are_built_by_the_guard() {
        assert_eq!(
            Request::SetAdaptive(true).encode().unwrap(),
            [0xFF, 3, 0, 2, 0x04, 0x95, 0x1A, 0x00, 3, 1]
        );
        assert_eq!(
            Request::Subscribe(Reports::NoiseControl).encode().unwrap(),
            [0xFF, 3, 0, 1, 0x04, 0x95, 0x00, 0x07, 0x0D]
        );
    }

    #[test]
    fn odd_values_are_kept_as_raw() {
        assert_eq!(
            decode(&frame(0x1B01, &[1, 7, 3, 9, 2, 1])),
            Message::Modes(
                Origin::Answer,
                Ok(Modes {
                    anti_wind: Some(Err(7)),
                    adaptive: Some(Err(9)),
                })
            )
        );
        assert_eq!(
            decode(&frame(0x1B01, &[1, 2, 3])),
            Message::Modes(Origin::Answer, Err(3))
        );
        assert_eq!(
            decode(&frame(0x0703, &[0, 101])),
            Message::Battery(
                Origin::Answer,
                vec![Level::NotReported, Level::Invalid(101)]
            )
        );
        assert_eq!(
            decode(&frame(0x0702, &[2])),
            Message::Charging(Origin::Answer, vec![None])
        );
        assert_eq!(
            decode(&Frame {
                vendor: 0x001D,
                command: 0x0103,
                payload: vec![]
            }),
            Message::Other
        );
    }
}
