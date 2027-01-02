//! The commands each maker's app uses for each setting, and where that is from.

use super::words::{Key, What};
use super::{Protocol, guard};
use crate::wire::{Basis, Source};

/// The commands of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    /// Whose.
    pub protocol: Protocol,
    /// The setting. Every gesture has the entry of [`KEY`].
    pub what: What,
    /// The question.
    pub read: u16,
    /// The change.
    pub write: u16,
    /// How many bytes a change has.
    pub length: usize,
}

/// Stands for every gesture.
pub const KEY: What = What::Key(Key {
    side: super::Side::Left,
    press: super::Press::Single,
});

const fn command(protocol: Protocol, what: What, read: u16, write: u16, length: usize) -> Command {
    Command {
        protocol,
        what,
        read,
        write,
        length,
    }
}

/// All of them.
#[rustfmt::skip]
pub static COMMANDS: &[Command] = &[
    command(Protocol::Soundpeats, What::Noise, 0x0310, 0x0311, 1),
    command(Protocol::Soundpeats, What::Cancelling, 0x0324, 0x0325, 1),
    command(Protocol::Soundpeats, What::Ambient, 0x034C, 0x034D, 1),
    command(Protocol::Soundpeats, What::GameMode, 0x030E, 0x030F, 1),
    command(Protocol::Soundpeats, What::MovieMode, 0x0327, 0x0328, 1),
    command(Protocol::Soundpeats, What::SpatialAudio, 0x0357, 0x0358, 1),
    command(Protocol::Soundpeats, What::DynamicEq, 0x0331, 0x0332, 1),
    command(Protocol::Soundpeats, What::Bass, 0x033C, 0x033D, 1),
    command(Protocol::Soundpeats, What::TwoDevices, 0x0314, 0x0315, 1),
    command(Protocol::Soundpeats, What::InEar, 0x030C, 0x030D, 1),
    command(Protocol::Soundpeats, What::Touch, 0x0312, 0x0313, 1),
    command(Protocol::Soundpeats, KEY, 0x03AA, 0x03AB, 2),
    command(Protocol::EarfunGaia, What::Noise, 0x0315, 0x0314, 1),
    command(Protocol::EarfunGaia, What::Cancelling, 0x033B, 0x033A, 1),
    command(Protocol::EarfunGaia, What::Ambient, 0x033D, 0x033C, 1),
    command(Protocol::EarfunGaia, What::GameMode, 0x0313, 0x0312, 1),
    command(Protocol::EarfunGaia, What::TwoDevices, 0x0326, 0x0327, 1),
    command(Protocol::EarfunGaia, What::InEar, 0x034A, 0x0349, 1),
    command(Protocol::EarfunGaia, What::Microphone, 0x0331, 0x0330, 1),
    command(Protocol::EarfunGaia, What::AutoOff, 0x0348, 0x0347, 1),
    command(Protocol::EarfunGaia, KEY, 0x030B, 0x030A, 4),
    command(Protocol::Earfun, What::Noise, 0x2080, 0x2085, 1),
    command(Protocol::Earfun, What::Cancelling, 0x2310, 0x2315, 1),
    command(Protocol::Earfun, What::Ambient, 0x2300, 0x2305, 1),
    command(Protocol::Earfun, What::GameMode, 0x2030, 0x2035, 1),
    command(Protocol::Earfun, What::TwoDevices, 0x2140, 0x2145, 1),
    command(Protocol::Earfun, What::SpatialAudio, 0x2190, 0x2195, 1),
    command(Protocol::Earfun, What::Bass, 0x2340, 0x2345, 1),
    command(Protocol::Earfun, What::AutoOff, 0x2130, 0x2135, 1),
    command(Protocol::Earfun, KEY, 0x2070, 0x2075, 8),
    command(Protocol::OneMore, What::Noise, 0x005F, 0x005E, 1),
    command(Protocol::OneMore, What::Equalizer, 0x006A, 0x0069, 1),
    command(Protocol::OneMore, What::Connection, 0x006C, 0x006B, 1),
    command(Protocol::OneMore, What::GameMode, 0x006C, 0x006B, 1),
    command(Protocol::OneMore, What::SpatialAudio, 0x0083, 0x0082, 1),
    command(Protocol::OneMore, What::TwoDevices, 0x0077, 0x0076, 1),
    command(Protocol::OneMore, What::TakenOut, 0x0063, 0x0062, 1),
    command(Protocol::OneMore, KEY, 0x0087, 0x0084, 2),
    command(Protocol::Moondrop, What::Noise, 0x1003, 0x1004, 1),
    command(Protocol::Moondrop, What::Equalizer, 0x0A02, 0x0A03, 1),
    command(Protocol::Motorola, What::Noise, 0x0200, 0x0201, 2),
    command(Protocol::Motorola, What::Equalizer, 0x0302, 0x0303, 1),
    command(Protocol::Motorola, What::SpatialAudio, 0x030A, 0x030B, 2),
    command(Protocol::Motorola, What::GameMode, 0x030E, 0x030F, 1),
    command(Protocol::Motorola, What::Bass, 0x031C, 0x031D, 1),
    command(Protocol::Motorola, What::InEar, 0x0402, 0x0403, 1),
    command(Protocol::Baseus, What::Noise, 0x33, 0x34, 2),
    command(Protocol::Baseus, What::GameMode, 0x23, 0x24, 1),
    command(Protocol::Baseus, What::Bass, 0x53, 0x54, 1),
    command(Protocol::BaseusWrapped, What::Noise, 0x33, 0x34, 2),
    command(Protocol::BaseusWrapped, What::GameMode, 0x23, 0x24, 1),
    command(Protocol::BaseusWrapped, What::Bass, 0x53, 0x54, 1),
    command(Protocol::Technics, What::Noise, 0x000A, 0x000B, 3),
    command(Protocol::Technics, What::AdaptiveCancelling, 0x0067, 0x0068, 1),
    command(Protocol::Technics, What::Ambient, 0x0021, 0x0022, 2),
    command(Protocol::Technics, What::Equalizer, 0x0901, 0x0900, 3),
    command(Protocol::Technics, What::Delay, 0x003A, 0x003B, 1),
    command(Protocol::Technics, What::AutoOff, 0x0006, 0x0007, 2),
    command(Protocol::Haylou, What::Noise, 0x0909, 0x0804, 1),
    command(Protocol::Haylou, What::GameMode, 0x090B, 0x0805, 1),
    command(Protocol::Haylou, What::TwoDevices, 0x0911, 0x0809, 1),
    command(Protocol::Haylou, What::WindNoise, 0x0914, 0x080C, 1),
    command(Protocol::Qcy, What::Noise, 0xFE17, 0xFF17, 3),
    command(Protocol::Qcy, What::GameMode, 0xC105, 0xC005, 1),
    command(Protocol::Qcy, What::TwoDevices, 0xFE24, 0xFF24, 1),
    command(Protocol::Qcy, What::WindNoise, 0xFE2A, 0xFF2A, 1),
    command(Protocol::QcyNew, What::Noise, 0xFE17, 0xFF17, 3),
    command(Protocol::QcyNew, What::GameMode, 0xFE09, 0xFF09, 1),
    command(Protocol::QcyNew, What::TwoDevices, 0xFE24, 0xFF24, 1),
    command(Protocol::QcyNew, What::DynamicEq, 0xFE27, 0xFF27, 1),
    command(Protocol::QcyNew, KEY, 0xFE2B, 0xFF2B, 2),
    command(Protocol::QcyItems, What::Noise, 0xFE17, 0xFF17, 3),
    command(Protocol::QcyItems, What::GameMode, 0xFE09, 0xFF09, 1),
    command(Protocol::QcyItems, What::InEar, 0xFE06, 0xFF06, 1),
    command(Protocol::QcyItems, What::TwoDevices, 0xFE24, 0xFF24, 1),
    command(Protocol::QcyItems, What::DynamicEq, 0xFE27, 0xFF27, 1),
    command(Protocol::QcyItems, What::WindNoise, 0xFE2A, 0xFF2A, 1),
    command(Protocol::QcyItems, What::SpatialAudio, 0xFE2D, 0xFF2D, 1),
    // Read and written on a characteristic of its own.
    command(Protocol::QcyItems, KEY, 0x000D, 0x000D, 2),
    command(Protocol::QcyItemsOld, What::Noise, 0xFE0C, 0xFF0C, 1),
    command(Protocol::QcyItemsOld, What::GameMode, 0xFE09, 0xFF09, 1),
    command(Protocol::QcyItemsOld, KEY, 0x000D, 0x000D, 2),
    command(Protocol::Tozo, What::Noise, 0x0030, 0x1004, 1),
    command(Protocol::Tozo, What::GameMode, 0x0006, 0x1006, 1),
    command(Protocol::Tozo, What::InEar, 0x0016, 0x1016, 1),
    command(Protocol::Tozo, What::TwoDevices, 0x0025, 0x1025, 1),
    command(Protocol::Tozo, KEY, 0x0003, 0x1003, 10),
    command(Protocol::Pixel2020, What::InEar, 0x0801, 0x0901, 1),
    command(Protocol::Pixel2020, What::AdaptiveSound, 0x0805, 0x0905, 1),
    command(Protocol::Pixel2020, What::Sharing, 0x0806, 0x0906, 1),
    command(Protocol::Pixel2020, What::Touch, 0x080B, 0x090B, 1),
    command(Protocol::Pixel2020, What::Bass, 0x080C, 0x090C, 1),
    command(Protocol::Pixel2020, What::Alerts, 0x0809, 0x0909, 2),
    command(Protocol::Pixel2020, What::AlertBaby, 0x0809, 0x0909, 4),
    command(Protocol::Pixel2020, What::AlertDog, 0x0809, 0x0909, 4),
    command(Protocol::Pixel2020, What::AlertSiren, 0x0809, 0x0909, 4),
    command(Protocol::PixelA, What::InEar, 0x0801, 0x0901, 1),
    command(Protocol::PixelA, What::AdaptiveSound, 0x0805, 0x0905, 1),
    command(Protocol::PixelA, What::Touch, 0x080B, 0x090B, 1),
    command(Protocol::PixelA, What::Bass, 0x080C, 0x090C, 1),
    command(Protocol::PixelA, What::Loudness, 0x080D, 0x090D, 1),
    command(Protocol::PixelA, What::BassLevel, 0x080E, 0x090E, 1),
    command(Protocol::Beats, What::InEar, 0x014C, 0x014A, 1),
    command(Protocol::Beats, What::OneEarbud, 0x047C, 0x047E, 1),
    command(Protocol::Beats, What::CaseTones, 0x050C, 0x050A, 1),
    // JBL: a number from C000 up is ours, for a command that says only in its payload what it is about (`jbl.rs`). The length is that of a
    // mode on the later chips; `jbl::fits` has the others.
    command(Protocol::JblAb155, What::Noise, 0x0901, 0x0E06, 4),
    command(Protocol::JblAb155, What::Prompts, 0xC009, 0xC109, 1),
    command(Protocol::JblAb155, What::VoiceAware, 0xC007, 0xC107, 1),
    command(Protocol::JblAb1562, What::Noise, 0x0901, 0x0E06, 4),
    command(Protocol::JblAb1562, What::Prompts, 0xC009, 0xC109, 1),
    command(Protocol::JblAb1562, What::VoiceAware, 0xC007, 0xC107, 1),
    command(Protocol::JblAb158, What::Noise, 0x0901, 0x0E06, 4),
    command(Protocol::JblAb158, What::Prompts, 0xC009, 0xC109, 1),
    command(Protocol::JblAb158, What::VoiceAware, 0xC007, 0xC107, 1),
    command(Protocol::JblAb158, What::AutoOff, 0xC001, 0xC101, 4),
    command(Protocol::JblAb158, What::SpatialAudio, 0x0013, 0x0012, 2),
    // The id to ask with, the id to change with (bit 14 marks a change); a value and three bytes of 0.
    command(Protocol::Shokz, What::SpatialAudio, 0x002B, 0x402B, 4),
    command(Protocol::Shokz, What::InEar, 0x0022, 0x401F, 4),
    command(Protocol::Shokz, What::CallNoise, 0x0034, 0x4038, 4),
    command(Protocol::Shokz, What::DropAlert, 0x0047, 0x4068, 4),
    command(Protocol::Shokz, What::OneEarStereo, 0x009B, 0x4109, 4),
    command(Protocol::Shokz, What::SwapSides, 0x0023, 0x4020, 4),
    command(Protocol::Shokz, What::HoldVolume, 0x0027, 0x4028, 4),
    command(Protocol::Shokz, What::Mistouch, 0x0036, 0x403A, 4),
    command(Protocol::Shokz, What::Delay, 0x003E, 0x4060, 4),
    command(Protocol::Shokz, What::Noise, 0x003C, 0x403E, 4),
    command(Protocol::Shokz, What::ButtonSounds, 0x0012, 0x4016, 4),
    command(Protocol::Shokz, What::BusyLight, 0x0014, 0x4018, 4),
    command(Protocol::Shokz, What::RefuseCalls, 0x0013, 0x4017, 4),
    command(Protocol::Shokz, What::MuteReminder, 0x0015, 0x4019, 4),
    command(Protocol::ShokzMeet2, What::MuteReminder, 0x0071, 0x4051, 4),
    command(Protocol::ShokzMeet2, What::LiftToMute, 0x0074, 0x4054, 4),
];

/// Changes with a command of their own beside the one in [`COMMANDS`]: TOZO switches each noise control mode on by itself.
#[rustfmt::skip]
pub static MORE_CHANGES: &[(Protocol, u16, &str)] = &[
    (Protocol::Tozo, 0x1005, "transparency"),
    (Protocol::Tozo, 0x1007, "noise control against wind"),
    (Protocol::Tozo, 0x1011, "adaptive noise control"),
];

/// The questions that are no setting: the firmware and the batteries.
#[rustfmt::skip]
pub static QUESTIONS: &[(Protocol, u16, &str)] = &[
    (Protocol::Soundpeats, 0x0309, "the firmware, with the code of the model"),
    (Protocol::Soundpeats, 0x0306, "the battery of the left earbud, or of the headphones"),
    (Protocol::Soundpeats, 0x0307, "the battery of the right earbud"),
    (Protocol::Soundpeats, 0x0323, "the battery of the case"),
    (Protocol::EarfunGaia, 0x0309, "the firmware"),
    (Protocol::EarfunGaia, 0x0306, "the battery of the left earbud, or of the headphones"),
    (Protocol::EarfunGaia, 0x0307, "the battery of the right earbud"),
    (Protocol::EarfunGaia, 0x0317, "the battery of the case"),
    (Protocol::Earfun, 0x1010, "the firmware"),
    (Protocol::Earfun, 0x1014, "the batteries of the earbuds, or of the headphones"),
    (Protocol::Earfun, 0x1018, "the battery of the case"),
    (Protocol::OneMore, 0x004D, "the greeting"),
    (Protocol::OneMore, 0x004E, "the batteries and the firmware of both earbuds"),
    (Protocol::Moondrop, 0x0300, "the version of the frames"),
    (Protocol::Moondrop, 0x0005, "the firmware"),
    (Protocol::Moondrop, 0x1A01, "the batteries"),
    (Protocol::Motorola, 0x0000, "the version of the protocol"),
    (Protocol::Motorola, 0x0005, "the batteries"),
    (Protocol::Baseus, 0x02, "the battery"),
    (Protocol::Baseus, 0x19, "the firmware"),
    (Protocol::Baseus, 0x27, "the battery of the case"),
    (Protocol::BaseusWrapped, 0x02, "the battery"),
    (Protocol::BaseusWrapped, 0x19, "the firmware"),
    (Protocol::BaseusWrapped, 0x27, "the battery of the case"),
    (Protocol::Technics, 0x0000, "the model id"),
    (Protocol::Technics, 0x0CD4, "which earbud leads"),
    (Protocol::Technics, 0x0CD6, "the battery of one earbud, or of the headphones"),
    (Protocol::Technics, 0x0040, "the battery of the case"),
    (Protocol::Haylou, 0x0202, "the battery"),
    (Protocol::Shokz, 0x0002, "the firmware"),
    (Protocol::Shokz, 0x0003, "the batteries of the earbuds, or of the headset"),
    (Protocol::Shokz, 0x000B, "the battery of the case"),
    (Protocol::Qcy, 0x0305, "the firmware"),
    (Protocol::Qcy, 0xC100, "the batteries"),
    (Protocol::QcyNew, 0xFE30, "the firmware"),
    (Protocol::QcyNew, 0xFE2F, "the batteries"),
    (Protocol::QcyItems, 0x0007, "the firmware"),
    (Protocol::QcyItems, 0x0008, "the batteries"),
    (Protocol::QcyItemsOld, 0x0007, "the firmware"),
    (Protocol::QcyItemsOld, 0x0008, "the batteries"),
    (Protocol::Tozo, 0x0001, "the firmware"),
    (Protocol::Tozo, 0x0002, "the batteries"),
    (Protocol::Pixel2020, 0x0400, "opens the conversation; the earbuds tell their model, firmware and batteries"),
    (Protocol::PixelA, 0x0400, "opens the conversation; the earbuds tell their model, firmware and batteries"),
    (Protocol::Beats, 0x013A, "the product id"),
    (Protocol::Beats, 0x0152, "the battery"),
    (Protocol::JblChip, 0xC201, "the name of the chip"),
    (Protocol::JblAb155, 0x1C07, "the firmware"),
    (Protocol::JblAb155, 0x0CD4, "which earbud leads"),
    (Protocol::JblAb155, 0x0CD6, "the battery of one earbud, or of the headphones"),
    (Protocol::JblAb155, 0x000B, "the battery of the case"),
    (Protocol::TozoAiroha, 0x0CD4, "which earbud leads"),
    (Protocol::TozoAiroha, 0x0CD6, "the battery of one earbud"),
    (Protocol::SkullcandyRail, 0x0CD4, "which earbud leads"),
    (Protocol::SkullcandyRail, 0x0CD6, "the battery of one earbud"),
    (Protocol::SkullcandyRail, 0x000B, "the battery of the case"),
    (Protocol::JblAb1562, 0x1C07, "the firmware"),
    (Protocol::JblAb1562, 0x0CD4, "which earbud leads"),
    (Protocol::JblAb1562, 0x0CD6, "the battery of one earbud, or of the headphones"),
    (Protocol::JblAb1562, 0x000B, "the battery of the case"),
    (Protocol::JblAb158, 0x1C07, "the firmware"),
    (Protocol::JblAb158, 0x0CD4, "which earbud leads"),
    (Protocol::JblAb158, 0x0CD6, "the battery of one earbud, or of the headphones"),
    (Protocol::JblAb158, 0x000B, "the battery of the case"),
    (Protocol::JblAb155, 0xC202, "the product id"),
    (Protocol::JblAb1562, 0x1C09, "the product id, behind the address"),
    (Protocol::JblAb158, 0xC202, "the product id"),
];

/// The commands of `what`.
#[must_use]
pub fn of(protocol: Protocol, what: What) -> Option<&'static Command> {
    let what = match what {
        What::Key(_) => KEY,
        What::Noise
        | What::Cancelling
        | What::Ambient
        | What::Curve
        | What::GameMode
        | What::MovieMode
        | What::SpatialAudio
        | What::DynamicEq
        | What::Bass
        | What::TwoDevices
        | What::InEar
        | What::Touch
        | What::Microphone
        | What::AutoOff
        | What::Equalizer
        | What::Connection
        | What::AdaptiveCancelling
        | What::Delay
        | What::WindNoise
        | What::AdaptiveSound
        | What::Loudness
        | What::BassLevel
        | What::Sharing
        | What::Alerts
        | What::AlertBaby
        | What::AlertDog
        | What::AlertSiren
        | What::OneEarbud
        | What::CaseTones
        | What::VoiceAware
        | What::Prompts
        | What::CallNoise
        | What::Mistouch
        | What::HoldVolume
        | What::SwapSides
        | What::DropAlert
        | What::OneEarStereo
        | What::ButtonSounds
        | What::BusyLight
        | What::RefuseCalls
        | What::MuteReminder
        | What::LiftToMute
        | What::TakenOut => what,
    };
    let find = |protocol| {
        COMMANDS
            .iter()
            .find(|c| c.protocol == protocol && c.what == what)
    };
    // The OpenMeet2 has the other switches of the OpenMeet.
    find(protocol).or_else(|| (protocol == Protocol::ShokzMeet2).then(|| find(Protocol::Shokz))?)
}

const HAYLOU_ONE: &str = "https://github.com/santiagorelancio/haylou-s40-windows/blob/a2a335e643fa6a7e7c54ef17d06e07ca6dceb718/docs/PROTOCOLO-S40.md";
const HAYLOU_TWO: &str = "https://github.com/Flopster101/HLControl/blob/5066d36e43f0f8287e48cf3237f370979a376386/assets/scripts/haylou_control.py";

/// A document of PairFree, at the commit that was read.
macro_rules! pairfree {
    ($path:literal) => {
        concat!(
            "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            $path
        )
    };
}

/// The maker's app, the place in it, and who read it; `None` for Haylou.
fn read_in(protocol: Protocol) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match protocol {
        Protocol::Haylou => return None,
        Protocol::Shokz | Protocol::ShokzMeet2 => (
            "Shokz 6.3.0 for Android",
            "CommonDeviceSppCmdUtil, CommonDeviceDataUtilNew and the screens of each model",
            pairfree!("data/shokz/research/FINDINGS.md"),
        ),
        Protocol::Qcy | Protocol::QcyNew | Protocol::QcyItems | Protocol::QcyItemsOld => (
            "QCY 4.0.7 and QCY Audio 1.2.2 for Android, and QCY's control panels",
            "JLDeviceImpl, QCYHeadsetClient, QCYConnectManager, DataBean and ItemViewSwitch",
            pairfree!("docs/qcy/PROTOCOL.md"),
        ),
        Protocol::Tozo => (
            "TOZO 5.5.2 and 5.5.3 for Android",
            "BleBasicCmd, DataEncoderImpl, DeviceDataEncoder and FunctionSupportHelp",
            pairfree!("docs/tozo/PROTOCOL.md"),
        ),
        Protocol::Pixel2020 | Protocol::PixelA => (
            "Google's Pixel Buds app 1.0.990706425 for Android",
            "grp (the frame), gpd and gpe (the settings of each model), shi and shn",
            pairfree!("docs/pixel/PROTOCOL.md"),
        ),
        Protocol::Beats => (
            "Beats 2.12 for Android",
            "libB2pAdapter.so (get_b2p_opcode_name and the B2pAdapter functions) and products_descriptor.json",
            pairfree!("docs/apple/B2P.md"),
        ),
        Protocol::JblChip | Protocol::JblAb155 | Protocol::JblAb1562 | Protocol::JblAb158 => (
            "JBL Headphones 5.37.10 for Android",
            "AirohaConnector (which asks for the chip first), com.airoha.adapter.harman (AirohaDeviceStatusControl, AirohaAB1562DeviceStatusControl and its MmiStage classes) and RacePacket",
            pairfree!("docs/jbl/PROTOCOL.md"),
        ),
        Protocol::TozoAiroha => (
            "TOZO 5.5.2 for Android",
            "AirohaBlemanager and HeadsetAirohaControl (getAnc, setAncSetting), libmmi1562",
            pairfree!("docs/tozo/PROTOCOL.md"),
        ),
        Protocol::SkullcandyRail => (
            "Skullcandy 5.0.6 for Android",
            "com.bragi.sdk.android.device.config.c (T70, T80_PLUS) and the anc and transparency request providers",
            pairfree!("docs/skullcandy/PROTOCOL.md"),
        ),
        Protocol::Soundpeats => (
            "PeatsAudio 1.9.45 and SOUNDPEATS 2.5.3 for Android",
            "FunctionEnum, FunctionStatusEnum and DefaultSppDeviceModel; FeatureConstant in 2.5.3",
            pairfree!("docs/soundpeats/PROTOCOL.md"),
        ),
        Protocol::EarfunGaia | Protocol::Earfun => (
            "EarFun Audio 20.1.61 for Android",
            "QualcommProtocolParser, EarfunProtocolParser and DeviceType",
            pairfree!("docs/earfun/PROTOCOL.md"),
        ),
        Protocol::OneMore => (
            "1MORE 2.0.0 and 2.1.3, and 1MORE Life 5.0.3, for Android",
            "Cmd.kt, Dispatcher.kt, Const.kt and BluetoothOrderConstents",
            pairfree!("docs/1more/PROTOCOL.md"),
        ),
        Protocol::Moondrop => (
            "MOONDROP 2.28.0 for Android",
            "pz5, sq1, e94, nf4 and ff4 (the names in the app are shortened)",
            pairfree!("docs/moondrop/PROTOCOL.md"),
        ),
        Protocol::Motorola => (
            "Moto Buds 2.001.01.24 for Android",
            "BudsProxy, PduParser and BudsConfigType",
            pairfree!("docs/motorola/PROTOCOL.md"),
        ),
        // The commands are in `COMMANDS.md`; each model and how it is reached are in `data/baseus/catalogue.json`, and the
        // scenes and strengths of its noise control in `BaseusAnc.kt`. The wrapping is in `docs/baseus/TRANSPORT.md`.
        Protocol::Baseus | Protocol::BaseusWrapped => (
            "Baseus 2.18.0 for Android",
            "EarphoneFunctionShowFragmentNewUI and NoiseReduceDataModel (the commands, COMMANDS.md), DeviceManager (each model, \
             data/baseus/catalogue.json) and its scenes and strengths (BaseusAnc.kt)",
            pairfree!("docs/baseus/COMMANDS.md"),
        ),
        Protocol::Technics => (
            "Technics Audio Connect 5.0.1 for Android",
            "RaceIdPana, and DeviceMmiAiroha to DeviceMmiAiroha5",
            pairfree!("docs/technics/PROTOCOL.md"),
        ),
    })
}

/// What the command `id` of `protocol` rests on: the maker's own app, read by somebody who names the class, or for Haylou
/// two people who each tried it on their own S40.
#[must_use]
pub fn basis(protocol: Protocol, id: u16) -> Basis {
    let source = |url| Source::Command {
        name: guard::name_of(protocol, id).unwrap_or(""),
        id,
        url,
        date: "2026-12-28",
    };
    match read_in(protocol) {
        Some((app, place, url)) => Basis::Official {
            app,
            place,
            read_in: source(url),
        },
        None => Basis::Separate([source(HAYLOU_ONE), source(HAYLOU_TWO)]),
    }
}
