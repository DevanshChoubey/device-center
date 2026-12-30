// The numbers and layouts are facts from the projects named in `docs/vivo-id-audit.md`, each seen on
// real earbuds. Only numbers and values are taken; the code is ours.

//! The requests this app sends to vivo earbuds and the messages it reads.
//!
//! The answer to a request has the request's number plus `8000`, and so has a report the earbuds
//! send on their own: the two look the same. The first payload byte is a status, `00` for success.

use super::frame::{Frame, GREETING_VENDOR, VENDOR};
use super::guard::{Named, Refusal, encode_named};
use super::models::VivoModel;

const ANSWER: u16 = 0x8000;

/// A noise control mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Noise cancelling.
    NoiseCancelling,
    /// No noise control.
    Off,
    /// Transparency.
    Transparency,
}

impl NoiseMode {
    const fn byte(self) -> u8 {
        match self {
            Self::NoiseCancelling => 0,
            Self::Off => 1,
            Self::Transparency => 2,
        }
    }

    const fn of(raw: u8) -> Raw<Self> {
        match raw {
            0 => Ok(Self::NoiseCancelling),
            1 => Ok(Self::Off),
            2 => Ok(Self::Transparency),
            other => Err(other),
        }
    }
}

/// How strong noise cancelling is, or what it is tuned for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseLevel {
    /// Chosen by the earbuds.
    Adaptive,
    /// The weakest.
    Mild,
    /// In between.
    Standard,
    /// The strongest.
    Deep,
    /// Tuned for a plane.
    Plane,
    /// Tuned for a metro train.
    Metro,
    /// Tuned for a bus.
    Bus,
    /// A value this app has no name for.
    Unknown(u8),
}

impl NoiseLevel {
    pub(super) const fn byte(self) -> u8 {
        match self {
            Self::Standard => 0,
            Self::Mild => 1,
            Self::Deep => 2,
            Self::Adaptive => 3,
            Self::Plane => 5,
            Self::Metro => 6,
            Self::Bus => 7,
            Self::Unknown(raw) => raw,
        }
    }

    pub(super) const fn of(raw: u8) -> Self {
        match raw {
            0 => Self::Standard,
            1 => Self::Mild,
            2 => Self::Deep,
            3 => Self::Adaptive,
            5 => Self::Plane,
            6 => Self::Metro,
            7 => Self::Bus,
            other => Self::Unknown(other),
        }
    }
}

/// What transparency lets through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TransparencyKind {
    /// Everything.
    Standard,
    /// Voices above the rest.
    Voice,
    /// A value this app has no name for.
    Unknown(u8),
}

impl TransparencyKind {
    pub(super) const fn byte(self) -> u8 {
        match self {
            Self::Standard => 1,
            Self::Voice => 2,
            Self::Unknown(raw) => raw,
        }
    }

    pub(super) const fn of(raw: u8) -> Self {
        match raw {
            1 => Self::Standard,
            2 => Self::Voice,
            other => Self::Unknown(other),
        }
    }
}

/// An equalizer preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EqPreset {
    /// Standard.
    Standard,
    /// Clear vocals.
    Vocal,
    /// Strong bass.
    Bass,
    /// Clear treble.
    Treble,
    /// Audiobooks.
    Audiobook,
    /// "Master Hi-Fi" (TWS 5 Hi-Fi only).
    MasterHiFi,
    /// A value this app has no name for.
    Unknown(u8),
}

impl EqPreset {
    pub(super) const fn byte(self) -> u8 {
        match self {
            Self::Standard => 0,
            Self::Vocal => 1,
            Self::Bass => 2,
            Self::Treble => 3,
            Self::Audiobook => 5,
            Self::MasterHiFi => 0x0B,
            Self::Unknown(raw) => raw,
        }
    }

    const fn of(raw: u8) -> Self {
        match raw {
            0 => Self::Standard,
            1 => Self::Vocal,
            2 => Self::Bass,
            3 => Self::Treble,
            5 => Self::Audiobook,
            0x0B => Self::MasterHiFi,
            other => Self::Unknown(other),
        }
    }
}

/// The noise cancelling level and the kind of transparency. A change of the mode carries both back
/// as the earbuds reported them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Levels {
    /// The noise cancelling level.
    pub level: NoiseLevel,
    /// The kind of transparency.
    pub transparency: TransparencyKind,
}

/// The five reports the earbuds can be asked to send, by command number.
pub const REGISTRATIONS: [u16; 5] = [0x0202, 0x0203, 0x0204, 0x0205, 0x0206];

/// A request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// The greeting. Nothing else is answered before it.
    Greeting,
    /// Ask for one of the reports of [`REGISTRATIONS`].
    Register(u16),
    /// Ask for the model code.
    Model,
    /// Ask for the batteries.
    Battery,
    /// Ask for the noise control state.
    Noise,
    /// Change the noise control mode. `Levels` where the model's payload carries them.
    SetNoise(NoiseMode, Option<Levels>),
    /// Ask for the equalizer preset.
    Equalizer,
    /// Choose an equalizer preset.
    SetEqualizer(EqPreset),
    /// Ask whether game mode is on.
    GameMode,
    /// Turn game mode on or off.
    SetGameMode(bool),
    /// Ask whether wear detection is on.
    WearDetection,
    /// Turn wear detection on or off.
    SetWearDetection(bool),
    /// Ask where the earbuds are.
    Wear,
}

impl Request {
    /// Its command number.
    #[must_use]
    pub const fn command(self) -> u16 {
        match self {
            Self::Greeting => 0x0300,
            Self::Register(command) => command,
            Self::Model => 0x021B,
            Self::Battery => 0x0207,
            Self::Noise => 0x0230,
            Self::SetNoise(..) => 0x0130,
            Self::Equalizer => 0x0218,
            Self::SetEqualizer(_) => 0x0118,
            Self::GameMode => 0x0251,
            Self::SetGameMode(_) => 0x0151,
            Self::WearDetection => 0x0203,
            Self::SetWearDetection(_) => 0x0103,
            Self::Wear => 0x020D,
        }
    }

    /// The bytes to send to `model`.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not let the request pass.
    pub fn encode(self, model: &VivoModel) -> Result<Vec<u8>, Refusal> {
        self.encode_named(model, None)
    }

    /// The bytes to send to `model`, whose greeting named `version`.
    ///
    /// # Errors
    /// [`Refusal`] when the guard does not let the request pass.
    pub fn encode_named(
        self,
        model: &VivoModel,
        version: Option<Named>,
    ) -> Result<Vec<u8>, Refusal> {
        let payload = match self {
            Self::Greeting
            | Self::Register(_)
            | Self::Model
            | Self::Battery
            | Self::Equalizer
            | Self::GameMode
            | Self::WearDetection
            | Self::Wear => Vec::new(),
            Self::Noise => model.profile.generation.noise_question().to_vec(),
            Self::SetNoise(mode, levels) => {
                let mut payload = vec![mode.byte()];
                match (model.profile.generation.fixed_noise_tail(), levels) {
                    (Some(tail), _) => payload.extend(tail),
                    (None, Some(l)) => {
                        payload.extend([l.level.byte(), l.transparency.byte()]);
                    }
                    // The guard refuses it: the model needs both bytes.
                    (None, None) => {}
                }
                payload
            }
            Self::SetEqualizer(preset) => vec![preset.byte()],
            Self::SetGameMode(on) | Self::SetWearDetection(on) => vec![u8::from(on)],
        };
        let registration = matches!(self, Self::Register(_));
        encode_named(model, version, self.command(), &payload, registration)
    }
}

/// The level of one battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A percentage, 1 to 100.
    Percent(u8),
    /// The earbuds have no level for it (`FF`, or `00`).
    NotReported,
    /// Not a percentage.
    Invalid(u8),
}

/// One battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Its level.
    pub level: Level,
    /// Whether it is charging.
    pub charging: bool,
}

/// A value that may not be one we know.
pub type Raw<T> = Result<T, u8>;

/// The noise control state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noise {
    /// The mode.
    pub mode: Raw<NoiseMode>,
    /// The two bytes after it, where the message has both. They are levels only on a model of the
    /// table with [`super::models::Generation::fixed_noise_tail`] `None`.
    pub levels: Option<Levels>,
}

/// Where an earbud is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Place {
    /// In the ear.
    Worn,
    /// In the case.
    InCase,
    /// Neither.
    Out,
}

/// Where both earbuds are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Places {
    /// The left earbud.
    pub left: Place,
    /// The right earbud.
    pub right: Place,
}

/// A message from the earbuds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The answer to the greeting, with the message version it names, if it names one.
    Greeting(Option<Named>),
    /// The earbuds took a registration, by command number.
    Registered(u16),
    /// The model code, or `None` when it is not one.
    Model(Option<String>),
    /// Left, right and case; `Err` with the length when the message has another shape.
    Battery(Result<[Cell; 3], usize>),
    /// The noise control state.
    Noise(Noise),
    /// The equalizer preset.
    Equalizer(EqPreset),
    /// Whether game mode is on.
    GameMode(Raw<bool>),
    /// Whether wear detection is on.
    WearDetection(Raw<bool>),
    /// Where the earbuds are.
    Wear(Places),
    /// The firmware version, from the earbuds' own usage report.
    Firmware(String),
    /// The earbuds took the change with this command number.
    Acknowledged(u16),
    /// The earbuds answered the request with this command number with an error status.
    Failed(u16),
    /// Anything else.
    Other,
}

/// What `frame` says.
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    let command = frame.command & !ANSWER;
    if frame.command & ANSWER == 0 {
        return Message::Other;
    }
    if frame.vendor == GREETING_VENDOR {
        return if command == 0x0300 {
            Message::Greeting(Named::from_greeting(&frame.payload))
        } else {
            Message::Other
        };
    }
    if frame.vendor != VENDOR || !reads(command) {
        return Message::Other;
    }
    match (command, frame.payload.as_slice()) {
        (_, [status, ..]) if *status != 0 => Message::Failed(command),
        (0x0130 | 0x0118 | 0x0151 | 0x0103, _) => Message::Acknowledged(command),
        // `0203` is a registration and the wear detection question; only the latter has a value.
        (0x0203, [0, on, ..]) => Message::WearDetection(flag(*on)),
        (0x0202..=0x0206, _) => Message::Registered(command),
        (0x021B, [0, rest @ ..]) => Message::Model(model_code(rest)),
        (0x0207, _) => Message::Battery(battery(&frame.payload)),
        (0x0230, [0, mode, tail @ ..]) => Message::Noise(Noise {
            mode: NoiseMode::of(*mode),
            levels: match tail {
                [level, transparency, ..] => Some(Levels {
                    level: NoiseLevel::of(*level),
                    transparency: TransparencyKind::of(*transparency),
                }),
                [] | [_] => None,
            },
        }),
        (0x0218, [0, preset]) => Message::Equalizer(EqPreset::of(*preset)),
        (0x0251, [0, on]) => Message::GameMode(flag(*on)),
        (0x020D, [0, flags]) => Message::Wear(places(*flags)),
        (0x0224, json) => firmware(json).map_or(Message::Other, Message::Firmware),
        _ => Message::Other,
    }
}

/// Whether the answer to `command` is read: a command we send, or the usage report.
fn reads(command: u16) -> bool {
    command == 0x0224 || super::guard::SENT.iter().any(|s| s.command == command)
}

const fn flag(raw: u8) -> Raw<bool> {
    match raw {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(other),
    }
}

fn battery(payload: &[u8]) -> Result<[Cell; 3], usize> {
    let [0, left, right, case, charging] = payload else {
        return Err(payload.len());
    };
    let cell = |raw: u8, bit: u8| Cell {
        level: match raw {
            // 00 is taken for "no level" too, to be safe: earbuds at 0% are off.
            0 | 0xFF => Level::NotReported,
            1..=100 => Level::Percent(raw),
            _ => Level::Invalid(raw),
        },
        charging: charging & bit != 0,
    };
    Ok([cell(*left, 1), cell(*right, 2), cell(*case, 4)])
}

const fn places(flags: u8) -> Places {
    const fn place(worn: bool, in_case: bool) -> Place {
        match (worn, in_case) {
            (true, _) => Place::Worn,
            (false, true) => Place::InCase,
            (false, false) => Place::Out,
        }
    }
    Places {
        left: place(flags & 4 != 0, flags & 1 != 0),
        right: place(flags & 8 != 0, flags & 2 != 0),
    }
}

/// The model code: a length, then letters and digits. What follows (the chip) is not read.
fn model_code(rest: &[u8]) -> Option<String> {
    let (len, rest) = rest.split_first()?;
    let code = rest.get(..usize::from(*len))?;
    let ok = (1..=16).contains(&code.len()) && code.iter().all(u8::is_ascii_alphanumeric);
    ok.then(|| String::from_utf8_lossy(code).into_owned())
}

/// The firmware version in a usage report: the text after `"V":"` up to `_` or the quote, when it
/// is only digits and dots. The rest of the report (it can hold a serial number) is not read.
fn firmware(payload: &[u8]) -> Option<String> {
    const KEY: &[u8] = br#""V":""#;
    let at = payload.windows(KEY.len()).position(|w| w == KEY)?;
    let value = payload.get(at.checked_add(KEY.len())?..)?;
    let end = value.iter().position(|b| matches!(b, b'_' | b'"'))?;
    let version = value.get(..end)?;
    let ok = (1..=16).contains(&version.len())
        && version.iter().all(|b| b.is_ascii_digit() || *b == b'.')
        && version.iter().any(u8::is_ascii_digit);
    ok.then(|| String::from_utf8_lossy(version).into_owned())
}

#[cfg(test)]
mod tests;
