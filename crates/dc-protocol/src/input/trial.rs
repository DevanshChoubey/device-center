//! Changes that a person may try on their own device, because the sources leave something open: only one ordinary source
//! describes them, or the sources disagree on a value. Approved by the owner on 2026-12-26 ("Build all three"), as rule H2
//! in `docs/engineering-rules.md` describes it.
//!
//! [`TRIED`] is a list of its own beside what is sent to every device. A report of a trial is made only with a [`Permit`],
//! which holds the bytes of that one report. A permit comes from what the device itself said a moment before.
//!
//! What a device said before ([`Before`]) is kept on the disk by the caller before anything is sent.

use dc_core::input::InputSetting;
use dc_core::input_keys::RapidMove;
use serde::{Deserialize, Serialize};

use super::guard::{Frame, Proof, Refused};
use super::{Exchange, Family, Model, razer, rongyuan};

/// What can be tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trial {
    /// Which number means one fixed colour of the light of a keyboard with a chip of `RongYuan`.
    LightColour,
    /// The brightness of the light at the sides of such a keyboard.
    SideLight,
    /// The brightness of the logo of a Basilisk V3 Pro 35K Phantom Green Edition.
    LogoBrightness,
    /// The effect and colour of that logo.
    LogoLight,
    /// The stored profile that a Naga V2 Pro uses.
    Profile,
    /// The stored profile that a Razer keyboard uses.
    KeyboardProfile,
    /// One value of a Razer mouse or keyboard.
    Value(Value),
    /// Two keys of a keyboard with a chip of `RongYuan`, of which the last one that is pressed wins.
    LastWins,
    /// A key of such a keyboard that types something else when it is only tapped.
    TapHold,
    /// The number that says when a magnetic key of such a keyboard counts as let go.
    LetGo,
    /// The dead zone at the top of the way of such a key.
    Top,
}

/// A value that can be tried. Each has a command of its own that holds nothing else, and one that reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Value {
    /// How the wheel turns, on a mouse whose wheel has three ways.
    WheelModes,
    /// What the lamp of the receiver shows.
    ReceiverLamp,
    /// After how long the light of a keyboard gets darker on its battery.
    DimOnBattery,
    /// How a keyboard tells two presses apart.
    TunedPresses,
    /// What the dial of a keyboard does.
    Dial,
}

impl Value {
    /// Every one of them.
    pub const ALL: [Self; 5] = [
        Self::WheelModes,
        Self::ReceiverLamp,
        Self::DimOnBattery,
        Self::TunedPresses,
        Self::Dial,
    ];
}

/// An entry of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tried {
    /// Which one.
    pub trial: Trial,
    /// The family it is for.
    pub family: Family,
    /// The command that changes it, as in [`super::guard::Sent::command`].
    pub command: u16,
    /// The question for it, where that is on this list alone, too.
    pub question: Option<u16>,
    /// Where it is from: one ordinary source, or those that disagree.
    pub sources: &'static [Proof],
    /// Why it is not certain, for the person who tries it.
    pub unsure: &'static str,
}

const fn told(url: &'static str) -> Proof {
    Proof { url, real: false }
}

const fn seen(url: &'static str) -> Proof {
    Proof { url, real: true }
}

/// Everything that may be tried.
pub static TRIED: &[&Tried] = &[
    &LIGHT_COLOUR,
    &SIDE_LIGHT,
    &LOGO_BRIGHTNESS,
    &LOGO_LIGHT,
    &PROFILE,
    &KEYBOARD_PROFILE,
    &razer::trial::values::WHEEL_MODES,
    &razer::trial::values::RECEIVER_LAMP,
    &razer::trial::values::DIM_ON_BATTERY,
    &razer::trial::values::TUNED_PRESSES,
    &razer::trial::values::DIAL,
    &LAST_WINS,
    &TAP_HOLD,
    &LET_GO,
    &TOP,
];

static LIGHT_COLOUR: Tried = Tried {
    trial: Trial::LightColour,
    family: Family::RongYuan,
    command: 0x07,
    question: None,
    // The driver of a 4211 has 7. The firmware and the maker's app, as sharkfin reads them, have 8 for 4211 and differ from
    // each other for 2268 (its `led-flags.json` and `led-flags.vendor.json`; what the byte is, is in the link). For every other model without a colour here only the maker's app says which.
    sources: &[
        told(
            "https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/1f28144eabf983a4cff4559aea52e68bb4fbb5d7/ui/PROTOCOLLO.md",
        ),
        told(
            "https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L105-L111",
        ),
    ],
    unsure: "On some keyboards the number 7 means one colour and 8 all colours in turn, on others it is the other way round. \
             Which of the two this model uses is not known for certain.",
};

static SIDE_LIGHT: Tried = Tried {
    trial: Trial::SideLight,
    family: Family::RongYuan,
    command: 0x08,
    question: None,
    // All three go back to the maker's app; none says that somebody saw the light follow.
    sources: &[
        told(
            "https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/b9bce32ba9aaeb8e8c4703946f7c5bc980b3deaa/iot_driver_linux/monsgeek-keyboard/src/lib.rs#L484-L502",
        ),
        told(
            "https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/protocol.py#L256-L282",
        ),
        told(
            "https://github.com/dniminenn/sharkfin/blob/5402ec28bce88e0654df9b8ce8e58d5f98764149/docs/PROTOCOL.md?plain=1#L404-L409",
        ),
    ],
    unsure: "How the light at the sides is set was read in the maker's program. Nobody is known to have seen it on a real keyboard.",
};

const MACRAZER: &str = "https://github.com/SorcRR/macrazer/blob/31ff7454f3489a2a3f0cf688d559715559d7a9ab/Sources/MacRazer/RazerDevices.swift#L1080-L1097";
const LOGO_UNSURE: &str = "One program changed the light of the logo on real mice of this model, in two tests of three on the cable. The lists of the others do \
                           not say that it can be changed.";

static LOGO_BRIGHTNESS: Tried = Tried {
    trial: Trial::LogoBrightness,
    family: Family::Razer,
    command: 0x0F04,
    question: None,
    sources: &[seen(MACRAZER)],
    unsure: LOGO_UNSURE,
};

static LOGO_LIGHT: Tried = Tried {
    trial: Trial::LogoLight,
    family: Family::Razer,
    command: 0x0F02,
    question: None,
    sources: &[seen(MACRAZER)],
    unsure: LOGO_UNSURE,
};

static PROFILE: Tried = Tried {
    trial: Trial::Profile,
    family: Family::Razer,
    command: 0x0504,
    question: None,
    sources: &[seen(
        "https://github.com/Bmwascher/razer-naga-companion/blob/7e7f69d857504d02e02ed9c1be2a9b2b0348304f/src/NagaBatteryTray/Hid/RazerProtocol.cs#L319-L325",
    )],
    unsure: "Only one program has chosen another stored profile on this model. It works on other mice of this maker.",
};

static KEYBOARD_PROFILE: Tried = Tried {
    trial: Trial::KeyboardProfile,
    family: Family::Razer,
    command: 0x0504,
    question: None,
    // Seen on a real BlackWidow V3 Pro; that the others have several is from the generated list.
    sources: &[
        seen(
            "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/docs/protocol.md?plain=1#L397-L412",
        ),
        told(
            "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/crates/rzproto/src/catalog/gen/keyboards.rs",
        ),
    ],
    unsure: "Other keyboards of this maker were seen to change to another stored profile this way. Nobody is known to have done it on this model.",
};

const JOBS_UNSURE: &str = "The maker's program sets this in the same way on all keyboards of this kind. Whether this model has it is not known.";
// The maker's app has one class for all of these keyboards; both read it there. The second also has the firmware of three other models.
const JOBS: &[Proof] = &[
    told(
        "https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L371-L401",
    ),
    told(
        "https://github.com/dniminenn/sharkfin/blob/fc754f0994d22b3e0f5fc6e1288776df11272146/docs/PROTOCOL.md?plain=1#L650-L779",
    ),
];

/// What belongs to it (tables 5 and 9, and `0A` for what a tap types) goes with the same conversation, which asks for all of it again
/// (`rongyuan::keymap`).
static LAST_WINS: Tried = Tried {
    trial: Trial::LastWins,
    family: Family::RongYuan,
    command: 0x65,
    question: None,
    sources: JOBS,
    unsure: JOBS_UNSURE,
};

static TAP_HOLD: Tried = Tried {
    trial: Trial::TapHold,
    family: Family::RongYuan,
    command: 0x65,
    question: None,
    sources: JOBS,
    unsure: JOBS_UNSURE,
};

/// `E5` with table 1 reads it. Two readings of the maker's app disagree; the third source stored and read it on a real keyboard and says that its meaning is
/// not known.
static LET_GO: Tried = Tried {
    trial: Trial::LetGo,
    family: Family::RongYuan,
    command: 0x65,
    question: None,
    sources: &[
        // From the bottom.
        told(
            "https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/i18n_sv.py#L102-L107",
        ),
        // From the top, like the depth.
        told(
            "https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L81-L107",
        ),
        seen(
            "https://github.com/inarisound/OpenFun60/blob/3f2e28f18772a079f3850502bc8c3b9a1d90ae24/docs/PROTOCOL.md?plain=1#L75",
        ),
    ],
    unsure: "The number says where a key counts as let go on its way up. The sources disagree on whether it counts from the top or from the bottom.",
};

/// Table FB. The two that read the maker's app agree on its bytes and on the first firmware with it; in the firmware itself one reading found it only on
/// the model 3708.
static TOP: Tried = Tried {
    trial: Trial::Top,
    family: Family::RongYuan,
    command: 0x65,
    question: None,
    sources: &[
        told(
            "https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L50-L75",
        ),
        told(
            "https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L90-L108",
        ),
        told(
            "https://github.com/dniminenn/sharkfin/blob/717b5fc3ddbe73aa04d1ce75c3608d7462f05b56/docs/PROTOCOL.md?plain=1#L686",
        ),
    ],
    unsure: "By a reading of the maker's app, keyboards with newer firmware have it. In the firmware itself it was found on one other model only, and nobody is \
             known to have tried it.",
};

/// Whether the old value goes back also after a yes: the keys of the trial are not those the person wants to have so. The yes opens the
/// setting.
#[must_use]
pub fn always_goes_back(trial: Trial) -> bool {
    match trial {
        Trial::LastWins | Trial::TapHold | Trial::LetGo | Trial::Top => true,
        Trial::LightColour
        | Trial::SideLight
        | Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_) => false,
    }
}

/// The entry of `trial`.
#[must_use]
pub fn tried(trial: Trial) -> &'static Tried {
    match trial {
        Trial::LightColour => &LIGHT_COLOUR,
        Trial::SideLight => &SIDE_LIGHT,
        Trial::LogoBrightness => &LOGO_BRIGHTNESS,
        Trial::LogoLight => &LOGO_LIGHT,
        Trial::Profile => &PROFILE,
        Trial::KeyboardProfile => &KEYBOARD_PROFILE,
        Trial::Value(value) => razer::trial::values::tried(value),
        Trial::LastWins => &LAST_WINS,
        Trial::TapHold => &TAP_HOLD,
        Trial::LetGo => &LET_GO,
        Trial::Top => &TOP,
    }
}

/// What a device said before a trial. With it the old value can be put back, also after the program was started again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    /// What is tried.
    pub trial: Trial,
    /// The number of the model, as the device names it.
    pub model: u32,
    /// Its firmware.
    pub firmware: u16,
    /// The stored profile in use, from 0: the value belongs to it.
    pub profile: u8,
    /// The old value, byte for byte as it was read.
    pub(super) old: Vec<u8>,
}

/// A setting that the person said works on their device. It counts only for this model with this firmware.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    /// What was tried.
    pub trial: Trial,
    /// The number of the model.
    pub model: u32,
    /// Its firmware then.
    pub firmware: u16,
    /// The one of [`ways`] that worked.
    pub way: u8,
    /// What the device used in its place before.
    pub(super) was: u8,
}

impl Before {
    /// The old value as a setting, where it is one that is not shown on the page of the device.
    #[must_use]
    pub fn setting(&self) -> Option<InputSetting> {
        match self.trial {
            Trial::LightColour | Trial::LastWins | Trial::TapHold | Trial::LetGo | Trial::Top => {
                None
            }
            Trial::SideLight => rongyuan::settings::trial::brightness(&self.old),
            Trial::LogoBrightness
            | Trial::LogoLight
            | Trial::Profile
            | Trial::KeyboardProfile
            | Trial::Value(_) => razer::trial::setting(self.trial, &self.old),
        }
    }

    /// The old number for letting go of a key.
    #[must_use]
    pub fn let_go(&self) -> Option<RapidMove> {
        rongyuan::keymap::trial::let_go(self)
    }

    /// The old depth of a key and its old dead zone at the top.
    #[must_use]
    pub fn top(&self) -> Option<(RapidMove, RapidMove)> {
        rongyuan::keymap::trial::top(self)
    }

    /// The old value as it was read, for a report.
    #[must_use]
    pub fn old(&self) -> &[u8] {
        &self.old
    }

    /// The person said that `way` works.
    #[must_use]
    pub fn opened(&self, way: u8) -> Opened {
        Opened {
            trial: self.trial,
            model: self.model,
            firmware: self.firmware,
            way,
            was: match self.trial {
                Trial::LightColour => rongyuan::settings::trial::colours_of(&self.old),
                Trial::SideLight
                | Trial::LogoBrightness
                | Trial::LogoLight
                | Trial::Profile
                | Trial::KeyboardProfile
                | Trial::Value(_)
                | Trial::LastWins
                | Trial::TapHold
                | Trial::LetGo
                | Trial::Top => 0,
            },
        }
    }
}

/// A version of the firmware, as the maker of the device that `trial` is for writes it.
#[must_use]
pub fn version(trial: Trial, firmware: u16) -> String {
    let [major, minor] = firmware.to_be_bytes();
    match trial {
        Trial::LightColour
        | Trial::SideLight
        | Trial::LastWins
        | Trial::TapHold
        | Trial::LetGo
        | Trial::Top => {
            format!("{major:X}.{minor:02X}")
        }
        Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_) => format!("{major}.{minor}"),
    }
}

/// The values that are tried one after the other, the likelier one first.
#[must_use]
pub fn ways(trial: Trial) -> &'static [u8] {
    match trial {
        Trial::LightColour => &[7, 8],
        // There is only one: the next one, or the other one.
        Trial::SideLight
        | Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_)
        | Trial::LastWins
        | Trial::TapHold
        | Trial::LetGo
        | Trial::Top => &[1],
    }
}

/// What is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Send {
    /// One of [`ways`].
    Try(u8),
    /// The old value.
    Back,
}

/// Allows one report, byte for byte. Only a conversation of this module makes one, from what the device said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permit {
    trial: Trial,
    bytes: Vec<u8>,
}

impl Permit {
    pub(super) fn new(trial: Trial, bytes: Vec<u8>) -> Self {
        Self { trial, bytes }
    }

    /// The report it is for.
    ///
    /// # Errors
    /// [`Refused`] when the guard does not take it.
    pub(super) fn frame(self, family: Family) -> Result<Frame, Refused> {
        Frame::trial(family, self.bytes.clone(), &self)
    }

    /// Whether it allows `bytes` with `command` for a device of `family`.
    pub(super) fn allows(&self, family: Family, command: u16, bytes: &[u8]) -> bool {
        let entry = tried(self.trial);
        // Several trials have the same command, each with a table of its own.
        let own =
            family != Family::RongYuan || rongyuan::keymap::trial::is_about(self.trial, bytes);
        let listed = entry.command == command || entry.question == Some(command);
        entry.family == family && listed && self.bytes == bytes && own
    }
}

/// How a conversation about a trial ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heard {
    /// What the device said before anything was sent; `None` when it said nothing usable, or nothing that could be put back.
    pub before: Option<Before>,
    /// The report that was sent. `None`: nothing was changed.
    pub sent: Option<Vec<u8>>,
    /// What the device said when it was asked again, as [`Before::old`].
    pub after: Option<Vec<u8>>,
    /// It has now what was to be sent, whether or not it had to be.
    pub has_it: bool,
    /// Why nothing was sent, when it did answer.
    pub refused: Option<NotSent>,
}

/// Why nothing was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSent {
    /// It is another model, or has another firmware.
    AnotherDevice,
    /// It uses another stored profile than the one the old value is of.
    AnotherProfile,
    /// The setting is not what it was when it was read for this trial.
    Changed,
    /// Nobody could see the result: the light is dark or switched off.
    Unseen,
    /// There is no second one to change to.
    OnlyOne,
    /// Only the settings of the first stored profile are changed on this model, and it uses another one.
    NotInThisProfile,
    /// The keyboard does not say in the known form which second jobs its keys have.
    AnotherForm,
    /// A key of the trial does something else than what is printed on it, or has a second job.
    KeyInUse,
    /// The key of the trial has numbers with which nobody could notice a difference, or that no source knows.
    NothingToNotice,
}

/// Talks with one device about a trial.
pub trait Talk: std::marker::Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange; empty when none came.
    fn answer(&mut self, report: &[u8]);

    /// What was learned.
    fn heard(&self) -> Heard;
}

/// Asks the device for what it has now, and changes nothing. `None` for a device this cannot be tried on.
#[must_use]
pub fn look(model: &'static Model, slot: u8, trial: Trial) -> Option<Box<dyn Talk>> {
    if tried(trial).family != model.family {
        return None;
    }
    match trial {
        Trial::LightColour | Trial::SideLight => {
            rongyuan::settings::trial::look(model, slot, trial)
        }
        Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_) => razer::trial::look(model, trial),
        Trial::LastWins | Trial::TapHold | Trial::LetGo | Trial::Top => {
            rongyuan::keymap::trial::look(model, slot, trial)
        }
    }
}

/// Sends one value and asks for it again. The device first says again which one it is, and what it has: a trial is sent
/// only when that is still `before`. The old value is put back whatever it has, if it is the same device and profile.
#[must_use]
pub fn send(model: &'static Model, slot: u8, before: &Before, what: Send) -> Option<Box<dyn Talk>> {
    let known = match what {
        Send::Try(way) => ways(before.trial).contains(&way),
        Send::Back => true,
    };
    if !known || tried(before.trial).family != model.family {
        return None;
    }
    match before.trial {
        Trial::LightColour | Trial::SideLight => {
            rongyuan::settings::trial::send(model, slot, before, what)
        }
        Trial::LogoBrightness
        | Trial::LogoLight
        | Trial::Profile
        | Trial::KeyboardProfile
        | Trial::Value(_) => razer::trial::send(model, before, what),
        Trial::LastWins | Trial::TapHold | Trial::LetGo | Trial::Top => {
            rongyuan::keymap::trial::send(model, slot, before, what)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::guard::never_sent;

    #[test]
    fn every_entry_has_a_source_a_reason_and_is_on_no_list_of_never() {
        for entry in TRIED {
            assert_eq!(tried(entry.trial), *entry);
            assert_ne!(entry.sources.len(), 0);
            for source in entry.sources {
                assert!(
                    source.url.starts_with("https://github.com/"),
                    "{}",
                    source.url
                );
                let commit = source.url.split("/blob/").nth(1).and_then(|r| r.get(..40));
                let pinned = commit.is_some_and(|c| c.bytes().all(|b| b.is_ascii_hexdigit()));
                assert!(pinned, "{}", source.url);
            }
            assert!(entry.unsure.ends_with('.'));
            assert_ne!(ways(entry.trial).len(), 0);
            let never = never_sent(entry.family);
            assert!(never.iter().all(|n| n.command != entry.command));
        }
    }

    #[test]
    fn a_permit_is_for_one_report_of_its_own_command_and_family() {
        let permit = Permit::new(Trial::LightColour, vec![7, 1]);
        assert!(permit.allows(Family::RongYuan, 7, &[7, 1]));
        assert!(!permit.allows(Family::RongYuan, 7, &[7, 2]));
        assert!(!permit.allows(Family::RongYuan, 6, &[7, 1]));
        assert!(!permit.allows(Family::Razer, 7, &[7, 1]));
    }

    #[test]
    fn a_version_is_written_as_the_maker_does() {
        assert_eq!(version(Trial::LightColour, 0x0510), "5.10");
        assert_eq!(version(Trial::LogoLight, 0x0235), "2.53");
    }

    // Factory reset, calibration, Fn, pictures, the model number, pairing, bootloader: a permit does not help.
    #[test]
    fn a_permit_opens_nothing_that_is_never_sent() {
        for never in never_sent(Family::RongYuan) {
            let mut bytes = vec![0; 64];
            bytes[0] = u8::try_from(never.command).unwrap();
            let permit = Permit::new(Trial::LightColour, bytes);
            assert_eq!(permit.frame(Family::RongYuan), Err(Refused));
        }
    }
}
