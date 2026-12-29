//! What the newer Arctis Nova headsets take beside what [`super::Request`] asks of them: the microphone level, lights, Bluetooth,
//! the base with its screen and line-out, and the equalizer. Also the Arctis Nova Elite, Nova Pro Omni and `GameBuds`, and the Arctis Pro
//! Wireless.
//!
//! [`encode`] is the only way to a [`Frame`] for these, and checks the finished bytes against [`SETTINGS`] and [`SENT`].
//!
//! An equalizer of a Nova 7, 5 or 3 is one block of ten bands, each with its frequency, kind of filter, gain and width. Only the gain
//! of a band is changed here; everything else goes back as it was read ([`with_gain`]).

use super::{Frame, Refusal, denied};
use crate::headsets::models::{Extra, Family, Model};
use crate::wire::{Basis, Source};
pub use taps::{DIFFERENT, NO_WAY_BACK, Taps, action, no_way_back, taps, with_action};

/// Which equalizer of a headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// Sound over the dongle.
    Dongle,
    /// Sound over Bluetooth.
    Bluetooth,
    /// The microphone.
    Microphone,
}

impl Curve {
    /// Its number on a Nova 7.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Dongle => 0,
            Self::Bluetooth => 1,
            Self::Microphone => 2,
        }
    }
}

/// An answer that holds several settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    /// `B0`: battery, Bluetooth; asked with [`super::Request::Status`].
    Status,
    /// `20`: sound and microphone; asked with [`super::Request::Sidetone`].
    Audio,
    /// `A0`: timer and light; asked with [`super::Request::PowerOff`].
    Power,
    /// `80`: the screen of a Nova Pro Wireless and a Nova Elite.
    Screen,
    /// `12`: all settings of an Arctis Pro Wireless; asked with [`super::Request::Sidetone`].
    Settings,
    /// An equalizer of ten full bands.
    Curve(Curve),
}

/// Ten full bands of six bytes: the frequency (low byte first), the kind of filter, the gain, the width in thousandths (low byte first).
pub type Bands = [u8; 60];

/// What can be asked. Nothing else makes a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// [`Block::Screen`].
    Screen,
    /// [`Block::Curve`].
    Curve(Curve),
    /// The firmware of a Nova 5 and of its dongle ([`versions`]).
    Versions,
    /// Sets one of [`SETTINGS`].
    Set(Extra, u8),
    /// What the line-out of a Nova Pro Wireless carries: the computer, what is plugged in, the microphone; 0 to 100 each.
    Stream([u8; 3]),
    /// The ten gains of the own preset of a Nova Pro Wireless, in half decibels from -10 dB.
    Gains([u8; 10]),
    /// Nova 7: the name of the equalizer that follows, "Custom".
    Name(Curve),
    /// The ten bands.
    Bands(Curve, Bands),
    /// Nova 7: uses what was sent.
    Apply,
    /// All gestures of the `GameBuds`.
    Taps(Taps),
}

/// A setting of one byte: how it is changed, and where an answer has it.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// The headsets.
    pub family: Family,
    /// Which one.
    pub what: Extra,
    /// The command that changes it.
    pub command: u8,
    /// The answer that has it.
    pub block: Block,
    /// Its place there, counted from the first byte of the report.
    pub at: usize,
    /// What it rests on.
    pub basis: Basis,
}

/// A command that is no [`Setting`].
#[derive(Debug, Clone, Copy)]
pub struct Sent {
    /// The headsets.
    pub families: &'static [Family],
    /// Its number.
    pub command: u8,
    /// What it is.
    pub name: &'static str,
    /// What it rests on.
    pub basis: Basis,
}

macro_rules! read_in {
    ($command:literal, $name:literal, $url:expr) => {
        Source::Command {
            name: $name,
            id: $command,
            url: $url,
            date: "2026-12-28",
        }
    };
}
/// `elegos/Linux-Arctis-Manager`, 1ccd4e4, GPL-3.0.
macro_rules! lam {
    ($at:literal) => {
        concat!(
            "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_",
            $at
        )
    };
}
/// `Sapd/HeadsetControl`, 580e62d, GPL-3.0-or-later: what the owner of a real one added.
macro_rules! hc {
    ($at:literal) => {
        concat!(
            "https://github.com/Sapd/HeadsetControl/blob/580e62d43a1f6bb9be0c2f90a589fc68a2ae6c25/lib/devices/steelseries_arctis_",
            $at
        )
    };
}
/// `loteran/Arctis-Sound-Manager`, cf5ece8, GPL-3.0-or-later.
macro_rules! asm {
    ($at:literal) => {
        concat!(
            "https://github.com/loteran/Arctis-Sound-Manager/blob/cf5ece805f6ddc3077c94ff961bba224980d6bff/",
            $at
        )
    };
}
/// The maker's own file, retold by the first; its `docs/v3-backlog.md` names the file (L303, L389, L416).
macro_rules! official {
    ($file:literal, $command:literal, $name:literal, $at:literal) => {
        Basis::Official {
            app: "SteelSeries' own description of the device",
            place: $file,
            read_in: read_in!($command, $name, lam!($at)),
        }
    };
}
macro_rules! pro {
    ($command:literal, $name:literal, $at:literal) => {
        official!("base_arctis_nova_pro_wireless.device", $command, $name, $at)
    };
}
macro_rules! seven {
    ($command:literal, $name:literal, $at:literal) => {
        official!("base_arctis_nova_7_gen2_tx.device", $command, $name, $at)
    };
}
macro_rules! three {
    ($command:literal, $name:literal, $at:literal) => {
        official!(
            "base_arctis_nova_3_wireless_tx.device",
            $command,
            $name,
            $at
        )
    };
}
macro_rules! elite {
    ($command:literal, $name:literal, $at:literal) => {
        official!("base_arctis_nova_elite_tx.device", $command, $name, $at)
    };
}
macro_rules! buds {
    ($command:literal, $name:literal, $at:literal) => {
        official!("base_arctis_gamebuds_dongle.device", $command, $name, $at)
    };
}
macro_rules! older {
    ($command:literal, $name:literal, $at:literal) => {
        official!("arctis-pro-wireless.device", $command, $name, $at)
    };
}
macro_rules! separate {
    ($command:literal, $name:literal, $one:expr, $other:expr) => {
        Basis::Separate([
            read_in!($command, $name, $one),
            read_in!($command, $name, $other),
        ])
    };
}

const fn row(
    family: Family,
    what: Extra,
    command: u8,
    (block, at): (Block, usize),
    basis: Basis,
) -> Setting {
    Setting {
        family,
        what,
        command,
        block,
        at,
        basis,
    }
}

/// Every setting of one byte. The places on a Nova Pro Wireless count its report number.
#[rustfmt::skip]
pub static SETTINGS: &[Setting] = &[
    row(Family::NovaPro, Extra::MicrophoneLevel, 0x37, (Block::Audio, 17), pro!(0x37, "microphone level", "nova_pro_wireless.yaml#L85-L88")),
    row(Family::NovaPro, Extra::Preset, 0x2E, (Block::Audio, 6), pro!(0x2E, "equalizer", "nova_pro_wireless.yaml#L122-L147")),
    row(Family::NovaPro, Extra::LineOut, 0x43, (Block::Audio, 19), pro!(0x43, "line-out", "nova_pro_wireless.yaml#L95-L98")),
    row(Family::NovaPro, Extra::StartBluetooth, 0xB2, (Block::Status, 2), pro!(0xB2, "Bluetooth when switched on", "nova_pro_wireless.yaml#L164-L167")),
    // What the three values are called: `docs/v3-backlog.md` L319 there.
    row(Family::NovaPro, Extra::CallSound, 0xB3, (Block::Status, 3), pro!(0xB3, "sound during a call", "nova_pro_wireless.yaml#L169-L172")),
    row(Family::NovaPro, Extra::MuteLight, 0xBF, (Block::Status, 11), pro!(0xBF, "light of the muted microphone", "nova_pro_wireless.yaml#L174-L177")),
    row(Family::NovaPro, Extra::ScreenOff, 0x83, (Block::Screen, 2), pro!(0x83, "screen goes dark", "nova_pro_wireless.yaml#L149-L152")),
    row(Family::NovaPro, Extra::ScreenBrightness, 0x85, (Block::Screen, 3), pro!(0x85, "brightness of the screen", "nova_pro_wireless.yaml#L154-L157")),
    row(Family::NovaPro, Extra::HomeScreen, 0x89, (Block::Screen, 5), pro!(0x89, "home screen", "nova_pro_wireless.yaml#L159-L162")),
    row(Family::NovaPercent, Extra::MicrophoneLevel, 0x37, (Block::Audio, 1), seven!(0x37, "microphone level", "nova_7_gen2.yaml#L34-L37")),
    row(Family::NovaPercent, Extra::MuteLight, 0xAE, (Block::Power, 2), seven!(0xAE, "light of the muted microphone", "nova_7_gen2.yaml#L52-L55")),
    row(Family::NovaPercent, Extra::StartBluetooth, 0xB2, (Block::Status, 7), seven!(0xB2, "Bluetooth when switched on", "nova_7_gen2.yaml#L62-L65")),
    row(Family::NovaPercent, Extra::CallSound, 0xB3, (Block::Status, 8), seven!(0xB3, "sound during a call", "nova_7_gen2.yaml#L67-L73")),
    row(Family::NovaElite, Extra::NoiseControl, 0xBD, (Block::Status, 10), elite!(0xBD, "noise control", "nova_elite.yaml#L109-L116")),
    row(Family::NovaElite, Extra::CancellingLevel, 0xB8, (Block::Status, 16), elite!(0xB8, "noise cancelling level", "nova_elite.yaml#L118-L125")),
    row(Family::NovaElite, Extra::AmbientLevel, 0xB9, (Block::Status, 8), elite!(0xB9, "ambient sound level", "nova_elite.yaml#L127-L130")),
    row(Family::NovaElite, Extra::StartBluetooth, 0xB2, (Block::Status, 2), elite!(0xB2, "Bluetooth when switched on", "nova_elite.yaml#L189-L192")),
    row(Family::NovaElite, Extra::CallSound, 0xB3, (Block::Status, 3), elite!(0xB3, "sound during a call", "nova_elite.yaml#L194-L201")),
    row(Family::NovaElite, Extra::MuteLight, 0xBF, (Block::Status, 11), elite!(0xBF, "light of the muted microphone", "nova_elite.yaml#L101-L104")),
    row(Family::NovaElite, Extra::ScreenOff, 0x83, (Block::Screen, 2), elite!(0x83, "screen goes dark", "nova_elite.yaml#L165-L168")),
    row(Family::NovaElite, Extra::ScreenBrightness, 0x85, (Block::Screen, 3), elite!(0x85, "brightness of the screen", "nova_elite.yaml#L160-L163")),
    row(Family::NovaElite, Extra::HomeScreen, 0x89, (Block::Screen, 5), elite!(0x89, "home screen", "nova_elite.yaml#L175-L178")),
    row(Family::GameBuds, Extra::NoiseControl, 0xBD, (Block::Status, 9), buds!(0xBD, "noise control", "gamebuds_dongle.yaml#L119-L123")),
    row(Family::GameBuds, Extra::CancellingLevel, 0xB8, (Block::Status, 8), buds!(0xB8, "noise cancelling level", "gamebuds_dongle.yaml#L130-L133")),
    // The three levels as they are sent: L57-L61 there.
    row(Family::GameBuds, Extra::AmbientLevel, 0xB9, (Block::Status, 7), buds!(0xB9, "ambient sound level", "gamebuds_dongle.yaml#L125-L128")),
    row(Family::GameBuds, Extra::WearSensor, 0xC5, (Block::Status, 12), buds!(0xC5, "in-ear detection", "gamebuds_dongle.yaml#L135-L138")),
    row(Family::ArctisPro, Extra::MuteLight, 0x3E, (Block::Settings, 4), older!(0x3E, "light of the muted microphone", "pro_wireless.yaml#L41-L45")),
    row(Family::ArctisPro, Extra::ScreenBrightness, 0x85, (Block::Settings, 6), older!(0x85, "brightness of the screen", "pro_wireless.yaml#L23-L27")),
    row(Family::ArctisPro, Extra::ScreenOff, 0x60, (Block::Settings, 11), older!(0x60, "screen goes dark", "pro_wireless.yaml#L66-L70")),
    row(Family::ArctisPro, Extra::StartBluetooth, 0x62, (Block::Settings, 13), older!(0x62, "Bluetooth when switched on", "pro_wireless.yaml#L47-L51")),
    row(Family::ArctisPro, Extra::CallSound, 0x63, (Block::Settings, 14), older!(0x63, "sound during a call", "pro_wireless.yaml#L53-L58")),
];

/// The same of the family that a Nova 5 shares with a Nova 3 Wireless, by its first product id.
#[rustfmt::skip]
pub static FIVE: &[Setting] = &[
    row(Family::NovaFive, Extra::MicrophoneLevel, 0x37, (Block::Audio, 61), separate!(0x37, "microphone level", hc!("nova_5.hpp#L301-L324"), lam!("nova_5.yaml#L27-L30"))),
    row(Family::NovaFive, Extra::MuteLight, 0xAE, (Block::Power, 2), separate!(0xAE, "light of the muted microphone", hc!("nova_5.hpp#L326-L352"), lam!("nova_5.yaml#L47-L50"))),
];
/// Of a Nova 3 Wireless.
#[rustfmt::skip]
pub static THREE: &[Setting] = &[
    row(Family::NovaFive, Extra::MicrophoneLevel, 0x37, (Block::Audio, 61), three!(0x37, "microphone level", "nova_3_wireless.yaml#L73-L76")),
];

const fn sent(families: &'static [Family], command: u8, name: &'static str, basis: Basis) -> Sent {
    Sent {
        families,
        command,
        name,
        basis,
    }
}
const PRO: &[Family] = &[Family::NovaPro];
const ELITE: &[Family] = &[Family::NovaElite];
const SEVEN: &[Family] = &[Family::NovaPercent];
const FIVE_FAMILY: &[Family] = &[Family::NovaFive];

/// Every other command.
#[rustfmt::skip]
pub static SENT: &[Sent] = &[
    sent(PRO, 0x80, "screen settings", pro!(0x80, "screen settings", "nova_pro_wireless.yaml#L221-L233")),
    sent(ELITE, 0x80, "screen settings", elite!(0x80, "screen settings", "nova_elite.yaml#L229-L242")),
    // The file has a 0 as the second value; the maker's app was recorded to repeat the first there
    // (Arctis-Sound-Manager cf5ece8, `nova_pro_wireless.yaml` L385-L387). The base answers 0 for it.
    sent(PRO, 0x47, "stream mix", pro!(0x47, "stream mix", "nova_pro_wireless.yaml#L100-L106")),
    sent(PRO, 0x33, "own equalizer", pro!(0x33, "own equalizer", "nova_pro_wireless.yaml#L108-L120")),
    sent(SEVEN, 0x32, "equalizer", seven!(0x32, "equalizer", "nova_7_gen2.yaml#L291-L440")),
    sent(SEVEN, 0xA7, "name of the equalizer", seven!(0xA7, "name of the equalizer", "nova_7_gen2.yaml#L201-L229")),
    sent(SEVEN, 0x33, "equalizer", seven!(0x33, "equalizer", "nova_7_gen2.yaml#L201-L229")),
    // On a Nova 5 the same number is the volume limiter.
    sent(SEVEN, 0x27, "equalizer is complete", seven!(0x27, "equalizer is complete", "nova_7_gen2.yaml#L201-L229")),
    // `20` with the equalizer of a real one: `super::SENT`. The change also in `HeadsetControl` for both headsets.
    sent(FIVE_FAMILY, 0x33, "equalizer", separate!(0x33, "equalizer", hc!("nova_5.hpp#L438-L489"), lam!("nova_5.yaml#L153-L160"))),
    // Only asked: the change (`34`) has no two separate sources for a Nova 5, and nobody says that a real one took it ([`is_only_shown`], [`TRIED`]).
    sent(FIVE_FAMILY, 0x22, "Bluetooth equalizer", Basis::Seen(read_in!(0x22, "Bluetooth equalizer", asm!("src/arctis_sound_manager/devices/nova_5.yaml#L164-L167")))),
    // Measured on a real 2232 (its commit 86ab0ef). Asked only for a trial, and where one opened something.
    sent(FIVE_FAMILY, VERSIONS, "firmware", Basis::Seen(read_in!(0x10, "firmware", asm!("src/arctis_sound_manager/devices/nova_5.yaml#L221-L231")))),
    sent(FIVE_FAMILY, 0x33, "equalizer of a Nova 3", three!(0x33, "equalizer", "nova_3_wireless.yaml#L185-L192")),
    sent(FIVE_FAMILY, 0x22, "Bluetooth equalizer of a Nova 3", three!(0x22, "Bluetooth equalizer", "nova_3_wireless.yaml#L260-L305")),
    sent(FIVE_FAMILY, 0x34, "Bluetooth equalizer of a Nova 3", three!(0x34, "Bluetooth equalizer", "nova_3_wireless.yaml#L194-L201")),
];

const BUDS: &[Family] = &[Family::GameBuds];
/// All gestures of the `GameBuds` in one report.
pub static BUDS_SENT: Sent = sent(BUDS, taps::COMMAND, "buttons", taps::BASIS);

/// The question for the firmware.
const VERSIONS: u8 = 0x10;

/// The commands that belong to a Nova 3 Wireless in the shared family; its gains are written like those of a Nova 7.
const NOVA_THREE: u16 = 0x2269;

/// Whether `model` is a Nova 3 Wireless.
fn is_three(model: &Model) -> bool {
    model.products.contains(&NOVA_THREE)
}

/// Whether `what` is read on `model` and not changed: the Bluetooth equalizer of a Nova 5. Two projects name the change, but
/// one began as a copy of the other and neither names the maker's file, so they count as one source (H2).
pub(super) fn is_only_shown(model: &Model, what: Extra) -> bool {
    matches!(what, Extra::BluetoothBand(_)) && in_halves(model)
}

/// The settings of `model`.
fn settings(model: &Model) -> &'static [Setting] {
    if model.family != Family::NovaFive {
        SETTINGS
    } else if is_three(model) {
        THREE
    } else {
        FIVE
    }
}

/// How `what` is changed on `model`, and where an answer has it.
#[must_use]
pub fn setting(model: &Model, what: Extra) -> Option<&'static Setting> {
    settings(model)
        .iter()
        .find(|s| s.family == model.family && s.what == what)
}

/// Whether `model` has an equalizer of full bands of this kind, and at which byte of its answer they start.
#[must_use]
pub fn bands_at(model: &Model, curve: Curve) -> Option<usize> {
    let offered = |what| model.extra(what).is_some();
    let has = match curve {
        Curve::Dongle => offered(Extra::Band(0)),
        Curve::Bluetooth => offered(Extra::BluetoothBand(0)),
        Curve::Microphone => offered(Extra::MicrophoneBand(0)),
    };
    // The second byte of a Nova 7 is the number of the equalizer.
    let from = if model.family == Family::NovaPercent {
        2
    } else {
        1
    };
    let whole = matches!(model.family, Family::NovaPercent | Family::NovaFive);
    (has && whole).then_some(from)
}

/// How a gain is written: on a Nova 5 in half decibels from -10 dB, else in tenths with a sign.
fn in_halves(model: &Model) -> bool {
    is_five(model)
}

/// Whether `model` is a Nova 5. Asking a real one often made it crackle (`loteran/Arctis-Sound-Manager` cf5ece8, `devices/nova_5.yaml` L63-L70).
#[must_use]
pub fn is_five(model: &Model) -> bool {
    model.family == Family::NovaFive && !is_three(model)
}

/// The largest gain with a sign, in tenths of a decibel.
const MOST: i16 = 120;
const HALVES: u8 = 40;

/// The value of a gain, as [`crate::headsets::models::Values::Decibels`] of `model` counts it. `None` for one it cannot have.
fn value_of(model: &Model, raw: u8) -> Option<u8> {
    if in_halves(model) {
        return (raw <= HALVES).then_some(raw);
    }
    let above = i16::from(raw.cast_signed()).checked_add(MOST)?;
    u8::try_from(above)
        .ok()
        .filter(|v| i16::from(*v) <= MOST.saturating_mul(2))
}

/// The other way round.
fn raw_of(model: &Model, value: u8) -> Option<u8> {
    if in_halves(model) {
        return (value <= HALVES).then_some(value);
    }
    let tenths = i16::from(value).checked_sub(MOST)?;
    let raw = i8::try_from(tenths).ok()?.cast_unsigned();
    value_of(model, raw).map(|_| raw)
}

/// The ten bands of an answer, when every one of them is a band this headset can have.
#[must_use]
pub fn bands(model: &Model, curve: Curve, report: &[u8]) -> Option<Bands> {
    let from = bands_at(model, curve)?;
    let bands = Bands::try_from(report.get(from..)?.get(..60)?).ok()?;
    is_whole(model, &bands).then_some(bands)
}

/// Frequency, kind of filter, gain and width of a band.
fn parts(band: [u8; 6]) -> (u16, u8, u8, u16) {
    let [low, high, kind, gain, narrow, wide] = band;
    let hertz = u16::from_le_bytes([low, high]);
    (hertz, kind, gain, u16::from_le_bytes([narrow, wide]))
}

fn is_whole(model: &Model, bands: &Bands) -> bool {
    bands.as_chunks::<6>().0.iter().all(|band| {
        let (hertz, kind, gain, width) = parts(*band);
        // 20001 is a band that is switched off.
        (20..=20_001).contains(&hertz)
            && kind <= 6
            && (200..=10_000).contains(&width)
            && value_of(model, gain).is_some()
    })
}

/// The gain of band `n`, and its frequency.
#[must_use]
pub fn gain(model: &Model, bands: &Bands, n: u8) -> Option<(u8, u16)> {
    let (hertz, _, raw, _) = parts(*bands.as_chunks::<6>().0.get(usize::from(n))?);
    Some((value_of(model, raw)?, hertz))
}

/// The same bands with another gain for band `n`.
#[must_use]
pub fn with_gain(model: &Model, mut bands: Bands, n: u8, value: u8) -> Option<Bands> {
    let place = usize::from(n).checked_mul(6)?.checked_add(3)?;
    *bands.get_mut(place)? = raw_of(model, value)?;
    Some(bands)
}

/// What a person may try on their own Nova 5 ("Try it", rule H2), and what a yes opens there: nothing else sends it, and [`encode`] refuses it.
///
/// One ordinary source: `elegos/Linux-Arctis-Manager` names the command and its bands. `loteran/Arctis-Sound-Manager` names it too, but its
/// file began as a copy of that one, and nobody says that a real one took it. That one sends a name (`A5`) before it, this one does not; we
/// send none. No harm from it is known on this headset or one like it: the Nova 3 of the same family takes the same command.
pub static TRIED: Tried = Tried {
    command: 0x34,
    source: read_in!(0x34, "Bluetooth equalizer", lam!("nova_5.yaml#L162-L169")),
};

/// A command that is only tried, and its one source.
#[derive(Debug, Clone, Copy)]
pub struct Tried {
    /// Its number.
    pub command: u8,
    /// Where it is named.
    pub source: Source,
}

/// Makes the report with the ten Bluetooth bands of a Nova 5, for a trial or once the person said that it works.
///
/// A gain goes no further than the range that a source names for these bands: -10 to +10 dB, a number from 0 to 40 (`loteran/Arctis-Sound-Manager`
/// cf5ece8, `devices/nova_5.yaml` L135-L140 and L162-L167). `Linux-Arctis-Manager` has -12 to +12 there, which that number cannot say.
///
/// # Errors
/// [`Refusal`] for another model, and for bands that the headset cannot have.
pub fn encode_tried(model: &Model, bands: &Bands) -> Result<Frame, Refusal> {
    if !is_five(model) {
        return Err(Refusal::NotOnModel(super::NO_QUESTION));
    }
    if !is_whole(model, bands) {
        return Err(Refusal::Value(u32::from(TRIED.command)));
    }
    let bytes = [&[0, TRIED.command][..], bands].concat();
    Ok(Frame { bytes })
}

/// How many bands a trial turns down, and by how much, in half decibels.
const DOWN: usize = 3;
const BY: u8 = 12;

/// The bands that a trial sends: the lowest three 6 dB lower, none below -10 dB, and everything else as it is. `None` when none of the three can go
/// down: a trial never makes anything louder.
#[must_use]
pub fn lower(model: &Model, bands: &Bands) -> Option<Bands> {
    if !is_five(model) {
        return None;
    }
    let mut new = *bands;
    for [_, _, _, gain, ..] in new.as_chunks_mut::<6>().0.iter_mut().take(DOWN) {
        *gain = gain.saturating_sub(BY);
    }
    (new != *bands).then_some(new)
}

/// The ten gains of a Nova 5, in half decibels from -10 dB.
#[must_use]
pub fn gains(bands: &Bands) -> [u8; 10] {
    let mut gains = [0; 10];
    for (gain, band) in gains.iter_mut().zip(bands.as_chunks::<6>().0) {
        *gain = parts(*band).2;
    }
    gains
}

/// The firmware of a Nova 5.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versions {
    /// Of the headset, "1.7".
    pub headset: String,
    /// Of its dongle, "0.1.22.0".
    pub dongle: String,
}

/// The answer to [`Ask::Versions`]: twelve letters each, that of the dongle from byte 1 and that of the headset from byte 25, which is empty while the
/// headset is off. `None` when one of them is no version.
#[must_use]
pub fn versions(report: &[u8]) -> Option<Versions> {
    let (first, rest) = report.split_first()?;
    let of = |from: usize| {
        let text = rest.get(from..)?.get(..12)?;
        let text = std::str::from_utf8(text).ok()?.trim_end_matches('\0');
        let part = |p: &str| p.parse::<u32>().ok().map(|n| n.to_string());
        let parts: Option<Vec<String>> = text.split('.').map(part).collect();
        parts.filter(|p| p.len() > 1).map(|p| p.join("."))
    };
    (*first == VERSIONS).then_some(())?;
    Some(Versions {
        dongle: of(0)?,
        headset: of(24)?,
    })
}

/// Why a Nova 5 does not get another Bluetooth equalizer.
const ONLY_SHOWN: &str = "one source alone says how this is changed";

/// What an Arctis Pro Wireless wants behind every command.
const CHECK: u8 = 0xAA;

/// The name a Nova 7 is given for an equalizer that is not one of the maker's.
const NAME: &[u8] = b"Custom";

fn build(model: &Model, ask: &Ask) -> Option<Vec<u8>> {
    let id = if model.family == Family::NovaPro {
        6
    } else {
        u8::from(model.family == Family::NovaElite)
    };
    let seven = model.family == Family::NovaPercent;
    let rest = match ask {
        Ask::Screen => vec![0x80],
        Ask::Versions => vec![VERSIONS],
        Ask::Curve(curve) => match (seven, curve) {
            (true, _) => vec![0x32, curve.number()],
            (false, Curve::Bluetooth) => vec![0x22],
            // Those of the dongle are in `Block::Audio`, and the microphone has none.
            (false, Curve::Dongle | Curve::Microphone) => return None,
        },
        Ask::Set(what, value) if model.family == Family::ArctisPro => {
            vec![setting(model, *what)?.command, CHECK, *value]
        }
        Ask::Set(what, value) => vec![setting(model, *what)?.command, *value],
        Ask::Stream([computer, aux, microphone]) => {
            vec![0x47, *computer, *computer, *aux, *microphone]
        }
        Ask::Gains(gains) => [&[0x33][..], gains].concat(),
        Ask::Name(curve) => [&[0xA7, curve.number(), 1][..], NAME].concat(),
        Ask::Bands(curve, bands) => match (seven, curve) {
            (true, _) => [&[0x33, curve.number()][..], bands].concat(),
            (false, Curve::Dongle) => [&[0x33][..], bands].concat(),
            (false, Curve::Bluetooth) => [&[0x34][..], bands].concat(),
            (false, Curve::Microphone) => return None,
        },
        Ask::Apply => vec![0x27],
        Ask::Taps(table) => [&[taps::COMMAND][..], table].concat(),
    };
    Some([&[id][..], &rest].concat())
}

/// The last look at the finished bytes.
fn check(model: &Model, bytes: &[u8]) -> Result<(), Refusal> {
    let family = model.family;
    let (command, rest) = match (family, bytes) {
        (Family::NovaPro, [6, command, rest @ ..])
        | (Family::NovaElite, [1, command, rest @ ..])
        | (Family::ArctisPro, [0, command, CHECK, rest @ ..])
        | (Family::NovaPercent | Family::NovaFive | Family::GameBuds, [0, command, rest @ ..]) => {
            (*command, rest)
        }
        _ => return Err(Refusal::NotListed(u32::MAX)),
    };
    let id = u32::from(command);
    if let Some(never) = denied(family, id) {
        return Err(Refusal::NeverSent(never));
    }
    if let Some(s) = settings(model)
        .iter()
        .find(|s| s.family == family && s.command == command)
    {
        let offer = model.extra(s.what).ok_or(Refusal::NotListed(id))?;
        let takes = matches!(rest, [value] if offer.takes(*value));
        return takes.then_some(()).ok_or(Refusal::Value(id));
    }
    if family == Family::GameBuds && command == taps::COMMAND {
        return taps::check(model, rest);
    }
    if !SENT
        .iter()
        .any(|s| s.families.contains(&family) && s.command == command)
    {
        return Err(Refusal::NotListed(id));
    }
    let has = |n: u8| {
        [Curve::Dongle, Curve::Bluetooth, Curve::Microphone]
            .into_iter()
            .any(|c| c.number() == n && bands_at(model, c).is_some())
    };
    if (family, command) == (Family::NovaFive, 0x34) && !is_three(model) {
        return Err(Refusal::NotOnModel(ONLY_SHOWN));
    }
    let whole = |bands: &[u8]| Bands::try_from(bands).is_ok_and(|b| is_whole(model, &b));
    let fits = match (family, command, rest) {
        (Family::NovaPro | Family::NovaElite, 0x80, []) | (Family::NovaPercent, 0x27, []) => true,
        (Family::NovaPro, 0x47, [one, again, levels @ ..]) => {
            one == again && levels.len() == 2 && rest.iter().all(|v| *v <= 100)
        }
        (Family::NovaPro, 0x33, gains) => gains.len() == 10 && gains.iter().all(|g| *g <= HALVES),
        (Family::NovaPercent, 0x32, [n]) => has(*n),
        (Family::NovaPercent, 0xA7, [n, 1, name @ ..]) => has(*n) && name == NAME,
        (Family::NovaPercent, 0x33, [n, bands @ ..]) => has(*n) && whole(bands),
        (Family::NovaFive, VERSIONS, []) => is_five(model),
        (Family::NovaFive, 0x22, []) => has(1),
        (Family::NovaFive, 0x33, bands) => has(0) && whole(bands),
        (Family::NovaFive, 0x34, bands) => has(1) && whole(bands),
        _ => false,
    };
    fits.then_some(()).ok_or(Refusal::Value(id))
}

/// Makes the report for `ask`.
///
/// # Errors
/// [`Refusal`] for another model, and for a value that the model does not take.
pub fn encode(model: &Model, ask: &Ask) -> Result<Frame, Refusal> {
    let bytes = build(model, ask).ok_or(Refusal::NotOnModel(super::NO_QUESTION))?;
    check(model, &bytes)?;
    Ok(Frame { bytes })
}

mod taps;
#[cfg(test)]
mod tests;
