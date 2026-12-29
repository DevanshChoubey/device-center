//! What the page says of Corsair's special mode, in which alone one mouse takes a change (design/mock/visit.js).

use dc_api::headsets::SpecialMode;
use dc_api::input_devices::{InputSnapshot, InputState};

use super::name;
use crate::view::headset::Banner;

/// Under the last group of such a mouse.
pub(super) const FOOT: &str = "Every setting shows what the mouse last confirmed, in its own mode. Others have changed these settings on this model, but \
                               nobody has yet with Device Center. A change counts only when the mouse confirms it after the special mode is off.";

/// What is to be said of the special mode; `None` for every device but that one, and while it does not answer.
#[must_use]
pub fn special_banner(s: &InputSnapshot) -> Option<Banner> {
    if s.state != InputState::On {
        return None;
    }
    let name = name(s);
    let (warn, title, text) = match s.special {
        SpecialMode::Never => return None,
        SpecialMode::Before | SpecialMode::NoNote => (
            false,
            "A change takes a moment here.".to_owned(),
            "This mouse takes a change only in a special mode of Corsair's. Device Center switches it on, makes the one change, and switches it off \
             again. Its lights and stored buttons may pause for that moment.",
        ),
        SpecialMode::Owed => (
            true,
            format!("{name} may still be in Corsair's special mode."),
            "Unplug it and plug it in again if its buttons or lights behave oddly. Device Center keeps trying to switch the mode off.",
        ),
        SpecialMode::StillOwed => (
            true,
            format!("{name} is plugged in again and still in Corsair's special mode."),
            "Its battery can keep it running without the cable. Device Center is switching the mode off; this line goes away when the mouse says \
             that it is back.",
        ),
        SpecialMode::Back => (
            false,
            format!("{name} is back in its own mode."),
            "You can change it again.",
        ),
        SpecialMode::AnotherProgram => (
            false,
            "Another program has this mouse.".to_owned(),
            "It is in Corsair's special mode already, and Device Center did not do that. Close iCUE, OpenLinkHub or ckb-next to change it here.",
        ),
        SpecialMode::JustWoke => (
            false,
            "This computer may have just woken up.".to_owned(),
            "Changes are on again in half a minute.",
        ),
    };
    Some(Banner {
        warn,
        title,
        text: text.to_owned(),
    })
}

/// Whether the banner has the button that sends the way back again.
#[must_use]
pub fn can_try_now(s: &InputSnapshot) -> bool {
    s.state == InputState::On && matches!(s.special, SpecialMode::Owed | SpecialMode::StillOwed)
}

/// Whether a change that failed left it in its own mode for certain.
pub(super) const fn is_back(special: SpecialMode) -> bool {
    matches!(special, SpecialMode::Before | SpecialMode::Back)
}
