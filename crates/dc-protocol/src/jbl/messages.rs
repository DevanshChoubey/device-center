// The command numbers and layouts are facts from Limplom/jblcli `src/jblcli/drivers/hp_bes.py`
// (0376a54, Unlicense) and mauricioprado00/jbl-ctl `jbl.py` (0927c9f, MIT), both on a Live 770NC,
// duskyme/jbl-tune-flex-ctrl (b8bb0ed, facts only) and edsuuu/OpenHeadphones
// `src/protocol/jbl.rs` (dfb48e8, MIT), both on a Tune Flex 2, AhmadRun/jbl-control
// `bin/jbl/protocol.py` (a276b85, MIT) on a Wave Buds 2, and Omega-Destroyer/PairFree
// `docs/jbl/PROTOCOL.md` (0ebba78, GPL-3.0-or-later); read 2026-12-20, see
// `docs/jbl-id-audit.md`. The code is ours.

//! What the JBL frames this app reads mean, and the requests it can make.

use super::frame::Frame;

/// The device acknowledges a command: `00`, the command, a status.
pub const ACK: u8 = 0x00;
/// Ask for the device information.
pub const INFO_REQUEST: u8 = 0x11;
/// The device information; also sent when notifications are switched on.
pub const INFO: u8 = 0x12;
/// The batteries.
pub const BATTERY: u8 = 0x25;
/// Noise control and the noise cancelling level.
pub const NOISE: u8 = 0x91;
/// Spatial sound.
pub const SPATIAL: u8 = 0x9D;
/// The low-volume equalizer.
pub const LOW_VOLUME_EQ: u8 = 0x9E;
/// The equalizer.
pub const EQUALIZER: u8 = 0xA2;
/// Ask for a part of the status; `30` is the whole of it.
pub const STATUS_REQUEST: u8 = 0x21;
/// The status.
pub const STATUS: u8 = 0x22;
/// Set the automatic power off.
pub const POWER_OFF: u8 = 0x33;
/// Features by number, on the newer earbuds. The value has the number, two bytes high first, and its length before it.
pub const FEATURE: u8 = 0x06;
/// The automatic power off, as a feature.
pub(super) const FEATURE_POWER_OFF: u8 = 0x0B;
/// Spatial sound, as a feature.
pub(super) const FEATURE_SPATIAL: u8 = 0x0C;
/// Playing and pausing by wearing.
pub const AUTO_PLAY: u8 = 0x35;
/// The touch controls of both earbuds.
pub const TOUCH: u8 = 0x77;
/// Voice prompts and their language.
pub const VOICE_PROMPTS: u8 = 0x93;
/// `VoiceAware`: how much of your own voice you hear in a call.
pub const VOICE_AWARE: u8 = 0x98;
/// The balance between left and right.
pub const BALANCE: u8 = 0xA8;
/// The device refuses a command: `EE`, the command, a code.
pub const REFUSED: u8 = 0xEE;

/// Adaptive noise cancelling, in the answer about noise cancelling.
pub(super) const ADAPTIVE: u8 = 0x01;
/// Automatic compensation, in the answer about noise cancelling.
pub(super) const COMPENSATION: u8 = 0x08;

/// The noise cancelling levels a model with [`super::models::JblModel::anc_level`] has.
pub const ANC_LEVELS: std::ops::RangeInclusive<u8> = 1..=7;

/// A noise control mode, by the maker's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NoiseMode {
    /// Noise cancelling (`01`).
    NoiseCancelling,
    /// Ambient Aware (`02`): surrounding sound is let in.
    AmbientAware,
    /// `TalkThru` (`03`): voices are let in and the music is lowered.
    TalkThru,
    /// None of them.
    Off,
}

/// The equalizer curve in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Equalizer {
    /// No curve.
    Off,
    /// Jazz (`01`).
    Jazz,
    /// Vocal (`02`).
    Vocal,
    /// Bass (`03`).
    Bass,
    /// Club (`06`).
    Club,
    /// Studio (`07`).
    Studio,
    /// Extreme bass (`09`).
    ExtremeBass,
    /// A curve that is none of the presets. It is only reported.
    Custom,
}

/// An equalizer preset: its category and its ten gains in dB.
type Preset = (Equalizer, u8, [f32; 10]);

/// The presets, as the maker's app wrote them to a Live 770NC (jblcli
/// `tests/fixtures/live770nc_capture.json` `eq_set`).
static PRESETS: [Preset; 6] = [
    (
        Equalizer::Studio,
        7,
        [-2.0, -1.0, -1.0, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    (
        Equalizer::Bass,
        3,
        [4.0, 4.0, 3.0, 2.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    (
        Equalizer::Club,
        6,
        [2.0, 1.5, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 2.0],
    ),
    (
        Equalizer::ExtremeBass,
        9,
        [4.0, 4.5, 4.5, 3.5, -1.0, 0.0, 0.0, 2.0, 2.0, 0.0],
    ),
    (
        Equalizer::Vocal,
        2,
        [-1.5, -3.0, -3.0, 1.0, 3.5, 3.5, 3.0, 1.5, 0.0, -1.5],
    ),
    (
        Equalizer::Jazz,
        1,
        [4.0, 3.0, 1.0, 2.5, -1.5, -1.5, 0.0, 1.0, 3.0, 4.0],
    ),
];

/// The centre frequency of each band, in Hz.
const FREQUENCIES: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// The curves the device keeps for itself (its factory tuning and a hearing profile). They are not
/// the curve the user chose.
const OWN_CURVES: [u8; 2] = [201, 202];

/// What spatial sound is set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SpatialSound {
    /// Off.
    Off,
    /// On, for music (`01`).
    Music,
    /// On, for films (`02`).
    Movie,
    /// On, for games (`03`).
    Game,
}

/// How much of your own voice you hear in a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum VoiceAware {
    /// Nothing is added.
    Off,
    /// A little (`01`).
    Low,
    /// More (`02`).
    Mid,
    /// The most (`03`).
    High,
}

/// When the device turns itself off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PowerOff {
    /// Never.
    Never,
    /// After this many minutes without sound.
    After(u16),
}

/// The times the maker's app offers on a Live 770NC, in minutes.
pub const POWER_OFF_MINUTES: [u16; 3] = [30, 60, 120];

/// How far the balance goes to each side: what the Live 770NC's owner sets. The maker's app has one step more.
pub const BALANCE_STEPS: std::ops::RangeInclusive<i8> = -15..=15;

/// Something to ask of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Ask for the device information.
    Info,
    /// Ask for the batteries.
    Battery,
    /// Ask for the noise control mode.
    NoiseMode,
    /// Ask for the noise cancelling level.
    AncLevel,
    /// Ask for the equalizer curve in use.
    Equalizer,
    /// Ask for spatial sound.
    Spatial,
    /// Ask for the low-volume equalizer.
    LowVolumeEq,
    /// Ask whether voice prompts are spoken.
    VoicePrompts,
    /// Ask for `VoiceAware`.
    VoiceAware,
    /// Ask for the balance.
    Balance,
    /// Ask for the whole status, for the automatic power off in it.
    Status,
    /// Say what kind of host this is, which the newest devices are told first.
    Hello,
    /// Ask whether noise cancelling adapts by itself.
    Adaptive,
    /// Ask whether noise cancelling makes up for how the device sits.
    Compensation,
    /// Ask whether wearing plays and pauses.
    AutoPlay,
    /// Ask what the touch controls of both earbuds do.
    Touch,
    /// Change the noise control mode.
    SetNoiseMode(NoiseMode),
    /// Change the noise cancelling level.
    SetAncLevel(u8),
    /// Choose an equalizer preset.
    SetEqualizer(Equalizer),
    /// Change spatial sound.
    SetSpatial(SpatialSound),
    /// Turn the low-volume equalizer on or off.
    SetLowVolumeEq(bool),
    /// Turn spoken prompts on or off; off leaves tones.
    SetVoicePrompts(bool),
    /// Change `VoiceAware`: on or off, and the level, which goes along when it is off.
    SetVoiceAware(bool, VoiceLevel),
    /// Change the balance: below 0 is left.
    SetBalance(i8),
    /// Change the automatic power off.
    SetPowerOff(PowerOff),
    /// Change whether noise cancelling adapts by itself.
    SetAdaptive(bool),
    /// Change whether noise cancelling makes up for how the device sits.
    SetCompensation(bool),
    /// Change whether wearing plays and pauses.
    SetAutoPlay(bool),
    /// Change what the touch controls of one earbud do, all four at once.
    SetTouch(Ear, TouchKeys),
}

/// The level of `VoiceAware`. The device keeps it while `VoiceAware` is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceLevel {
    /// `01`.
    Low,
    /// `02`.
    Mid,
    /// `03`.
    High,
}

impl VoiceLevel {
    /// The byte of the level.
    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Mid => 2,
            Self::High => 3,
        }
    }

    /// `VoiceAware` at this level.
    #[must_use]
    pub const fn on(self) -> VoiceAware {
        match self {
            Self::Low => VoiceAware::Low,
            Self::Mid => VoiceAware::Mid,
            Self::High => VoiceAware::High,
        }
    }
}

impl VoiceAware {
    /// The request for this value, with the level the device has now for off.
    #[must_use]
    pub const fn request(self, level: VoiceLevel) -> Request {
        match self {
            Self::Off => Request::SetVoiceAware(false, level),
            Self::Low => Request::SetVoiceAware(true, VoiceLevel::Low),
            Self::Mid => Request::SetVoiceAware(true, VoiceLevel::Mid),
            Self::High => Request::SetVoiceAware(true, VoiceLevel::High),
        }
    }
}

/// The bands of a curve, as they follow the header in an equalizer frame.
fn bands(gains: &[f32; 10]) -> Vec<u8> {
    let mut out = vec![10];
    for (gain, frequency) in gains.iter().zip(FREQUENCIES) {
        // a peaking band, its gain, its frequency, its width (10)
        out.push(1);
        out.extend(gain.to_le_bytes());
        out.extend(frequency.to_le_bytes());
        out.push(10);
    }
    out
}

/// The payload that selects `preset`; `None` for [`Equalizer::Off`] and [`Equalizer::Custom`],
/// which are not sent.
pub(super) fn preset_payload(preset: Equalizer) -> Option<Vec<u8>> {
    let (_, category, gains) = PRESETS.iter().find(|p| p.0 == preset)?;
    let mut out = vec![0x03, *category];
    // calibration 0, 48 kHz, no gain left and right
    out.extend([0, 0, 0, 0, 0x30, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend(bands(gains));
    Some(out)
}

/// A battery level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Percent, 1 to 100.
    Percent(u8),
    /// The device has no level for this part now (`7F` or `FF`, or 0: a part that is off).
    NotReported,
    /// No level.
    Invalid(u8),
}

/// One part's battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unit {
    /// Its level.
    pub level: Level,
    /// Whether it charges, if the device says so.
    pub charging: Option<bool>,
}

impl Unit {
    pub(super) fn new(level: u8, charging: u8) -> Self {
        Self {
            level: match level {
                1..=100 => Level::Percent(level),
                0 | 0x7F | 0xFF => Level::NotReported,
                _ => Level::Invalid(level),
            },
            charging: match charging {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            },
        }
    }
}

/// The batteries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Batteries {
    /// The left earbud; headphones report their one battery on both sides.
    pub left: Unit,
    /// The right earbud.
    pub right: Unit,
    /// The case.
    pub case: Unit,
}

/// The device information this app reads. The name in it is not kept.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Info {
    /// The product id.
    pub product_id: u16,
    /// The device's own address, in the order it is written.
    pub address: [u8; 6],
    /// The firmware version, `a.b.c`.
    pub firmware: [u8; 3],
    /// The battery of headphones: the maker's app reads it here. A Live 770NC says `FF` and answers the question instead.
    pub battery: Option<Unit>,
}

/// The address is left out (rule D7).
impl std::fmt::Debug for Info {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Info")
            .field("product_id", &self.product_id)
            .field("firmware", &self.firmware)
            .finish_non_exhaustive()
    }
}

/// A value this app cannot read: what it is called, and the raw byte or length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreadable {
    /// What was wrong, for messages.
    pub what: &'static str,
    /// The byte or the length.
    pub raw: u32,
}

impl Unreadable {
    fn length(what: &'static str, payload: &[u8]) -> Self {
        Self {
            what,
            raw: u32::try_from(payload.len()).unwrap_or(u32::MAX),
        }
    }

    fn byte(what: &'static str, raw: u8) -> Self {
        Self {
            what,
            raw: u32::from(raw),
        }
    }
}

/// What a frame says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The device information.
    Info(Result<Info, Unreadable>),
    /// The batteries.
    Battery(Result<Batteries, Unreadable>),
    /// The noise control mode.
    NoiseMode(Result<NoiseMode, Unreadable>),
    /// The noise cancelling level.
    AncLevel(Result<u8, Unreadable>),
    /// The equalizer curve in use.
    Equalizer(Result<Equalizer, Unreadable>),
    /// Spatial sound.
    Spatial(Result<SpatialSound, Unreadable>),
    /// The low-volume equalizer.
    LowVolumeEq(Result<bool, Unreadable>),
    /// Whether prompts are spoken.
    VoicePrompts(Result<bool, Unreadable>),
    /// Whether `VoiceAware` is on, and its level.
    VoiceAware(Result<(bool, VoiceLevel), Unreadable>),
    /// The balance: below 0 is left.
    Balance(Result<i8, Unreadable>),
    /// The automatic power off.
    PowerOff(Result<PowerOff, Unreadable>),
    /// Whether noise cancelling adapts by itself.
    Adaptive(Result<bool, Unreadable>),
    /// Whether noise cancelling makes up for how the device sits.
    Compensation(Result<bool, Unreadable>),
    /// Whether wearing plays and pauses.
    AutoPlay(Result<bool, Unreadable>),
    /// What the touch controls of the left and the right earbud do; `None` for one that was not in the answer.
    Touch([Option<TouchKeys>; 2]),
    /// The answer about noise cancelling ends: what was not in it, the device does not say.
    NoiseAnswer,
    /// The device acknowledges this command, which does not say that it did it.
    Acknowledged(u8),
    /// The device refuses this command.
    Refused(u8),
    /// Anything else, by its command byte.
    Other(u8),
}

/// An earbud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ear {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

impl Ear {
    /// The numbers of one tap, two taps, three taps and holding. A real Wave Buds 2 and a real TUNE BUDS have these
    /// (PairFree 67877f47 `data/jbl/reports/2100_2.9.0_0.24.2.txt`, `20B9_6.1.0.txt`).
    pub(super) const fn gestures(self) -> [u8; 4] {
        match self {
            Self::Left => [0x06, 0x07, 0x08, 0x0C],
            Self::Right => [0x09, 0x0A, 0x0B, 0x0E],
        }
    }
}

/// What an earbud's touch controls are for. The maker's app offers these four, each with a function for every gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TouchSet {
    /// Play or pause, the next and the previous track, the voice assistant.
    Playback,
    /// The next noise control mode, `TalkThru`, the voice assistant.
    NoiseControl,
    /// Louder, quieter, the voice assistant.
    Volume,
    /// Nothing.
    Nothing,
    /// Something else, which is only reported.
    Other,
}

/// What the page of the maker's app begins with on a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchPage {
    /// Play or pause.
    pub play: u8,
    /// The modes that a tap goes through, where it is known.
    pub cycle: Option<u8>,
}

/// The functions of one tap, two taps, three taps and holding, as the device numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchKeys([u8; 4]);

/// Going through the noise control modes: which of them, the number says.
const CYCLES: [u8; 4] = [0x09, 0x0B, 0x0C, 0x0D];
/// Play or pause: the first also dismisses the assistant.
const PLAY: [u8; 2] = [0x0A, 0x08];
const PHONES_ASSISTANT: u8 = 0xA1;
/// The assistants that can be chosen in the maker's app. With one of them only the playback set has it.
const OTHER_ASSISTANTS: [u8; 3] = [0xA4, 0xA6, 0xA8];

impl TouchKeys {
    fn read(ear: Ear, pairs: &[u8]) -> Option<Self> {
        let of = |gesture: u8| {
            let pair = pairs.as_chunks::<2>().0.iter().find(|p| p[0] == gesture);
            pair.map(|p| p[1])
        };
        let [one, two, three, hold] = ear.gestures();
        Some(Self([of(one)?, of(two)?, of(three)?, of(hold)?]))
    }

    /// The set these are.
    #[must_use]
    pub fn set(self) -> TouchSet {
        let [one, two, three, hold] = self.0;
        let assists = hold == PHONES_ASSISTANT || OTHER_ASSISTANTS.contains(&hold);
        match (one, two, three) {
            (0, 0, 0) if hold == 0 => TouchSet::Nothing,
            (one, 0x05, 0x06) if PLAY.contains(&one) && assists => TouchSet::Playback,
            (one, 0x04, 0) if CYCLES.contains(&one) && (assists || hold == 0) => {
                TouchSet::NoiseControl
            }
            (0x01, 0x02, 0) if assists || hold == 0 => TouchSet::Volume,
            _ => TouchSet::Other,
        }
    }

    /// The functions of `set`. What the maker's app takes from the earbuds is taken from `now`, what both do now: which modes a tap goes
    /// through, how it plays, and the assistant. `None` for [`TouchSet::Other`], and for noise control where neither the earbuds nor
    /// `page` say which modes a tap goes through.
    #[must_use]
    pub fn of(set: TouchSet, now: [Option<Self>; 2], page: TouchPage) -> Option<Self> {
        let kept = |at: usize, known: &[u8]| {
            let mut told = now.iter().flatten().filter_map(|k| k.0.get(at).copied());
            told.find(|b| known.contains(b))
        };
        let assistant = kept(3, &OTHER_ASSISTANTS);
        let hold = if assistant.is_some() {
            0
        } else {
            PHONES_ASSISTANT
        };
        Some(Self(match set {
            TouchSet::Playback => [
                kept(0, &PLAY).unwrap_or(page.play),
                0x05,
                0x06,
                assistant.unwrap_or(PHONES_ASSISTANT),
            ],
            TouchSet::NoiseControl => [kept(0, &CYCLES).or(page.cycle)?, 0x04, 0, hold],
            TouchSet::Volume => [0x01, 0x02, 0, hold],
            TouchSet::Nothing => [0; 4],
            TouchSet::Other => return None,
        }))
    }

    /// The payload of a change.
    pub(super) fn change(self, ear: Ear) -> Vec<u8> {
        [&[0x00], &self.pairs(ear)[..]].concat()
    }

    /// The functions, each behind its gesture.
    pub(super) fn pairs(self, ear: Ear) -> [u8; 8] {
        let [a, b, c, d] = ear.gestures();
        let [one, two, three, hold] = self.0;
        [a, one, b, two, c, three, d, hold]
    }
}

/// Everything `frame` says: the answer about noise cancelling has more than one setting in it.
#[must_use]
pub fn decode_all(frame: &Frame) -> Vec<Message> {
    let (NOISE, [0x22, pairs @ ..]) = (frame.command, frame.payload.as_slice()) else {
        return vec![decode(frame)];
    };
    let switch = |id: u8, what| {
        pairs.as_chunks::<2>().0.iter().find_map(|pair| match pair {
            [found, on] if *found == id => Some(flag(&[*on], what, what)),
            _ => None,
        })
    };
    [
        anc_level(pairs).map(Message::AncLevel),
        switch(ADAPTIVE, "adaptive noise cancelling").map(Message::Adaptive),
        switch(COMPENSATION, "automatic compensation").map(Message::Compensation),
    ]
    .into_iter()
    .flatten()
    .chain([Message::NoiseAnswer])
    .collect()
}

/// What `frame` says.
#[must_use]
pub fn decode(frame: &Frame) -> Message {
    let p = frame.payload.as_slice();
    match (frame.command, p) {
        (INFO, _) => Message::Info(info(p)),
        (BATTERY, _) => Message::Battery(batteries(p)),
        (NOISE, [0x12, pairs @ ..]) => Message::NoiseMode(noise_mode(pairs)),
        (NOISE, [0x22, pairs @ ..]) => {
            anc_level(pairs).map_or(Message::Other(NOISE), Message::AncLevel)
        }
        (EQUALIZER, [0x04, category, ..]) if OWN_CURVES.contains(category) => {
            Message::Other(EQUALIZER)
        }
        (EQUALIZER, [0x04, rest @ ..]) => Message::Equalizer(equalizer(rest)),
        (SPATIAL, [0x02, rest @ ..]) => Message::Spatial(spatial(rest)),
        (LOW_VOLUME_EQ, [0x02, rest @ ..]) => Message::LowVolumeEq(match rest {
            [0, ..] => Ok(false),
            [1, ..] => Ok(true),
            [other, ..] => Err(Unreadable::byte("low-volume equalizer", *other)),
            [] => Err(Unreadable::length("low-volume equalizer length", p)),
        }),
        (VOICE_PROMPTS, [0x05, rest @ ..]) => {
            Message::VoicePrompts(flag(rest, "voice prompts", "voice prompts length"))
        }
        (VOICE_AWARE, [0x02, rest @ ..]) => Message::VoiceAware(voice_aware(rest)),
        (BALANCE, [0x02, rest @ ..]) => Message::Balance(balance(rest)),
        (STATUS, [0x30, rest @ ..]) => {
            power_off(rest).map_or(Message::Other(STATUS), Message::PowerOff)
        }
        (STATUS, [0x38, rest @ ..]) => Message::AutoPlay(flag(
            rest,
            "auto play and pause",
            "auto play and pause length",
        )),
        (TOUCH, [0x02, pairs @ ..]) => {
            Message::Touch([Ear::Left, Ear::Right].map(|ear| TouchKeys::read(ear, pairs)))
        }
        (FEATURE, [0x02, rest @ ..]) => feature(rest).unwrap_or(Message::Other(FEATURE)),
        (ACK, [command, ..]) => Message::Acknowledged(*command),
        (REFUSED, [command, ..]) => Message::Refused(*command),
        (command, _) => Message::Other(command),
    }
}

/// The first feature this app reads: its number (high byte first), its length, its value.
fn feature(mut p: &[u8]) -> Option<Message> {
    while let [high, low, length, rest @ ..] = p {
        let (value, rest) = rest.split_at_checked(usize::from(*length))?;
        match (*high, *low, value) {
            (0, FEATURE_POWER_OFF, [on, low, high]) => {
                return minutes(*on, u16::from_le_bytes([*low, *high])).map(Message::PowerOff);
            }
            (0, FEATURE_SPATIAL, [on, kind]) => {
                return Some(Message::Spatial(match (on, kind) {
                    (0, _) => Ok(SpatialSound::Off),
                    (1, 1) => Ok(SpatialSound::Movie),
                    (1, 2) => Ok(SpatialSound::Music),
                    (1, 3) => Ok(SpatialSound::Game),
                    (1, kind) => Err(Unreadable::byte("spatial sound kind", *kind)),
                    (on, _) => Err(Unreadable::byte("spatial sound", *on)),
                }));
            }
            _ => p = rest,
        }
    }
    None
}

/// Name (16 bytes), product id (2, low byte first), colour, battery, address (6, last byte first),
/// firmware (3).
fn info(p: &[u8]) -> Result<Info, Unreadable> {
    let read = || {
        let (_, rest) = p.split_at_checked(16)?;
        let [
            id_low,
            id_high,
            _,
            battery,
            a5,
            a4,
            a3,
            a2,
            a1,
            a0,
            f0,
            f1,
            f2,
            ..,
        ] = rest
        else {
            return None;
        };
        Some(Info {
            product_id: u16::from_le_bytes([*id_low, *id_high]),
            address: [*a0, *a1, *a2, *a3, *a4, *a5],
            firmware: [*f0, *f1, *f2],
            battery: Some(Unit::new(battery & 0x7F, battery >> 7)),
        })
    };
    read().ok_or(Unreadable::length("device information length", p))
}

/// `01`, left and right charging, left and right level, case charging, case level; then values
/// this app does not read.
fn batteries(p: &[u8]) -> Result<Batteries, Unreadable> {
    match p {
        [0x01, left_on, right_on, left, right, case_on, case, ..] => Ok(Batteries {
            left: Unit::new(*left, *left_on),
            right: Unit::new(*right, *right_on),
            case: Unit::new(*case, *case_on),
        }),
        [0x01, ..] | [] => Err(Unreadable::length("battery answer length", p)),
        [other, ..] => Err(Unreadable::byte("battery answer", *other)),
    }
}

/// Pairs of a mode and whether it is on. Exactly the three modes, at most one of them on.
fn noise_mode(pairs: &[u8]) -> Result<NoiseMode, Unreadable> {
    let [1, cancelling, 2, ambient, 3, talk] = pairs else {
        return Err(Unreadable::length("noise control length", pairs));
    };
    match (cancelling, ambient, talk) {
        (1, 0, 0) => Ok(NoiseMode::NoiseCancelling),
        (0, 1, 0) => Ok(NoiseMode::AmbientAware),
        (0, 0, 1) => Ok(NoiseMode::TalkThru),
        (0, 0, 0) => Ok(NoiseMode::Off),
        _ => Err(Unreadable {
            what: "noise control modes",
            raw: u32::from_be_bytes([0, *cancelling, *ambient, *talk]),
        }),
    }
}

/// The level (`04`) among the advanced noise cancelling pairs, if it is there.
fn anc_level(pairs: &[u8]) -> Option<Result<u8, Unreadable>> {
    pairs.as_chunks::<2>().0.iter().find_map(|pair| match pair {
        [0x04, level] if ANC_LEVELS.contains(level) => Some(Ok(*level)),
        [0x04, level] => Some(Err(Unreadable::byte("noise cancelling level", *level))),
        _ => None,
    })
}

/// Category, calibration (4), sample rate, left and right gain (8), then the bands.
fn equalizer(p: &[u8]) -> Result<Equalizer, Unreadable> {
    let short = || Unreadable::length("equalizer answer length", p);
    let (head, curve) = p.split_at_checked(14).ok_or_else(short)?;
    let category = *head.first().ok_or_else(short)?;
    // The device leaves old bytes after a curve that is off.
    if category == 0 {
        return Ok(Equalizer::Off);
    }
    let count = usize::from(*curve.first().ok_or_else(short)?);
    let len = count.saturating_mul(10).saturating_add(1);
    let curve = curve.get(..len).ok_or_else(short)?;
    Ok(PRESETS
        .iter()
        .find(|(_, theirs, gains)| *theirs == category && bands(gains) == curve)
        .map_or(Equalizer::Custom, |p| p.0))
}

/// One byte, 0 or 1.
fn flag(p: &[u8], what: &'static str, length: &'static str) -> Result<bool, Unreadable> {
    match p {
        [0, ..] => Ok(false),
        [1, ..] => Ok(true),
        [other, ..] => Err(Unreadable::byte(what, *other)),
        [] => Err(Unreadable::length(length, p)),
    }
}

/// The level, then whether it is on.
fn voice_aware(p: &[u8]) -> Result<(bool, VoiceLevel), Unreadable> {
    let [level, on, ..] = p else {
        return Err(Unreadable::length("VoiceAware length", p));
    };
    let level = match level {
        1 => VoiceLevel::Low,
        2 => VoiceLevel::Mid,
        3 => VoiceLevel::High,
        other => return Err(Unreadable::byte("VoiceAware level", *other)),
    };
    match on {
        0 => Ok((false, level)),
        1 => Ok((true, level)),
        other => Err(Unreadable::byte("VoiceAware", *other)),
    }
}

/// `01`, whether it is on, `02`, the value: 84 is left, 100 the middle, 116 right. Off is the middle.
fn balance(p: &[u8]) -> Result<i8, Unreadable> {
    let [1, on, 2, value, ..] = p else {
        return Err(Unreadable::length("balance length", p));
    };
    match (on, value) {
        (0, _) => Ok(0),
        (1, 84..=116) => i8::try_from(i16::from(*value).saturating_sub(100))
            .map_err(|_| Unreadable::byte("balance", *value)),
        (1, other) => Err(Unreadable::byte("balance", *other)),
        (other, _) => Err(Unreadable::byte("balance switch", *other)),
    }
}

/// After nine values this app does not read: whether it is on, and the minutes, low byte first. `None` for a status that says
/// that it does not have them (`FFFF`) or ends before them.
fn power_off(p: &[u8]) -> Option<Result<PowerOff, Unreadable>> {
    let [on, low, high] = p.get(9..12)? else {
        return None;
    };
    minutes(*on, u16::from_le_bytes([*low, *high]))
}

/// Whether it is on, and the minutes.
fn minutes(on: u8, minutes: u16) -> Option<Result<PowerOff, Unreadable>> {
    match (on, minutes) {
        (_, u16::MAX) => None,
        (0, _) => Some(Ok(PowerOff::Never)),
        (1, 0) => Some(Err(Unreadable::byte("automatic power off minutes", 0))),
        (1, minutes) => Some(Ok(PowerOff::After(minutes))),
        (other, _) => Some(Err(Unreadable::byte("automatic power off", other))),
    }
}

/// Whether it is on, and its kind.
fn spatial(p: &[u8]) -> Result<SpatialSound, Unreadable> {
    match p {
        [0, _, ..] => Ok(SpatialSound::Off),
        [1, 1, ..] => Ok(SpatialSound::Music),
        [1, 2, ..] => Ok(SpatialSound::Movie),
        [1, 3, ..] => Ok(SpatialSound::Game),
        [1, kind, ..] => Err(Unreadable::byte("spatial sound kind", *kind)),
        [on, _, ..] => Err(Unreadable::byte("spatial sound", *on)),
        [_] | [] => Err(Unreadable::length("spatial sound length", p)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::frames;
    use super::super::frame::tests::hex;
    use super::*;

    fn read(s: &str) -> Message {
        let mut all = frames(&hex(s));
        assert_eq!(all.len(), 1, "{s}");
        decode(&all.remove(0))
    }

    fn unit(level: u8, charging: Option<bool>) -> Unit {
        Unit {
            level: Level::Percent(level),
            charging,
        }
    }

    // provenance: observed. Live 770NC, 2026-12-14, Android HCI capture: jblcli (0376a54)
    // tests/fixtures/live770nc_capture.json (address already zeroed there). Tune Flex 2,
    // 2026-11: OpenHeadphones (dfb48e8) src/protocol/jbl.rs:388, address replaced here.
    #[test]
    fn device_information() {
        assert_eq!(
            read(
                "aa12254a424c204c697665203737304e432d00ce2000ff000000000000040900ffff080000000101"
            ),
            Message::Info(Ok(Info {
                product_id: 0x20CE,
                address: [0; 6],
                firmware: [4, 9, 0],
                // `FF`: these headphones do not have it here.
                battery: Some(Unit::new(0x7F, 1)),
            }))
        );
        let flex = "aa 12 1d 4a 42 4c 20 54 75 6e 65 20 46 6c 65 78 20 32 00 0e 21 00 64 \
                    01 00 00 00 00 02 03 05 00";
        assert_eq!(
            read(flex),
            Message::Info(Ok(Info {
                product_id: 0x210E,
                address: [2, 0, 0, 0, 0, 1],
                firmware: [3, 5, 0],
                battery: Some(unit(100, Some(false))),
            }))
        );
        assert!(matches!(read("aa 12 02 4a 42"), Message::Info(Err(_))));
    }

    // provenance: observed. Live 770NC (jblcli, as above); Tune Flex 2 (OpenHeadphones :385);
    // JBL TUNE BUDS, a user's report (PairFree 0ebba78 data/jbl/reports/20B9_6.1.0.txt)
    #[test]
    fn batteries_of_headphones_and_earbuds() {
        let Message::Battery(Ok(b)) = read("aa250d0100005a5a0000000000000000") else {
            panic!("no battery");
        };
        assert_eq!(
            (b.left, b.right),
            (unit(90, Some(false)), unit(90, Some(false)))
        );
        assert_eq!(b.case.level, Level::NotReported);

        let Message::Battery(Ok(b)) = read("aa 25 0d 01 00 00 64 64 00 28 f8 10 64 00 28 00")
        else {
            panic!("no battery");
        };
        assert_eq!(b.left, unit(100, Some(false)));
        assert_eq!(b.case, unit(40, Some(false)));

        let Message::Battery(Ok(b)) = read("aa 25 0d 01 ff 00 ff 50 00 46 ff ff 27 10 86 01")
        else {
            panic!("no battery");
        };
        assert_eq!(
            b.left,
            Unit {
                level: Level::NotReported,
                charging: None
            }
        );
        assert_eq!(b.right, unit(80, Some(false)));
        assert_eq!(b.case, unit(70, Some(false)));
    }

    // Unknown is never 0 % or a guess. provenance: derived-doc, duskyme (b8bb0ed)
    // tests/JblTuneFlexCtrl.Tests/ProtocolTests.cs:144 (`7F` for an earbud in the case)
    #[test]
    fn a_level_that_is_none_is_not_reported() {
        assert_eq!(Unit::new(0x7F, 0).level, Level::NotReported);
        assert_eq!(Unit::new(0, 0).level, Level::NotReported);
        assert_eq!(Unit::new(101, 0).level, Level::Invalid(101));
        assert!(matches!(read("aa 25 02 01 00"), Message::Battery(Err(_))));
        assert!(matches!(
            read("aa 25 07 02 00 00 64 64 00 64"),
            Message::Battery(Err(_))
        ));
    }

    // provenance: observed (Wave Buds 2, AhmadRun/jbl-control a276b85
    // tests/fixtures/wave-buds-2.txt:9; JBL TUNE BUDS report as above) and derived-doc, duskyme
    // ProtocolTests.cs `Noise_notification`
    #[test]
    fn noise_control_modes() {
        for (bytes, mode) in [
            ("aa 91 07 12 01 01 02 00 03 00", NoiseMode::NoiseCancelling),
            ("aa 91 07 12 01 00 02 01 03 00", NoiseMode::AmbientAware),
            ("aa 91 07 12 01 00 02 00 03 01", NoiseMode::TalkThru),
            ("aa 91 07 12 01 00 02 00 03 00", NoiseMode::Off),
        ] {
            assert_eq!(read(bytes), Message::NoiseMode(Ok(mode)));
        }
        for bytes in [
            "aa 91 07 12 01 01 02 01 03 00",
            "aa 91 07 12 01 02 02 00 03 00",
            "aa 91 03 12 01 01",
        ] {
            assert!(matches!(read(bytes), Message::NoiseMode(Err(_))), "{bytes}");
        }
    }

    // provenance: observed (Tune Flex 2, OpenHeadphones src/protocol/jbl.rs:383)
    #[test]
    fn noise_cancelling_level() {
        assert_eq!(
            read("aa 91 09 22 01 01 04 06 05 01 a1 06"),
            Message::AncLevel(Ok(6))
        );
        assert!(matches!(
            read("aa 91 03 22 04 08"),
            Message::AncLevel(Err(_))
        ));
        assert_eq!(read("aa 91 03 22 01 01"), Message::Other(NOISE));
    }

    // provenance: observed (Live 770NC, jblcli live770nc_capture.json `eq_ret`; Tune Flex 2 off,
    // OpenHeadphones :398; factory curve, OpenHeadphones :403)
    #[test]
    fn equalizer_curves() {
        let club = "aaa274000406000000003000000000000000000a0100000040000000420a010000c03f000080420a010000803f0000fa420a010000000000007a430a01000000000000fa430a010000000000007a440a01000000000000fa440a010000803f00007a450a010000803f0000fa450a010000004000007a460a";
        assert_eq!(read(club), Message::Equalizer(Ok(Equalizer::Club)));
        // the same category with another gain is not the preset
        let changed = club.replacen("0100000040", "0100008040", 1);
        assert_eq!(read(&changed), Message::Equalizer(Ok(Equalizer::Custom)));

        let mut off = hex("aa a2 74 00 04 00 00000000 00 00000000 00000000 00 61 72 61 6d");
        off.resize(120, 0);
        assert_eq!(
            decode(&frames(&off)[0]),
            Message::Equalizer(Ok(Equalizer::Off))
        );
        let mut factory = hex("aa a2 74 00 04 ca 00000000 00 0000a0c0 0000a0c0 0a");
        factory.resize(120, 0);
        assert_eq!(decode(&frames(&factory)[0]), Message::Other(EQUALIZER));
        assert!(matches!(
            read("aa a2 03 00 04 03 00"),
            Message::Equalizer(Err(_))
        ));
    }

    // provenance: observed (Live 770NC, jblcli `spatial_ret`) and derived-doc, jblcli
    // src/jblcli/drivers/hp_bes.py `parse_spatial`, `parse_lowvol_eq`
    #[test]
    fn spatial_sound_and_low_volume_equalizer() {
        assert_eq!(
            read("aa9d03020101"),
            Message::Spatial(Ok(SpatialSound::Music))
        );
        assert_eq!(
            read("aa 9d 03 02 00 03"),
            Message::Spatial(Ok(SpatialSound::Off))
        );
        assert!(matches!(
            read("aa 9d 03 02 01 04"),
            Message::Spatial(Err(_))
        ));
        assert_eq!(read("aa 9e 02 02 01"), Message::LowVolumeEq(Ok(true)));
        assert!(matches!(
            read("aa 9e 02 02 02"),
            Message::LowVolumeEq(Err(_))
        ));
    }

    #[test]
    fn a_refusal_names_its_command_and_requests_are_no_answer() {
        assert_eq!(read("aa ee 02 91 01"), Message::Refused(NOISE));
        assert_eq!(read("aa 91 01 11"), Message::Other(NOISE));
        assert_eq!(read("aa a2 02 01 ff"), Message::Other(EQUALIZER));
        assert_eq!(read("aa 00 02 15 00"), Message::Acknowledged(0x15));
    }

    // provenance: observed (a real Tune Flex 2, OpenHeadphones dfb48e8 src/protocol/jbl.rs:396): adaptive on, the level 6, and two
    // pairs this app does not read. The features are synthetic, in the layout of earshot jbl.md L326 (2da98aa).
    #[test]
    fn the_answer_about_noise_cancelling_has_several_settings() {
        let all = |s: &str| decode_all(&frames(&hex(s)).remove(0));
        assert_eq!(
            all("aa 91 09 22 01 01 04 06 05 01 a1 06"),
            [
                Message::AncLevel(Ok(6)),
                Message::Adaptive(Ok(true)),
                Message::NoiseAnswer
            ]
        );
        assert_eq!(
            all("aa 91 05 22 01 02 08 00"),
            [
                Message::Adaptive(Err(Unreadable::byte("adaptive noise cancelling", 2))),
                Message::Compensation(Ok(false)),
                Message::NoiseAnswer
            ]
        );
        for (frame, message) in [
            (
                "aa 06 07 00 02 00 0b 03 01 1e 00",
                Message::PowerOff(Ok(PowerOff::After(30))),
            ),
            // the name comes first, and is passed over
            (
                "aa 06 09 00 02 00 01 01 41 00 0c 02 01",
                Message::Other(FEATURE),
            ),
            (
                "aa 06 0a 00 02 00 01 01 41 00 0c 02 01 01",
                Message::Spatial(Ok(SpatialSound::Movie)),
            ),
            ("aa 22 02 38 01", Message::AutoPlay(Ok(true))),
        ] {
            assert_eq!(read(frame), message, "{frame}");
        }
    }

    // rule D7
    #[test]
    fn debug_text_holds_no_address() {
        let text = format!(
            "{:?}",
            Info {
                product_id: 0x20CE,
                address: [0xAB; 6],
                firmware: [1, 2, 3],
                battery: None,
            }
        );
        assert!(!text.contains("171") && !text.contains("address"), "{text}");
    }

    // provenance: derived-doc. mauricioprado00/jbl-ctl (0927c9f) jbl.py:148-181 and README.md:119-136, its owner's Live 770NC, and PairFree
    // (0ebba78) docs/jbl/PROTOCOL.md:119-135 and :211-213, the maker's app. The status frame with 30 minutes is a real Tune 720BT's, :132.
    #[test]
    fn prompts_voice_aware_balance_and_power_off() {
        assert_eq!(read("aa 93 02 05 01"), Message::VoicePrompts(Ok(true)));
        assert_eq!(read("aa 93 02 05 00"), Message::VoicePrompts(Ok(false)));
        // the language
        assert_eq!(read("aa 93 02 02 01"), Message::Other(VOICE_PROMPTS));
        assert_eq!(
            read("aa 98 03 02 02 00"),
            Message::VoiceAware(Ok((false, VoiceLevel::Mid)))
        );
        assert_eq!(
            read("aa 98 03 02 03 01"),
            Message::VoiceAware(Ok((true, VoiceLevel::High)))
        );
        for wrong in ["aa 98 03 02 04 01", "aa 98 03 02 01 02", "aa 98 02 02 01"] {
            assert!(
                matches!(read(wrong), Message::VoiceAware(Err(_))),
                "{wrong}"
            );
        }
        for (frame, steps) in [
            ("aa a8 05 02 01 01 02 64", 0),
            ("aa a8 05 02 01 01 02 54", -16),
            ("aa a8 05 02 01 01 02 69", 5),
            ("aa a8 05 02 01 00 02 69", 0),
        ] {
            assert_eq!(read(frame), Message::Balance(Ok(steps)), "{frame}");
        }
        for wrong in [
            "aa a8 05 02 01 01 02 53",
            "aa a8 05 02 01 02 02 64",
            "aa a8 03 02 01 01",
        ] {
            assert!(matches!(read(wrong), Message::Balance(Err(_))), "{wrong}");
        }
        assert_eq!(
            read("AA 22 0D 30 00 00 9E E6 00 01 00 00 00 01 1E 00"),
            Message::PowerOff(Ok(PowerOff::After(30)))
        );
        assert_eq!(
            read("aa 22 0d 30 00 00 00 00 00 00 00 00 00 00 78 00"),
            Message::PowerOff(Ok(PowerOff::Never))
        );
        assert!(matches!(
            read("aa 22 0d 30 00 00 00 00 00 00 00 00 00 01 00 00"),
            Message::PowerOff(Err(_))
        ));
        // absent, too short, and another part of the status
        for other in [
            "aa 22 0d 30 00 00 00 00 00 00 00 00 00 01 ff ff",
            "aa 22 03 30 00 00",
            "aa 22 02 35 01",
        ] {
            assert_eq!(read(other), Message::Other(STATUS), "{other}");
        }
    }
}
