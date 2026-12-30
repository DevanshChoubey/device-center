//! What `dcx` prints for the readings of AirPods and Beats.

use dc_api::airpods::{
    AirpodsReadings, AirpodsSetting, NoiseMode, Placement, SwipeLength, Tune, TuneKind,
};
use dc_core::Freshness;

use crate::render::{reading, switch, write_state};

/// The lines of a status block, as (label, text).
pub(crate) fn lines(a: &AirpodsReadings) -> Vec<(String, String)> {
    vec![
        (
            "Noise control".to_owned(),
            reading(&a.noise_control, |w| {
                write_state(w, |v| mode(*v).to_owned())
            }),
        ),
        (
            "Conversational awareness".to_owned(),
            reading(&a.conversational_awareness, |v| switch(*v)),
        ),
        (
            "Ear detection".to_owned(),
            reading(&a.ear_detection, |v| worn(*v)),
        ),
    ]
    .into_iter()
    .chain(TuneKind::ALL.map(|kind| {
        (
            title(kind).to_owned(),
            reading(a.tune(kind), |w| write_state(w, |v| word(*v).to_owned())),
        )
    }))
    .collect()
}

const fn title(kind: TuneKind) -> &'static str {
    match kind {
        TuneKind::PersonalizedVolume => "Personalized volume",
        TuneKind::VolumeSwipe => "Volume swipe",
        TuneKind::VolumeSwipeLength => "Time between swipes",
    }
}

const fn word(tune: Tune) -> &'static str {
    match tune {
        Tune::PersonalizedVolume(on) | Tune::VolumeSwipe(on) => {
            if on {
                "On"
            } else {
                "Off"
            }
        }
        Tune::VolumeSwipeLength(SwipeLength::Default) => "Default",
        Tune::VolumeSwipeLength(SwipeLength::Longer) => "Longer",
        Tune::VolumeSwipeLength(SwipeLength::Longest) => "Longest",
    }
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
