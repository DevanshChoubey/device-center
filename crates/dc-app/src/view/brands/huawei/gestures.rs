//! The gestures of Huawei earbuds: taps, press and hold with its noise modes, swipe and pinch
//! (design/mock/brands/huawei.js, approved 2026-12-29 by the coordinator, under the owner's delegation).

use dc_api::Setting;
use dc_api::huawei::{
    GestureAction, GestureReading, HuaweiModel, HuaweiReadings, HuaweiSetting, Slot,
    gesture_no_way_back, gesture_said, gesture_title, gesture_words,
};
use dc_core::WriteState;

use super::plain;
use crate::view::kit::{Field, Kit};

/// A row for each gesture the model has.
pub(super) fn rows(k: &mut Kit<'_>, model: &HuaweiModel, r: &HuaweiReadings) {
    for one in &r.gestures {
        let slot = one.slot;
        let to = |action| Setting::Huawei(HuaweiSetting::Gesture(slot, action));
        let title = gesture_title(slot);
        let row = if let Some((does, sub)) = pinch(slot).filter(|(does, _)| on_or_off(one, *does)) {
            let on = Field::from(&one.reading).map(|a: GestureAction| a == does);
            k.switch(title, on, |on| {
                to(if on { does } else { GestureAction::Nothing })
            })
            .sub(sub)
        } else {
            let options: Vec<(String, GestureAction)> = one
                .offered
                .iter()
                .map(|a| (gesture_words(*a), *a))
                .collect();
            k.choice(
                title,
                &one.reading,
                &options,
                |a| gesture_said(slot, *a),
                to,
            )
        };
        row.locked(gesture_no_way_back(model, r, slot).map(plain));
    }
}

/// A pinch does one thing or nothing: the thing, and the line that says it.
const fn pinch(slot: Slot) -> Option<(GestureAction, &'static str)> {
    match slot {
        Slot::PinchOnce => Some((GestureAction::PlayPause, "Plays or pauses")),
        Slot::PinchTwice => Some((GestureAction::Next, "Next track")),
        Slot::PinchThreeTimes => Some((GestureAction::Previous, "Previous track")),
        Slot::DoubleTap
        | Slot::DoubleTapLeft
        | Slot::DoubleTapRight
        | Slot::TripleTapLeft
        | Slot::TripleTapRight
        | Slot::Hold
        | Slot::HoldLeft
        | Slot::HoldRight
        | Slot::HoldCycle
        | Slot::Steps
        | Slot::StepsLeft
        | Slot::StepsRight
        | Slot::Swipe
        | Slot::SwipeLeft
        | Slot::SwipeRight
        | Slot::PinchHoldLeft
        | Slot::PinchHoldRight => None,
    }
}

/// Whether a switch can say it: `does`, nothing, or no answer. Two values for two earbuds, or an unknown one, it cannot.
fn on_or_off(one: &GestureReading, does: GestureAction) -> bool {
    let shown = one.reading.value().map(WriteState::shown);
    shown.is_none_or(|a| *a == does || *a == GestureAction::Nothing)
}
