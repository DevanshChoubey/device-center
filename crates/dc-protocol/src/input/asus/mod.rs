//! ASUS ROG and TUF mice, by their cable, their own receiver or the ROG Omni receiver.
//!
//! One protocol: a report of 64 bytes goes out and the answer repeats its first bytes. By cable and by a receiver of its own the
//! reports have no number. The Omni receiver carries a mouse and a keyboard: report 1 asks the receiver itself, report 3 goes to the
//! mouse, and the report of the keyboard (2) is never sent. `FF AA` is the answer of a mouse that sleeps, is out of reach, or does not
//! know the question.
//!
//! derived-upstream, facts only: G-Helper `ddece35f` (GPL-3.0) for the models and their questions, libratbag `f77322f9` (MIT) and
//! ratbag-python `cd6146e1` (MIT), which are by one author and count once, `RIGStats` `0cc3106d` (MIT), which reads ASUS Gear Link,
//! `phifogg/squire-gear` `b1062ce2` (MIT), which recorded two mice and Armoury Crate, and `OpenRGB` `04aeccb4` (GPL-2.0-or-later) for the
//! lights. Which model rests on what: `models.rs` and `docs/input-id-audit.md`, "ASUS ROG and TUF".

mod battery;
pub(super) mod buttons;
mod models;
mod report;
pub mod settings;
mod talk;
mod values;

pub use battery::Battery;
pub use models::MODELS;
pub use report::{command_of, is_answer};

use std::time::Duration;

use models::{gear_link, ghelper, openmouse, ratbag, squire};

use super::guard::{NeverSent, Proof, Purpose, Sent};
use super::{Channel, Model, Plug};

/// The reports by cable and by a receiver of its own: without a number.
pub(super) const PLAIN: &[(u8, usize)] = &[(0, LENGTH)];
/// The reports of the Omni receiver that are sent: its own, and those to the mouse.
pub(super) const OMNI: &[(u8, usize)] = &[(RECEIVER, LENGTH - 1), (MOUSE, LENGTH - 1)];
/// That of the ROG `SpeedNova` 8K receiver.
pub(super) const NOVA: &[(u8, usize)] = &[(MOUSE, LENGTH - 1)];
/// The length of a report without a number.
const LENGTH: usize = 64;
/// The number of the reports to the Omni receiver itself.
const RECEIVER: u8 = 1;
/// The number of the reports to the mouse behind a receiver that numbers them.
const MOUSE: u8 = 3;
/// How long an answer is waited for. By the Omni receiver answers took up to 275 ms (`squire-gear`, `omni_chunk_timing`).
pub(super) const LIMIT: Duration = Duration::from_millis(600);

/// Which profile and which stage are used.
pub const PROFILE: u16 = 0x1200;
/// What the buttons do, by group.
pub const BUTTONS: u16 = 0x1205;
/// The light of a zone.
pub const LIGHT: u16 = 0x1203;
/// Resolutions, their colours, and the other settings of the sensor.
pub const SENSOR: u16 = 0x1204;
/// The battery and the time until it sleeps.
pub const POWER: u16 = 0x1207;
/// Whether the Omni receiver has its booster on.
pub const BOOSTER: u16 = 0x7D20;
/// What the Omni receiver carries.
pub const PAIRS: u16 = 0xA000;
/// Changing what one button does.
pub const SET_BUTTON: u16 = 0x5121;
/// Using another profile.
pub const SET_PROFILE: u16 = 0x5002;
/// Storing what was changed.
pub const SAVE: u16 = 0x5003;
/// Changing the light of a zone.
pub const SET_LIGHT: u16 = 0x5128;
/// Changing the time until it sleeps, with everything beside it as it was read.
pub const SET_POWER: u16 = 0x5137;
/// `51 31` with a field: the numbers from here on are ours. The fields 0 to 3 are resolutions, with their colours, where a mouse has
/// four of them. One with two has its rate, its delay and its straight lines in 2, 3 and 4.
pub const FIELD: u16 = 0x3100;

/// Why the settings of `model` are not read, when a sister has them; `None` when they are.
#[must_use]
pub fn left_out(model: &Model) -> Option<&'static str> {
    (model.product == models::SPEEDNOVA).then_some(
        "This receiver comes with two different mice and does not say which one it has, and what they are asked is not the same. \
         With the cable the settings of a ROG Harpe II Ace can be read and changed",
    )
}

/// The Omni receiver, which only the helper program asks on Linux, and why it may: it carries a keyboard, too.
pub const RECEIVERS: &[(u16, u16, &str)] = &[(
    0x0B05,
    models::OMNI_RECEIVER,
    "it can carry a keyboard beside the mouse. That has its reports under the number 2 (`squire-gear` `protocol.json`), and only 1 and 3 \
     are asked for, looked at or let out",
)];

/// Whether `model` can carry a keyboard beside the mouse, on the same interface. No source proves that nothing it types comes there.
#[must_use]
pub fn carries_a_keyboard(model: &Model) -> bool {
    model.product == models::OMNI_RECEIVER
}

/// Whether an input report of `model` with this number is to be dropped without looking at it: only the numbers that are asked for can
/// answer. Where the reports have no number there is only one.
#[must_use]
pub fn is_left_unread(model: &Model, number: u8) -> bool {
    match model.channel {
        Channel::Interrupt { reports, .. } => reports.iter().all(|r| r.0 != 0 && r.0 != number),
        Channel::Feature(_)
        | Channel::Both { .. }
        | Channel::Numbered(_)
        | Channel::Fetched { .. }
        | Channel::Commands { .. } => false,
    }
}

/// Whether `model` has a battery. One behind the Omni receiver always has.
#[must_use]
pub fn has_battery(model: &Model) -> bool {
    model.plug == Plug::Receiver
        || models::traits(model.product).is_some_and(models::Traits::has_battery)
}

/// Whether `model` is known to have a light that can be set.
#[must_use]
pub fn is_lit(model: &Model) -> bool {
    models::traits(model.product).is_some_and(models::Traits::is_lit)
}

const fn sent(
    command: u16,
    name: &'static str,
    purpose: Purpose,
    first: (&'static str, bool),
    second: (&'static str, bool),
) -> Sent {
    Sent {
        command,
        name,
        purpose,
        proofs: [
            Proof {
                url: first.0,
                real: first.1,
            },
            Proof {
                url: second.0,
                real: second.1,
            },
        ],
    }
}

const fn change(read_back: u16) -> Purpose {
    Purpose::Change { read_back }
}

/// What is sent. Beside each is a reading of ASUS Gear Link or G-Helper, and what somebody else sent to a real mouse.
#[rustfmt::skip]
pub const SENT: &[Sent] = &[
    sent(PAIRS, "what the receiver carries", Purpose::Ask, (squire!("protocol.json#L1674"), true), (openmouse!("src/asus/omni.ts#L59"), true)),
    sent(BOOSTER, "booster of the receiver", Purpose::Ask, (gear_link!("L1859"), true), (openmouse!("src/asus/omni.ts#L86"), true)),
    sent(PROFILE, "profile and stage", Purpose::Ask, (squire!("protocol.json#L121"), true), (ratbag!("src/asus.c#L38"), true)),
    sent(POWER, "battery", Purpose::Ask, (gear_link!("L1548"), true), (squire!("protocol.json#L37"), true)),
    sent(SENSOR, "sensor", Purpose::Ask, (squire!("protocol.json#L133"), true), (ratbag!("src/asus.c#L36"), true)),
    sent(BUTTONS, "buttons", Purpose::Ask, (squire!("protocol.json#L235"), true), (ratbag!("src/asus.c#L37"), true)),
    sent(LIGHT, "light", Purpose::Ask, (squire!("protocol.json#L170"), true), (ratbag!("src/asus.c#L35"), true)),
    sent(SET_BUTTON, "set a button", change(BUTTONS), (gear_link!("L1881"), true), (ratbag!("src/asus.c#L41"), true)),
    sent(SET_PROFILE, "use a profile", change(PROFILE), (gear_link!("L1840"), true), (ratbag!("src/asus.c#L42"), true)),
    sent(SAVE, "store", change(PROFILE), (gear_link!("L1840"), true), (squire!("protocol.json#L506"), true)),
    sent(FIELD, "first resolution", change(SENSOR), (gear_link!("L1840"), true), (squire!("protocol.json#L506"), true)),
    sent(FIELD + 1, "second resolution", change(SENSOR), (gear_link!("L1840"), true), (squire!("protocol.json#L506"), true)),
    sent(FIELD + 2, "third resolution, or the rate", change(SENSOR), (gear_link!("L1840"), true), (squire!("protocol.json#L469"), true)),
    sent(FIELD + 3, "fourth resolution, or the delay", change(SENSOR), (gear_link!("L1840"), true), (squire!("protocol.json#L506"), true)),
    sent(FIELD + 4, "rate, or straight lines", change(SENSOR), (gear_link!("L1840"), true), (squire!("protocol.json#L453"), true)),
    sent(FIELD + 5, "button delay", change(SENSOR), (gear_link!("L1840"), true), (ratbag!("src/asus.c#L528"), true)),
    sent(FIELD + 6, "straight lines", change(SENSOR), (gear_link!("L1840"), true), (squire!("protocol.json#L421"), true)),
    sent(FIELD + 9, "stage in use", change(PROFILE), (gear_link!("L1840"), true), (squire!("protocol.json#L485"), true)),
    sent(FIELD + 10, "number of stages", change(PROFILE), (gear_link!("L1840"), true), (squire!("protocol.json#L493"), true)),
    sent(SET_LIGHT, "set the light", change(LIGHT), (ghelper!("AsusMouse.cs#L2067"), true), (squire!("protocol.json#L342"), true)),
    sent(SET_POWER, "set the sleep time", change(POWER), (gear_link!("L1849"), true), (squire!("protocol.json#L407"), true)),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// What must never be sent. A question of `12` that is on neither list is not sent either: asking a ROG keyboard one number after
/// another left it broken for good (`RIGStats` `docs/control-architecture.md`, "Live testing on real hardware").
#[rustfmt::skip]
pub const NEVER_SENT: &[NeverSent] = &[
    never(0x1212, "serial number", "it tells one mouse from every other"),
    never(0x1201, "buttons", "it is what the buttons do right now"),
    never(0x5004, "factory reset", "it clears all profiles"),
    never(0x5122, "rapid fire", "no second source"),
    // ASUS Gear Link calls it `setCalibration`: the height goes with the surface, and one other byte starts a calibration.
    never(0x5135, "height and surface", "calibration"),
    never(0x5136, "surface reset", "calibration"),
    never(0x5142, "light by the computer", "nothing reads it back"),
    never(0xA200, "pairing", "pairing"),
    never(0xA201, "forgetting a device", "pairing"),
    never(0xB000, "restart of the receiver", "it drops every link"),
];

#[cfg(test)]
mod tests;
