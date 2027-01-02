//! The guard: what may be sent to these earbuds, and what never.
//!
//! [`ask`] and [`change`] are the only ways to bytes. A question must be one of the opening or belong to a setting of the
//! model; a change must be to a value that the model's list has. The bytes are then checked against [`NEVER_SENT`] once more.

use thiserror::Error;

use super::commands::{COMMANDS, MORE_CHANGES, QUESTIONS, of};
use super::eq::{self, Curve};
use super::models::Model;
use super::readable;
use super::{Ask, Choice, Protocol, What, frame};

/// Why something is not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refused {
    /// The command is on no list, or on the one of what is never sent.
    #[error("device-center does not send this command")]
    Command,
    /// The model does not have the setting, or its value.
    #[error("this model does not have the setting or the value")]
    NotOnModel,
    /// The setting is only shown.
    #[error("{0}")]
    OnlyShown(&'static str),
    /// The change carries other settings with it, and the earbuds have not told those yet.
    #[error("the earbuds have not told what the change would carry with it")]
    NotReadYet,
}

/// A command that is never sent, whatever is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Never {
    /// Whose.
    pub protocol: Protocol,
    /// The command.
    pub command: u16,
    /// What it does.
    pub what: &'static str,
}

const fn never(protocol: Protocol, command: u16, what: &'static str) -> Never {
    Never {
        protocol,
        command,
        what,
    }
}

/// From the documents named at [`super::commands::basis`]. Opening one needs a new yes from the owner.
#[rustfmt::skip]
pub static NEVER_SENT: &[Never] = &[
    never(Protocol::Soundpeats, 0x0305, "factory reset"),
    never(Protocol::Soundpeats, 0x0316, "restart"),
    never(Protocol::Soundpeats, 0x0317, "connects the classic link"),
    never(Protocol::Soundpeats, 0x0322, "voice prompt language: a T3 Pro restarted for ever after it"),
    never(Protocol::Soundpeats, 0x0334, "LE Audio: restarts the earbuds"),
    never(Protocol::Soundpeats, 0x0336, "LE Audio broadcast"),
    never(Protocol::Soundpeats, 0x0339, "LDAC: drops the link and switches two devices"),
    never(Protocol::Soundpeats, 0x033A, "sound in the left earbud"),
    never(Protocol::Soundpeats, 0x033B, "sound in the right earbud"),
    never(Protocol::Soundpeats, 0x033E, "plays sounds to drain water"),
    never(Protocol::Soundpeats, 0x034F, "volume limit"),
    never(Protocol::Soundpeats, 0x0351, "sends an address"),
    never(Protocol::Soundpeats, 0x0352, "names and addresses of the paired phones"),
    never(Protocol::Soundpeats, 0x0353, "connects another phone"),
    never(Protocol::Soundpeats, 0x0363, "fit test: plays a sound in the ear"),
    never(Protocol::Soundpeats, 0x0368, "reset state"),
    never(Protocol::Soundpeats, 0x0378, "Auracast"),
    never(Protocol::Soundpeats, 0x03AC, "resets the gestures"),
    never(Protocol::EarfunGaia, 0x0308, "restart"),
    never(Protocol::EarfunGaia, 0x0316, "renames the earbuds"),
    never(Protocol::EarfunGaia, 0x0329, "connects another device"),
    never(Protocol::EarfunGaia, 0x032A, "disconnects a device"),
    never(Protocol::EarfunGaia, 0x032B, "pairs a new device"),
    never(Protocol::EarfunGaia, 0x032C, "names and addresses of the paired devices"),
    never(Protocol::EarfunGaia, 0x032E, "codecs: restarts the earbuds"),
    never(Protocol::EarfunGaia, 0x0332, "sound in the earbuds"),
    never(Protocol::EarfunGaia, 0x0336, "factory reset"),
    never(Protocol::EarfunGaia, 0x0351, "switches the earbuds off, and the player's keys"),
    never(Protocol::EarfunGaia, 0x0353, "volume limit"),
    never(Protocol::EarfunGaia, 0x0357, "plays on another phone"),
    never(Protocol::EarfunGaia, 0x0358, "names of the paired phones"),
    never(Protocol::EarfunGaia, 0x0359, "serial number"),
    never(Protocol::Earfun, 0x1000, "factory reset"),
    never(Protocol::Earfun, 0x2015, "renames the earbuds"),
    never(Protocol::Earfun, 0x2025, "switches the earbuds off, and the player's keys"),
    never(Protocol::Earfun, 0x2055, "sound in the earbuds"),
    never(Protocol::Earfun, 0x2105, "codecs: restarts the earbuds"),
    never(Protocol::Earfun, 0x2115, "voice prompt language: restarts some models"),
    never(Protocol::Earfun, 0x2150, "names and addresses of the paired devices"),
    never(Protocol::Earfun, 0x2165, "connects another device"),
    never(Protocol::Earfun, 0x2175, "disconnects a device"),
    never(Protocol::Earfun, 0x2185, "pairs a new device"),
    never(Protocol::Earfun, 0x2325, "volume limit"),
    never(Protocol::OneMore, 0x0038, "music on the earbuds"),
    never(Protocol::OneMore, 0x0039, "music on the earbuds"),
    never(Protocol::OneMore, 0x003A, "music on the earbuds"),
    never(Protocol::OneMore, 0x0049, "deletes music on the earbuds"),
    never(Protocol::OneMore, 0x004C, "volume"),
    never(Protocol::OneMore, 0x004F, "a licence with a serial number"),
    never(Protocol::OneMore, 0x005A, "sound in the earbuds"),
    never(Protocol::OneMore, 0x005B, "starts finding the earbuds"),
    never(Protocol::OneMore, 0x0071, "uploads music"),
    never(Protocol::OneMore, 0x0072, "uploads music"),
    never(Protocol::OneMore, 0x0073, "uploads music"),
    never(Protocol::OneMore, 0x0094, "volume limit"),
    never(Protocol::Moondrop, 0x0201, "the gestures, with a serial number on some models"),
    never(Protocol::Moondrop, 0x0202, "the gestures, with a serial number on some models"),
    never(Protocol::Moondrop, 0x0203, "sets all gestures at once"),
    never(Protocol::Moondrop, 0x0C00, "firmware update"),
    never(Protocol::Moondrop, 0x0C01, "firmware update"),
    never(Protocol::Moondrop, 0x0C02, "firmware update"),
    never(Protocol::Moondrop, 0x1E02, "raises or lowers the output"),
    never(Protocol::Moondrop, 0x2003, "codec: restarts the earbuds"),
    never(Protocol::Moondrop, 0x2004, "codec: restarts the earbuds"),
    never(Protocol::Moondrop, 0x2006, "codec: restarts the earbuds"),
    never(Protocol::Moondrop, 0x2805, "name and address of a phone"),
    never(Protocol::Moondrop, 0x2806, "name and address of a phone"),
    never(Protocol::Moondrop, 0x2807, "disconnects a phone"),
    never(Protocol::Moondrop, 0x2A00, "Bluetooth address"),
    never(Protocol::Moondrop, 0x2A01, "Bluetooth address"),
    never(Protocol::Moondrop, 0x3001, "power"),
    never(Protocol::Moondrop, 0x4401, "sound in an earbud"),
    never(Protocol::Moondrop, 0x4402, "sound in an earbud"),
    never(Protocol::Moondrop, 0x0A06, "writes an equalizer curve"),
    never(Protocol::Moondrop, 0x0A07, "writes an equalizer curve"),
    never(Protocol::Moondrop, 0x0A08, "prepares an equalizer curve"),
    never(Protocol::Motorola, 0x0004, "the serial numbers"),
    never(Protocol::Motorola, 0x0006, "Bluetooth addresses"),
    never(Protocol::Motorola, 0x0007, "renames the earbuds"),
    never(Protocol::Motorola, 0x000F, "pairing keys"),
    never(Protocol::Motorola, 0x0010, "pairing keys"),
    never(Protocol::Motorola, 0x0102, "gestures"),
    never(Protocol::Motorola, 0x0104, "demo mode"),
    never(Protocol::Motorola, 0x0203, "starts a hearing measurement"),
    never(Protocol::Motorola, 0x0206, "ear canal measurement"),
    never(Protocol::Motorola, 0x020C, "volume protection"),
    never(Protocol::Motorola, 0x030D, "codec"),
    never(Protocol::Motorola, 0x0314, "raises the volume"),
    never(Protocol::Motorola, 0x0317, "changes the volume by itself"),
    never(Protocol::Motorola, 0x0400, "fit test: plays a sound in the ear"),
    never(Protocol::Motorola, 0x0405, "sound in the earbuds"),
    never(Protocol::Motorola, 0x0407, "two devices"),
    never(Protocol::Motorola, 0x040B, "LE Audio"),
    never(Protocol::Motorola, 0x0500, "usage record"),
    never(Protocol::Motorola, 0x0502, "usage record"),
    never(Protocol::Motorola, 0x0503, "usage record"),
    never(Protocol::Motorola, 0x0601, "finding by other phones"),
    never(Protocol::Motorola, 0x0700, "log"),
    never(Protocol::Motorola, 0x0701, "log"),
    never(Protocol::Motorola, 0x0A00, "shares the sound with others"),
    never(Protocol::Baseus, 0x01, "asks for everything, with Bluetooth addresses"),
    never(Protocol::Baseus, 0x22, "buttons"),
    never(Protocol::Baseus, 0x31, "writes an equalizer curve, which cannot be read back"),
    never(Protocol::Baseus, 0x75, "codec: drops the link"),
    never(Protocol::Baseus, 0x79, "sleep mode"),
    never(Protocol::Baseus, 0x80, "Bluetooth addresses"),
    never(Protocol::Baseus, 0x94, "volume limit"),
    never(Protocol::Baseus, 0x97, "two devices"),
    never(Protocol::BaseusWrapped, 0x01, "asks for everything, with Bluetooth addresses"),
    never(Protocol::BaseusWrapped, 0x22, "buttons"),
    never(Protocol::BaseusWrapped, 0x31, "writes an equalizer curve, which cannot be read back"),
    never(Protocol::BaseusWrapped, 0x75, "codec: drops the link"),
    never(Protocol::BaseusWrapped, 0x79, "sleep mode"),
    never(Protocol::BaseusWrapped, 0x80, "Bluetooth addresses"),
    never(Protocol::BaseusWrapped, 0x94, "volume limit"),
    never(Protocol::BaseusWrapped, 0x97, "two devices"),
    never(Protocol::Baseus, 0x10, "a sound in the ear"),
    never(Protocol::BaseusWrapped, 0x10, "a sound in the ear"),
    never(Protocol::Baseus, 0x1A, "firmware update"),
    never(Protocol::BaseusWrapped, 0x1A, "firmware update"),
    never(Protocol::Baseus, 0x37, "restores the default controls"),
    never(Protocol::BaseusWrapped, 0x37, "restores the default controls"),
    never(Protocol::Baseus, 0x3C, "starts pairing"),
    never(Protocol::BaseusWrapped, 0x3C, "starts pairing"),
    never(Protocol::Baseus, 0x3D, "connects or forgets another device"),
    never(Protocol::BaseusWrapped, 0x3D, "connects or forgets another device"),
    never(Protocol::Baseus, 0x3E, "names and addresses of other devices"),
    never(Protocol::BaseusWrapped, 0x3E, "names and addresses of other devices"),
    never(Protocol::Baseus, 0x4D, "a hearing profile"),
    never(Protocol::BaseusWrapped, 0x4D, "a hearing profile"),
    never(Protocol::Baseus, 0x7F, "measures the ear"),
    never(Protocol::BaseusWrapped, 0x7F, "measures the ear"),
    never(Protocol::Technics, 0x0001, "provisions the model id"),
    never(Protocol::Technics, 0x0003, "writes the colour"),
    never(Protocol::Technics, 0x0005, "voice prompt language"),
    never(Protocol::Technics, 0x0011, "codec: drops the link"),
    never(Protocol::Technics, 0x001A, "gestures"),
    never(Protocol::Technics, 0x001B, "resets the gestures"),
    never(Protocol::Technics, 0x0029, "erases the log"),
    never(Protocol::Technics, 0x002F, "plays the own voice"),
    never(Protocol::Technics, 0x0030, "stores noise control for good"),
    never(Protocol::Technics, 0x0033, "two devices"),
    never(Protocol::Technics, 0x0039, "adjusts noise cancelling"),
    never(Protocol::Technics, 0x0041, "factory reset"),
    never(Protocol::Technics, 0x0042, "power off"),
    never(Protocol::Technics, 0x0049, "names of the connected devices"),
    never(Protocol::Technics, 0x004A, "demo mode"),
    never(Protocol::Technics, 0x004B, "demo mode"),
    never(Protocol::Technics, 0x004F, "fit test: plays a sound in the ear"),
    never(Protocol::Technics, 0x0050, "fit test"),
    never(Protocol::Technics, 0x0051, "fit test"),
    never(Protocol::Technics, 0x0054, "clears the record of charging faults"),
    never(Protocol::Technics, 0x005A, "LE Audio: clears all pairings"),
    never(Protocol::Technics, 0x005D, "volume limit"),
    never(Protocol::Technics, 0x006B, "pairs another device"),
    never(Protocol::Technics, 0x006D, "registered devices"),
    never(Protocol::Technics, 0x0A01, "writes the memory"),
    never(Protocol::Technics, 0x0A03, "reserves memory"),
    never(Protocol::Technics, 0x1C00, "firmware update"),
    never(Protocol::Technics, 0x1C01, "firmware update"),
    never(Protocol::Technics, 0x2C01, "sound in the earbuds"),
    never(Protocol::Shokz, 0x4006, "test: tunes the sound processing"),
    never(Protocol::Shokz, 0x400A, "test: tunes the noise reduction"),
    never(Protocol::Shokz, 0x4010, "turns two devices off, which can drop the link"),
    never(Protocol::Shokz, 0x4012, "factory reset"),
    never(Protocol::Shokz, 0x4014, "leaves update mode"),
    never(Protocol::Shokz, 0x4021, "rings an earbud: a sound in the ear"),
    never(Protocol::Shokz, 0x4022, "reconnects, used around updates"),
    never(Protocol::Shokz, 0x402F, "handshake of the firmware updater"),
    never(Protocol::Shokz, 0x4030, "handshake of the firmware updater"),
    never(Protocol::Shokz, 0x4057, "plays the ringtone"),
    never(Protocol::Shokz, 0x4061, "diagnostics"),
    never(Protocol::Shokz, 0x4062, "diagnostics"),
    never(Protocol::Shokz, 0x4064, "renames the earbuds"),
    never(Protocol::Shokz, 0x4065, "head tracking calibration"),
    never(Protocol::Shokz, 0x4070, "Wi-Fi, stores a password"),
    never(Protocol::Shokz, 0x4071, "Wi-Fi, stores a password"),
    never(Protocol::Shokz, 0x407F, "deletes music"),
    never(Protocol::Shokz, 0x4080, "deletes music"),
    never(Protocol::Shokz, 0x4090, "erases the storage"),
    never(Protocol::Shokz, 0x40A0, "firmware over Wi-Fi"),
    never(Protocol::Shokz, 0x40A1, "firmware over Wi-Fi"),
    never(Protocol::Shokz, 0x4103, "deletes recordings"),
    never(Protocol::Shokz, 0x4104, "signs in to the maker's AI service"),
    never(Protocol::Haylou, 0x0200, "the name"),
    never(Protocol::Haylou, 0x0900, "the Bluetooth address"),
    never(Protocol::Haylou, 0x0808, "codec: restarts the headphones"),
    never(Protocol::Qcy, 0xFF01, "reset"),
    never(Protocol::Qcy, 0xFF02, "clears the pairings"),
    never(Protocol::Qcy, 0xFF03, "factory reset"),
    never(Protocol::Qcy, 0xFF08, "volume"),
    never(Protocol::Qcy, 0xFF0D, "test mode"),
    never(Protocol::Qcy, 0xFF11, "fit test: plays a sound in the ear"),
    never(Protocol::Qcy, 0xFF14, "power off after a time: 0 switches off at once"),
    never(Protocol::Qcy, 0xFF18, "renames the earbuds"),
    never(Protocol::Qcy, 0xFF1D, "volume of the prompts"),
    never(Protocol::Qcy, 0xFF1E, "takes a photo"),
    never(Protocol::Qcy, 0xFF1F, "power off"),
    never(Protocol::Qcy, 0xFF23, "codec: restarts the earbuds"),
    never(Protocol::Qcy, 0xFF25, "restart"),
    never(Protocol::Qcy, 0xFF26, "resets the gestures"),
    never(Protocol::Qcy, 0xFF34, "pairs the earbuds with each other"),
    never(Protocol::Qcy, 0xFF3E, "clock"),
    never(Protocol::Qcy, 0xFF3F, "alarm"),
    never(Protocol::Qcy, 0xFF45, "hearing test"),
    never(Protocol::Qcy, 0xFF46, "hearing test"),
    never(Protocol::Qcy, 0xFF47, "hearing test"),
    never(Protocol::Qcy, 0xFF4B, "sound in the earbuds"),
    never(Protocol::Qcy, 0xFE4D, "names and addresses of the paired phones"),
    never(Protocol::Qcy, 0xFF4D, "connects or deletes a phone"),
    never(Protocol::Qcy, 0xFE4F, "address of a phone"),
    never(Protocol::Qcy, 0xFF4F, "connects or deletes a phone"),
    never(Protocol::Qcy, 0xFF66, "pairs a new phone"),
    never(Protocol::Qcy, 0xC001, "renames the earbuds"),
    never(Protocol::QcyNew, 0xFF01, "reset"),
    never(Protocol::QcyNew, 0xFF02, "clears the pairings"),
    never(Protocol::QcyNew, 0xFF03, "factory reset"),
    never(Protocol::QcyNew, 0xFF08, "volume"),
    never(Protocol::QcyNew, 0xFF0D, "test mode"),
    never(Protocol::QcyNew, 0xFF11, "fit test: plays a sound in the ear"),
    never(Protocol::QcyNew, 0xFF14, "power off after a time: 0 switches off at once"),
    never(Protocol::QcyNew, 0xFF18, "renames the earbuds"),
    never(Protocol::QcyNew, 0xFF1D, "volume of the prompts"),
    never(Protocol::QcyNew, 0xFF1E, "takes a photo"),
    never(Protocol::QcyNew, 0xFF1F, "power off"),
    never(Protocol::QcyNew, 0xFF23, "codec: restarts the earbuds"),
    never(Protocol::QcyNew, 0xFF25, "restart"),
    never(Protocol::QcyNew, 0xFF26, "resets the gestures"),
    never(Protocol::QcyNew, 0xFF34, "pairs the earbuds with each other"),
    never(Protocol::QcyNew, 0xFF3E, "clock"),
    never(Protocol::QcyNew, 0xFF3F, "alarm"),
    never(Protocol::QcyNew, 0xFF45, "hearing test"),
    never(Protocol::QcyNew, 0xFF46, "hearing test"),
    never(Protocol::QcyNew, 0xFF47, "hearing test"),
    never(Protocol::QcyNew, 0xFF4B, "sound in the earbuds"),
    never(Protocol::QcyNew, 0xFE4D, "names and addresses of the paired phones"),
    never(Protocol::QcyNew, 0xFF4D, "connects or deletes a phone"),
    never(Protocol::QcyNew, 0xFE4F, "address of a phone"),
    never(Protocol::QcyNew, 0xFF4F, "connects or deletes a phone"),
    never(Protocol::QcyNew, 0xFF66, "pairs a new phone"),
    never(Protocol::QcyNew, 0xC001, "renames the earbuds"),
    never(Protocol::Tozo, 0x1010, "switches the earbuds off"),
    never(Protocol::Tozo, 0x0020, "the case's Bluetooth address"),
    never(Protocol::Tozo, 0x0109, "the Bluetooth address"),
    never(Protocol::Tozo, 0x1009, "adjusts a noise cancelling microphone"),
    never(Protocol::Tozo, 0x100A, "adjusts a noise cancelling microphone"),
    never(Protocol::Tozo, 0x1013, "spatial audio: may restart the earbuds, and resets the equalizer"),
    never(Protocol::Tozo, 0x1014, "calibration"),
    never(Protocol::Tozo, 0x1021, "talks to the charging case"),
    never(Protocol::Tozo, 0x1027, "the player's keys"),
    never(Protocol::Tozo, 0x1028, "volume"),
    never(Protocol::Tozo, 0x1029, "codec: restarts the earbuds"),
    never(Protocol::Tozo, 0x102D, "fit test: plays a sound in the ear"),
    never(Protocol::Tozo, 0x102E, "fit test"),
    never(Protocol::Tozo, 0x102C, "posture monitoring"),
    never(Protocol::Pixel2020, 0x0904, "the touch actions, which Google's app writes only as they are"),
    never(Protocol::Pixel2020, 0x0908, "says that the setup is finished"),
    never(Protocol::Pixel2020, 0x090A, "diagnostics"),
    never(Protocol::PixelA, 0x0908, "says that the setup is finished"),
    never(Protocol::PixelA, 0x090A, "diagnostics"),
    never(Protocol::Beats, 0x0008, "restart"),
    never(Protocol::Beats, 0x0154, "factory reset"),
    never(Protocol::Beats, 0x012C, "the name"),
    never(Protocol::Beats, 0x0134, "renames them"),
    never(Protocol::Beats, 0x014E, "the microphone: nobody names its values"),
    never(Protocol::Beats, 0x015A, "noise control: what the headphones then answer is not known"),
    never(Protocol::Beats, 0x0430, "a block with the serial numbers"),
    // The list for these models (PairFree 67877f47 data/jbl/commands.json `airoha.never_send`), and what else of the chip is dangerous.
    never(Protocol::JblChip, 0x1101, "keys: among them power off, pairing and factory reset"),
    never(Protocol::JblChip, 0x0A01, "writes a stored key"),
    never(Protocol::JblChip, 0x0A09, "loads a stored key again"),
    never(Protocol::JblChip, 0x0A0A, "writes the touch controls to the chip"),
    never(Protocol::JblChip, 0x0D01, "passes a command on to the other earbud"),
    never(Protocol::JblChip, 0x0010, "how they were used"),
    never(Protocol::JblChip, 0x0011, "clears how they were used"),
    never(Protocol::JblChip, 0x0016, "how they were used"),
    never(Protocol::JblChip, 0x0030, "pairs a dongle"),
    never(Protocol::JblChip, 0x0031, "switches the dongle"),
    never(Protocol::JblChip, 0x0055, "names and addresses of other devices"),
    never(Protocol::JblChip, 0x0056, "connects another device"),
    never(Protocol::JblChip, 0x0057, "forgets a paired device"),
    never(Protocol::JblChip, 0x0067, "writes the list of paired devices"),
    never(Protocol::JblChip, 0x0083, "the case"),
    never(Protocol::JblChip, 0x0090, "the clock"),
    never(Protocol::JblChip, 0x0093, "passes on commands of another protocol"),
    never(Protocol::JblChip, 0x0094, "writes what the device says of itself"),
    never(Protocol::JblChip, 0x0015, "SafeSound: protects the hearing"),
    never(Protocol::JblChip, 0x0050, "the sound limiter"),
    never(Protocol::JblChip, 0x0063, "a hearing profile"),
    never(Protocol::JblChip, 0x0071, "a hearing profile"),
    never(Protocol::JblChip, 0x0073, "a hearing profile"),
    never(Protocol::JblChip, 0x0076, "Hi-Res: drops the link"),
    never(Protocol::JblChip, 0x0078, "makes the outside louder"),
    never(Protocol::JblChip, 0x2C01, "plays a sound"),
    never(Protocol::JblChip, 0x1C00, "firmware"),
    never(Protocol::JblChip, 0x1C01, "firmware"),
    never(Protocol::JblChip, 0x1C02, "firmware"),
    never(Protocol::JblChip, 0x1C08, "firmware"),
];

/// What the command is for, in our words, if it is one that is sent.
#[must_use]
pub fn name_of(protocol: Protocol, id: u16) -> Option<&'static str> {
    // The OpenMeet2 takes what the OpenMeet does, beside what is its own.
    if protocol == Protocol::ShokzMeet2 {
        return named(protocol, id).or_else(|| named(Protocol::Shokz, id));
    }
    named(protocol, id)
}

fn named(protocol: Protocol, id: u16) -> Option<&'static str> {
    let more = QUESTIONS.iter().chain(MORE_CHANGES);
    more.clone()
        .find(|(p, q, _)| *p == protocol && *q == id)
        .map(|(_, _, name)| *name)
        .or_else(|| {
            let of = |c: &&super::commands::Command| c.protocol == protocol;
            let command = COMMANDS.iter().filter(of);
            command.clone().find(|c| c.read == id).map_or_else(
                || {
                    command
                        .clone()
                        .find(|c| c.write == id)
                        .map(|_| "changes a setting")
                },
                |_| Some("reads a setting"),
            )
        })
}

/// Whose list of what is never sent holds for `protocol`: QCY's items mean the same however they travel.
const fn never_of(protocol: Protocol) -> Protocol {
    match protocol {
        Protocol::QcyItems | Protocol::QcyItemsOld => Protocol::QcyNew,
        Protocol::Soundpeats
        | Protocol::EarfunGaia
        | Protocol::Earfun
        | Protocol::OneMore
        | Protocol::Moondrop
        | Protocol::Motorola
        | Protocol::Baseus
        | Protocol::BaseusWrapped
        | Protocol::Technics
        | Protocol::Haylou
        | Protocol::Qcy
        | Protocol::QcyNew
        | Protocol::Tozo
        | Protocol::Pixel2020
        | Protocol::PixelA
        | Protocol::Beats
        | Protocol::Shokz => protocol,
        Protocol::ShokzMeet2 => Protocol::Shokz,
        Protocol::JblChip
        | Protocol::JblAb155
        | Protocol::JblAb1562
        | Protocol::JblAb158
        | Protocol::TozoAiroha
        | Protocol::SkullcandyRail => Protocol::JblChip,
    }
}

fn encode(protocol: Protocol, ask: &Ask, sequence: u16) -> Result<Vec<u8>, Refused> {
    let never = NEVER_SENT
        .iter()
        .any(|n| n.protocol == never_of(protocol) && n.command == ask.command);
    if never || name_of(protocol, ask.command).is_none() {
        return Err(Refused::Command);
    }
    frame::assemble(protocol, ask.command, &ask.payload, sequence).ok_or(Refused::Command)
}

/// The bytes of a question to `model`. `sequence` counts what was sent on this link, for the makers whose frames have it.
///
/// # Errors
/// [`Refused`].
pub fn ask(model: &Model, ask: &Ask, sequence: u16) -> Result<Vec<u8>, Refused> {
    let opening = super::opening(model).contains(ask) || super::batteries(model).contains(ask);
    let setting = model
        .offers()
        .any(|o| super::question(model.protocol, o.what).as_ref() == Some(ask));
    if !(opening || setting) {
        return Err(Refused::NotOnModel);
    }
    encode(model.protocol, ask, sequence)
}

/// The bytes that change `what` of `model` to `choice`. `last` is the payload that the earbuds last answered with to the
/// question for it.
///
/// # Errors
/// [`Refused`].
pub fn change(
    model: &Model,
    what: What,
    choice: Choice,
    last: Option<&[u8]>,
    sequence: u16,
) -> Result<Vec<u8>, Refused> {
    let offer = model.offer(what).ok_or(Refused::NotOnModel)?;
    if let Some(why) = offer.only_shown {
        return Err(Refused::OnlyShown(why));
    }
    let byte = offer.byte(choice).ok_or(Refused::NotOnModel)?;
    let ask = super::change(model.protocol, offer, byte, last).ok_or(Refused::NotReadYet)?;
    let length = of(model.protocol, what).map(|c| c.length);
    let fits = if model.maker == super::models::Maker::Jbl {
        super::jbl::fits(model.protocol, what, &ask.payload)
    } else {
        length == Some(ask.payload.len())
    };
    if !fits {
        return Err(Refused::Command);
    }
    encode(model.protocol, &ask, sequence)
}

/// The bytes of the equalizer `curve` of the person's own, one frame per band, for a `model` that told the firmware code `code`.
/// The earbuds cannot say how their equalizer is, so nothing is read first and nothing confirms it (rule H2, "Send").
///
/// # Errors
/// [`Refused::NotOnModel`] for a model without one or a curve it does not take, [`Refused::Command`] for a command that is not
/// of the equalizer.
pub fn curve(model: &Model, code: Option<&str>, curve: &Curve) -> Result<Vec<Vec<u8>>, Refused> {
    let spec = eq::spec(model, code).ok_or(Refused::NotOnModel)?;
    let frames = spec.frames(curve).ok_or(Refused::NotOnModel)?;
    frames
        .into_iter()
        .map(|(command, payload)| {
            let never = NEVER_SENT
                .iter()
                .any(|n| n.protocol == never_of(model.protocol) && n.command == command);
            if never || !eq::COMMANDS.contains(&command) {
                return Err(Refused::Command);
            }
            frame::band(model.protocol, command, &payload).ok_or(Refused::Command)
        })
        .collect()
}

/// The question for the equalizer of a model that can say it.
///
/// # Errors
/// [`Refused::NotOnModel`] for a model without one.
pub fn curve_question(model: &Model, sequence: u16) -> Result<Vec<u8>, Refused> {
    let form = readable::form(model).ok_or(Refused::NotOnModel)?;
    own_frame(model, &form.question(), sequence)
}

/// The change of that equalizer to `curve`, built on `last`, the payload the earbuds last answered the question with.
///
/// # Errors
/// [`Refused::NotOnModel`] for a model without one, [`Refused::NotReadYet`] for a curve that cannot be built on `last`.
pub fn curve_change(
    model: &Model,
    curve: &Curve,
    last: &[u8],
    sequence: u16,
) -> Result<Vec<u8>, Refused> {
    let form = readable::form(model).ok_or(Refused::NotOnModel)?;
    let ask = form.change(curve, last).ok_or(Refused::NotReadYet)?;
    own_frame(model, &ask, sequence)
}

/// The change that gives that equalizer the curve of the answer `before` again, byte for byte.
///
/// # Errors
/// [`Refused::NotOnModel`] for a model without one, [`Refused::NotReadYet`] for an answer that is no curve of its range.
pub fn curve_put_back(model: &Model, before: &[u8], sequence: u16) -> Result<Vec<u8>, Refused> {
    let form = readable::form(model).ok_or(Refused::NotOnModel)?;
    let ask = form.put_back(before).ok_or(Refused::NotReadYet)?;
    own_frame(model, &ask, sequence)
}

/// A frame of the equalizer: checked against what is never sent, like every other.
fn own_frame(model: &Model, ask: &Ask, sequence: u16) -> Result<Vec<u8>, Refused> {
    let never = NEVER_SENT
        .iter()
        .any(|n| n.protocol == never_of(model.protocol) && n.command == ask.command);
    if never {
        return Err(Refused::Command);
    }
    frame::assemble(model.protocol, ask.command, &ask.payload, sequence).ok_or(Refused::Command)
}

#[cfg(test)]
mod tests;
