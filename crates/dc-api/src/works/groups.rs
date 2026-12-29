//! The groups of settings a person can speak for, and which of them a device has.

use dc_core::input::InputField;

use crate::DeviceSnapshot;
use crate::check::settings::{State, settings};

/// A group of settings, in the order it is shown.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Group {
    /// That it is found, connects and answers.
    Connecting,
    /// Its battery levels.
    Battery,
    /// Noise cancelling, transparency and what belongs to them.
    Noise,
    /// The equalizer and everything else that changes the sound.
    Sound,
    /// What its buttons, taps and gestures do.
    Buttons,
    /// Whether it is worn.
    Wearing,
    /// Several devices at a time, the list of them, and low latency.
    Connections,
    /// The DPI and its stages.
    Dpi,
    /// The polling rate.
    PollingRate,
    /// The scroll wheel.
    Wheel,
    /// The lights.
    Lights,
    /// What the keys and buttons of a mouse or keyboard do.
    Keys,
    /// The profiles in its memory.
    Profiles,
    /// When it sleeps.
    Sleep,
    /// Anything else.
    Other,
}

impl Group {
    /// Every group.
    pub const ALL: [Self; 15] = [
        Self::Connecting,
        Self::Battery,
        Self::Noise,
        Self::Sound,
        Self::Buttons,
        Self::Wearing,
        Self::Connections,
        Self::Dpi,
        Self::PollingRate,
        Self::Wheel,
        Self::Lights,
        Self::Keys,
        Self::Profiles,
        Self::Sleep,
        Self::Other,
    ];

    /// Its name on the page and in the report.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::Battery => "Battery",
            Self::Noise => "Noise control",
            Self::Sound => "Sound",
            Self::Buttons => "Buttons and gestures",
            Self::Wearing => "Wearing detection",
            Self::Connections => "Connections",
            Self::Dpi => "DPI",
            Self::PollingRate => "Polling rate",
            Self::Wheel => "Scroll wheel",
            Self::Lights => "Lights",
            Self::Keys => "Keys and buttons",
            Self::Profiles => "Profiles",
            Self::Sleep => "Sleep",
            Self::Other => "Other settings",
        }
    }

    /// Its word on the command line.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Connecting => "connecting",
            Self::Battery => "battery",
            Self::Noise => "noise",
            Self::Sound => "sound",
            Self::Buttons => "buttons",
            Self::Wearing => "wearing",
            Self::Connections => "connections",
            Self::Dpi => "dpi",
            Self::PollingRate => "polling-rate",
            Self::Wheel => "wheel",
            Self::Lights => "lights",
            Self::Keys => "keys",
            Self::Profiles => "profiles",
            Self::Sleep => "sleep",
            Self::Other => "other",
        }
    }

    pub(crate) fn of_field(field: InputField) -> Self {
        match field {
            InputField::Dpi
            | InputField::DpiStages
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::Rotation
            | InputField::DynamicSensitivity
            | InputField::SensitivityCurve
            | InputField::ReceiverLamp
            | InputField::ReceiverLamps
            | InputField::ScreenBrightness
            | InputField::More(_)
            | InputField::CrownSmooth
            | InputField::PointerSpeed => Self::Dpi,
            InputField::PollingRate => Self::PollingRate,
            InputField::SleepAfter | InputField::Sleep(_) => Self::Sleep,
            InputField::Wheel
            | InputField::WheelAcceleration
            | InputField::SmartReel
            | InputField::WheelForce
            | InputField::WheelRelease
            | InputField::WheelStage
            | InputField::ScrollReversed
            | InputField::ThumbWheelReversed => Self::Wheel,
            InputField::Profile | InputField::OnboardProfiles => Self::Profiles,
            InputField::Light(_)
            | InputField::Brightness(_)
            | InputField::KeyLight
            | InputField::KeysLit
            | InputField::LitFor(_)
            | InputField::StageColours => Self::Lights,
            InputField::ArrowSwap
            | InputField::Layers
            | InputField::KeySystem
            | InputField::KeyOff(_)
            | InputField::LayoutOptions
            | InputField::RapidAllTheWay
            | InputField::FnKeysFirst => Self::Keys,
            InputField::PerformanceMode
            | InputField::Haptics
            | InputField::Debounce
            | InputField::LiftOff
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorAngle
            | InputField::SensorMode
            | InputField::StraightLines => Self::Other,
        }
    }
}

/// The words that decide, in this order: a field belongs to the first group one of whose words is in its name.
/// The names are those of the snapshot's fields, with blanks (`check::settings`).
const WORDS: [(Group, &[&str]); 7] = [
    (Group::Battery, &["battery"]),
    (
        Group::Buttons,
        &["touch", "gesture", "hold", "cycle", "double tap"],
    ),
    (
        Group::Wearing,
        &[
            "wear",
            "in ear",
            "ear detection",
            "on head",
            "taken off",
            "pause",
            "places",
        ],
    ),
    (
        Group::Sound,
        &[
            "eq",
            "equalizer",
            "bass",
            "balance",
            "spatial",
            "dsee",
            "high res",
            "ldac",
            "sound mode",
            "hearing profile",
            "vocal",
            "volume",
            "mono",
        ],
    ),
    (
        Group::Connections,
        &[
            "multipoint",
            "dual connection",
            "hosts",
            "paired",
            "latency",
            "game mode",
        ],
    ),
    (
        Group::Noise,
        &[
            "noise",
            "ambient",
            "anc",
            "nc mode",
            "manual level",
            "adaptive",
            "transparency",
            "wind",
            "environment",
            "anr",
            "audio mode",
            "cancelling",
            "hear through",
            "listening",
            "conversation",
            "speak to chat",
        ],
    ),
    (Group::Other, &[]),
];

fn of_reading(name: &str) -> Group {
    let has = |word: &&str| {
        let padded = format!(" {name} ");
        if word.len() <= 3 {
            // Short ones are whole words: "eq" is not in "request".
            padded.contains(&format!(" {word} "))
        } else {
            padded.contains(*word)
        }
    };
    WORDS
        .iter()
        .find(|(_, words)| words.iter().any(has))
        .map_or(Group::Other, |(group, _)| *group)
}

/// The groups `device` has something in. What its model or this app does not have is left out.
pub(crate) fn of_device(device: &DeviceSnapshot) -> Vec<Group> {
    let mut out = vec![Group::Connecting];
    for setting in settings(device) {
        let here = match setting.state {
            State::Shown | State::Old | State::Missing(_) => true,
            State::NotHere(_) => false,
        };
        // Nobody can say of a version whether it is right, nor of a number of the model.
        let told = ["firmware", "model id"].contains(&setting.name.as_str());
        if here && !told {
            out.push(of_reading(&setting.name));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_is_in_the_group_a_person_looks_for_it_in() {
        for (name, group) in [
            ("battery left", Group::Battery),
            ("noise control", Group::Noise),
            ("noise cycle", Group::Buttons),
            ("nc cycle", Group::Buttons),
            ("anc level", Group::Noise),
            ("ambient level", Group::Noise),
            ("listening", Group::Noise),
            ("speak to chat config", Group::Noise),
            ("eq preset", Group::Sound),
            ("volume eq", Group::Sound),
            ("ten band equalizer", Group::Sound),
            ("stereo balance", Group::Sound),
            ("dsee", Group::Sound),
            ("touch and hold", Group::Buttons),
            ("head gestures", Group::Buttons),
            ("in ear detection", Group::Wearing),
            ("pause when taken off", Group::Wearing),
            ("wear left", Group::Wearing),
            ("multipoint", Group::Connections),
            ("paired hosts", Group::Connections),
            ("low latency", Group::Connections),
            ("auto power off", Group::Other),
            ("voice notifications", Group::Other),
            ("sidetone", Group::Other),
        ] {
            assert_eq!(of_reading(name), group, "{name}");
        }
    }

    #[test]
    fn words_and_labels_are_each_groups_own() {
        for (i, a) in Group::ALL.iter().enumerate() {
            for b in &Group::ALL[i + 1..] {
                assert!(a < b, "{a:?} {b:?}: not in order");
                assert_ne!(a.word(), b.word());
                assert_ne!(a.label(), b.label());
            }
        }
    }
}
