//! Lamzu mice from the Maya X on, and `WLmouse` mice, by their cable or their receiver.
//!
//! One protocol for both makers: a feature report of 64 bytes without a number, with a target, a length, a class and a command. The
//! answer is fetched in the same way, has a state in front and repeats target, class and command. The interface has nothing else on it.
//!
//! derived-upstream, facts only: `DenzoNL/lamzuctl` `d16e85ae` (MIT), which reads Lamzu's web app Aurora 1.0.40 and tried a Maya X;
//! `ARTJ1/WLMouseHub` `3166992d` (no licence), which reads WL MOUSE HUB 1.0.47 and tried a HUAN; `Creationsss/wl-mouse` `946cc06f`
//! (AGPL-3.0), which has the list of mice of that app as it is; `ak4duy/lamzu-hub-linux` `f0755ac6` (MIT), which tried a Thorn V2 on Linux, and
//! `man1akmn/BeastHub` `b366ffbe` (MIT), which tried a Beast Max. What is open and what is not: `docs/input-id-audit.md`, "Lamzu and
//! `WLmouse`". The first Lamzu mice speak the protocol of [`super::atk`]. The older wireless mice of Glorious answer the question for the
//! battery in the same way; nothing else is asked of them.

mod battery;
pub(super) mod buttons;
mod models;
mod report;
pub mod settings;
mod talk;
mod values;

pub use battery::Battery;
pub use models::{SOURCES, models};
pub use report::command_of;

use models::{ctl, hub};

use super::guard::{NeverSent, Proof, Purpose, Sent};

/// The battery. A number here is the class and the command; reading has bit 7 of the command.
pub const BATTERY: u16 = 0x0083;
/// Which mouse the receiver has.
pub const PAIRED: u16 = 0x008B;
/// Which profile is used.
pub const PROFILE: u16 = 0x0085;
/// How often it reports.
pub const RATE: u16 = 0x0180;
/// The resolutions of the stages.
pub const DPI: u16 = 0x0181;
/// Which stage is used.
pub const STAGE: u16 = 0x0182;
/// Straight lines.
pub const STRAIGHT: u16 = 0x0184;
/// The height.
pub const LIFT: u16 = 0x0188;
/// Motion sync.
pub const SYNC: u16 = 0x0189;
/// Ripple control.
pub const RIPPLE: u16 = 0x018A;
/// Whether the two directions can have resolutions of their own.
pub const SPLIT: u16 = 0x018D;
/// What one button does.
pub const BUTTON: u16 = 0x0380;
/// The delay of the buttons.
pub const DEBOUNCE: u16 = 0x0088;
/// The time until it sleeps.
pub const SLEEP: u16 = 0x0087;
/// The bit that makes a command a question.
pub(super) const ASKS: u16 = 0x80;

const fn asks(command: u16, name: &'static str, first: &'static str, second: &'static str) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: first,
                real: true,
            },
            Proof {
                url: second,
                real: true,
            },
        ],
    }
}

/// The change that belongs to a question.
const fn sets(
    question: u16,
    name: &'static str,
    first: &'static str,
    second: &'static str,
) -> Sent {
    Sent {
        command: question ^ ASKS,
        purpose: Purpose::Change {
            read_back: question,
        },
        ..asks(question, name, first, second)
    }
}

/// What is sent. Beside each are the reading of Lamzu's app and that of `WLmouse`'s.
#[rustfmt::skip]
pub const SENT: &[Sent] = &[
    asks(BATTERY, "battery", ctl!("L403"), hub!("L32")),
    asks(PAIRED, "which mouse the receiver has", ctl!("L410"), hub!("L63")),
    asks(PROFILE, "profile in use", ctl!("L440"), hub!("L33")),
    asks(RATE, "polling rate", ctl!("L480"), hub!("L40")),
    asks(DPI, "resolutions", ctl!("L507"), hub!("L41")),
    asks(STAGE, "stage in use", ctl!("L528"), hub!("L42")),
    asks(STRAIGHT, "straight lines", ctl!("L600"), hub!("L45")),
    asks(LIFT, "height", ctl!("L572"), hub!("L44")),
    asks(SYNC, "motion sync", ctl!("L599"), hub!("L46")),
    asks(RIPPLE, "ripple control", ctl!("L601"), hub!("L47")),
    asks(SPLIT, "whether the directions differ", ctl!("L552"), hub!("L49")),
    asks(DEBOUNCE, "button delay", ctl!("L583"), hub!("L38")),
    asks(SLEEP, "sleep time", ctl!("L623"), hub!("L39")),
    asks(BUTTON, "button", ctl!("L682"), hub!("L57")),
    sets(BUTTON, "set a button", ctl!("L665"), hub!("L57")),
    sets(PROFILE, "use a profile", ctl!("L447"), hub!("L33")),
    sets(RATE, "set the polling rate", ctl!("L485"), hub!("L40")),
    sets(DPI, "set the resolutions", ctl!("L517"), hub!("L41")),
    sets(STAGE, "use a stage", ctl!("L532"), hub!("L42")),
    sets(STRAIGHT, "turn straight lines on or off", ctl!("L600"), hub!("L45")),
    sets(LIFT, "set the height", ctl!("L572"), hub!("L44")),
    sets(SYNC, "turn motion sync on or off", ctl!("L599"), hub!("L46")),
    sets(RIPPLE, "turn ripple control on or off", ctl!("L601"), hub!("L47")),
    sets(DEBOUNCE, "set the button delay", ctl!("L583"), hub!("L38")),
    sets(SLEEP, "set the sleep time", ctl!("L623"), hub!("L39")),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// What must never be sent.
#[rustfmt::skip]
pub const NEVER_SENT: &[NeverSent] = &[
    never(0x0000, "factory reset, or the start of a firmware update", "one command for both"),
    never(0x000D, "profile reset", "it clears a profile"),
    never(0x0010, "ids of the receiver", "it gives the receiver other USB ids"),
    never(0x0082, "serial number", "it can tell one mouse from every other"),
    never(0x010D, "directions of their own", "the app of the maker writes the stages again after it; not offered"),
    never(0x0401, "room for a macro", "macros are left alone"),
    never(0x0402, "deleting a macro", "macros are left alone"),
    never(0x0403, "macro", "macros are left alone"),
    never(0xB001, "erasing the firmware", "firmware"),
    never(0xB002, "writing the firmware", "firmware"),
    never(0xB004, "end of a firmware update", "firmware"),
];

#[cfg(test)]
mod tests;
