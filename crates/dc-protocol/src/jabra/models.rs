// The names and product ids are facts from Omega-Destroyer/PairFree `docs/jabra/MODELS.md` L11-L61
// (commit 0ebba78, GPL-3.0-or-later): what the vendor's app knows. The product ids of the Elite 8
// Active, Elite Active 75t and Elite 7 Active are also in answers of real earbuds
// (`docs/jabra-id-audit.md`). Read 2026-12-21, and the settings of each model 2026-12-29. The code is ours.

//! Recognising Jabra devices, and what this app may ask each model.
//!
//! The control link is the plain serial port, which says nothing about the maker, so the whole
//! Bluetooth name decides, and the session then checks the product id before anything else (or, on seven models, the list of features). A
//! device the owner renamed is not recognised.

use super::extra::Extra;
use super::gaia::GAIA_UUID;
use super::messages::{NoiseMode, Switch};
use crate::model::{DeviceFacts, SPP_UUID, Uuid128};
use crate::wire::{Basis, Source};

/// The shape of a device, which decides its battery parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// Two earbuds and a case.
    Earbuds,
    /// Headphones or a headset with one battery.
    Headband,
    /// Earphones on a neckband, with one battery.
    Neckband,
}

/// What this app may send a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Nothing at all. No model is left with it.
    None,
    /// The same, in the frames of `super::gaia`. The settings are those that some of these models have; the earbuds say which are there.
    Gaia(Settings),
    /// Questions, and the changes it takes.
    Settings(Settings),
}

/// The settings of a model. Every one of them has a basis: [`BASES`], the guard's list, or the model's form (`super::forms`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Whether it is asked for events. A real Elite 8 Active and Elite 10 take the mask this app sends, and a real Elite 85t
    /// refused it, so the others are not asked. Without it a level has no side.
    pub events: bool,
    /// The noise modes, by the noise command. Empty for a model without it.
    pub modes: &'static [NoiseMode],
    /// Whether the `HearThrough` level can be read and changed, 0 to 4.
    pub level: bool,
    /// Whether a real one was seen to take an equalizer curve that did not follow the request that turns the equalizer on. Then a
    /// refusal of that request does not end the change.
    pub curve_alone: bool,
    /// The on/off settings.
    pub switches: &'static [Switch],
    /// The settings with a few fixed values.
    pub extras: &'static [Extra],
    /// Who tried the changes.
    pub tried: Tried,
}

/// What people are known to have changed on a model with a program other than the vendor's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tried {
    /// Everything this app offers.
    All,
    /// Only this, in our words.
    Only(&'static str),
    /// Nothing.
    Nothing,
}

/// A Jabra device we know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JabraModel {
    /// The name, which is also the Bluetooth name it comes with.
    pub name: &'static str,
    /// Its shape.
    pub body: Body,
    /// The product ids it answers (one per variant for offices). A model of `super::gaia` is not asked for it.
    pub products: &'static [u16],
    /// What may be sent to it.
    pub access: Access,
}

impl JabraModel {
    /// Its settings; `None` when nothing may be sent to it.
    #[must_use]
    pub const fn settings(&self) -> Option<&Settings> {
        match &self.access {
            Access::None => None,
            Access::Settings(settings) | Access::Gaia(settings) => Some(settings),
        }
    }

    /// Whether it has the frames of `super::gaia`.
    #[must_use]
    pub const fn is_gaia(&self) -> bool {
        matches!(self.access, Access::Gaia(_))
    }

    /// Whether it says which earbud a battery level belongs to.
    #[must_use]
    pub const fn names_sides(&self) -> bool {
        self.has_events() || self.is_gaia()
    }

    /// Whether anything may be sent to it.
    #[must_use]
    pub const fn readable(&self) -> bool {
        self.settings().is_some()
    }

    /// The noise modes that can be set.
    #[must_use]
    pub const fn modes(&self) -> &'static [NoiseMode] {
        match self.settings() {
            Some(settings) => settings.modes,
            None => &[],
        }
    }

    /// Whether the event subscription is sent, which also says whose level is reported.
    #[must_use]
    pub const fn has_events(&self) -> bool {
        matches!(self.settings(), Some(settings) if settings.events)
    }

    /// Whether the `HearThrough` level can be read and changed.
    #[must_use]
    pub const fn has_hear_through_level(&self) -> bool {
        matches!(self.settings(), Some(settings) if settings.level)
    }

    /// The on/off settings.
    #[must_use]
    pub const fn switches(&self) -> &'static [Switch] {
        match self.settings() {
            Some(settings) => settings.switches,
            None => &[],
        }
    }

    /// The settings with a few fixed values.
    #[must_use]
    pub const fn extras(&self) -> &'static [Extra] {
        match self.settings() {
            Some(settings) => settings.extras,
            None => &[],
        }
    }

    /// Whether the curve of a preset is sent although the device refused to turn the equalizer on.
    #[must_use]
    pub const fn takes_curve_alone(&self) -> bool {
        matches!(self.settings(), Some(settings) if settings.curve_alone)
    }
}

const ALL_MODES: &[NoiseMode] = &[NoiseMode::Off, NoiseMode::HearThrough, NoiseMode::Anc];
const WORN: &[Switch] = &[Switch::InEarDetection, Switch::AutoPause];

/// The settings of a model before anything is said about it.
const PLAIN: Settings = Settings {
    events: false,
    modes: &[],
    level: false,
    curve_alone: false,
    switches: &[],
    extras: &[],
    tried: Tried::Nothing,
};

/// The Elite 10 and the Elite 7 family.
const EARBUDS: &[Extra] = &[
    Extra::ButtonModes,
    Extra::Announcements,
    Extra::Sidetone,
    Extra::CallSound,
    Extra::AnswerByWearing,
    Extra::MuteByTakingOut,
    Extra::MuteReminder,
    Extra::SleepTimer,
];

/// The second generation of the Elite 10 and the Elite 8 Active: what the first has, without the music during `HearThrough`, whose
/// form has other values than a real Elite 8 Active took.
const SECOND: Settings = Settings {
    modes: ALL_MODES,
    switches: &Switch::ALL,
    extras: &[
        Extra::ButtonModes,
        Extra::OneEarbudHearThrough,
        Extra::Announcements,
        Extra::Sidetone,
        Extra::CallSound,
        Extra::CallVolume,
        Extra::AnswerByWearing,
        Extra::MuteByTakingOut,
        Extra::MuteReminder,
        Extra::SleepTimer,
    ],
    ..PLAIN
};

const ELITE_7: Settings = Settings {
    modes: ALL_MODES,
    switches: WORN,
    extras: EARBUDS,
    ..PLAIN
};

const ELITE_75T: Settings = Settings {
    modes: ALL_MODES,
    extras: &[
        Extra::ButtonModes,
        Extra::PauseWhenApart,
        Extra::VoicePrompts,
        Extra::SmallSidetone,
        Extra::CallSound,
        Extra::MuteReminder,
        Extra::SleepTimer,
    ],
    ..PLAIN
};

const ELITE_65T: Settings = Settings {
    extras: &[
        Extra::OlderHearThrough,
        Extra::SixHearThroughLevels,
        Extra::PauseWhenApart,
        Extra::SmallSidetone,
        Extra::CallSound,
        Extra::CallerName,
    ],
    ..PLAIN
};

/// What the headsets for offices have beside noise control.
const OFFICE: &[Extra] = &[
    Extra::Announcements,
    Extra::ButtonSounds,
    Extra::Sidetone,
    Extra::CallSound,
    Extra::MuteReminder,
    Extra::Ringtone,
    Extra::BusyLight,
    Extra::LongSleepTimer,
];

/// The Evolve2 65 Flex, and the Elite Flex, which is the same headset for everybody.
const FLEX: Settings = Settings {
    modes: ALL_MODES,
    level: true,
    switches: &[Switch::AutoPause],
    extras: &[
        Extra::NoiseCancellingLevel,
        Extra::ButtonModes,
        Extra::Announcements,
        Extra::ButtonSounds,
        Extra::Sidetone,
        Extra::CallSound,
        Extra::MuteReminder,
        Extra::Ringtone,
        Extra::BusyLight,
        Extra::LongSleepTimer,
    ],
    ..PLAIN
};

const fn known(
    name: &'static str,
    body: Body,
    products: &'static [u16],
    settings: Settings,
) -> JabraModel {
    JabraModel {
        name,
        body,
        products,
        access: Access::Settings(settings),
    }
}

/// What a model of `super::gaia` can have; the earbuds list what they do have.
const GAIA: Settings = Settings {
    level: true,
    switches: WORN,
    extras: &[
        Extra::NoiseModes,
        Extra::HearThroughAlone,
        Extra::ButtonModes,
        Extra::HearThroughMusic,
        Extra::OwnVoice,
        Extra::AnswerByWearing,
        Extra::MuteByTakingOut,
    ],
    ..PLAIN
};

const fn gaia(name: &'static str, products: &'static [u16]) -> JabraModel {
    JabraModel {
        name,
        body: Body::Earbuds,
        products,
        access: Access::Gaia(GAIA),
    }
}

/// Every Jabra device we know, those we can read first. What each has is the form of the vendor's app for its product
/// (`super::forms`); the values that differ between models are typed from the same rows.
pub static JABRA_MODELS: &[JabraModel] = &[
    known(
        "Jabra Elite 8 Active",
        Body::Earbuds,
        &[11847],
        Settings {
            events: true,
            level: true,
            // recorded on a real one, with the music during `HearThrough`
            extras: &[
                Extra::HearThroughMusic,
                Extra::OneEarbudHearThrough,
                Extra::ButtonModes,
                Extra::Sidetone,
                Extra::CallSound,
                Extra::CallVolume,
                Extra::AnswerByWearing,
                Extra::MuteByTakingOut,
                Extra::MuteReminder,
                Extra::SleepTimer,
                Extra::Announcements,
            ],
            tried: Tried::All,
            ..SECOND
        },
    ),
    // undone37/EarCtl src/jabra.rs (8ea6751) changes the curve of a real one without that request.
    known(
        "Jabra Elite 10",
        Body::Earbuds,
        &[11846],
        Settings {
            events: true,
            level: true,
            curve_alone: true,
            tried: Tried::Only(
                "noise control, the HearThrough level, the equalizer presets and the pause when taken out",
            ),
            ..ELITE_7
        },
    ),
    known("Jabra Elite Active 75t", Body::Earbuds, &[9420], ELITE_75T),
    known(
        "Jabra Elite 85t",
        Body::Earbuds,
        &[9421],
        Settings {
            modes: ALL_MODES,
            extras: &[
                Extra::ButtonModes,
                Extra::PauseWhenApart,
                Extra::Announcements,
                Extra::Sidetone,
                Extra::CallSound,
                Extra::MuteReminder,
                Extra::SleepTimer,
            ],
            tried: Tried::Only("noise control, the equalizer presets and the pause when apart"),
            ..PLAIN
        },
    ),
    // Its form has two modes: Gadgetbridge switches between the same two on a real one.
    known(
        "Jabra Evolve2 55",
        Body::Headband,
        &[9459, 9461, 9462, 9464, 9490, 9492],
        Settings {
            modes: &[NoiseMode::Off, NoiseMode::Anc],
            extras: OFFICE,
            tried: Tried::Only("noise control"),
            ..PLAIN
        },
    ),
    known("Jabra Elite 7 Active", Body::Earbuds, &[9447], ELITE_7),
    known("Jabra Elite 7 Pro", Body::Earbuds, &[9439], ELITE_7),
    known("Jabra Elite 7 Sport", Body::Earbuds, &[9494], ELITE_7),
    known("Jabra Elite 10 Gen 2", Body::Earbuds, &[11865], SECOND),
    known(
        "Jabra Elite 8 Active Gen 2",
        Body::Earbuds,
        &[11866],
        SECOND,
    ),
    known("Jabra Elite 75t", Body::Earbuds, &[9383], ELITE_75T),
    known("Jabra Elite 65t", Body::Earbuds, &[9342], ELITE_65T),
    known("Jabra Elite Active 65t", Body::Earbuds, &[9353], ELITE_65T),
    known(
        "Jabra Elite 85h",
        Body::Headband,
        &[9355],
        Settings {
            switches: WORN,
            extras: &[
                Extra::OlderNoiseControl,
                Extra::SevenHearThroughLevels,
                Extra::VoicePrompts,
                Extra::Sidetone,
                Extra::CallSound,
                Extra::AnswerByWearing,
                Extra::MuteReminder,
                Extra::LongSleepTimer,
            ],
            ..PLAIN
        },
    ),
    known(
        "Jabra Elite 45h",
        Body::Headband,
        &[9381],
        Settings {
            extras: &[
                Extra::Announcements,
                Extra::ButtonSounds,
                Extra::Sidetone,
                Extra::CallSound,
                Extra::MuteReminder,
                Extra::SleepTimer,
            ],
            ..PLAIN
        },
    ),
    known("Jabra Elite Flex", Body::Headband, &[9520], FLEX),
    known(
        "Jabra Elite 65e",
        Body::Neckband,
        &[13655],
        Settings {
            extras: &[
                Extra::NoiseCancelling,
                Extra::VoicePrompts,
                Extra::Vibration,
                Extra::Sidetone,
            ],
            ..PLAIN
        },
    ),
    known(
        "Jabra Elite 45e",
        Body::Neckband,
        &[9347],
        Settings {
            extras: &[Extra::Sidetone, Extra::CallSound, Extra::CallerName],
            ..PLAIN
        },
    ),
    known(
        "Jabra Elite Active 45e",
        Body::Neckband,
        &[9362],
        Settings {
            extras: &[Extra::VoicePrompts, Extra::Sidetone, Extra::CallSound],
            ..PLAIN
        },
    ),
    gaia("Jabra Elite 2", &[9441]),
    gaia("Jabra Elite 3", &[9442]),
    gaia("Jabra Elite 3 Active", &[9493]),
    gaia("Jabra Elite 4", &[11848]),
    gaia("Jabra Elite 4 Active", &[9446]),
    gaia("Jabra Elite 5", &[9458]),
    gaia("Jabra Connect 5t", &[9501]),
    known(
        "Jabra Evolve2 Buds",
        Body::Earbuds,
        &[9483, 9484],
        Settings {
            modes: ALL_MODES,
            level: true,
            switches: WORN,
            extras: &[
                Extra::NoiseCancellingLevel,
                Extra::ButtonModes,
                Extra::Announcements,
                Extra::Sidetone,
                Extra::CallSound,
                Extra::AnswerByWearing,
                Extra::MuteByTakingOut,
                Extra::MuteReminder,
                Extra::LongSleepTimer,
            ],
            ..PLAIN
        },
    ),
    // Its pause and the names of its callers have the values the other way round, so neither is offered.
    known(
        "Jabra Evolve 65t",
        Body::Earbuds,
        &[9367],
        Settings {
            extras: &[
                Extra::OlderHearThrough,
                Extra::SixHearThroughLevels,
                Extra::VoicePrompts,
                Extra::SmallSidetone,
                Extra::CallSound,
            ],
            ..PLAIN
        },
    ),
    known(
        "Jabra Evolve 65e",
        Body::Neckband,
        &[9358],
        Settings {
            extras: &[
                Extra::OlderHearThrough,
                Extra::SevenHearThroughLevels,
                Extra::ButtonSounds,
                Extra::Sidetone,
                Extra::CallSound,
                Extra::MuteReminder,
                Extra::BusyLight,
            ],
            ..PLAIN
        },
    ),
    known(
        "Jabra Evolve2 65",
        Body::Headband,
        &[9379, 9395, 9397, 9399],
        Settings {
            extras: OFFICE,
            ..PLAIN
        },
    ),
    known(
        "Jabra Evolve2 65 Flex",
        Body::Headband,
        &[9495, 9497, 9507, 9509],
        FLEX,
    ),
    known(
        "Jabra Evolve2 75",
        Body::Headband,
        &[9433, 9435],
        Settings {
            modes: ALL_MODES,
            level: true,
            switches: WORN,
            extras: &[
                Extra::ButtonModes,
                Extra::Announcements,
                Extra::ButtonSounds,
                Extra::Sidetone,
                Extra::CallSound,
                Extra::MuteByTakingOut,
                Extra::MuteReminder,
                Extra::Ringtone,
                Extra::BusyLight,
                Extra::LongSleepTimer,
            ],
            ..PLAIN
        },
    ),
    known(
        "Jabra Evolve2 85",
        Body::Headband,
        &[9401, 9403],
        Settings {
            switches: WORN,
            extras: &[
                Extra::OlderNoiseControl,
                Extra::SevenHearThroughLevels,
                Extra::Announcements,
                Extra::ButtonSounds,
                Extra::Sidetone,
                Extra::CallSound,
                Extra::MuteByTakingOut,
                Extra::MuteReminder,
                Extra::Ringtone,
                Extra::BusyLight,
                Extra::LongSleepTimer,
            ],
            ..PLAIN
        },
    ),
];

/// What a change of a model rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingBasis {
    /// The product id.
    pub product: u16,
    /// The setting byte after `13`.
    pub setting: u8,
    /// Something official, or two separate sources (`docs/jabra-id-audit.md`).
    pub basis: Basis,
}

const fn at(name: &'static str, id: u16, url: &'static str) -> Source {
    Source::Command {
        name,
        id,
        url,
        date: "2026-12-25",
    }
}

/// It reads the maker's app and names no place in it, so it is an ordinary source.
const BLUECASTER: Source = at(
    "AMBIENCE_PRODUCTS, 13 BE 01",
    0x13BE,
    "https://github.com/SeiyaFunaokaJP/BlueCaster/blob/9907ae8ee1ffd4c64a00c500e5a65a06c71907c0/crates/profiles/vendor-control/src/jabra.rs#L199-L209",
);

/// A line of hush's notes: Jabra Sound+ 5.21.0 with the places in it (L7), and its own runs on a real Elite 10 and Elite 85t (L62).
macro_rules! hush {
    ($name:literal, $id:literal, $line:literal) => {
        at(
            $name,
            $id,
            concat!(
                "https://github.com/dmitthedazed/hush/blob/6c6eaddee22245984e2c053929dffdbf5f5da3ea/docs/JABRA.md#L",
                $line
            ),
        )
    };
}

/// The maker's app switching a setting of a real Elite 8 Active, firmware 4.6.0, each read back (Kindleshard's notes, L3-L10 for the app).
macro_rules! recorded {
    ($screen:literal, $id:literal, $line:literal) => {
        Basis::Official {
            app: "Jabra Sound+ 5.21.0",
            place: concat!("its ", $screen, " switch, recorded with a real Elite 8 Active"),
            read_in: at(
                $screen,
                $id,
                concat!(
                    "https://github.com/Kindleshard/unofficial-jabra-elite-8-active/blob/cb19218d1bf535a738b22f8545177d3b2dba8793/jabra-protocol-notes.md#L",
                    $line
                ),
            ),
        }
    };
}

/// What each change rests on that is not in the guard's own list of sources for the Elite 8 Active and the Elite 10.
pub static BASES: &[SettingBasis] = &[
    SettingBasis {
        product: 11847,
        setting: 0x92,
        basis: recorded!("In-ear detection", 0x1392, "272-280"),
    },
    SettingBasis {
        product: 11847,
        setting: 0xEF,
        basis: recorded!("Reduce wind", 0x13EF, "255-264"),
    },
    // hush set the level of a real one and read it back: 0 to 4, 0 is the most (L33-L46). PairFree has the command and the values from the
    // maker's app. The mode has the sources of the guard's list.
    SettingBasis {
        product: 11846,
        setting: 0xBE,
        basis: Basis::Separate([
            hush!("13be strengths, selector 02", 0x13BE, "33-46"),
            Source::Command {
                name: "13/BE, selector 2, HearThrough level",
                id: 0x13BE,
                url: "https://github.com/Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/docs/jabra/PROTOCOL.md#L68",
                date: "2026-12-21",
            },
        ]),
    },
    SettingBasis {
        product: 11846,
        setting: 0x8E,
        basis: Basis::Official {
            app: "Jabra Sound+ 5.21.0",
            place: "res/raw/device_info.zip, the pause command of the Elite 10",
            read_in: hush!("138e Elite 10 auto-pause", 0x138E, "39"),
        },
    },
    SettingBasis {
        product: 9420,
        setting: 0xBE,
        basis: Basis::Separate([
            // a recording of the maker's app with a real one, firmware 2.0.0
            at(
                "setMode, 13 BE 01 over the serial port",
                0x13BE,
                "https://github.com/pLum0/JabraLibre/blob/0abedd6146280c8ca0376a1b955dc0616bee9066/README.md#L68-L99",
            ),
            BLUECASTER,
        ]),
    },
    SettingBasis {
        product: 9421,
        setting: 0xBE,
        basis: Basis::Separate([hush!("13be mode", 0x13BE, "32"), BLUECASTER]),
    },
    SettingBasis {
        product: 9421,
        setting: 0x7D,
        basis: Basis::Official {
            app: "Jabra Sound+ 5.21.0",
            place: "libjabralib.so, the equalizer structures",
            read_in: hush!("137d EQ, 137e EQ enable", 0x137D, "35-48"),
        },
    },
    SettingBasis {
        product: 9461,
        setting: 0xBE,
        basis: Basis::Separate([
            // recordings of the maker's app with a real one
            at(
                "FEAT_ANC, 13 BE 01",
                0x13BE,
                "https://github.com/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/service/devices/jabra/JabraEvolve255Support.kt#L1033-L1041",
            ),
            BLUECASTER,
        ]),
    },
];

/// The Jabra device with exactly this Bluetooth name.
#[must_use]
pub fn model_by_name(name: &str) -> Option<&'static JabraModel> {
    JABRA_MODELS.iter().find(|m| m.name == name)
}

/// A Jabra device a session may talk to: its name is that of a readable model, and it lists the
/// serial port. The session still checks the product id first.
#[must_use]
pub fn match_readable(facts: &DeviceFacts<'_>) -> Option<&'static JabraModel> {
    let model = model_by_name(facts.name?)?;
    (model.readable() && service(model, facts.uuids).is_some()).then_some(model)
}

/// The service that `model` is opened on, of those the device lists: the serial port, and for a model of `super::gaia` first the service
/// of its frames, as in the vendor's app.
#[must_use]
pub fn service(model: &JabraModel, listed: &[Uuid128]) -> Option<Uuid128> {
    [GAIA_UUID, SPP_UUID]
        .into_iter()
        .find(|uuid| listed.contains(uuid) && (*uuid == SPP_UUID || model.is_gaia()))
}

/// What a change of the setting with this byte rests on, for one product: a real device first, then the form of the vendor's app.
#[must_use]
pub fn basis(product: u16, setting: u8) -> Option<Basis> {
    let own = BASES
        .iter()
        .find(|b| b.product == product && b.setting == setting);
    own.map(|b| b.basis)
        .or_else(|| super::forms::form(product)?.basis(setting))
}

#[cfg(test)]
mod tests;
