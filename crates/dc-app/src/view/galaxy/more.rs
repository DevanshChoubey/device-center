//! The settings of the newer Galaxy Buds that only Samsung's own apps show, as rows of the page kit under the approved groups of
//! each Galaxy page (design/mock/brands/galaxy-more.js). A model has only the rows its own list has.

use dc_api::{
    DeviceSnapshot, GALAXY_CURVE_HZ, GALAXY_CURVE_LIMIT, GalaxyCurve, GalaxyEq, GalaxyReadings,
    GalaxySetting, GalaxySwitch, Setting, galaxy_pinches,
};
use dc_core::{Reading, WriteState};

use crate::view::kit::{Field, Kit, Page, Range, signed};
use crate::view::time::Now;
use crate::writes::Writes;

/// Which Galaxy page the rows are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The Sound page.
    Sound,
    /// The Noise Control page.
    Noise,
    /// The Ambient Sound page.
    Ambient,
    /// The Ear Detection page.
    Ear,
    /// The Controls & Gestures page.
    Controls,
}

/// Under the sliders of the own curve. What a step is in dB is in no source.
pub const CURVE_NOTE: &str = "The steps are those of Samsung's app, not decibels. The earbuds forget this curve when they turn off.";

/// The groups of a page and the switches in each.
const fn groups(place: Place) -> &'static [(&'static str, &'static [GalaxySwitch])] {
    use GalaxySwitch as S;
    match place {
        Place::Sound => &[
            (
                "Voices and volume",
                &[S::VoiceBoost, S::EvenVolume, S::AdaptiveVolume, S::SoundFit],
            ),
            ("Calls", &[S::ClearCalls]),
        ],
        Place::Noise => &[("Around you", &[S::Siren])],
        Place::Ambient => &[("People near you", &[S::ConversationBoost])],
        Place::Ear => &[("On the earbuds", &[S::PauseMedia, S::CallsInEar])],
        Place::Controls => &[(
            "Gestures",
            &[
                S::SingleTap,
                S::DoubleTap,
                S::TripleTap,
                S::TouchHold,
                S::DoubleTapCalls,
                S::TouchHoldCalls,
                S::Swipe,
            ],
        )],
    }
}

/// The switches a page shows, for the freshness of its values.
pub fn switches(place: Place) -> impl Iterator<Item = GalaxySwitch> {
    groups(place).iter().flat_map(|(_, s)| s.iter().copied())
}

/// The title of a switch and the line under it.
fn words(switch: GalaxySwitch, pinch: bool) -> (&'static str, Option<&'static str>) {
    let gesture = |tap, pinched| (if pinch { pinched } else { tap }, None);
    match switch {
        GalaxySwitch::PauseMedia => (
            "Pause by the earbuds",
            Some("The earbuds pause the music themselves when you take one out"),
        ),
        GalaxySwitch::CallsInEar => (
            "Calls in the earbuds when worn",
            Some("A call moves to the earbuds when you put them in"),
        ),
        GalaxySwitch::ClearCalls => (
            "Clearer calls",
            Some("The other person is easier to understand"),
        ),
        GalaxySwitch::Siren => (
            "Listen for sirens",
            Some("Ambient sound comes on when the earbuds hear a siren"),
        ),
        GalaxySwitch::AdaptiveVolume => (
            "Adaptive volume",
            Some("The volume follows the noise around you"),
        ),
        GalaxySwitch::SoundFit => (
            "Fit the sound to your ears",
            Some("Adjusts the sound to how the earbuds sit"),
        ),
        GalaxySwitch::VoiceBoost => ("Voice boost", Some("Makes voices clearer")),
        GalaxySwitch::EvenVolume => (
            "Even volume",
            Some("Brings quiet and loud parts closer together"),
        ),
        GalaxySwitch::ConversationBoost => (
            "Conversation boost",
            Some("Makes voices louder in the custom ambient sound"),
        ),
        GalaxySwitch::SingleTap => gesture("Single tap", "Single pinch"),
        GalaxySwitch::DoubleTap => gesture("Double tap", "Double pinch"),
        GalaxySwitch::TripleTap => gesture("Triple tap", "Triple pinch"),
        GalaxySwitch::TouchHold => gesture("Touch and hold", "Pinch and hold"),
        GalaxySwitch::DoubleTapCalls => gesture("Double tap in calls", "Double pinch in calls"),
        GalaxySwitch::TouchHoldCalls => {
            gesture("Touch and hold in calls", "Pinch and hold in calls")
        }
        GalaxySwitch::Swipe => ("Swipe", Some("Changes the volume")),
    }
}

/// Whether the earbuds use the own curve, as far as they said.
fn on_own_curve(eq: &Reading<WriteState<GalaxyEq>>) -> bool {
    eq.value()
        .is_some_and(|write| *write.shown() == GalaxyEq::Custom)
}

const BANDS: [&str; GALAXY_CURVE_HZ.len()] = [
    "63 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz",
];

/// The sliders of the own curve, while the earbuds use it. A change keeps the other bands.
fn curve(k: &mut Kit<'_>, g: &GalaxyReadings) {
    let Some(reading) = g.more.curve.as_ref().filter(|_| on_own_curve(&g.eq)) else {
        return;
    };
    k.group("Your own curve");
    let Some(now) = reading.value().map(|write| *write.shown()) else {
        k.value("Your own curve", reading, |_| String::new());
        return;
    };
    let limit = i32::from(GALAXY_CURVE_LIMIT);
    for (at, title) in BANDS.into_iter().enumerate() {
        k.slider(
            title,
            Field::from(reading).map(move |c: GalaxyCurve| c.0.get(at).copied().unwrap_or(0)),
            Range::new(limit.saturating_neg(), limit),
            signed,
            move |v| {
                let mut gains = now;
                if let Some(band) = gains.0.get_mut(at) {
                    *band = i8::try_from(v).unwrap_or(0);
                }
                Setting::Galaxy(GalaxySetting::Curve(gains))
            },
        );
    }
    k.group_note(CURVE_NOTE);
}

/// The groups of `place`, or `None` where the model has none of its rows.
pub fn page(s: &DeviceSnapshot, place: Place, writes: &Writes, now: &Now) -> Option<Page> {
    let g = s.galaxy.as_ref()?;
    let mut k = Kit::new(s, writes, now);
    if place == Place::Sound {
        curve(&mut k, g);
    }
    for (title, switches) in groups(place) {
        k.group(*title);
        for which in switches.iter().copied() {
            let Some(reading) = g.more.switches.get(&which) else {
                continue;
            };
            let (title, sub) = words(which, galaxy_pinches(s));
            let row = k.switch(title, reading, |on| {
                Setting::Galaxy(GalaxySetting::Switch(which, on))
            });
            if let Some(sub) = sub {
                row.sub(sub);
            }
        }
    }
    // The page around these groups says what every setting shows and how old the values are.
    match k.finish() {
        Page::Groups { groups, .. } if groups.is_empty() => None,
        Page::Groups { groups, .. } => Some(Page::Groups {
            groups,
            footnote: None,
        }),
        Page::Loading { groups, .. } if groups.is_empty() => None,
        page @ (Page::Loading { .. } | Page::Notice(_)) => Some(page),
    }
}

#[cfg(test)]
mod tests;
