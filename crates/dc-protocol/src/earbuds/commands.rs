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
        | What::AutoOff => what,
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
