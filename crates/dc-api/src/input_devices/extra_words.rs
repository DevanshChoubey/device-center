//! What the app and `dcx` call the settings of [`super::extras`], the same in both.

use super::{Extra, ExtraTakes as Takes, ExtraView, Tap, extra_action, key_action_word};

const LAYOUT: &str =
    "Which keys are soldered or plugged in. It only tells programs which drawing fits";

/// What a key does that was never given anything else.
const OWN: &str = "its own function";

fn tap_words(tap: Tap) -> (&'static str, &'static str, &'static str) {
    match tap {
        Tap::Term => (
            "tap-or-hold",
            "Tap or hold",
            "A key held longer than this counts as held",
        ),
        Tap::PermissiveHold => (
            "hold-sooner",
            "Hold sooner",
            "A key counts as held when another one is pressed and let go meanwhile",
        ),
        Tap::HoldOnOther => (
            "hold-on-other-key",
            "Hold on another key",
            "A key counts as held as soon as another one is pressed",
        ),
        Tap::Retro => (
            "tap-after-hold",
            "Tap after holding",
            "A key held and let go alone still counts as tapped",
        ),
        Tap::QuickTerm => (
            "repeat-after-tap",
            "Repeat after a tap",
            "Pressed again within this time, a key repeats what it types when tapped",
        ),
        Tap::Chordal => (
            "hold-with-other-hand",
            "Hold with the other hand",
            "A key counts as held only together with a key of the other hand",
        ),
        Tap::Flow => (
            "tap-while-typing",
            "Tap while typing",
            "A key counts as tapped when the one before it was pressed less than this ago",
        ),
        Tap::Toggle => (
            "taps-for-layer",
            "Taps for a layer",
            "How many taps of a layer key keep the layer on",
        ),
        Tap::CodeDelay => (
            "tap-length",
            "Length of a tap",
            "How long the keyboard keeps a tapped key down",
        ),
        Tap::CapsDelay => (
            "caps-lock-length",
            "Length of a tap of Caps Lock",
            "The same for Caps Lock",
        ),
        Tap::Combo => (
            "combo-time",
            "Time for a combo",
            "Within this time all keys of a combo must be pressed",
        ),
        Tap::OneShotTaps => (
            "one-shot-taps",
            "Taps that lock a one-shot key",
            "How many taps hold it until it is tapped again; 0 is never",
        ),
        Tap::OneShotTime => (
            "one-shot-time",
            "Time of a one-shot key",
            "How long it waits for the next key; 0 is without end",
        ),
        Tap::AutoShift => (
            "auto-shift-time",
            "Time for Auto Shift",
            "Held this long, a key types its capital letter where Auto Shift is on",
        ),
    }
}

/// Its name for `dcx`. `label` is what the device's own list calls it ([`ExtraView::label`]).
#[must_use]
pub fn extra_name(which: Extra, label: &str) -> String {
    let count = |n: u8| u16::from(n).saturating_add(1);
    match which {
        Extra::Knob { layer, knob, right } => {
            let way = if right { "right" } else { "left" };
            format!("knob-{}-{way}-layer-{}", count(knob), count(layer))
        }
        Extra::Layout(at) => format!("layout-{}", count(at)),
        Extra::Tap(tap) => tap_words(tap).0.to_owned(),
        Extra::Key(_) => format!("key-{}", label.to_lowercase().replace(' ', "-")),
        Extra::Place(at) => format!("computer-{}", count(at)),
    }
}

/// Its title.
#[must_use]
pub fn extra_title(view: &ExtraView) -> String {
    match view.which {
        Extra::Knob { knob, right, .. } => {
            let way = if right { "right" } else { "left" };
            format!("Knob {}, turned {way}", u16::from(knob).saturating_add(1))
        }
        Extra::Layout(_) | Extra::Key(_) => view.label.clone(),
        Extra::Place(at) => format!("Computer {}", u16::from(at).saturating_add(1)),
        Extra::Tap(tap) => tap_words(tap).1.to_owned(),
    }
}

/// The line under its title.
#[must_use]
pub fn extra_sub(which: Extra) -> &'static str {
    match which {
        Extra::Knob { .. } => "What it does when it is turned this way",
        Extra::Layout(_) => LAYOUT,
        Extra::Tap(tap) => tap_words(tap).2,
        Extra::Key(_) => "What it does. The keyboard keeps it, also on another computer",
        Extra::Place(_) => "A computer this device can be with",
    }
}

/// One of its values, in words.
#[must_use]
pub fn extra_value(takes: &Takes, value: u32) -> String {
    match takes {
        Takes::Switch if value == 0 => "off".to_owned(),
        Takes::Switch => "on".to_owned(),
        Takes::Range { unit: "", .. } => value.to_string(),
        Takes::Range { unit, .. } => format!("{value} {unit}"),
        Takes::Choices(all) => {
            let name = all.iter().find(|c| c.0 == value).map(|c| c.1.clone());
            name.unwrap_or_else(|| value.to_string())
        }
        Takes::Stored { .. } if value == 0 => OWN.to_owned(),
        Takes::Keys | Takes::Stored { .. } => key_action_word(extra_action(takes, value)),
        Takes::Place => match value {
            2 => "this one",
            1 => "another one was connected here",
            _ => "nothing was connected here",
        }
        .to_owned(),
    }
}
