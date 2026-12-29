//! What each Arctis and Logitech headset takes beside sidetone and timer. How it is sent: [`super::guard::nova`],
//! [`super::guard::nine`], [`super::guard::logitech`], [`super::guard::pro_x_2`] and
//! [`super::guard::addressed`].

use super::extras::{Extra, ExtraOffer, Tap, Values, offer_of};

/// Ten bands of an equalizer, each with the same gains.
macro_rules! ten_bands {
    ($kind:path, $values:expr) => {
        [
            offer_of($kind(0), $values),
            offer_of($kind(1), $values),
            offer_of($kind(2), $values),
            offer_of($kind(3), $values),
            offer_of($kind(4), $values),
            offer_of($kind(5), $values),
            offer_of($kind(6), $values),
            offer_of($kind(7), $values),
            offer_of($kind(8), $values),
            offer_of($kind(9), $values),
        ]
    };
}
/// Several lists of settings as one.
#[allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "only statics are made with it, so a wrong length does not compile"
)]
const fn joined<const N: usize>(lists: &[&[ExtraOffer]]) -> [ExtraOffer; N] {
    let mut all = [offer_of(Extra::Preset, Values::Switch); N];
    let (mut list, mut to) = (0, 0);
    while list < lists.len() {
        let mut from = 0;
        while from < lists[list].len() {
            all[to] = lists[list][from];
            from += 1;
            to += 1;
        }
        list += 1;
    }
    all
}

/// Half decibels up to 10, as the maker's app has them on a Nova Pro Wireless, a Nova 5 and an Arctis 9.
const TEN_DECIBELS: Values = Values::Decibels {
    min: -10,
    max: 10,
    per: 2,
    every: 1,
};
/// Up to 12, told in tenths and offered in halves.
const TWELVE_DECIBELS: Values = Values::Decibels {
    min: -12,
    max: 12,
    per: 10,
    every: 5,
};
/// Its lowest value is silence, which is the headset's own button to choose.
const fn microphone(max: u8) -> ExtraOffer {
    offer_of(Extra::MicrophoneLevel, Values::Level { min: 1, max })
}
const START_BLUETOOTH: ExtraOffer = offer_of(Extra::StartBluetooth, Values::Switch);
/// Down by 12 dB, or silent.
const CALL_SOUND: ExtraOffer = offer_of(
    Extra::CallSound,
    Values::Named(&[(0, "Mixed"), (1, "Lower"), (2, "Muted")]),
);
/// The own preset of a Nova Pro Wireless and of an Arctis 9: only with it are the own bands heard.
pub const OWN_PRESET: u8 = 4;

const NOVA_PRO_PRESETS: &[(u8, &str)] = &[
    (0, "Flat"),
    (1, "Bass Boost"),
    (2, "Focus"),
    (3, "Smiley"),
    (OWN_PRESET, "Custom"),
    (5, "Apex Legends"),
    (6, "Baldur's Gate 3"),
    (7, "COD MWII"),
    (8, "COD Warzone 2"),
    (9, "Destiny 2"),
    (10, "Diablo IV"),
    (11, "Fortnite"),
    (12, "FPS Footsteps"),
    (13, "GTA V"),
    (14, "Minecraft"),
    (15, "Overwatch 2"),
    (16, "PUBG"),
    (17, "Rainbow Six Siege"),
    (18, "Rocket League"),
];
const SCREEN_TIMES: &[(u8, &str)] = &[
    (0, "Never"),
    (1, "1 minute"),
    (2, "5 minutes"),
    (3, "10 minutes"),
    (4, "15 minutes"),
    (5, "30 minutes"),
    (6, "60 minutes"),
];
const fn share(what: Extra) -> ExtraOffer {
    offer_of(what, Values::Level { min: 0, max: 100 })
}
pub(super) static NOVA_PRO: [ExtraOffer; 22] = joined(&[
    &[
        microphone(10),
        offer_of(Extra::MuteLight, Values::Level { min: 1, max: 10 }),
        offer_of(Extra::Preset, Values::Named(NOVA_PRO_PRESETS)),
    ],
    &ten_bands!(Extra::Band, TEN_DECIBELS),
    &[
        START_BLUETOOTH,
        CALL_SOUND,
        offer_of(
            Extra::LineOut,
            Values::Named(&[(1, "Speakers"), (2, "Stream")]),
        ),
        share(Extra::StreamMain),
        share(Extra::StreamAux),
        share(Extra::StreamMicrophone),
        offer_of(Extra::ScreenBrightness, Values::Level { min: 1, max: 10 }),
        offer_of(Extra::ScreenOff, Values::Named(SCREEN_TIMES)),
        offer_of(
            Extra::HomeScreen,
            Values::Named(&[(0, "Detailed"), (1, "Simple")]),
        ),
    ],
]);
pub(super) static NOVA_SEVEN: [ExtraOffer; 34] = joined(&[
    &[
        microphone(7),
        offer_of(
            Extra::MuteLight,
            Values::Named(&[(0, "Off"), (1, "Low"), (2, "Medium"), (3, "High")]),
        ),
        START_BLUETOOTH,
        CALL_SOUND,
    ],
    &ten_bands!(Extra::Band, TWELVE_DECIBELS),
    &ten_bands!(Extra::BluetoothBand, TWELVE_DECIBELS),
    &ten_bands!(Extra::MicrophoneBand, TWELVE_DECIBELS),
]);
pub(super) static NOVA_FIVE: [ExtraOffer; 22] = joined(&[
    &[
        microphone(15),
        offer_of(
            Extra::MuteLight,
            Values::Named(&[(0, "Off"), (1, "Low"), (4, "Medium"), (10, "High")]),
        ),
    ],
    &ten_bands!(Extra::Band, TEN_DECIBELS),
    &ten_bands!(Extra::BluetoothBand, TEN_DECIBELS),
]);
pub(super) static NOVA_THREE: [ExtraOffer; 21] = joined(&[
    &[microphone(15)],
    &ten_bands!(Extra::Band, TWELVE_DECIBELS),
    &ten_bands!(Extra::BluetoothBand, TWELVE_DECIBELS),
]);

/// The gain of its microphone is told in decibels.
pub(super) static ARCTIS_NINE: [ExtraOffer; 13] = joined(&[
    &[
        offer_of(
            Extra::MicrophoneLevel,
            Values::Decibels {
                min: -25,
                max: 0,
                per: 1,
                every: 1,
            },
        ),
        offer_of(Extra::Surround, Values::Switch),
        offer_of(
            Extra::Preset,
            Values::Named(&[
                (0, "Flat"),
                (1, "Bass Boost"),
                (2, "Reference"),
                (3, "Smiley"),
                (OWN_PRESET, "Custom"),
            ]),
        ),
    ],
    &ten_bands!(Extra::Band, TEN_DECIBELS),
]);

/// Whole decibels up to 12.
const WHOLE_DECIBELS: Values = Values::Decibels {
    min: -12,
    max: 12,
    per: 1,
    every: 1,
};
const LIGHT: Values = Values::Named(&[
    (0, "Off"),
    (1, "White"),
    (2, "Red"),
    (3, "Orange"),
    (4, "Yellow"),
    (5, "Green"),
    (6, "Cyan"),
    (7, "Blue"),
    (8, "Purple"),
    (9, "All colours in turn"),
]);
const LIGHTS: [ExtraOffer; 2] = [
    offer_of(Extra::SideLight, LIGHT),
    offer_of(Extra::LogoLight, LIGHT),
];
pub(super) static G733: [ExtraOffer; 2] = LIGHTS;
/// With an equalizer in the headset ([`super::guard::logitech`] says why only these).
pub(super) static G93X: [ExtraOffer; 12] =
    joined(&[&ten_bands!(Extra::Band, WHOLE_DECIBELS), &LIGHTS]);
/// It has five bands.
pub(super) static PRO_X_2: [ExtraOffer; 5] = [
    offer_of(Extra::Band(0), WHOLE_DECIBELS),
    offer_of(Extra::Band(1), WHOLE_DECIBELS),
    offer_of(Extra::Band(2), WHOLE_DECIBELS),
    offer_of(Extra::Band(3), WHOLE_DECIBELS),
    offer_of(Extra::Band(4), WHOLE_DECIBELS),
];

/// Of a `BlackShark` V3 X: the bands, up to 6 dB as in Synapse.
pub(super) static V3_X: [ExtraOffer; 12] = joined(&[
    &[
        offer_of(Extra::NoiseFilter, Values::Switch),
        offer_of(Extra::PowerSaving, Values::Switch),
    ],
    &ten_bands!(
        Extra::Band,
        Values::Decibels {
            min: -6,
            max: 6,
            per: 1,
            every: 1,
        }
    ),
]);

/// Up to 6, told in steps of 0.05 and offered in halves.
const SIX_DECIBELS: Values = Values::Decibels {
    min: -6,
    max: 6,
    per: 20,
    every: 10,
};
/// The gain of the microphone of a later Logitech headset.
const fn microphone_decibels(max: i8) -> ExtraOffer {
    offer_of(
        Extra::MicrophoneLevel,
        Values::Decibels {
            min: -12,
            max,
            per: 1,
            every: 1,
        },
    )
}
/// The range is what Solaar's owner of one saw (e7304c4, `settings_templates.py` L1777-L1781).
pub(super) static G522: [ExtraOffer; 11] = joined(&[
    &[microphone_decibels(12)],
    &ten_bands!(Extra::Band, SIX_DECIBELS),
]);
/// The range is that of G HUB (`HeadsetControl` 17fc34f, `logitech_gpro_x3_lightspeed.hpp` L28-L31).
pub(super) static PRO_X_3: [ExtraOffer; 11] = joined(&[
    &[microphone_decibels(15)],
    &ten_bands!(Extra::Band, SIX_DECIBELS),
]);
pub(super) static G325: [ExtraOffer; 11] = joined(&[
    &[offer_of(Extra::NoiseFilter, Values::Switch)],
    &ten_bands!(Extra::Band, SIX_DECIBELS),
]);

const NOISE_CONTROL: ExtraOffer = offer_of(
    Extra::NoiseControl,
    Values::Named(&[(0, "Off"), (1, "Ambient sound"), (2, "Noise cancelling")]),
);
const CANCELLING: ExtraOffer = offer_of(
    Extra::CancellingLevel,
    Values::Named(&[(1, "Low"), (2, "Medium"), (3, "High")]),
);
/// What can be read of an Arctis Nova Elite and a Nova Pro Omni ([`super::guard::nova`]).
pub(super) static NOVA_ELITE: [ExtraOffer; 9] = [
    NOISE_CONTROL,
    CANCELLING,
    offer_of(Extra::AmbientLevel, Values::Level { min: 1, max: 10 }),
    offer_of(Extra::MuteLight, Values::Level { min: 1, max: 10 }),
    START_BLUETOOTH,
    CALL_SOUND,
    offer_of(Extra::ScreenBrightness, Values::Level { min: 1, max: 10 }),
    offer_of(Extra::ScreenOff, Values::Named(SCREEN_TIMES)),
    offer_of(
        Extra::HomeScreen,
        Values::Named(&[(0, "Detailed"), (1, "Simple")]),
    ),
];
/// What a tap on the `GameBuds` can do: every action of the maker's app ([`super::guard::nova::taps`]).
const fn tap(which: Tap) -> ExtraOffer {
    offer_of(
        Extra::Tap(which),
        Values::Named(&[
            (0x00, "Nothing"),
            (0xCD, "Play or pause"),
            (0xB5, "Next track"),
            (0xB6, "Previous track"),
            (0xE9, "Volume up"),
            (0xEA, "Volume down"),
            (0x49, "Noise control"),
            (0x51, "Voice assistant"),
            (0xE2, "Mute the microphone"),
            (0x53, "Dongle or Bluetooth"),
        ]),
    )
}
/// Of the `GameBuds`: the maker's app sends only three levels of ambient sound.
pub(super) static GAME_BUDS: [ExtraOffer; 8] = [
    NOISE_CONTROL,
    CANCELLING,
    offer_of(
        Extra::AmbientLevel,
        Values::Named(&[(3, "Low"), (6, "Medium"), (10, "High")]),
    ),
    offer_of(Extra::WearSensor, Values::Switch),
    tap(Tap::LeftSingle),
    tap(Tap::LeftDouble),
    tap(Tap::RightSingle),
    tap(Tap::RightDouble),
];
/// Of an Arctis Pro Wireless. The time of its screen counts in tens of seconds (Arctis-Sound-Manager cf5ece8,
/// `devices/arctis_pro_wireless.yaml` L176-L188).
pub(super) static ARCTIS_PRO: [ExtraOffer; 5] = [
    offer_of(Extra::MuteLight, Values::Level { min: 0, max: 10 }),
    offer_of(Extra::StartBluetooth, Values::Switch),
    offer_of(
        Extra::CallSound,
        Values::Named(&[(0, "Lower"), (1, "Muted")]),
    ),
    offer_of(Extra::ScreenBrightness, Values::Level { min: 0, max: 10 }),
    offer_of(
        Extra::ScreenOff,
        Values::Named(&[
            (3, "30 seconds"),
            (6, "1 minute"),
            (12, "2 minutes"),
            (18, "3 minutes"),
            (30, "5 minutes"),
            (60, "10 minutes"),
        ]),
    ),
];
