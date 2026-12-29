//! Ninjutso mice: the TEN, the TEN AIR and the Sora V3, by their cable or their receiver.
//!
//! One numbered feature report of 15 bytes: a command, how much goes with it, the profile, and up to eight bytes. The answer is fetched in the
//! same way and repeats the command; what it says begins at its ninth byte.
//!
//! derived-upstream, facts only: `Turducken1984/ninjutso-rs` `3865bc40` (GPL-3.0), whose author changed a TEN on Linux and read it back;
//! `OpenMouse-Project/mouse-protocol` `ef29e64d` (AGPL-3.0), `src/ninjutso`, which reads the maker's web app `NinjaForce`; `Nuitfanee/ClickSync`
//! `3a945428` (GPL-2.0), which has a Sora V3; `DrStopor/ninjutso-battery-tray` `4c11f581` (MIT), `docs/hid-protocol.md`, which reads `NinjaForce`
//! 1.0.8 (`getPrf`, `getRepRate`, `getStage` and `getDpi`) and has the answers of a TEN; `luxiaosaki-alt/SoraV3Battery` `dd67cfdc` (no
//! licence), with those of a Sora V3. What is open and what is not: `docs/input-id-audit.md`, "Ninjutso".

mod battery;
mod models;
mod report;
pub mod settings;
mod talk;

pub use battery::Battery;
pub use models::{MODELS, RECEIVERS};
pub use report::{command_of, is_answer};

use super::guard::{NeverSent, Proof, Purpose, Sent};

/// Whether it charges.
pub const CHARGING: u16 = 17;
/// The battery in percent.
pub const BATTERY: u16 = 18;
/// Whether the receiver reaches its mouse.
pub const ONLINE: u16 = 19;
/// The product id of the mouse that the receiver has.
pub const PAIRED: u16 = 167;
/// Which profile is used.
pub const PROFILE: u16 = 16;
/// The resolution of a stage.
pub const DPI: u16 = 4;
/// How often it reports.
pub const RATE: u16 = 6;
/// The height.
pub const LIFT: u16 = 8;
/// Motion sync.
pub const SYNC: u16 = 14;
/// The minutes until it sleeps.
pub const SLEEP: u16 = 25;
/// Which stage is used.
pub const STAGE: u16 = 28;
/// How many stages there are.
pub const COUNT: u16 = 30;

/// The change that belongs to a question has the number before it.
const fn change_of(question: u16) -> u16 {
    question.saturating_sub(1)
}

macro_rules! app {
    ($line:literal) => {
        concat!("https://github.com/OpenMouse-Project/mouse-protocol/blob/ef29e64d2cacd845c9a312715c67a10ecea59a43/src/ninjutso/index.ts#", $line)
    };
}
macro_rules! ten {
    ($line:literal) => {
        concat!("https://github.com/Turducken1984/ninjutso-rs/blob/3865bc40f4ac0689d755853b1dcd099b682d9ea0/src/protocol.rs#", $line)
    };
}

/// `ClickSync`, whose author has a Sora V3 (`README.md` 243: a supported device).
const V3_SLEEP: &str = "https://github.com/Nuitfanee/ClickSync/blob/3a945428b25bf6b2db0e8750f819666caff9cda5/src/protocols/protocol_api_ninjutso.js#L144";

const fn asks(command: u16, name: &'static str, app: &'static str, ten: &'static str) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Ask,
        proofs: [
            Proof {
                url: app,
                real: false,
            },
            Proof {
                url: ten,
                real: true,
            },
        ],
    }
}

const fn sets(question: u16, name: &'static str, app: &'static str, ten: &'static str) -> Sent {
    Sent {
        command: change_of(question),
        purpose: Purpose::Change {
            read_back: question,
        },
        ..asks(question, name, app, ten)
    }
}

/// What is sent. Beside each are the reading of the maker's app and the program whose author has a TEN. These are not two sources: the
/// program has its numbers from that reading, and what counts is that its author sent them to a real TEN. The sleep time was not among
/// what they tried; for that the second is `ClickSync`. What may be changed on which mouse is in `models.rs`, each with what it rests on.
#[rustfmt::skip]
pub const SENT: &[Sent] = &[
    asks(CHARGING, "charging", app!("L44"), ten!("L26")),
    asks(BATTERY, "battery", app!("L45"), ten!("L27")),
    asks(ONLINE, "whether the receiver reaches its mouse", app!("L46"), ten!("L28")),
    asks(PAIRED, "which mouse the receiver has", app!("L66"), ten!("L48")),
    asks(PROFILE, "profile in use", app!("L48"), ten!("L30")),
    asks(DPI, "resolution of a stage", app!("L51"), ten!("L33")),
    asks(RATE, "polling rate", app!("L52"), ten!("L34")),
    asks(LIFT, "height", app!("L53"), ten!("L35")),
    asks(SYNC, "motion sync", app!("L55"), ten!("L37")),
    asks(SLEEP, "sleep time", app!("L60"), V3_SLEEP),
    asks(STAGE, "stage in use", app!("L49"), ten!("L31")),
    asks(COUNT, "number of stages", app!("L50"), ten!("L32")),
    sets(DPI, "set the resolution of a stage", app!("L67"), ten!("L50")),
    sets(STAGE, "use a stage", app!("L68"), ten!("L51")),
    sets(RATE, "set the polling rate", app!("L70"), ten!("L53")),
    sets(LIFT, "set the height", app!("L71"), ten!("L54")),
    sets(SYNC, "turn motion sync on or off", app!("L73"), ten!("L56")),
    sets(SLEEP, "set the sleep time", app!("L78"), V3_SLEEP),
];

const fn never(command: u16, name: &'static str, why: &'static str) -> NeverSent {
    NeverSent { command, name, why }
}

/// What must never be sent. The numbers: `ClickSync` `3a945428`, `src/protocols/protocol_api_ninjutso.js` 130-160.
pub const NEVER_SENT: &[NeverSent] = &[
    never(
        0x01,
        "button",
        "it can take the left button away; not offered yet",
    ),
    never(0x0F, "use a profile", "how many there are is not known"),
    never(0x14, "factory reset", "it erases what the person set"),
    never(0x1A, "pair", "it can cut the mouse off from its receiver"),
    never(0x1D, "number of stages", "nobody is known to have tried it"),
];

#[cfg(test)]
mod tests;
