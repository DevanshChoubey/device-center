//! `SteelSeries` mice and keyboards: batteries, and what a few are set to.
//!
//! Every command is output report 0 of 64 bytes on the interface with usage page FFC0; an Apex 3 TKL takes its
//! questions as a feature report of 256 bytes, and an Apex Pro TKL (2023) everything as one of 644 ([`apex`]). An Apex Pro has its own set of commands (`analog.rs`). Which question a model takes
//! and how its answer reads is in [`models`]; what a mouse is set to is in [`settings`], and what its buttons do in
//! [`buttons`]. What cannot be read back, and the command that saves, are in `unread`; a Rival 3 Gen 2 stores its DPI
//! without that.
//!
//! A receiver whose device sleeps sends `40 FF` instead of an answer, and may do so just before the answer, so
//! both are waited for.
//!
//! Layouts and sources: `docs/input-id-audit.md`.

use std::time::Duration;

use super::guard::{Frame, NeverSent, Proof, Purpose, Sent};
use super::{Channel, Conversation, Exchange, Family, Found, Model, Presence};

pub(in crate::input) mod analog;
pub mod apex;
pub mod buttons;
pub mod models;
pub(super) mod screen;
pub mod settings;
pub(super) mod unread;

pub use models::MODELS;
use models::{Layout, Way};

/// The Aerox 9 Wireless `WoW` Edition, by receiver and by cable.
const WOW: [u16; 2] = [0x1874, 0x1876];

/// What is known of the plain model and neither asked nor shown on `model`, as a sentence. steelmc 7f97b20b read the firmware
/// 1.5.2 of the `WoW` Edition (`aerox/README.md` L46, `aerox/src/protocol.rs` L11-L13): the handlers for the report rate and the
/// buttons did not come out the same as those of the plain Aerox 9, so a wrong value could pass for a right one.
#[must_use]
pub fn left_out(model: &Model) -> Option<&'static str> {
    WOW.contains(&model.product).then_some(
        "The polling rate and the buttons are not shown: the firmware of this edition handles them in another way than that of \
         the plain Aerox 9.",
    )
}

/// The length of the report, without its number.
pub const REPORT: usize = 64;

/// The battery, by a receiver.
const BATTERY: u8 = 0xD2;
/// The battery, by cable, and through the base station of the Rival Pro.
const BATTERY_CABLE: u8 = 0x92;
/// The battery of a Rival 3 Wireless. It takes the argument 1, and its answer has no echo.
const BATTERY_PLAIN: u8 = 0xAA;
/// Whether the receiver reaches its device.
const LINK: u8 = 0xBC;
/// The bit of a question. The change of a setting is the same command without it.
const ASKS: u8 = 0x80;
/// The report rate of a Rival 3 Gen 2, and by cable of an Aerox 3 Wireless Gen 2 and an Aerox 9 Wireless.
const RATE: u8 = 0xAB;
/// The DPI stages of these two by cable. For a Rival Pro, its report rates.
const STAGES: u8 = 0xAD;
/// The DPI stages of a Rival Pro.
const STAGES_PRO: u8 = 0xB4;
/// Its sleep time and its click response.
const SLEEP: u8 = 0xA9;
const CLICK: u8 = 0x9C;
/// The sleep time of an Aerox 9 Wireless by its receiver.
const RADIO_SLEEP: u8 = 0xE9;
/// The report rate and the DPI stages of an Aerox 3 Wireless Gen 2 and an Aerox 9 Wireless by their receivers.
const RADIO_RATE: u8 = 0xEB;
const RADIO_STAGES: u8 = 0xED;
/// The brightness of an Aerox 9 Wireless by its receiver.
const AIR_LIGHT: u8 = 0xE3;
/// The DPI stages, report rate and power settings of a Rival 3 Wireless. The answers have no echo.
const PLAIN_STAGES: u8 = 0xA0;
const PLAIN_RATE: u8 = 0x97;
const POWER: u8 = 0xAB;
/// The brightness of an Aerox 9 Wireless by cable, and of an Apex 3 TKL, which is asked with a feature report.
const BRIGHTNESS: u8 = 0xA3;
/// The highest level of an Apex 3 TKL.
const LEVELS: u8 = 16;
/// The length of its feature report.
pub const FEATURE: usize = 256;

/// The first two bytes of what a receiver says while its device is not listening.
const ASLEEP: [u8; 2] = [0x40, 0xFF];
/// Bit 7 of the level byte: charging.
const CHARGING: u8 = 0x80;
/// The highest step, 100 percent.
const FULL: u8 = 21;
/// How often a question is asked; each further time only after a silence.
const SENDS: u8 = 3;
/// The most reports read after one question: the maker's app shares the interface.
const READS: u8 = 8;
/// How long after a command its answer is read. A mouse that gets commands faster than this can hang.
const SETTLE: Duration = Duration::from_millis(50);
/// The longest wait for one report. It is also the pause before the next question.
const LIMIT: Duration = Duration::from_millis(500);

const fn proof(url: &'static str, real: bool) -> Proof {
    Proof { url, real }
}

const fn asks(command: u8, name: &'static str, proofs: [Proof; 2]) -> Sent {
    Sent {
        command: command as u16,
        name,
        purpose: Purpose::Ask,
        proofs,
    }
}

/// A question of [`analog`], by its number in the lists.
const fn asks_own(command: u16, name: &'static str, proofs: [Proof; 2]) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Ask,
        proofs,
    }
}

/// A change of [`analog`]; `of` has the question first.
const fn changes_own(
    [read_back, command]: [u16; 2],
    name: &'static str,
    proofs: [Proof; 2],
) -> Sent {
    Sent {
        purpose: Purpose::Change { read_back },
        ..asks_own(command, name, proofs)
    }
}

/// The change of what `ask` asks for.
const fn changes(ask: u8, name: &'static str, proofs: [Proof; 2]) -> Sent {
    Sent {
        purpose: Purpose::Change {
            read_back: ask as u16,
        },
        ..asks(ask & !ASKS, name, proofs)
    }
}

macro_rules! at {
    ($repository:literal, $at:expr) => {
        concat!("https://github.com/", $repository, "/blob/", $at)
    };
}
macro_rules! steelmc {
    ($at:literal) => {
        at!(
            "milescoviello/steelmc",
            concat!("e957348f3b6a209224a01bd9a6acde4282f95bae/", $at)
        )
    };
}

/// `apex-analog/` of the same project.
macro_rules! analog {
    ($at:literal) => {
        at!(
            "milescoviello/steelmc",
            concat!(
                "c3555bcfa24f039136770b75db4152e506a8bef7/apex-analog/src/",
                $at
            )
        )
    };
}
macro_rules! analog_readme {
    ($line:literal) => {
        at!(
            "milescoviello/steelmc",
            concat!(
                "c3555bcfa24f039136770b75db4152e506a8bef7/apex-analog/README.md?plain=1#L",
                $line
            )
        )
    };
}
macro_rules! rival_5 {
    ($at:literal) => {
        at!(
            "OpenMouse-Project/mouse-protocol",
            concat!(
                "ef29e64d2cacd845c9a312715c67a10ecea59a43/src/steelseries/rival-5.ts",
                $at
            )
        )
    };
}
macro_rules! rivalcfg {
    ($at:literal) => {
        at!("flozz/rivalcfg", $at)
    };
}
macro_rules! ratcommander {
    ($line:literal) => {
        at!(
            "galdorork/ratcommander-linux",
            concat!(
                "2879347435dcfd16ffa63a37002afc7d0a9fc9b3/docs/HARDWARE-RESULTS.md?plain=1#L",
                $line
            )
        )
    };
}
macro_rules! webgg_pro {
    ($line:literal) => {
        at!(
            "ovurrsl/webGG",
            concat!(
                "13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/14-SENSEI-RIVAL-PRO-8K-RE-AND-HANDOFF.md?plain=1#L",
                $line
            )
        )
    };
}
macro_rules! ssgg {
    ($at:literal) => {
        at!(
            "Ven0m0/steelseriesgg-rs",
            concat!("f51f5b89e29154f55d68a32963099ace21b48e1a/", $at)
        )
    };
}
macro_rules! ssmouse {
    ($line:literal) => {
        at!(
            "ViktorPetrov0605/ssmouse",
            concat!(
                "c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L",
                $line
            )
        )
    };
}
/// The firmware of the Rival 3 Gen 2, function by function: official ([`crate::sources`]).
macro_rules! firmware {
    ($line:literal) => {
        at!(
            "MrMati/rival_re",
            concat!(
                "4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/input/decomp.c#L",
                $line
            )
        )
    };
}
/// GG's own definitions of the wired mice: official.
macro_rules! gg {
    ($at:literal) => {
        at!(
            "OpenMouse-Project/mouse-protocol",
            concat!(
                "da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/",
                $at
            )
        )
    };
}
macro_rules! mousework {
    ($line:literal) => {
        at!(
            "mlkonrad/mousework",
            concat!(
                "99d3824e0248481bd42de374ed169538481a7c46/mousework/protocol.py#L",
                $line
            )
        )
    };
}

/// The owner of a Rival Pro who read every one of its settings back.
const PRO: Proof = proof(
    "https://github.com/flozz/rivalcfg/pull/294#issue-6026146568",
    true,
);
/// The owner of an Aerox 9 Wireless who changed every one of its settings by receiver, and read them back.
const AEROX_9: Proof = proof(steelmc!("aerox/README.md?plain=1#L62"), true);

/// Every command we send. Some have a second meaning on another model, and then an entry for each that was seen on a
/// real device. A form that nobody has tried is not here: which model takes it, and from which sources, is in
/// `docs/input-id-audit.md`.
#[rustfmt::skip]
pub static SENT: &[Sent] = &[
    // The keyboards whose keys tell how far they are pressed: handlers in the firmware 4.16.8, each tried on a real one.
    asks_own(analog::KEYS[0], "what the keys do, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L18"), true),
        proof(analog_readme!("447"), true),
    ]),
    changes_own(analog::KEYS, "set what the keys do, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L47"), true),
        proof(analog_readme!("473"), true),
    ]),
    asks_own(analog::DEPTH[0], "how deep the keys must go, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L13"), true),
        proof(analog_readme!("442"), true),
    ]),
    changes_own(analog::DEPTH, "set how deep the keys must go, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L35"), true),
        proof(analog_readme!("465"), true),
    ]),
    asks_own(analog::MODE[0], "rapid trigger, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L14"), true),
        proof(analog_readme!("443"), true),
    ]),
    changes_own(analog::MODE, "set rapid trigger, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L36"), true),
        proof(analog_readme!("466"), true),
    ]),
    asks_own(analog::MOVE[0], "the distance for rapid trigger, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L23"), true),
        proof(analog_readme!("450"), true),
    ]),
    changes_own(analog::MOVE, "set the distance for rapid trigger, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L38"), true),
        proof(analog_readme!("467"), true),
    ]),
    asks_own(analog::START[0], "where a second press starts, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L20"), true),
        proof(analog_readme!("449"), true),
    ]),
    changes_own(analog::START, "set where a second press starts, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L37"), true),
        proof(analog_readme!("427"), true),
    ]),
    asks_own(analog::GUARD[0], "the guard against slips, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L26"), true),
        proof(analog_readme!("452"), true),
    ]),
    changes_own(analog::GUARD, "set the guard against slips, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L41"), true),
        proof(analog_readme!("470"), true),
    ]),
    asks_own(analog::BY[0], "how much deeper a guarded key must go, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L27"), true),
        proof(analog_readme!("453"), true),
    ]),
    // Read in the firmware, and tried by nobody: L426 of the same README.
    changes_own(analog::BY, "set how much deeper a guarded key must go, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L42"), false),
        proof(analog_readme!("471"), false),
    ]),
    asks_own(analog::LASTS[0], "how long a guard lasts, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L28"), true),
        proof(analog_readme!("454"), true),
    ]),
    changes_own(analog::LASTS, "set how long a guard lasts, Apex Pro Gen 3 and Apex Pro", [
        proof(analog!("commands.rs#L43"), false),
        proof(analog_readme!("472"), false),
    ]),
    asks(BATTERY, "battery, by receiver", [
        proof("https://github.com/gort818/aerox3-wireless/blob/aa1020d493bfcb451438a5cd5e00aed249d9bc29/aerox3-wireless.txt#L151", true),
        proof("https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wireless.py#L7-L34", false),
    ]),
    asks(BATTERY_CABLE, "battery, by cable", [
        proof("https://github.com/GUHPY/OpenGG/blob/620f4b3a5de4f16e48c31a0ee428a2683463df42/docs/protocol.md?plain=1#L25", true),
        proof("https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox3_wireless_wired.py#L165-L171", false),
    ]),
    asks(BATTERY_PLAIN, "battery, Rival 3 Wireless", [
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L239", true),
        proof("https://github.com/flozz/rivalcfg/blob/189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_wireless.py#L71-L77", false),
    ]),
    asks(LINK, "whether the receiver reaches its device", [
        proof("https://github.com/GUHPY/OpenGG/blob/620f4b3a5de4f16e48c31a0ee428a2683463df42/docs/protocol.md?plain=1#L11", true),
        proof("https://github.com/milescoviello/steelmc/blob/e957348f3b6a209224a01bd9a6acde4282f95bae/aerox/src/protocol.rs#L90", true),
    ]),
    asks(RATE, "report rate, Rival 3 Gen 2", [
        proof("https://github.com/Ven0m0/steelseriesgg-rs/blob/117e08f1ff758ba71a5423d2728b2e9e9db480e1/src/devices/hid_reports.rs#L2809-L2815", true),
        proof("https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/AGENTS.md?plain=1#L26", false),
    ]),
    changes(RATE, "set the report rate, Rival 3 Gen 2", [
        proof("https://github.com/Ven0m0/steelseriesgg-rs/blob/117e08f1ff758ba71a5423d2728b2e9e9db480e1/src/devices/hid_reports.rs#L2728-L2733", true),
        proof("https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/input/decomp.c#L3336-L3342", false),
    ]),
    asks(STAGES, "DPI stages, Aerox 3 Wireless Gen 2 by cable", [
        proof("https://github.com/flozz/rivalcfg/issues/276#issuecomment-7663164931", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L158-L163", false),
    ]),
    asks(STAGES, "report rates, Rival Pro", [
        proof("https://github.com/flozz/rivalcfg/pull/294#issue-6026146568", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L205-L210", false),
    ]),
    asks(STAGES_PRO, "DPI stages, Rival Pro", [
        proof("https://github.com/flozz/rivalcfg/pull/294#issue-6026146568", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L195-L202", false),
    ]),
    asks(RATE, "report rate, Aerox 3 Wireless Gen 2 by cable", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L41", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L166-L168", false),
    ]),
    asks(RADIO_RATE, "report rate, Aerox 3 Wireless Gen 2 by receiver", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L45", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L166-L168", false),
    ]),
    changes(RADIO_RATE, "set the report rate, Aerox 3 Wireless Gen 2", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L45", true),
        proof("https://github.com/milescoviello/steelmc/blob/e957348f3b6a209224a01bd9a6acde4282f95bae/devices/families/extras.json#L1676-L1715", false),
    ]),
    asks(RADIO_STAGES, "DPI stages, Aerox 3 Wireless Gen 2 by receiver", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L43", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L158-L163", false),
    ]),
    changes(RADIO_STAGES, "set the DPI stages, Aerox 3 Wireless Gen 2", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L43-L44", true),
        proof("https://github.com/flozz/rivalcfg/issues/276#issuecomment-7663164931", true),
    ]),
    asks(PLAIN_STAGES, "DPI stages, Rival 3 Wireless", [
        proof("https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L526-L531", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L240", false),
    ]),
    asks(PLAIN_RATE, "report rate, Rival 3 Wireless", [
        proof("https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L532-L533", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L242", false),
    ]),
    asks(POWER, "power settings, Rival 3 Wireless", [
        proof("https://github.com/ViktorPetrov0605/ssmouse/blob/c515a307ac26e309672bd1be02a3a7ad397653f8/src/protocol.rs#L537-L545", true),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L243", false),
    ]),
    asks(BRIGHTNESS, "brightness, Apex 3 TKL", [
        proof("https://github.com/hex-dump/perihub/blob/b8d47ad7ea0039e21ac43eda7b99e9fbeb8206ed/crates/perihub-core/src/apex/mod.rs#L228-L234", true),
        proof("https://github.com/gorkemgun/apex-3-tkl/blob/2246f1c30e7ba0baf4ef399daff8637cabd432bb/apex3_tkl/updater.py#L53", true),
    ]),
    changes(BRIGHTNESS, "set the brightness, Apex 3 TKL", [
        proof("https://github.com/hex-dump/perihub/blob/b8d47ad7ea0039e21ac43eda7b99e9fbeb8206ed/crates/perihub-core/src/apex/mod.rs#L154-L157", true),
        proof("https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/a4d6ce27d8c031390cefa133e18d0257e3b898f2/Controllers/SteelSeriesController/SteelSeriesApex8ZoneController/SteelSeriesApex8ZoneController.h#L81-L92", true),
    ]),
    changes(STAGES, "set the DPI stages, Aerox 3 Wireless Gen 2 by cable", [
        proof("https://github.com/flozz/rivalcfg/issues/276#issuecomment-7663164931", true),
        proof("https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/aerox-3-wireless-gen2.ts#L31-L40", false),
    ]),
    asks(RADIO_STAGES, "DPI stages, Aerox 9 Wireless by receiver", [
        AEROX_9,
        proof(ratcommander!("37"), true),
    ]),
    changes(RADIO_STAGES, "set the DPI stages, Aerox 9 Wireless by receiver", [
        AEROX_9,
        proof(ratcommander!("41"), true),
    ]),
    asks(STAGES, "DPI stages, Aerox 9 Wireless by cable", [
        proof(ratcommander!("14"), true),
        proof(steelmc!("aerox/src/protocol.rs#L99"), false),
    ]),
    changes(STAGES, "set the DPI stages, Aerox 9 Wireless by cable", [
        proof(ratcommander!("16"), true),
        proof(rivalcfg!("189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox9_wireless_wired.py#L25-L37"), false),
    ]),
    asks(RADIO_RATE, "report rate, Aerox 9 Wireless by receiver", [
        AEROX_9,
        proof(ratcommander!("42"), true),
    ]),
    changes(RADIO_RATE, "set the report rate, Aerox 9 Wireless by receiver", [
        AEROX_9,
        proof(ratcommander!("42"), true),
    ]),
    asks(RATE, "report rate, Aerox 9 Wireless by cable", [
        proof(ratcommander!("14"), true),
        proof(steelmc!("aerox/src/protocol.rs#L98"), false),
    ]),
    changes(RATE, "set the report rate, Aerox 9 Wireless by cable", [
        proof(ratcommander!("16"), true),
        proof(rivalcfg!("189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox9_wireless_wired.py#L38-L52"), false),
    ]),
    asks(AIR_LIGHT, "light settings, Aerox 9 Wireless by receiver", [
        AEROX_9,
        proof(ratcommander!("37"), true),
    ]),
    changes(AIR_LIGHT, "set the light settings, Aerox 9 Wireless by receiver", [
        AEROX_9,
        proof(rivalcfg!("2749a16ba3729cf5e6ed9bb1697a9ae9a5a5122c/rivalcfg/devices/aerox5_wireless_wired.py#L6-L13"), true),
    ]),
    asks(BRIGHTNESS, "light settings, Aerox 9 Wireless by cable", [
        proof(ratcommander!("14"), true),
        proof(steelmc!("aerox/src/protocol.rs#L93"), false),
    ]),
    changes(BRIGHTNESS, "set the light settings, Aerox 9 Wireless by cable", [
        proof(ratcommander!("16"), true),
        proof(rivalcfg!("2749a16ba3729cf5e6ed9bb1697a9ae9a5a5122c/rivalcfg/devices/aerox5_wireless_wired.py#L6-L13"), true),
    ]),
    changes(STAGES_PRO, "set the DPI stages, Rival Pro", [PRO, proof(webgg_pro!("113"), false)]),
    changes(STAGES, "set the report rates, Rival Pro", [PRO, proof(webgg_pro!("114"), false)]),
    asks(SLEEP, "sleep time, Rival Pro", [PRO, proof(webgg_pro!("105"), false)]),
    changes(SLEEP, "set the sleep time, Rival Pro", [PRO, proof(webgg_pro!("121"), false)]),
    asks(CLICK, "click response, Rival Pro", [PRO, proof(webgg_pro!("107"), false)]),
    changes(CLICK, "set the click response, Rival Pro", [PRO, proof(webgg_pro!("123"), false)]),
    changes(PLAIN_STAGES, "set the DPI stages, Rival 3 Wireless", [
        proof(ssmouse!("462-L482"), true),
        proof(mousework!("144-L149"), true),
    ]),
    changes(PLAIN_RATE, "set the report rate, Rival 3 Wireless", [
        proof(ssmouse!("455-L459"), true),
        proof(mousework!("196-L199"), true),
    ]),
    changes(POWER, "set the sleep time, Rival 3 Wireless", [
        proof(ssmouse!("484-L489"), true),
        proof(mousework!("221-L226"), true),
    ]),
    asks(buttons::GET_RADIO, "buttons, Aerox 9 Wireless by receiver", [
        AEROX_9,
        proof(ratcommander!("37"), true),
    ]),
    changes(buttons::GET_RADIO, "set the buttons, Aerox 9 Wireless by receiver", [
        AEROX_9,
        proof(ratcommander!("39-L40"), true),
    ]),
    asks(buttons::GET, "buttons, Aerox 9 Wireless by cable", [
        proof(ratcommander!("14"), true),
        proof(steelmc!("aerox/src/protocol.rs#L97"), false),
    ]),
    changes(buttons::GET, "set the buttons, Aerox 9 Wireless by cable", [
        proof(ratcommander!("17"), true),
        proof(rivalcfg!("4a8f45f1029d68621e264946ffd1101613745ba6/rivalcfg/devices/aerox9_wireless_wired.py#L137-L142"), true),
    ]),
    asks(buttons::GET_RADIO, "buttons, Aerox 3 Wireless Gen 2 by receiver", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L42", true),
        proof("https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/aerox-3-wireless-gen2.ts#L49-L52", false),
    ]),
    asks(buttons::GET, "buttons, Aerox 3 Wireless Gen 2 by cable", [
        proof("https://github.com/ovurrsl/webGG/blob/13441a9aa3d15544cd59d216fbed2c9c90cb8e31/docs/05-PHASE0-WINDOWS-VERIFICATION-PLAN.md?plain=1#L42", true),
        proof("https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/aerox-3-wireless-gen2.ts#L49-L52", false),
    ]),
    asks(apex::GET, "keys, Apex Pro TKL (2023)", [
        proof(ssgg!(".claude/rules/experimental-protocol.md?plain=1#L52"), true),
        proof("https://github.com/PashOK7/HallJoy/blob/753f88f8b764c473a428102492383f0e0447c295/src/HallJoyProject/HallJoy/steelseries_apex_gen3_protocol.h#L43-L47", false),
    ]),
    changes(apex::GET, "set the keys, Apex Pro TKL (2023)", [
        proof(ssgg!(".claude/rules/experimental-protocol.md?plain=1#L51"), true),
        proof("https://github.com/Kaan88/mdapex/blob/2d194462407ed979b3a98217c71b27b465b076fd/REVIEW.md?plain=1#L90-L92", false),
    ]),
    asks(RADIO_SLEEP, "sleep time, Aerox 9 Wireless by receiver", [
        proof(at!("milescoviello/steelmc", "7f97b20bdce95308930b836028ea13f3077b7f46/aerox/src/device.rs#L324-L327"), true),
        proof(at!("milescoviello/steelmc", "7f97b20bdce95308930b836028ea13f3077b7f46/aerox/src/protocol.rs#L96"), true),
    ]),
    changes(RADIO_SLEEP, "set the sleep time, Aerox 9 Wireless by receiver", [
        proof(at!("milescoviello/steelmc", "7f97b20bdce95308930b836028ea13f3077b7f46/aerox/src/device.rs#L389-L395"), true),
        proof(rivalcfg!("189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/aerox9_wireless_wired.py#L89-L100"), false),
    ]),
    // Rival 3 Gen 2: its firmware, the handler of a command and the table with its number. The commands are those of the Rival Pro and others, with its own layout.
    asks(STAGES_PRO, "DPI stages, Rival 3 Gen 2", [
        proof(firmware!("3543-L3565"), false),
        proof("https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/AGENTS.md?plain=1#L33", false),
    ]),
    changes(STAGES_PRO, "set the DPI stages, Rival 3 Gen 2", [
        proof(gg!("rival-3-v2.ts#L139-L159"), false),
        proof(firmware!("3568-L3606"), false),
    ]),
    asks(BRIGHTNESS, "brightness, Rival 3 Gen 2", [
        proof(firmware!("3655-L3660"), false),
        proof("https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/AGENTS.md?plain=1#L21", false),
    ]),
    changes(BRIGHTNESS, "set the brightness, Rival 3 Gen 2", [
        proof(firmware!("3663-L3669"), false),
        proof(rivalcfg!("189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/rival3_gen2.py#L86-L96"), false),
    ]),
    asks(buttons::GET, "buttons, Rival 3 Gen 2", [
        proof(firmware!("3391-L3398"), false),
        proof("https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/AGENTS.md?plain=1#L25", false),
    ]),
    changes(buttons::GET, "set the buttons, Rival 3 Gen 2", [
        proof(gg!("rival-3-v2.ts#L198-L291"), false),
        proof(firmware!("3401-L3407"), false),
    ]),
    asks(RATE, "report rate, Rival 5", [
        proof(rival_5!("#L31"), false),
        proof(rival_5!("#L67-L68"), false),
    ]),
    changes(RATE, "set the report rate, Rival 5", [
        proof(rival_5!("#L77-L82"), false),
        proof(at!("milescoviello/steelmc", "c3555bcfa24f039136770b75db4152e506a8bef7/devices/families/mice.json#L6923"), false),
    ]),
    asks(RATE, "report rate, Prime Mini", [
        proof(gg!("prime-mini.ts#L27-L28"), false),
        proof("https://github.com/mlkonrad/mousework/blob/99d3824e0248481bd42de374ed169538481a7c46/mousework/probe.py#L322", false),
    ]),
    changes(RATE, "set the report rate, Prime Mini", [
        proof(gg!("prime-mini.ts#L74-L79"), false),
        proof(rivalcfg!("189ff05f4022d58b9bac5cf388ad4a4b4892fc7f/rivalcfg/devices/prime_mini.py#L30-L44"), false),
    ]),
    asks(buttons::GET, "buttons, Rival Pro", [PRO, proof(webgg_pro!("99"), false)]),
    changes(buttons::GET, "set the buttons, Rival Pro", [PRO, proof(webgg_pro!("115"), false)]),
];

const fn never(command: u8, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent {
        command: command as u16,
        name,
        why,
    }
}

const PAIRS: &str = "it can cut the mouse off from its receiver";
const UNNEEDED: &str = "nothing here needs it";

/// What must never be sent. The three commands that save (`09`, `11`, `51`) were on it until 2026-12-26. The owner opened them that day
/// ("Build all three"), after a change and by a click of the person only: [`crate::input::unread`]. Only [`SENT`] is let through; this names the commands that would do harm.
pub static NEVER_SENT: &[NeverSent] = &[
    never(0x01, "pair again", PAIRS),
    never(0x71, "pairing", PAIRS),
    never(0x73, "pairing", PAIRS),
    never(0x1B, "factory reset", "it erases what the person set"),
    never(0x41, "restart the receiver", UNNEEDED),
    never(
        0x91,
        "restore defaults",
        "it wipes what the person set and writes the mouse's memory",
    ),
    never(
        0xD1,
        "restore defaults",
        "it wipes what the person set and writes the mouse's memory",
    ),
    never(
        0xFD,
        "factory reset, Rival Pro",
        "it erases what the person set",
    ),
    never(0x90, "firmware version, by cable", UNNEEDED),
    never(0xD0, "firmware version, by receiver", UNNEEDED),
    // Of an Apex Pro TKL: `38` and `83` (`Ven0m0/steelseriesgg-rs` 15572915, `docs/development/gg-keyboard-apis.md`, `oled_display`).
    NeverSent {
        command: STORES_PICTURE,
        name: "store a picture for the screen",
        why: "it writes over the picture that is stored in the keyboard",
    },
];

/// Two bytes, so no command of one byte is meant.
const STORES_PICTURE: u16 = 0x3883;

/// The report that starts with `bytes`, with its number in front.
fn packet(bytes: &[u8]) -> Vec<u8> {
    let mut report = vec![0];
    report.extend_from_slice(bytes);
    report.resize(REPORT + 1, 0);
    report
}

/// The question of `command` to a device on `channel`.
fn question(channel: Channel, command: u8) -> Vec<u8> {
    match (channel, command) {
        (Channel::Feature(apex::LENGTH), apex::GET) => apex::question(apex::ONE),
        (Channel::Both { feature, .. } | Channel::Feature(feature), _) => {
            let mut report = vec![command];
            report.resize(feature, 0);
            report
        }
        (Channel::Interrupt { .. }, BATTERY_PLAIN) => packet(&[command, 1]),
        (Channel::Interrupt { .. }, _) => packet(&[command]),
        // No model of this family numbers its feature reports.
        (Channel::Numbered(_) | Channel::Commands { .. } | Channel::Fetched { .. }, _) => {
            Vec::new()
        }
    }
}

/// The command of `bytes`, when it is exactly a report we build. Only the brightness of a keyboard is asked for with
/// a feature report, which has no number in front.
#[must_use]
pub fn command_of(bytes: &[u8]) -> Option<u16> {
    let (command, built) = match bytes {
        [BRIGHTNESS, rest @ ..] => {
            let whole = bytes.len() == FEATURE && rest.iter().all(|b| *b == 0);
            (BRIGHTNESS, whole)
        }
        [command @ (apex::GET | apex::SET), ..] => (*command, apex::fits(bytes)),
        [0, command @ (buttons::GET | buttons::GET_RADIO), ..] => (*command, buttons::fits(bytes)),
        [0, command, ..] if command & ASKS != 0 => (*command, bytes == packet(&[*command])),
        [0, command, ..] => (*command, settings::is_change(bytes) || buttons::fits(bytes)),
        _ => return None,
    };
    let listed = SENT.iter().any(|s| s.command == u16::from(command));
    (listed && built).then_some(u16::from(command))
}

/// The command of `bytes`, when it is a change that only `product` takes.
pub(super) fn own_of(product: u16, bytes: &[u8]) -> Option<u16> {
    if analog::of(product).is_some() {
        return analog::command_of(bytes);
    }
    settings::own_of(product, bytes).map(u16::from)
}

/// Whether nothing is asked to see that `model` is there.
pub(super) fn is_silent(model: &Model) -> bool {
    models::way(model).layout == Layout::NotAsked
}

/// Whether no source shows if the keys that its buttons press come over the interface with its settings: that of a Rival 5 is the first one, where the mouse
/// itself is (`OpenRGB` 04aeccb4 `SteelSeriesControllerDetect.cpp` L514).
pub(super) fn keys_not_known(model: &Model) -> bool {
    model.interface == 0
}

/// The keyboards with magnetic keys. One question gives the depth of every key now: `D7` on 1610, 1614 and 1640, `F3 50` on 1642, and `A2` on the
/// 1626 (`PashOK7/HallJoy` 753f88f8). A reader of the firmware 1.19.7 of the 1628 found none. Of the others nobody has looked, so it is taken as possible.
const MAGNETIC: &[u16] = &[
    0x1610, 0x1614, 0x1624, 0x1626, 0x1628, 0x1630, 0x1632, 0x1640, 0x1642, 0x1644, 0x1646,
];
/// Those of them that a rule of version 0.1.31 or older opened.
const RELEASED: &[u16] = &[0x1624, 0x1628, 0x1644, 0x1646];

/// Whether `model` has magnetic keys.
pub(super) fn is_magnetic(model: &Model) -> bool {
    MAGNETIC.contains(&model.product)
}

/// Whether a release came with a rule for this keyboard before it was known what can be asked there.
pub(super) fn rule_was_released(model: &Model) -> bool {
    RELEASED.contains(&model.product)
}

/// Whether `model` has a battery.
#[must_use]
pub fn has_battery(model: &Model) -> bool {
    match models::way(model).layout {
        Layout::NoBattery | Layout::Keys | Layout::NotAsked => false,
        Layout::Steps { .. } | Layout::Status | Layout::Percent => true,
    }
}

/// An answer without its number, 0, when it has one; `None` when it is not one of ours.
fn body(channel: Channel, report: &[u8]) -> Option<&[u8]> {
    match channel {
        Channel::Feature(length)
        | Channel::Both {
            feature: length, ..
        } => (report.len() == length).then_some(report),
        Channel::Interrupt { .. } => match report.split_first() {
            Some((0, body)) if body.len() == REPORT => Some(body),
            Some(_) | None => None,
        },
        Channel::Numbered(_) | Channel::Commands { .. } | Channel::Fetched { .. } => None,
    }
}

/// What a device said of its battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    presence: Presence,
    percent: Option<u8>,
    charging: Option<bool>,
}

impl Said {
    const fn only(presence: Presence) -> Self {
        Self {
            presence,
            percent: None,
            charging: None,
        }
    }

    const fn level(percent: Option<u8>) -> Self {
        Self {
            presence: Presence::On,
            percent,
            charging: None,
        }
    }
}

/// A percentage. 0 is also what an empty answer says, so it is no level.
fn percent(byte: u8) -> Option<u8> {
    (1..=100).contains(&byte).then_some(byte)
}

/// What a level byte in steps of 5 percent says.
fn steps(byte: u8, charging: bool) -> Said {
    let mut said = match byte & !CHARGING {
        // Said to mean off or asleep, so it is not an empty battery.
        0 => return Said::only(Presence::NoAnswer),
        step @ 1..=FULL => Said::level(step.checked_sub(1).and_then(|s| s.checked_mul(5))),
        // Outside the steps: it answered, and its level is not known.
        _ => Said::level(None),
    };
    if charging && said.percent.is_some() {
        said.charging = Some(byte & CHARGING != 0);
    }
    said
}

/// The battery in the answer to `way`; `None` when it is something else.
fn battery(way: &Way, body: &[u8]) -> Option<Said> {
    let echo = body.first() == Some(&way.ask);
    match (way.layout, body) {
        (Layout::Steps { charging }, [_, level, ..]) if echo => Some(steps(*level, charging)),
        (Layout::Status, [_, status, level, ..]) if echo => Some(Said::level(
            percent(*level).filter(|_| *status <= way.highest_status),
        )),
        // Without an echo, only an answer that is nothing but a level is taken for one.
        (Layout::Percent, [level, 0, 0 | 1, rest @ ..]) if rest.iter().all(|b| *b == 0) => {
            percent(*level).map(|p| Said::level(Some(p)))
        }
        (Layout::NoBattery, [_, code, ..]) if echo => {
            settings::says(way.ask, *code).then_some(Said::level(None))
        }
        (Layout::Keys, _) => apex::answer(apex::ONE, body).map(|_| Said::level(None)),
        (
            Layout::Steps { .. }
            | Layout::Status
            | Layout::Percent
            | Layout::NoBattery
            | Layout::NotAsked,
            _,
        ) => None,
    }
}

/// Asks for the battery; of a mouse without one, whether it is there.
#[derive(Debug)]
pub struct Battery {
    model: &'static Model,
    way: &'static Way,
    /// Whether the receiver must first say that it reaches its device: it may answer for one that is off.
    link: bool,
    sends: u8,
    reads: u8,
    /// Whether the last question is still waited for.
    waiting: bool,
    asleep: bool,
    /// A level without an echo, which a second answer must repeat.
    once: Option<Said>,
    /// Set when the conversation is over.
    end: Option<Said>,
}

impl Battery {
    pub(super) fn new(model: &'static Model) -> Self {
        let way = models::way(model);
        Self {
            model,
            way,
            link: way.link,
            sends: 0,
            reads: 0,
            waiting: false,
            asleep: false,
            once: None,
            end: (way.layout == Layout::NotAsked).then_some(Said::level(None)),
        }
    }

    /// What is known when no answer comes any more.
    fn without_answer(&self) -> Said {
        Said::only(if self.asleep {
            Presence::Off
        } else {
            Presence::NoAnswer
        })
    }

    /// Takes in one report, when it is an answer.
    fn take(&mut self, body: &[u8]) -> bool {
        if body.starts_with(&ASLEEP) {
            self.asleep = true;
            return false;
        }
        if self.link {
            match body {
                [LINK, 0, ..] => self.end = Some(Said::only(Presence::Off)),
                [LINK, 1, ..] => {
                    (self.link, self.sends, self.waiting) = (false, 0, false);
                }
                _ => return false,
            }
            return true;
        }
        let Some(said) = battery(self.way, body) else {
            return false;
        };
        if self.way.layout == Layout::Percent && self.once != Some(said) && self.sends < SENDS {
            (self.once, self.waiting) = (Some(said), false);
        } else if self.way.layout == Layout::Percent && self.once != Some(said) {
            // No two answers in a row were the same: another program's may be among them.
            self.end = Some(Said::level(None));
        } else {
            self.end = Some(said);
        }
        true
    }
}

impl Conversation for Battery {
    fn next(&mut self) -> Option<Exchange> {
        if self.end.is_some() {
            return None;
        }
        if self.waiting {
            return Some(Exchange {
                frame: None,
                wait: Duration::ZERO,
                read: true,
            });
        }
        let command = if self.link { LINK } else { self.way.ask };
        let frame = Frame::new(Family::SteelSeries, question(self.model.channel, command)).ok()?;
        self.sends = self.sends.saturating_add(1);
        self.reads = 0;
        self.waiting = true;
        Some(Exchange {
            frame: Some(frame),
            wait: self.model.wait,
            read: true,
        })
    }

    fn answer(&mut self, report: &[u8]) {
        if self.end.is_some() {
            return;
        }
        if report.is_empty() {
            self.waiting = false;
            if self.sends >= SENDS {
                self.end = Some(self.without_answer());
            }
            return;
        }
        self.reads = self.reads.saturating_add(1);
        if body(self.model.channel, report).is_some_and(|b| self.take(b)) {
            return;
        }
        if let Channel::Feature(_) | Channel::Both { .. } = self.model.channel {
            // The answer may just not be there yet, and no other report comes: it is asked again.
            self.waiting = false;
            if self.sends >= SENDS {
                self.end = Some(self.without_answer());
            }
            return;
        }
        // Reports that never stop: asking again at once would not leave the mouse a pause.
        if self.reads >= READS {
            self.end = Some(self.without_answer());
        }
    }

    fn found(&self) -> Vec<Found> {
        let said = self.end.unwrap_or(Said::only(Presence::NoAnswer));
        vec![Found {
            slot: 0,
            kind: self.model.kind,
            name: None,
            presence: said.presence,
            percent: said.percent,
            charging: said.charging,
        }]
    }
}

#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
