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
    command(Protocol::Technics, What::Noise, 0x000A, 0x000B, 3),
    command(Protocol::Technics, What::AdaptiveCancelling, 0x0067, 0x0068, 1),
    command(Protocol::Technics, What::Ambient, 0x0021, 0x0022, 2),
    command(Protocol::Technics, What::Equalizer, 0x0901, 0x0900, 3),
    command(Protocol::Technics, What::Delay, 0x003A, 0x003B, 1),
    command(Protocol::Technics, What::AutoOff, 0x0006, 0x0007, 2),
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
    (Protocol::Technics, 0x0000, "the model id"),
    (Protocol::Technics, 0x0CD4, "which earbud leads"),
    (Protocol::Technics, 0x0CD6, "the battery of one earbud, or of the headphones"),
    (Protocol::Technics, 0x0040, "the battery of the case"),
];

/// The commands of `what`.
#[must_use]
pub fn of(protocol: Protocol, what: What) -> Option<&'static Command> {
    let what = match what {
        What::Key(_) => KEY,
        What::Noise
        | What::Cancelling
        | What::Ambient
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
        | What::TakenOut => what,
    };
    COMMANDS
        .iter()
        .find(|c| c.protocol == protocol && c.what == what)
}

/// What the command `id` of `protocol` rests on: the maker's own app, read by somebody who names the class.
#[must_use]
pub fn basis(protocol: Protocol, id: u16) -> Basis {
    let (app, place, url) = match protocol {
        Protocol::Soundpeats => (
            "PeatsAudio 1.9.45 and SOUNDPEATS 2.5.3 for Android",
            "FunctionEnum, FunctionStatusEnum and DefaultSppDeviceModel; FeatureConstant in 2.5.3",
            concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                "docs/soundpeats/PROTOCOL.md"
            ),
        ),
        Protocol::EarfunGaia | Protocol::Earfun => (
            "EarFun Audio 20.1.61 for Android",
            "QualcommProtocolParser, EarfunProtocolParser and DeviceType",
            concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                "docs/earfun/PROTOCOL.md"
            ),
        ),
        Protocol::OneMore => (
            "1MORE 2.0.0 and 2.1.3, and 1MORE Life 5.0.3, for Android",
            "Cmd.kt, Dispatcher.kt, Const.kt and BluetoothOrderConstents",
            concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                "docs/1more/PROTOCOL.md"
            ),
        ),
        Protocol::Moondrop => (
            "MOONDROP 2.28.0 for Android",
            "pz5, sq1, e94, nf4 and ff4 (the names in the app are shortened)",
            concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                "docs/moondrop/PROTOCOL.md"
            ),
        ),
        Protocol::Motorola => (
            "Moto Buds 2.001.01.24 for Android",
            "BudsProxy, PduParser and BudsConfigType",
            concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                "docs/motorola/PROTOCOL.md"
            ),
        ),
        Protocol::Baseus => (
            "Baseus 2.18.0 for Android",
            "ClassicBtDataRwManager and BluetoothDataWriteManager",
            concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                "docs/baseus/PROTOCOL.md"
            ),
        ),
        Protocol::Technics => (
            "Technics Audio Connect 5.0.1 for Android",
            "RaceIdPana, and DeviceMmiAiroha to DeviceMmiAiroha5",
            concat!(
                "https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
                "docs/technics/PROTOCOL.md"
            ),
        ),
    };
    Basis::Official {
        app,
        place,
        read_in: Source::Command {
            name: guard::name_of(protocol, id).unwrap_or(""),
            id,
            url,
            date: "2026-12-28",
        },
    }
}
