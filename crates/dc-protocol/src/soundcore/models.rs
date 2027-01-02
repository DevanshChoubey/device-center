// Ported from BudsLink (https://github.com/maniacx/BudsLink), soundcoreConfig.js (SoundcoreConfiguration :6-9,
// vendorUuidForModel :13-15), soundcoreDevice.js (findModelByUuids :43-46, isSoundcore :48-54),
// soundcoreSocket.js (TX_INTERVAL_MS :17, postConnectInitialization :40-47, :160-167, :183-195),
// deviceConfigs/Liberty-4-NC.js and deviceConfigs/Liberty-5-Pro.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// The rows of models/rows.rs are from OpenSCQ30 (facts only); that file names the sources.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Soundcore model table, the state layout of a model and detection by UUID.
//!
//! Recognition is by UUID only, as upstream `isSoundcore`: the device must list the serial port
//! UUID and the model's vendor UUID. The name is never used. A vendor UUID with a model code that
//! is not in the table is not recognised; upstream's fall-back to the first model is not ported.

mod personal;
mod rows;

pub use personal::{Personal, PersonalRange};

use super::eq::EqLayout;
use super::messages::{ButtonFormat, ModeField, ModesFormat};
use crate::model::{DeviceFacts, SPP_UUID, Uuid128};

/// The first 14 bytes of the vendor UUID of a model of the A series,
/// `0cf12d31-fac3-4553-bd80-d6832e7b` (`soundcoreConfig.js:11` `SoundcoreVendorUuidPrefix`).
pub const VENDOR_UUID_PREFIX: [u8; 14] = [
    0x0c, 0xf1, 0x2d, 0x31, 0xfa, 0xc3, 0x45, 0x53, 0xbd, 0x80, 0xd6, 0x83, 0x2e, 0x7b,
];

/// The vendor UUID of the A series model with this code: the prefix, then the two code bytes
/// (`soundcoreConfig.js:13-15` `vendorUuidForModel`; upstream writes the code as four hex digits,
/// so `[0x39, 0x47]` is `3947`).
#[must_use]
pub fn vendor_uuid(code: [u8; 2]) -> Uuid128 {
    let mut bytes = [0u8; 16];
    for (slot, byte) in bytes
        .iter_mut()
        .zip(VENDOR_UUID_PREFIX.iter().chain(code.iter()))
    {
        *slot = *byte;
    }
    Uuid128(bytes)
}

/// The byte of a vendor UUID whose last hex digit names the series.
const SERIES_BYTE: usize = 13;
/// The bits of that byte that every vendor UUID shares.
const SHARED_BITS: u8 = 0xF0;

/// Whether the UUID is a Soundcore vendor UUID, whatever model its last five hex digits name
/// (`OpenSCQ30` `soundcore.rs:43-49`, b9d2bab).
#[must_use]
pub fn is_vendor_uuid(uuid: &Uuid128) -> bool {
    uuid.0
        .iter()
        .zip(VENDOR_UUID_PREFIX)
        .enumerate()
        .all(|(i, (a, b))| {
            let shared = if i == SERIES_BYTE { SHARED_BITS } else { 0xFF };
            a & shared == b & shared
        })
}

/// The letter of a model code, which is the hex digit before the code in the vendor UUID.
///
/// A letter in the name of a product does not say which digit its UUID has: a row gets
/// [`Series::D`] only when a source gives that UUID (`docs/soundcore-id-audit.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Series {
    /// `A3947`: the UUID ends in `b3947`.
    A,
    /// `D1101`: the UUID ends in `d1101`.
    D,
    /// `D1202C`: the UUID ends in `1202c`. The five last hex digits are the digits of the code and its
    /// letter, with no `d` in front, so byte 13 holds `7` and the first digit (`0x71`) and the code
    /// bytes are the two after it (`[0x20, 0x2c]`). Only the R60i NC has this shape.
    NoLetter,
}

impl Series {
    /// Byte 13 of the vendor UUID.
    const fn uuid_byte(self) -> u8 {
        match self {
            Self::A => 0x7b,
            Self::D => 0x7d,
            Self::NoLetter => 0x71,
        }
    }
}

/// What the model is, which says what its state has: earbuds have two batteries, two firmware
/// versions and maybe a case, headphones have one battery and one firmware version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Body {
    /// Two earbuds.
    Earbuds,
    /// Headphones, on or over the ears.
    Headband,
}

/// The key of a row of [`SOUNDCORE_MODELS`]. It names a row and nothing else: every behaviour is
/// data in the row, so no code matches on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundcoreModelId {
    /// Soundcore Liberty 4 NC (A3947).
    Liberty4Nc,
    /// Soundcore Liberty 5 Pro (A3956).
    Liberty5Pro,
    /// Soundcore Space A40 (A3936).
    SpaceA40,
    /// Soundcore P40i (A3955).
    P40i,
    /// Soundcore Liberty 3 Pro (A3952).
    Liberty3Pro,
    /// Soundcore Life P2 Mini (A3944).
    LifeP2Mini,
    /// Soundcore Life Note 3S (A3945).
    LifeNote3s,
    /// Soundcore A20i (A3948).
    A20i,
    /// Soundcore P20i, P25i and R50i, which share a code (A3949).
    P20i,
    /// Soundcore R50i VI (A3969), which has the P20i's state.
    R50iVi,
    /// Soundcore P30i and R50i NC, which share a code (A3959).
    P30i,
    /// Soundcore A30i (A3958), which the maker's app builds as the P30i.
    A30i,
    /// Soundcore Life Note C (A3943), which the maker's app builds as the Life P2 Mini.
    LifeNoteC,
    /// Soundcore Life Q20+ (A3045), which the maker's app builds as the Life Q30.
    LifeQ20Plus,
    /// Soundcore Liberty 4 (A3953).
    Liberty4,
    /// Soundcore Liberty 4 Pro (A3954).
    Liberty4Pro,
    /// Soundcore Liberty 5 (A3957).
    Liberty5,
    /// Soundcore Sport X20 (A3968).
    SportX20,
    /// Soundcore Life Note 3 (A3933).
    LifeNote3,
    /// Soundcore Life P3 (A3939).
    LifeP3,
    /// Soundcore `AeroClip` (A3388).
    AeroClip,
    /// Soundcore C30i (A3330).
    C30i,
    /// Soundcore V20i (A3876).
    V20i,
    /// Soundcore C50i (D1101).
    C50i,
    /// Soundcore Liberty 2 Pro (A3909).
    Liberty2Pro,
    /// Soundcore Liberty 2 Pro+ (A3930).
    Liberty2ProPlus,
    /// Soundcore Liberty Air 2 Pro (A3951).
    LibertyAir2Pro,
    /// Soundcore Life Dot 2S (A3926).
    LifeDot2s,
    /// Soundcore Life Dot 2 NC (A3931).
    LifeDot2Nc,
    /// Soundcore Life A2 NC (A3935).
    LifeA2Nc,
    /// Soundcore Life Q30 and Q30, which share a code (A3028).
    LifeQ30,
    /// Soundcore Life Tune (A3029).
    LifeTune,
    /// Soundcore Life Q35 (A3027).
    LifeQ35,
    /// Soundcore Life Tune Pro (A3030).
    LifeTunePro,
    /// Soundcore Life 2 Neo (A3033).
    Life2Neo,
    /// Soundcore Vortex (A3031).
    Vortex,
    /// Soundcore Q20i (A3004).
    Q20i,
    /// Soundcore Q11i (A3005).
    Q11i,
    /// Soundcore Space One (A3035).
    SpaceOne,
    /// Soundcore Space Q45 (A3040).
    SpaceQ45,
    /// Soundcore Space One Pro (A3062).
    SpaceOnePro,
    /// Soundcore Space 2 (D1402).
    Space2,
    /// Soundcore P31i (D1202).
    P31i,
    /// Soundcore R60i NC (D1202C).
    R60iNc,
    /// Soundcore Sleep A30 (D1301).
    SleepA30,
}

/// A one-byte on/off setting of the state, each with its own set command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Flag {
    /// `sound-leak-compensation`.
    SoundLeakCompensation,
    /// `gaming-mode`.
    GamingMode,
    /// `touch-tone`.
    TouchTone,
    /// `surround-sound`.
    SurroundSound,
    /// `auto-play-pause`.
    AutoPlayPause,
    /// `wearing-tone`.
    WearingTone,
    /// `touch-lock`.
    TouchLock,
    /// `low-battery-prompt`.
    LowBatteryPrompt,
}

/// Where a flag sits in the state body and the command that sets it (`flags` in the config).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlagSlot {
    /// Which flag.
    pub flag: Flag,
    /// Offset of its byte in the `01 01` body.
    pub offset: usize,
    /// The set command.
    pub command: [u8; 2],
}

/// How a button is pressed, with the id the set command carries (`ButtonId`,
/// `soundcoreConfig.js:145-150`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Press {
    /// One tap (wire 2).
    Single,
    /// Two taps (wire 0).
    Double,
    /// Touch and hold (wire 1).
    Long,
    /// Three taps (wire 5).
    Triple,
}

/// Which earbud (`ButtonSide`, `soundcoreConfig.js:152-155`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Side {
    /// The left earbud (wire 0).
    Left,
    /// The right earbud (wire 1).
    Right,
}

/// One touch gesture: a press on a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Button {
    /// The press.
    pub press: Press,
    /// The side.
    pub side: Side,
}

const fn button(press: Press, side: Side) -> Button {
    Button { press, side }
}

/// Offsets into the body of the `01 01` state frame (the config's `*Offset` keys).
///
/// A value the model does not report, or whose format is not ported, is `None`. The model's
/// [`SoundcoreModel::unported`] list says which of them the model has but this app cannot read
/// yet; every other `None` is something the model does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateLayout {
    /// The exact body length the offsets are valid for (`stateBodyLength`).
    pub body_len: usize,
    /// Other lengths a real device was seen to send with the same offsets: another firmware adds
    /// bytes at the end. Each is the length of a committed capture.
    pub other_lens: &'static [usize],
    /// A byte that must have this value for the offsets to hold, for a model whose state says itself
    /// how it is arranged. A state with another value is not read.
    pub marker: Option<(usize, u8)>,
    /// The link bytes: the host earbud (0 left, 1 right), then whether the other earbud is connected
    /// to it. `None` for a model whose row does not read them yet.
    pub earbud_link: Option<usize>,
    /// Left and right battery levels (`batteryOffset`); the one level of headphones.
    pub battery: usize,
    /// Left and right charging bytes; the one byte of headphones. `None` for a model whose state has none.
    pub charging: Option<usize>,
    /// The case battery level (`caseBatteryOffset`).
    pub case_battery: Option<usize>,
    /// The case level that means "not available", for a model known to send one.
    pub case_battery_none: Option<u8>,
    /// What a case level of 0 stands for, on a model that counts it another way than the level of its earbuds
    /// ([`SoundcoreModel::battery_offset`]).
    pub case_battery_offset: Option<u8>,
    /// The sound modes block (`soundModesOffset`) and its format.
    pub sound_modes: Option<(usize, &'static ModesFormat)>,
    /// Left firmware string, offset and length (`firmware.version`); the one version of headphones.
    /// `None` for a model that gives its
    /// firmware in another reply.
    pub firmware_left: Option<(usize, usize)>,
    /// Right firmware string, offset and length (`firmware.version2`).
    pub firmware_right: Option<(usize, usize)>,
    /// The serial number, offset and length (`serial`). For the scrubber and [`Self::code_in_serial`]: it is never
    /// a value. `None` when the state has none.
    pub serial: Option<(usize, usize)>,
    /// A state is read only when its serial number starts with the code of the row ([`SoundcoreModel::names_another`]).
    /// `false` for a state without one, and for the Liberty 4 NC, which was released without the check.
    pub code_in_serial: bool,
    /// The personal data besides the serial number. Kept only for the scrubber.
    pub personal: Personal,
    /// The multipoint on/off byte (`dualEnabledOffset`).
    pub dual_enabled: Option<usize>,
    /// The one-byte settings the model has, in the order of the state body (`flags`).
    pub flags: &'static [FlagSlot],
    /// Auto power off: enabled byte, then a duration index (`autoPowerOff.offset`).
    pub auto_power_off: Option<usize>,
    /// The immersive experience byte: status in the high four bits, the last mode in the low four.
    pub immersive: Option<usize>,
    /// Volume limit: enabled, dB, refresh rate (`limitHighVolume.offset`).
    pub limit_volume: Option<usize>,
    /// The touch gestures in [`SoundcoreModel::button_order`] (`buttons.offset`), and their format.
    pub buttons: Option<(usize, &'static ButtonFormat)>,
    /// The noise-control cycle byte (`ambientCycleOffset`).
    pub ambient_cycle: Option<usize>,
    /// The cycle byte has two sets: the low half applies while both earbuds are connected, the high
    /// half while one is. `false`: one set, in the low half.
    pub cycle_by_link: bool,
    /// The equalizer (`equalizer.offset`), and how it is read.
    pub equalizer: Option<(usize, EqLayout)>,
    /// The LDAC on/off byte, for a model that reports LDAC in its state rather than answering
    /// `01 7f`.
    pub ldac: Option<usize>,
    /// Whether spatial audio is on, on a model whose equalizer write turns it off.
    pub spatial_audio: Option<usize>,
}

/// When the session may send, as upstream does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// Wait after the link opens before the first request; firmware 08.61 drops an earlier one
    /// (`postConnectInitialization`, `soundcoreSocket.js:40-47`).
    pub connect_delay_ms: u64,
    /// The least time between two frames we send (`TX_INTERVAL_MS`, `:17`).
    pub tx_gap_ms: u64,
    /// Wait after the LDAC reply before asking for the hosts (`:125`).
    pub devices_after_ldac_ms: u64,
    /// Wait after the first state before asking for the hosts when LDAC never answers (`:164`).
    pub devices_without_ldac_ms: u64,
    /// How long a reply or read-back is waited for. Ours, the same 5 s the other sessions use.
    pub reply_wait_ms: u64,
}

/// The one timing every ported model uses.
pub const TIMING: Timing = Timing {
    connect_delay_ms: 100,
    tx_gap_ms: 250,
    devices_after_ldac_ms: 100,
    devices_without_ldac_ms: 1500,
    reply_wait_ms: 5000,
};

/// One Soundcore model, translated from its upstream device config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundcoreModel {
    /// Which model.
    pub id: SoundcoreModelId,
    /// The model's name without the brand, as the app shows it. Models that share a code cannot be told
    /// apart, so their row names them all.
    pub name: &'static str,
    /// The full name upstream uses (`name`).
    pub upstream_name: &'static str,
    /// The letter of the model code.
    pub series: Series,
    /// The digits of the model code as two bytes (`modelCode`, `3947` is `[0x39, 0x47]`).
    pub code: [u8; 2],
    /// Earbuds or headphones.
    pub body: Body,
    /// What a battery level of 0 stands for, in steps: 0, or 1 on a model whose lowest level is one
    /// step and not empty. It is added to every level of the earbuds and the case.
    pub battery_offset: u8,
    /// How many steps a full earbud has: the highest level, with [`Self::battery_offset`] added
    /// (`batteryMaxLevel`).
    pub battery_max: u8,
    /// The same for the case (`caseBatteryMaxLevel`).
    pub case_battery_max: u8,
    /// Where each value sits in the state body.
    pub layout: StateLayout,
    /// The auto power off durations in minutes, by index (`autoPowerOff.durations`).
    pub auto_power_off_minutes: &'static [u16],
    /// The editable equalizer bands (`equalizer.freqs.length`). `None` while the model's equalizer
    /// is not ported.
    pub eq_bands: Option<u8>,
    /// The custom equalizer range in dB, plus or minus (`equalizer.range`). `None` while the
    /// model's equalizer is not ported.
    pub eq_range_db: Option<u8>,
    /// The model has LDAC (`ldac`). It is read from the state when [`StateLayout::ldac`] is set,
    /// else asked for with `01 7f`.
    pub ldac: bool,
    /// The model has multipoint (`dualConnection`): the state's dual connection byte and the
    /// host list (`0b 01`), which is asked for only when the wire guard lists it for the model.
    pub dual_connection: bool,
    /// The gestures in the order of the state body (`buttons.order`).
    pub button_order: &'static [Button],
    /// What the model has but this app does not read yet, with the reason shown.
    pub unported: &'static [Unported],
    /// The firmware versions that have the low battery prompt setting. `None`: not known, so the
    /// setting is never shown as present (rule A1).
    pub low_battery_firmware: Option<&'static [FirmwareRange]>,
    /// A source shows that the earbuds answer the host list request (`0b 01`) at any time on a
    /// link, so a missing answer means that they do not respond (rule H6). Without one the
    /// session has no silence check.
    pub silence_check: bool,
    /// The one part of noise control that this row, which only a trial uses, lets out ([`row`]). `None` in every
    /// row of [`SOUNDCORE_MODELS`].
    pub tried: Option<ModeField>,
    /// Timing, see [`Timing`].
    pub timing: Timing,
}

/// The models whose noise control mode a person may try (`crate::buds_trial`).
static TRIED_ROWS: [SoundcoreModel; 2] = [
    SoundcoreModel {
        tried: Some(ModeField::Ambient),
        ..rows::P31I
    },
    SoundcoreModel {
        tried: Some(ModeField::Ambient),
        ..rows::P40I
    },
];
/// The row of the model with this id: the one everybody has, or the one a trial uses.
#[must_use]
pub fn row(id: SoundcoreModelId, tried: bool) -> Option<&'static SoundcoreModel> {
    let rows: &[SoundcoreModel] = if tried {
        &TRIED_ROWS
    } else {
        &SOUNDCORE_MODELS
    };
    rows.iter().find(|m| m.id == id)
}

/// Firmware versions from the first to the last, both included, each as (major, minor).
pub type FirmwareRange = ((u8, u8), (u8, u8));

/// An on/off setting whose byte every state of a model has, and that only some firmware is known to have.
/// The low battery prompt of the other models has [`SoundcoreModel::low_battery_firmware`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlagFirmware {
    /// The model.
    pub model: SoundcoreModelId,
    /// The setting.
    pub flag: Flag,
    /// The firmware that has it. Every earbud that is there must report one of these.
    pub ranges: &'static [FirmwareRange],
    /// What the sources say, for the audit (`docs/soundcore-id-audit.md`).
    pub sources: &'static str,
    /// The reason shown to the user on any other firmware.
    pub outside: &'static str,
}

/// The settings that need a certain firmware, see [`FlagFirmware`].
pub const FLAG_FIRMWARE: &[FlagFirmware] = &[
    FlagFirmware {
        model: SoundcoreModelId::P30i,
        flag: Flag::GamingMode,
        ranges: &[((1, 60), (u8::MAX, u8::MAX))],
        sources: "OpenSCQ30 a3959/packets/inbound/state_update.rs:88 and :125-126, b9d2bab: from firmware 01.60 on, on both \
                  earbuds; the recording that changes it has 01.65 (captures/a3959_01.65.txt)",
        outside: "gaming mode on this model needs firmware 01.60 or newer",
    },
    FlagFirmware {
        model: SoundcoreModelId::P30i,
        flag: Flag::LowBatteryPrompt,
        ranges: &[((1, 65), (1, 65))],
        sources: "the vendor's app changes it on firmware 01.65 (captures/a3959_01.65.txt); OpenSCQ30 a3959.rs:58, b9d2bab, \
                  offers it on every firmware and names none",
        outside: "it is not known which firmware of this model has this setting",
    },
    FlagFirmware {
        model: SoundcoreModelId::Liberty4Pro,
        flag: Flag::LowBatteryPrompt,
        ranges: &[((4, 29), (4, 29))],
        sources: "SoundcoreNext set it off and on and read it back on firmware 04.29 (.scratch/a3954-settings/issues/04-live-acceptance.md:28-30 and \
                  :52, c1bf3e6); OpenSCQ30 a3954.rs:75, b9d2bab, offers it on every firmware and names none",
        outside: "it is not known which firmware of this model has this setting",
    },
    FlagFirmware {
        model: SoundcoreModelId::R60iNc,
        flag: Flag::LowBatteryPrompt,
        ranges: &[((3, 89), (3, 89))],
        sources: "r60i-control set it and read it back on firmware 03.89 (docs/protocol.md:472 and :483, 2719f54); OpenSCQ30 d1202.rs, b9d2bab, offers \
                  it on every firmware and names none",
        outside: "it is not known which firmware of this model has this setting",
    },
];

/// The index that goes with "off" in an automatic power off write, for a model whose vendor's app does not send 0: observed, second
/// hand, `captures/a3959_01.65.txt` (`00 03`, sent while the index was 2). Gadgetbridge sends the same 3 to the Sport X20 and the V20i
/// (`SoundcoreProtocolImplV1.java:248-252` and `:708-718`, a96c488). `SoundcoreNext` switched a real Liberty 4 Pro off with the index it had, 2
/// (`04-live-acceptance.md:53`, c1bf3e6). `OpenSCQ30` sends the index of the state with "off", which can be any of these.
const POWER_OFF_INDEX_OF_OFF: &[(SoundcoreModelId, u8)] = &[
    (SoundcoreModelId::P30i, 3),
    (SoundcoreModelId::SportX20, 3),
    (SoundcoreModelId::V20i, 3),
    (SoundcoreModelId::Liberty4Pro, 2),
];

/// The first digits of the serial number of a model whose code does not start it: two owners' R60i NC (D1202C) have `1202`
/// (`captures/d1202c_04.89.txt`, and issue 268 of `OpenSCQ30`), as a P31i has.
const SERIAL_CODES: &[(SoundcoreModelId, [u8; 2])] = &[(SoundcoreModelId::R60iNc, [0x12, 0x02])];

/// A second start of the serial number of a model. observed: the owner's pair, Linux, 2026-12-31: a `soundcore R50i VI`,
/// firmware 18.46, has the A20i's 3948 (`captures/a3969_18.46_one_earbud.txt`). Its row is reached by that name alone.
const ALSO_SERIAL_CODES: &[(SoundcoreModelId, [u8; 2])] =
    &[(SoundcoreModelId::R50iVi, [0x39, 0x48])];

/// A part of the state that some models have in a format this app does not decode yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    /// The battery of the earbuds.
    EarbudBattery,
    /// The firmware version.
    Firmware,
    /// The case battery.
    CaseBattery,
    /// The sound modes (noise control and its sub-modes).
    SoundModes,
    /// The equalizer and `HearID` block.
    Equalizer,
    /// The touch gestures.
    Gestures,
    /// The automatic power off.
    AutoPowerOff,
    /// An on/off setting.
    Flag(Flag),
}

/// A feature the model has whose format is not ported (shown as `Unsupported` with `reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unported {
    /// Which feature.
    pub feature: Feature,
    /// The reason shown to the user.
    pub reason: &'static str,
}

impl SoundcoreModel {
    /// Why `feature` cannot be read on this model, if the model has it in a format that is not
    /// ported.
    #[must_use]
    pub fn unported(&self, feature: Feature) -> Option<&'static str> {
        self.unported
            .iter()
            .find(|u| u.feature == feature)
            .map(|u| u.reason)
    }

    /// Which firmware of this model has `flag`, if not every one is taken to have it.
    #[must_use]
    pub fn flag_firmware(&self, flag: Flag) -> Option<&'static FlagFirmware> {
        FLAG_FIRMWARE
            .iter()
            .find(|f| f.model == self.id && f.flag == flag)
    }

    /// The duration index that this model is sent with automatic power off "off".
    #[must_use]
    pub fn power_off_index_of_off(&self) -> u8 {
        POWER_OFF_INDEX_OF_OFF
            .iter()
            .find(|(id, _)| *id == self.id)
            .map_or(0, |(_, index)| *index)
    }

    /// The digits a serial number of this model starts with, as two bytes: those of its code, but for [`SERIAL_CODES`].
    pub(super) fn serial_code(&self) -> [u8; 2] {
        SERIAL_CODES
            .iter()
            .find(|(id, _)| *id == self.id)
            .map_or(self.code, |(_, digits)| *digits)
    }

    /// Every start that names this model: [`Self::serial_code`], then those of [`ALSO_SERIAL_CODES`].
    pub(super) fn serial_codes(&self) -> impl Iterator<Item = [u8; 2]> {
        let also = ALSO_SERIAL_CODES
            .iter()
            .filter(|(id, _)| *id == self.id)
            .map(|(_, digits)| *digits);
        std::iter::once(self.serial_code()).chain(also)
    }

    /// The model's vendor UUID: the prefix of its series, then the code (see [`vendor_uuid`]).
    #[must_use]
    pub fn vendor_uuid(&self) -> Uuid128 {
        let Uuid128(mut bytes) = vendor_uuid(self.code);
        if let Some(byte) = bytes.get_mut(SERIES_BYTE) {
            *byte = self.series.uuid_byte();
        }
        Uuid128(bytes)
    }
}

const fn blank(offset: usize, len: usize, blank: u8) -> PersonalRange {
    PersonalRange { offset, len, blank }
}

/// Of the equalizer block at 37 the byte before the `HearID` switch, which is the age on every sibling
/// (`OpenSCQ30` calls it unknown here, so it is masked in case it is), the `HearID` curves, their time and the custom curves
/// (`decodeEqualizer`, `soundcoreConfig.js:235-252`); then six bytes after the sound modes, which are the
/// time and the result of a noise cancelling test on the Liberty 4 (`OpenSCQ30`
/// `a3953/packets/state_update.rs:126`, b9d2bab). The `HearID` switch, type and genre are readings.
const PERSONAL: &[PersonalRange] = &[
    blank(59, 1, 0xff),
    blank(61, 20, 0xff),
    blank(81, 4, 0),
    blank(86, 20, 0xff),
    blank(133, 6, 0),
];

const LAYOUT: StateLayout = StateLayout {
    body_len: 159,
    other_lens: &[],
    marker: None,
    // `OpenSCQ30` a3947/packets/state_update.rs:89, b9d2bab
    earbud_link: Some(0),
    battery: 2,
    charging: Some(4),
    case_battery: Some(139),
    case_battery_none: None,
    case_battery_offset: None,
    sound_modes: Some((126, &ModesFormat::LIBERTY_4_NC)),
    firmware_left: Some((6, 5)),
    firmware_right: Some((11, 5)),
    serial: Some((16, 16)),
    code_in_serial: false,
    personal: Personal::At(PERSONAL),
    dual_enabled: Some(147),
    flags: &[
        FlagSlot {
            flag: Flag::SoundLeakCompensation,
            offset: 141,
            command: [0x10, 0x86],
        },
        FlagSlot {
            flag: Flag::GamingMode,
            offset: 143,
            command: [0x10, 0x85],
        },
        FlagSlot {
            flag: Flag::TouchTone,
            offset: 144,
            command: [0x01, 0x83],
        },
        FlagSlot {
            flag: Flag::SurroundSound,
            offset: 148,
            command: [0x02, 0x86],
        },
        FlagSlot {
            flag: Flag::AutoPlayPause,
            offset: 152,
            command: [0x01, 0x81],
        },
        FlagSlot {
            flag: Flag::WearingTone,
            offset: 153,
            command: [0x01, 0x8C],
        },
        FlagSlot {
            flag: Flag::TouchLock,
            offset: 156,
            command: [0x04, 0x86],
        },
        FlagSlot {
            flag: Flag::LowBatteryPrompt,
            offset: 157,
            command: [0x10, 0x82],
        },
    ],
    auto_power_off: Some(154),
    immersive: None,
    limit_volume: Some(149),
    buttons: Some((109, &ButtonFormat::LIBERTY_4_NC)),
    ambient_cycle: Some(125),
    cycle_by_link: false,
    equalizer: Some((37, EqLayout::Block)),
    ldac: None,
    spatial_audio: None,
};

const BUTTON_ORDER: &[Button] = &[
    button(Press::Single, Side::Left),
    button(Press::Single, Side::Right),
    button(Press::Double, Side::Left),
    button(Press::Double, Side::Right),
    button(Press::Long, Side::Left),
    button(Press::Long, Side::Right),
    button(Press::Triple, Side::Left),
    button(Press::Triple, Side::Right),
];

/// The firmware of the Liberty 4 NC that has the low battery prompt: 03.81 to 03.99, and 04.81 or
/// newer.
///
/// derived-doc: the vendor's app 5.0.35, as read by `PairFree` (`docs/soundcore/PROTOCOL.md`,
/// "Liberty 4 NC (A3947)", 46e760b, read 2026-12-05).
const LOW_BATTERY_FIRMWARE: &[FirmwareRange] = &[((3, 81), (3, 99)), ((4, 81), (u8::MAX, u8::MAX))];

/// Every model: first the two of `BudsLink`, whose configs differ only in name and model code
/// (`SoundcoreConfiguration`, `soundcoreConfig.js:6-9`), then those in `models/rows.rs`.
pub static SOUNDCORE_MODELS: [SoundcoreModel; 45] = [
    SoundcoreModel {
        id: SoundcoreModelId::Liberty4Nc,
        name: "Liberty 4 NC",
        upstream_name: "Soundcore Liberty 4 NC",
        series: Series::A,
        code: [0x39, 0x47],
        body: Body::Earbuds,
        battery_offset: 0,
        battery_max: 5,
        case_battery_max: 5,
        layout: LAYOUT,
        auto_power_off_minutes: &[10, 20, 30, 60],
        eq_bands: Some(8),
        eq_range_db: Some(6),
        ldac: true,
        dual_connection: true,
        button_order: BUTTON_ORDER,
        unported: &[],
        low_battery_firmware: Some(LOW_BATTERY_FIRMWARE),
        silence_check: true,
        tried: None,
        timing: TIMING,
    },
    SoundcoreModel {
        id: SoundcoreModelId::Liberty5Pro,
        name: "Liberty 5 Pro",
        upstream_name: "Soundcore Liberty 5 Pro",
        series: Series::A,
        code: [0x39, 0x56],
        body: Body::Earbuds,
        battery_offset: 0,
        battery_max: 5,
        case_battery_max: 5,
        layout: LAYOUT,
        auto_power_off_minutes: &[10, 20, 30, 60],
        eq_bands: Some(8),
        eq_range_db: Some(6),
        ldac: true,
        dual_connection: true,
        button_order: BUTTON_ORDER,
        unported: &[],
        low_battery_firmware: Some(LOW_BATTERY_FIRMWARE),
        silence_check: false,
        tried: None,
        timing: TIMING,
    },
    rows::SPACE_A40,
    rows::P40I,
    rows::LIBERTY_3_PRO,
    rows::P30I,
    rows::LIFE_P2_MINI,
    rows::LIFE_NOTE_3S,
    rows::A20I,
    rows::P20I,
    rows::R50I_VI,
    rows::LIBERTY_4,
    rows::LIBERTY_5,
    rows::SPORT_X20,
    rows::LIBERTY_4_PRO,
    rows::LIFE_NOTE_3,
    rows::LIFE_P3,
    rows::AEROCLIP,
    rows::C30I,
    rows::V20I,
    rows::C50I,
    rows::LIBERTY_2_PRO,
    rows::LIBERTY_2_PRO_PLUS,
    rows::LIBERTY_AIR_2_PRO,
    rows::LIFE_DOT_2S,
    rows::LIFE_DOT_2_NC,
    rows::LIFE_A2_NC,
    rows::LIFE_Q30,
    rows::LIFE_TUNE,
    rows::LIFE_Q35,
    rows::LIFE_TUNE_PRO,
    rows::LIFE_2_NEO,
    rows::VORTEX,
    rows::Q20I,
    rows::Q11I,
    rows::SPACE_ONE,
    rows::SPACE_Q45,
    rows::SPACE_ONE_PRO,
    rows::SPACE_2,
    rows::P31I,
    rows::R60I_NC,
    rows::SLEEP_A30,
    rows::A30I,
    rows::LIFE_NOTE_C,
    rows::LIFE_Q20_PLUS,
];

/// A recognised Soundcore device: its model and the RFCOMM service its control channel is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundcoreMatch {
    /// The model's table entry.
    pub model: &'static SoundcoreModel,
    /// The vendor UUID the device lists, which is the service the session opens.
    pub profile: Uuid128,
}

/// Vendor services that a model has besides the one of its code, or lists although they do not end in that code. The code stays
/// that of the row, which is what the serial number starts with. An entry needs an observed list of services, or the maker's
/// app read by name: `PairFree` names more variants, which have neither (`docs/soundcore-id-audit.md`).
const OTHER_SERVICES: [(SoundcoreModelId, [u8; 2]); 3] = [
    // observed, second hand: an owner's Q30, firmware 05.24, serial number 3028..: ncr/omarchy-headphones
    // docs/captures/soundcore-life-q30-bluetoothctl.txt, a342576 (captures/a3028_05.24.txt)
    (SoundcoreModelId::LifeQ30, [0x30, 0x2A]),
    // derived-doc: the maker's app 5.0.35, `A3949P25ProductModel.getSppUUID` (the P25i) and `A3949R50ProductModel.getSppUUID` (the
    // R50i), as read by PairFree data/completeness.json `soundcore-r50i-could-not-open`, 67877f4
    (SoundcoreModelId::P20i, [0x39, 0x4A]),
    (SoundcoreModelId::P20i, [0x39, 0x4B]),
];

/// Rows whose service no source names: the one the scheme of the others would give does not recognise them
/// ([`maybe_soundcore`] finds them by their name).
const NO_SERVICE_NAMED: [SoundcoreModelId; 4] = [
    SoundcoreModelId::R50iVi,
    SoundcoreModelId::A30i,
    SoundcoreModelId::LifeNoteC,
    SoundcoreModelId::LifeQ20Plus,
];

impl SoundcoreModel {
    /// Every vendor service that names this model, the one of its code first.
    fn vendor_uuids(&self) -> impl Iterator<Item = Uuid128> {
        let id = self.id;
        let own = (!NO_SERVICE_NAMED.contains(&id)).then(|| self.vendor_uuid());
        let others = OTHER_SERVICES
            .into_iter()
            .filter(move |(model, _)| *model == id)
            .map(|(_, code)| vendor_uuid(code));
        own.into_iter().chain(others)
    }
}

/// The model that a vendor UUID names.
#[must_use]
pub fn model_of_vendor_uuid(uuid: &Uuid128) -> Option<&'static SoundcoreModel> {
    SOUNDCORE_MODELS
        .iter()
        .find(|m| m.vendor_uuids().any(|own| own == *uuid))
}

/// Recognises a Soundcore device by UUID only (`soundcoreDevice.js:43-54` `isSoundcore`): the
/// device must list the serial port UUID and the vendor UUID of a table model. A vendor UUID
/// without the serial port is not recognised (upstream: some models have no serial port), and a
/// vendor UUID with an unknown model code is not either. The name is never used.
#[must_use]
pub fn match_soundcore(facts: &DeviceFacts<'_>) -> Option<SoundcoreMatch> {
    if !facts.uuids.contains(&SPP_UUID) {
        return None;
    }
    SOUNDCORE_MODELS
        .iter()
        .find_map(|model| {
            model
                .vendor_uuids()
                .find(|own| facts.uuids.contains(own))
                .map(|profile| SoundcoreMatch { model, profile })
        })
        .filter(|found| !left_to_the_state(facts.name, found.model))
}

/// Whether the service of `model` says nothing of a device with this name ([`R50I_VI_NAME`]).
fn left_to_the_state(name: Option<&str>, model: &SoundcoreModel) -> bool {
    name == Some(R50I_VI_NAME)
        && matches!(model.id, SoundcoreModelId::P20i | SoundcoreModelId::A20i)
}

/// A name that only points at a model until a state of the device names it.
struct ByName {
    /// The exact Bluetooth name.
    name: &'static str,
    /// The model it may be.
    model: SoundcoreModelId,
    /// One of the R50i names: a Soundcore vendor service that no row knows may be the model's and is opened instead of
    /// the serial port, and the state is asked for before Fast Pair is used.
    r50i: bool,
}

const fn serial_port_only(name: &'static str, model: SoundcoreModelId) -> ByName {
    ByName {
        name,
        model,
        r50i: false,
    }
}

const fn r50i(name: &'static str, model: SoundcoreModelId) -> ByName {
    ByName {
        name,
        model,
        r50i: true,
    }
}

/// The name that a service of the P20i or the A20i does not decide: the maker's app builds the R50i VI with their classes, so
/// its service may be one of theirs, and only the state's serial number tells them apart.
const R50I_VI_NAME: &str = "soundcore R50i VI";

/// The other rows that the state of a device tried by a model's name may name instead.
const ALSO_NAMED: [(SoundcoreModelId, &[SoundcoreModelId]); 1] = [(
    SoundcoreModelId::R50iVi,
    &[SoundcoreModelId::P20i, SoundcoreModelId::A20i],
)];

/// The rows that the state of a device tried as `model` may name, the model first. Each is named by its serial number, and
/// the first one named is the row: a `soundcore R50i VI` with 3948 is that model, not an A20i.
#[must_use]
pub fn rows_a_state_may_name(model: &'static SoundcoreModel) -> Vec<&'static SoundcoreModel> {
    let also = ALSO_NAMED
        .iter()
        .filter(|(id, _)| *id == model.id)
        .flat_map(|(_, also)| also.iter());
    let rows = also.filter_map(|id| SOUNDCORE_MODELS.iter().find(|m| m.id == *id));
    std::iter::once(model).chain(rows).collect()
}

/// Whether a device with this name is asked for its state before Fast Pair is used for it.
#[must_use]
pub fn asked_before_fast_pair(name: Option<&str>) -> bool {
    NAMED_ON_SERIAL_PORT
        .iter()
        .any(|by_name| by_name.r50i && name == Some(by_name.name))
}

/// The Bluetooth names of models that a source reaches on the standard serial port, without a vendor service, or whose service no
/// source names (`docs/soundcore-id-audit.md`). Only models whose state names them (`StateLayout::code_in_serial`).
const NAMED_ON_SERIAL_PORT: [ByName; 9] = [
    // OpenSCQ30 tools/soundcore-device-faker/devices/a3028.toml:1-3, b9d2bab; PairFree docs/soundcore/VIRTUAL_TESTING.md:14, 0ebba78
    serial_port_only("Soundcore Life Q30", SoundcoreModelId::LifeQ30),
    // PairFree data/soundcore/devices.json `A3958`, `A3943` and `A3045`, 67877f47: the names of the maker's app. No source
    // names their service
    serial_port_only("soundcore A30i", SoundcoreModelId::A30i),
    serial_port_only("soundcore Life Note C", SoundcoreModelId::LifeNoteC),
    serial_port_only("Soundcore Life Q20+", SoundcoreModelId::LifeQ20Plus),
    serial_port_only("soundcore Life Q20+ SE", SoundcoreModelId::LifeQ20Plus),
    // a user's report: PairFree data/soundcore/reports/A3029_03.50.txt, 0ebba78
    serial_port_only("Soundcore Tune", SoundcoreModelId::LifeTune),
    // an R50i whose computer lists no vendor service: PairFree docs/soundcore/PROTOCOL.md:33-37 and data/soundcore/devices.json
    // `A3949`, 67877f4. Both spellings, as the maker writes the newer names in lower case
    r50i("Soundcore R50i", SoundcoreModelId::P20i),
    r50i("soundcore R50i", SoundcoreModelId::P20i),
    // PairFree data/soundcore/devices.json `A3969`, 67877f4; a real pair reports this name. No source names its service
    r50i("soundcore R50i VI", SoundcoreModelId::R50iVi),
];

/// The service to open among the Soundcore vendor services that a device lists: the one with the code of the model, else
/// the only one, else the serial port.
fn service_to_try(model: &SoundcoreModel, uuids: &[Uuid128]) -> Uuid128 {
    let own = model.vendor_uuid();
    let mut listed = uuids.iter().filter(|u| is_vendor_uuid(u));
    match (uuids.contains(&own), listed.next(), listed.next()) {
        (true, ..) => own,
        (false, Some(only), None) => *only,
        (false, ..) => SPP_UUID,
    }
}

/// Whether exactly one Soundcore vendor service is listed, and no row knows it.
fn one_unknown_service(uuids: &[Uuid128]) -> bool {
    let mut listed = uuids.iter().filter(|u| is_vendor_uuid(u));
    matches!(
        (listed.next(), listed.next()),
        (Some(only), None) if model_of_vendor_uuid(only).is_none()
    )
}

/// The model that a device may be by its exact name, and the service to ask it on. It has the serial port and no vendor service
/// that says which model it is. For an R50i name and for a model whose service no source names, a vendor service that no row
/// knows does not stop that, and one such service is enough without the serial port. That recognises nothing: the device is a model only once a state of its own names it.
#[must_use]
pub fn maybe_soundcore(facts: &DeviceFacts<'_>) -> Option<SoundcoreMatch> {
    let by_name = NAMED_ON_SERIAL_PORT
        .iter()
        .find(|by_name| facts.name == Some(by_name.name))?;
    let of_a_model = facts
        .uuids
        .iter()
        .filter_map(model_of_vendor_uuid)
        .any(|model| !left_to_the_state(facts.name, model));
    // A model whose own service no source names may list one that no row knows.
    let own_service = by_name.r50i || NO_SERVICE_NAMED.contains(&by_name.model);
    let allowed = if facts.uuids.contains(&SPP_UUID) {
        !of_a_model && (own_service || !facts.uuids.iter().any(is_vendor_uuid))
    } else {
        own_service && one_unknown_service(facts.uuids)
    };
    if !allowed {
        return None;
    }
    let model = SOUNDCORE_MODELS.iter().find(|m| m.id == by_name.model)?;
    let profile = service_to_try(model, facts.uuids);
    Some(SoundcoreMatch { model, profile })
}

#[cfg(test)]
mod d_series_tests;

#[cfg(test)]
mod app_rows_tests;
#[cfg(test)]
mod named_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn facts<'a>(uuids: &'a [Uuid128], name: Option<&'a str>) -> DeviceFacts<'a> {
        DeviceFacts {
            name,
            modalias: None,
            uuids,
        }
    }

    fn uuid(text: &str) -> Uuid128 {
        Uuid128::parse(text).unwrap()
    }

    const COMMANDS: [([u8; 2], usize, Flag); 8] = [
        ([0x10, 0x86], 141, Flag::SoundLeakCompensation),
        ([0x10, 0x85], 143, Flag::GamingMode),
        ([0x01, 0x83], 144, Flag::TouchTone),
        ([0x02, 0x86], 148, Flag::SurroundSound),
        ([0x01, 0x81], 152, Flag::AutoPlayPause),
        ([0x01, 0x8c], 153, Flag::WearingTone),
        ([0x04, 0x86], 156, Flag::TouchLock),
        ([0x10, 0x82], 157, Flag::LowBatteryPrompt),
    ];

    fn assert_entry(m: &SoundcoreModel) {
        let l = &m.layout;
        assert_eq!(l.body_len, 159);
        assert_eq!(l.earbud_link, Some(0));
        assert_eq!(l.battery, 2);
        assert_eq!(l.case_battery, Some(139));
        assert_eq!(l.sound_modes, Some((126, &ModesFormat::LIBERTY_4_NC)));
        assert_eq!(l.firmware_left, Some((6, 5)));
        assert_eq!(l.firmware_right, Some((11, 5)));
        assert_eq!(l.serial, Some((16, 16)));
        assert_eq!(l.dual_enabled, Some(147));
        assert_eq!(l.flags.len(), COMMANDS.len());
        for (slot, (command, offset, flag)) in l.flags.iter().zip(COMMANDS) {
            assert_eq!(
                (slot.command, slot.offset, slot.flag),
                (command, offset, flag)
            );
        }
        assert_eq!(l.auto_power_off, Some(154));
        assert_eq!(l.limit_volume, Some(149));
        assert_eq!(l.buttons, Some((109, &ButtonFormat::LIBERTY_4_NC)));
        assert_eq!(l.ambient_cycle, Some(125));
        assert_eq!(l.equalizer, Some((37, EqLayout::Block)));
        assert_eq!(m.battery_max, 5);
        assert_eq!(m.case_battery_max, 5);
        assert_eq!(m.auto_power_off_minutes, [10, 20, 30, 60]);
        assert_eq!((m.eq_bands, m.eq_range_db), (Some(8), Some(6)));
        assert!(m.ldac && m.dual_connection);
        let order: Vec<(Press, Side)> = m.button_order.iter().map(|b| (b.press, b.side)).collect();
        assert_eq!(
            order,
            [
                (Press::Single, Side::Left),
                (Press::Single, Side::Right),
                (Press::Double, Side::Left),
                (Press::Double, Side::Right),
                (Press::Long, Side::Left),
                (Press::Long, Side::Right),
                (Press::Triple, Side::Left),
                (Press::Triple, Side::Right),
            ]
        );
        assert_eq!(
            m.timing,
            Timing {
                connect_delay_ms: 100,
                tx_gap_ms: 250,
                devices_after_ldac_ms: 100,
                devices_without_ldac_ms: 1500,
                reply_wait_ms: 5000,
            }
        );
    }

    // derived-upstream: deviceConfigs/Liberty-4-NC.js:1-71 (offsets, flags with their command
    // pairs, autoPowerOff durations, buttons.order, equalizer freqs and range), c7d169b; timing
    // from soundcoreSocket.js:17 (TX_INTERVAL_MS), :42 (100), :125 (100), :164 (1500), c7d169b.
    #[test]
    fn liberty_4_nc_entry_is_translated() {
        let m = &SOUNDCORE_MODELS[0];
        assert_eq!(m.id, SoundcoreModelId::Liberty4Nc);
        assert_eq!(m.name, "Liberty 4 NC");
        assert_eq!(m.upstream_name, "Soundcore Liberty 4 NC");
        assert_eq!(m.code, [0x39, 0x47]);
        assert_entry(m);
    }

    // derived-upstream: deviceConfigs/Liberty-5-Pro.js:1-71, c7d169b (identical to the
    // Liberty 4 NC but for the name and the model code 3956).
    #[test]
    fn liberty_5_pro_entry_is_translated() {
        let m = &SOUNDCORE_MODELS[1];
        assert_eq!(m.id, SoundcoreModelId::Liberty5Pro);
        assert_eq!(m.name, "Liberty 5 Pro");
        assert_eq!(m.upstream_name, "Soundcore Liberty 5 Pro");
        assert_eq!(m.code, [0x39, 0x56]);
        assert_entry(m);
    }

    // derived-upstream: soundcoreConfig.js:11-15 (vendorUuidForModel) with modelCode '3947' and
    // '3956' from the two device configs, c7d169b.
    #[test]
    fn vendor_uuids() {
        assert_eq!(
            vendor_uuid(SOUNDCORE_MODELS[0].code),
            uuid("0cf12d31-fac3-4553-bd80-d6832e7b3947")
        );
        assert_eq!(
            vendor_uuid(SOUNDCORE_MODELS[1].code),
            uuid("0cf12d31-fac3-4553-bd80-d6832e7b3956")
        );
        assert!(is_vendor_uuid(&uuid(
            "0cf12d31-fac3-4553-bd80-d6832e7b9999"
        )));
        assert!(!is_vendor_uuid(&SPP_UUID));
    }

    // derived-private: PN-SC-1 (the last five hex digits name the model, `b3936` or `d1101`).
    #[test]
    fn a_d_series_vendor_uuid() {
        let row = SoundcoreModel {
            series: Series::D,
            code: [0x11, 0x01],
            ..SOUNDCORE_MODELS[0]
        };
        assert_eq!(
            row.vendor_uuid(),
            uuid("0cf12d31-fac3-4553-bd80-d6832e7d1101")
        );
        assert_eq!(
            SOUNDCORE_MODELS[0].vendor_uuid(),
            uuid("0cf12d31-fac3-4553-bd80-d6832e7b3947")
        );
    }

    // derived-upstream: OpenSCQ30 soundcore.rs:43-49 (VENDOR_RFCOMM_UUID_MASK leaves the last five hex
    // digits open), b9d2bab.
    #[test]
    fn the_last_five_digits_of_a_vendor_uuid_are_open() {
        for (text, vendor) in [
            ("0cf12d31-fac3-4553-bd80-d6832e7d1101", true),
            ("0cf12d31-fac3-4553-bd80-d6832e7b3947", true),
            ("0cf12d31-fac3-4553-bd80-d6832e8d1101", false),
            ("0cf12d31-fac3-4553-bd80-d6832f7d1101", false),
        ] {
            assert_eq!(is_vendor_uuid(&uuid(text)), vendor, "{text}");
        }
    }

    // Two rows with one UUID would make the second unreachable.
    #[test]
    fn no_two_rows_share_a_vendor_uuid() {
        for (i, a) in SOUNDCORE_MODELS.iter().enumerate() {
            for b in SOUNDCORE_MODELS.iter().skip(i + 1) {
                for own in a.vendor_uuids() {
                    assert!(
                        b.vendor_uuids().all(|other| other != own),
                        "{} {}",
                        a.name,
                        b.name
                    );
                }
            }
        }
    }

    // derived-upstream: soundcoreDevice.js:48-54 (isSoundcore needs SPP and a model UUID), c7d169b.
    #[test]
    fn spp_and_vendor_uuid_match() {
        let vendor = uuid("0cf12d31-fac3-4553-bd80-d6832e7b3947");
        let found = match_soundcore(&facts(&[SPP_UUID, vendor], None)).unwrap();
        assert_eq!(found.model.id, SoundcoreModelId::Liberty4Nc);
        assert_eq!(found.profile, vendor);
        let pro = uuid("0cf12d31-fac3-4553-bd80-d6832e7b3956");
        let found = match_soundcore(&facts(&[pro, SPP_UUID], None)).unwrap();
        assert_eq!(found.model.id, SoundcoreModelId::Liberty5Pro);
    }

    // derived-upstream: soundcoreDevice.js:51 ("Some Soundcore models share the vendor uuid prefix
    // but have no serial port"), c7d169b.
    #[test]
    fn vendor_uuid_without_spp_is_none() {
        let vendor = uuid("0cf12d31-fac3-4553-bd80-d6832e7b3947");
        assert_eq!(match_soundcore(&facts(&[vendor], None)), None);
    }

    // derived-upstream: soundcoreDevice.js:81-82 falls back to the first model for an unknown
    // code; we do not port that fall-back (plan call 9), c7d169b.
    #[test]
    fn unknown_model_code_is_none() {
        let other = uuid("0cf12d31-fac3-4553-bd80-d6832e7b9999");
        assert_eq!(match_soundcore(&facts(&[SPP_UUID, other], None)), None);
    }

    // observed, second hand: the service list of an owner's Q30 with firmware 05.24, ncr/omarchy-headphones
    // docs/captures/soundcore-life-q30-bluetoothctl.txt, a342576: the serial port and `7b302a`, while its serial number starts with 3028. The
    // session opens the service the device lists. OpenSCQ30 and PairFree have `7b3028` for the same model, so that one stays.
    #[test]
    fn a_life_q30_is_recognised_by_the_service_a_real_one_lists() {
        let listed = uuid("0cf12d31-fac3-4553-bd80-d6832e7b302a");
        let scheme = uuid("0cf12d31-fac3-4553-bd80-d6832e7b3028");
        for vendor in [listed, scheme] {
            let found = match_soundcore(&facts(&[SPP_UUID, vendor], Some("soundcore  Q30")));
            let found = found.unwrap();
            assert_eq!(found.model.id, SoundcoreModelId::LifeQ30);
            assert_eq!(found.profile, vendor);
            assert_eq!(model_of_vendor_uuid(&vendor), Some(found.model));
            assert_eq!(match_soundcore(&facts(&[vendor], None)), None);
        }
        // the code, which the serial number is checked against, is not that of the service
        let q30 = model_of_vendor_uuid(&listed).unwrap();
        assert_eq!((q30.code, q30.vendor_uuid()), ([0x30, 0x28], scheme));
    }

    // derived-doc: PairFree docs/soundcore/PROTOCOL.md:33-37 and data/completeness.json `soundcore-r50i-could-not-open`, 67877f4: the
    // maker's app 5.0.35 gives the P25i and the R50i a service of their own (`A3949P25ProductModel` and `A3949R50ProductModel`,
    // `getSppUUID`). They share the code 3949, which the serial number starts with.
    #[test]
    fn the_p25i_and_the_r50i_are_recognised_by_their_own_services() {
        for text in [
            "0cf12d31-fac3-4553-bd80-d6832e7b394a",
            "0cf12d31-fac3-4553-bd80-d6832e7b394b",
        ] {
            let vendor = uuid(text);
            let found = match_soundcore(&facts(&[SPP_UUID, vendor], None)).expect(text);
            assert_eq!(found.model.id, SoundcoreModelId::P20i, "{text}");
            assert_eq!(found.model.code, [0x39, 0x49]);
            assert_eq!(found.profile, vendor);
            assert_eq!(match_soundcore(&facts(&[vendor], None)), None);
        }
    }

    // derived-doc: PairFree docs/soundcore/PROTOCOL.md:33-41, 0ebba78 names these for a variant of the A3926 and the A3935W, with no
    // class for either. No second source or recording shows one, so they are not matched (docs/soundcore-id-audit.md).
    #[test]
    fn the_other_variant_services_are_not_recognised() {
        for text in [
            "0cf12d31-fac3-4553-bd80-d6832e7b392b",
            "0cf12d31-fac3-4553-bd80-d6832e7b393c",
        ] {
            assert_eq!(
                match_soundcore(&facts(&[SPP_UUID, uuid(text)], None)),
                None,
                "{text}"
            );
        }
    }

    // derived-doc: PairFree docs/soundcore/PROTOCOL.md:642, 67877f4: the A3969 R50i VI. No source names the service that the maker's app
    // opens for it, so the one the scheme of the others would give does not recognise it.
    #[test]
    fn the_scheme_alone_does_not_recognise_the_r50i_vi() {
        let row = SOUNDCORE_MODELS
            .iter()
            .find(|m| m.id == SoundcoreModelId::R50iVi)
            .unwrap();
        assert_eq!((row.name, row.code), ("R50i VI", [0x39, 0x69]));
        let p20i = SOUNDCORE_MODELS
            .iter()
            .find(|m| m.id == SoundcoreModelId::P20i)
            .unwrap();
        assert_eq!(row.layout, p20i.layout);
        assert_eq!(row.button_order, p20i.button_order);
        let scheme = uuid("0cf12d31-fac3-4553-bd80-d6832e7b3969");
        assert_eq!(match_soundcore(&facts(&[SPP_UUID, scheme], None)), None);
        assert_eq!(model_of_vendor_uuid(&scheme), None);
    }

    // our rule H2: one weak source is not enough to write to a device. `7b395b` is the P30i / R50i NC in OpenSCQ30's device simulator
    // alone (tools/soundcore-device-faker/devices/a3959.toml:3, b9d2bab); no recording shows it (docs/soundcore-id-audit.md).
    #[test]
    fn a_vendor_uuid_of_the_simulator_alone_is_not_recognised() {
        let own = uuid("0cf12d31-fac3-4553-bd80-d6832e7b3959");
        let other = uuid("0cf12d31-fac3-4553-bd80-d6832e7b395b");
        assert_eq!(match_soundcore(&facts(&[SPP_UUID, other], None)), None);
        assert_eq!(model_of_vendor_uuid(&other), None);
        let found = match_soundcore(&facts(&[other, own, SPP_UUID], None)).unwrap();
        assert_eq!(found.model.id, SoundcoreModelId::P30i);
        assert_eq!(found.profile, own);
    }

    // derived-upstream: soundcoreDevice.js:43-54 never reads the name, c7d169b.
    #[test]
    fn name_alone_is_none() {
        assert_eq!(
            match_soundcore(&facts(&[SPP_UUID], Some("Soundcore Liberty 4 NC"))),
            None
        );
    }
}
