//! What `dcx` prints for the readings of AirPods and Beats.

use dc_api::airpods::{
    AirpodsReadings, AirpodsSetting, AppleLink, NoiseMode, OneWay, Placement, PressSpeed,
    SwipeLength, Tune, TuneKind,
};
use dc_core::Freshness;

use crate::render::{reading, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(a: &AirpodsReadings) -> Vec<(String, String)> {
    let link = a.link.as_ref().map(|link| {
        let state = match link {
            AppleLink::Off => "off; turn it on with `dcx airpods-link <device> on`".to_owned(),
            AppleLink::On => "on".to_owned(),
            AppleLink::Stopped(why) => format!("stopped. {why}"),
        };
        ("Device Center's link".to_owned(), state)
    });
    let rows = vec![
        (
            "Noise control".to_owned(),
            reading(&a.noise_control, |w| {
                write_state(w, |v| mode(*v).to_owned())
            }),
        ),
        (
            "Ear detection".to_owned(),
            reading(&a.ear_detection, |v| worn(*v)),
        ),
    ];
    let tunes = TuneKind::ALL.map(|kind| {
        (
            title(kind).to_owned(),
            reading(a.tune(kind), |w| write_state(w, |v| word(*v).to_owned())),
        )
    });
    link.into_iter().chain(rows).chain(tunes).collect()
}

const fn title(kind: TuneKind) -> &'static str {
    match kind {
        TuneKind::ConversationalAwareness => "Conversational awareness",
        TuneKind::OneBudNoiseCancelling => "Noise cancelling with one earbud",
        TuneKind::PressSpeed => "Press speed",
        TuneKind::PersonalizedVolume => "Personalized volume",
        TuneKind::VolumeSwipe => "Volume swipe",
        TuneKind::VolumeSwipeLength => "Time between swipes",
    }
}

const fn word(tune: Tune) -> &'static str {
    match tune {
        Tune::ConversationalAwareness(on)
        | Tune::OneBudNoiseCancelling(on)
        | Tune::PersonalizedVolume(on)
        | Tune::VolumeSwipe(on) => {
            if on {
                "On"
            } else {
                "Off"
            }
        }
        Tune::PressSpeed(PressSpeed::Default) | Tune::VolumeSwipeLength(SwipeLength::Default) => {
            "Default"
        }
        Tune::PressSpeed(PressSpeed::Slower) => "Slower",
        Tune::PressSpeed(PressSpeed::Slowest) => "Slowest",
        Tune::VolumeSwipeLength(SwipeLength::Longer) => "Longer",
        Tune::VolumeSwipeLength(SwipeLength::Longest) => "Longest",
    }
}

/// What `dcx set` says after sending what the earbuds can't confirm.
pub(crate) fn sent(what: OneWay) -> String {
    let warning = if what == OneWay::EarDetection(false) {
        " Music won't pause when you take an earbud out."
    } else {
        ""
    };
    format!("Sent. The earbuds can't confirm it.{warning}")
}

/// The last value the device reported for the setting asked for, or why there is none.
pub(crate) fn confirmed_value(
    a: &AirpodsReadings,
    setting: AirpodsSetting,
) -> Result<(String, Freshness), String> {
    match setting {
        AirpodsSetting::NoiseControl(_) => {
            crate::confirmed(&a.noise_control, |v| mode(*v).to_owned())
        }
        AirpodsSetting::Tune(tune) => {
            crate::confirmed(a.tune(tune.kind()), |v| word(*v).to_owned())
        }
        AirpodsSetting::Send(_) => Err("the earbuds never say it".to_owned()),
    }
}

/// Where the earbuds are, without saying which is which: the device does not.
fn worn([first, second]: [Placement; 2]) -> String {
    if first == second {
        format!("Both {}", place(first))
    } else {
        format!("One {}, one {}", place(first), place(second))
    }
}

const fn place(v: Placement) -> &'static str {
    match v {
        Placement::InEar => "in the ear",
        Placement::OutOfEar => "out of the ear",
        Placement::InCase => "in the case",
        Placement::NotConnected => "not connected",
    }
}

const fn mode(v: NoiseMode) -> &'static str {
    match v {
        NoiseMode::Off => "Off",
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Transparency => "Transparency",
        NoiseMode::Adaptive => "Adaptive",
    }
}
