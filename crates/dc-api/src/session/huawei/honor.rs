//! AI awareness, the double taps and press and hold of Honor earbuds.

use dc_core::{Freshness, ReadError, Timestamp};

use super::Session;
use super::values::{expire, invalid, not_read_yet, read, report, silent, start as begin_one};
use crate::ApiError;
use crate::huawei::{
    AwarenessTime, Feature, HoldAction, HoldModes, HonorReadings, HuaweiModel, HuaweiSetting, Side,
    TapAction,
};
use crate::session::reading::asked_again as again;

/// Why a double tap that has a word is refused.
pub(super) const TAP_NOT_OFFERED: &str = "these earbuds do not offer this double tap";

/// Link up: what failed on an earlier link is not read yet.
pub(super) fn start(r: &mut HonorReadings, model: &HuaweiModel) {
    let lacks = |feature| model.lacks(feature);
    not_read_yet(&mut r.ai_awareness, lacks(Feature::AiAwareness));
    not_read_yet(&mut r.awareness_time, lacks(Feature::AwarenessTime));
    not_read_yet(&mut r.double_tap_left, lacks(Feature::DoubleTap));
    not_read_yet(&mut r.double_tap_right, lacks(Feature::DoubleTap));
    not_read_yet(&mut r.hold, lacks(Feature::Hold));
    not_read_yet(&mut r.hold_modes, lacks(Feature::HoldModes));
}

/// What had no reply is asked for once more.
pub(super) fn asked_again(r: &mut HonorReadings) {
    again(&mut r.ai_awareness);
    again(&mut r.awareness_time);
    again(&mut r.double_tap_left);
    again(&mut r.double_tap_right);
    again(&mut r.hold);
    again(&mut r.hold_modes);
}

/// What has not come had no reply.
pub(super) fn no_reply(r: &mut HonorReadings) {
    silent(&mut r.ai_awareness, ReadError::NoReply);
    silent(&mut r.awareness_time, ReadError::NoReply);
    silent(&mut r.double_tap_left, ReadError::NoReply);
    silent(&mut r.double_tap_right, ReadError::NoReply);
    silent(&mut r.hold, ReadError::NoReply);
    silent(&mut r.hold_modes, ReadError::NoReply);
}

/// Whether each has an answer.
pub(super) fn all_read(r: &HonorReadings) -> bool {
    read(&r.ai_awareness)
        && read(&r.awareness_time)
        && read(&r.double_tap_left)
        && read(&r.double_tap_right)
        && read(&r.hold)
        && read(&r.hold_modes)
}

/// The change of `feature` was given up. Of the two double taps only the one asked for waits.
pub(super) fn not_confirmed(r: &mut HonorReadings, feature: Feature) {
    match feature {
        Feature::AiAwareness => expire(&mut r.ai_awareness),
        Feature::AwarenessTime => expire(&mut r.awareness_time),
        Feature::DoubleTap => {
            expire(&mut r.double_tap_left);
            expire(&mut r.double_tap_right);
        }
        Feature::Hold => expire(&mut r.hold),
        Feature::HoldModes => expire(&mut r.hold_modes),
        Feature::NoiseControl
        | Feature::CancellingLevel
        | Feature::InEar
        | Feature::WearDetection
        | Feature::LowLatency
        | Feature::TouchControls
        | Feature::Equalizer
        | Feature::Gestures => {}
    }
}

/// Marks the reading as waiting; see `values::start`.
pub(super) fn begin(
    r: &mut HonorReadings,
    setting: HuaweiSetting,
    now: Timestamp,
    feature: Feature,
) -> Result<bool, ApiError> {
    match setting {
        HuaweiSetting::AiAwareness(v) => begin_one(&mut r.ai_awareness, v, now, feature),
        HuaweiSetting::AwarenessTime(v) => begin_one(&mut r.awareness_time, v, now, feature),
        HuaweiSetting::DoubleTap(Side::Left, v) => {
            begin_one(&mut r.double_tap_left, v, now, feature)
        }
        HuaweiSetting::DoubleTap(Side::Right, v) => {
            begin_one(&mut r.double_tap_right, v, now, feature)
        }
        HuaweiSetting::Hold(v) => begin_one(&mut r.hold, v, now, feature),
        HuaweiSetting::HoldModes(v) => begin_one(&mut r.hold_modes, v, now, feature),
        HuaweiSetting::NoiseControl(_)
        | HuaweiSetting::CancellingLevel(_)
        | HuaweiSetting::WearDetection(_)
        | HuaweiSetting::LowLatency(_)
        | HuaweiSetting::TouchControls(_)
        | HuaweiSetting::Equalizer(_)
        | HuaweiSetting::Gesture(..) => Err(ApiError::StateUnknown {
            feature: super::values::words(feature),
        }),
    }
}

impl Session {
    pub(super) fn ai_awareness(&mut self, byte: u8, freshness: Freshness) {
        self.switch(Feature::AiAwareness, "AI awareness", byte, freshness);
    }

    pub(super) fn awareness_time(&mut self, byte: u8, freshness: Freshness) {
        if self.model.lacks(Feature::AwarenessTime).is_some() {
            return;
        }
        let wanted = match self.wanted(Feature::AwarenessTime) {
            Some(HuaweiSetting::AwarenessTime(time)) => Some(time),
            Some(_) | None => None,
        };
        let value = AwarenessTime::from_byte(byte);
        let mut heard = super::Heard::Nothing;
        self.readings(|h| {
            heard = report(&mut h.honor.awareness_time, value, freshness, wanted);
        });
        self.heard(heard);
    }

    pub(super) fn double_tap(
        &mut self,
        [left, right]: [u8; 2],
        offered: Vec<u8>,
        freshness: Freshness,
    ) {
        if self.model.lacks(Feature::DoubleTap).is_some() {
            return;
        }
        let (on_left, on_right) = match self.wanted(Feature::DoubleTap) {
            Some(HuaweiSetting::DoubleTap(Side::Left, tap)) => (Some(tap), None),
            Some(HuaweiSetting::DoubleTap(Side::Right, tap)) => (None, Some(tap)),
            Some(_) | None => (None, None),
        };
        let (left, right) = (TapAction::from_byte(left), TapAction::from_byte(right));
        let mut heard = [super::Heard::Nothing; 2];
        self.readings(|h| {
            let r = &mut h.honor;
            r.taps_offered = offered;
            heard = [
                report(&mut r.double_tap_left, left, freshness, on_left),
                report(&mut r.double_tap_right, right, freshness, on_right),
            ];
        });
        for one in heard {
            self.heard(one);
        }
    }

    /// Whether the earbuds list this double tap. A list that is not there offers nothing.
    pub(super) fn offers_tap(&self, tap: TapAction) -> bool {
        let state = self.state.borrow();
        let known = tap
            .byte()
            .zip(state.huawei.as_ref())
            .is_none_or(|(byte, h)| h.honor.taps_offered.contains(&byte));
        // Before the first answer the state is what is not known, and `begin` says that.
        known
            || state
                .huawei
                .as_ref()
                .is_some_and(|h| h.honor.double_tap_left.value().is_none())
    }

    /// Both earbuds share it. Two different answers say something this app has no word for.
    pub(super) fn hold(&mut self, left: u8, right: u8, freshness: Freshness) {
        if self.model.lacks(Feature::Hold).is_some() {
            return;
        }
        let wanted = match self.wanted(Feature::Hold) {
            Some(HuaweiSetting::Hold(action)) => Some(action),
            Some(_) | None => None,
        };
        if left != right {
            if wanted.is_none() {
                self.readings(|h| h.honor.hold = invalid("press and hold", right));
            }
            return;
        }
        let value = HoldAction::from_byte(left);
        let mut heard = super::Heard::Nothing;
        self.readings(|h| heard = report(&mut h.honor.hold, value, freshness, wanted));
        self.heard(heard);
    }

    /// Both earbuds share them, as with [`Session::hold`].
    pub(super) fn hold_modes(&mut self, left: u8, right: u8, freshness: Freshness) {
        if self.model.lacks(Feature::HoldModes).is_some() {
            return;
        }
        let wanted = match self.wanted(Feature::HoldModes) {
            Some(HuaweiSetting::HoldModes(modes)) => Some(modes),
            Some(_) | None => None,
        };
        if left != right {
            if wanted.is_none() {
                self.readings(|h| h.honor.hold_modes = invalid("modes of press and hold", right));
            }
            return;
        }
        let value = HoldModes::from_byte(left);
        let mut heard = super::Heard::Nothing;
        self.readings(|h| heard = report(&mut h.honor.hold_modes, value, freshness, wanted));
        self.heard(heard);
    }
}
