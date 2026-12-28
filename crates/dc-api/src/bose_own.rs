//! The words for what a Bose device has when it answers for it: its small switches and what its buttons do
//! (`dc_protocol::bose::own`). One place for the app and `dcx`.

use dc_core::Reading;
use dc_protocol::bose::messages::function as f;
use dc_protocol::bose::models::BOSE_MODELS;
use dc_protocol::bose::own::seen_on;

use crate::DeviceSnapshot;
use crate::bose_snapshot::{BoseReadings, BoseShortcut, Own};

/// The title of a switch.
#[must_use]
pub const fn bose_own_title(own: Own) -> &'static str {
    match own {
        Own::AutoVolume => "Adaptive volume",
        Own::KeepLevel => "Remember the noise cancelling level",
        Own::TouchControls => "Touch controls",
        Own::Ringtone => "Ring for calls",
        Own::Vibration => "Vibrate for calls",
        Own::Wearing => "Notice when worn",
        Own::WearPause => "Pause when taken off",
        Own::WearAnswer => "Answer by putting it on",
        Own::WearTransparency => "Let sound in with one earbud",
        Own::FlipToOff => "Turn off when upside down",
        Own::OffWhenStill => "Turn off when lying still",
    }
}

/// Its name in the JSON of `dcx`, and with `-` for `_` in `dcx set`.
#[must_use]
pub const fn bose_own_key(own: Own) -> &'static str {
    match own {
        Own::AutoVolume => "adaptive_volume",
        Own::KeepLevel => "keep_level",
        Own::TouchControls => "touch_controls",
        Own::Ringtone => "ring_for_calls",
        Own::Vibration => "vibrate_for_calls",
        Own::Wearing => "notice_when_worn",
        Own::WearPause => "pause_when_taken_off",
        Own::WearAnswer => "answer_by_wearing",
        Own::WearTransparency => "let_sound_in",
        Own::FlipToOff => "off_when_upside_down",
        Own::OffWhenStill => "off_when_still",
    }
}

/// The switches to show, in order. A device can have the pause, the answering and the transparency in two places; the one
/// with a row of its own is enough then.
#[must_use]
pub fn bose_own_shown(b: &BoseReadings) -> Vec<Own> {
    let twice = |own| match own {
        Own::WearPause => b.auto_pause.value().is_some(),
        Own::WearAnswer => b.auto_answer.value().is_some(),
        Own::WearTransparency => b.auto_transparency.value().is_some(),
        Own::AutoVolume
        | Own::KeepLevel
        | Own::TouchControls
        | Own::Ringtone
        | Own::Vibration
        | Own::Wearing
        | Own::FlipToOff
        | Own::OffWhenStill => false,
    };
    Own::ALL
        .into_iter()
        .filter(|own| b.own.contains_key(own) && !twice(*own))
        .collect()
}

/// What a button does, in words; `None` for a number this app does not know.
// derived-doc: `ActionButtonMode` of Bose's app (earshot 2da98aa `docs/bmap-from-bose-app-13.3.4.md`, after the table of the
// settings), read 2026-12-28; the words are ours.
#[must_use]
pub const fn bose_action(action: u8) -> Option<&'static str> {
    Some(match action {
        1 => "Voice assistant",
        2 => "Noise cancelling",
        3 => "Battery level",
        4 => "Play or pause",
        5 => "More noise cancelling",
        6 => "Less noise cancelling",
        7 => "Wake word on or off",
        9 => "Conversation mode",
        10 => "Next track",
        11 => "Previous track",
        12 => "Read notifications",
        13 => "Wind block",
        14 => "Nothing",
        16 => "Spotify",
        17 => "Next mode",
        18 => "Next volume",
        19 => "Immersive audio",
        _ => return None,
    })
}

/// The name of a button.
#[must_use]
pub const fn bose_button(button: u8) -> &'static str {
    match button {
        0 => "Noise cancelling button",
        2 => "Voice assistant button",
        3 => "Right shortcut",
        4 => "Left shortcut",
        16 => "Action button",
        128 => "Shortcut",
        _ => "Button",
    }
}

/// How it is pressed, where that needs saying.
#[must_use]
pub const fn bose_press(press: u8) -> Option<&'static str> {
    match press {
        5 | 9..=12 => Some("Press and hold"),
        6 => Some("Press twice"),
        7 => Some("Press twice and hold"),
        8 => Some("Press three times"),
        _ => None,
    }
}

/// Whether the button can be given another job: the device told more than one that this app knows.
#[must_use]
pub fn bose_shortcut_changes(shortcut: &BoseShortcut) -> bool {
    shortcut.offered.len() > 1
}

/// What was answered for and can be changed, though nobody is on record to have changed it on this model. Only of those with a
/// value, and as words inside a sentence.
pub(crate) fn not_tried(s: &DeviceSnapshot) -> Vec<String> {
    let model = BOSE_MODELS.iter().find(|m| Some(m.name) == s.model);
    let (Some(model), Some(b)) = (model, s.bose.as_ref()) else {
        return Vec::new();
    };
    let mut all: Vec<_> = bose_own_shown(b)
        .into_iter()
        .filter(|own| !seen_on(own.function(), model.id))
        .map(|own| bose_own_title(own).to_lowercase())
        .collect();
    let has_shortcut = b
        .shortcuts
        .iter()
        .any(|s| bose_shortcut_changes(s) && matches!(s.action, Reading::Value { .. }));
    if has_shortcut && !seen_on(f::BUTTONS, model.id) {
        all.push("what the button does".to_owned());
    }
    all
}

#[cfg(test)]
mod tests {
    use dc_protocol::bose::own::ACTIONS;

    use super::*;

    #[test]
    fn every_action_that_is_offered_has_words() {
        for action in 0..=u8::MAX {
            assert_eq!(
                bose_action(action).is_some(),
                ACTIONS.contains(&action),
                "{action}"
            );
        }
        let mut keys: Vec<_> = Own::ALL.into_iter().map(bose_own_key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Own::ALL.len());
    }
}
