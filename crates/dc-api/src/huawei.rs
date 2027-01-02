//! The Huawei and Honor part of a device snapshot: the readings only these earbuds have, the
//! settings a front end can ask for, what each model takes, and how the snapshot is filled when no
//! session reads them.
//!
//! The batteries and the firmware are in the generic [`DeviceSnapshot`] fields; every Sony field is
//! `Unsupported`. This module is the only place a front end imports Huawei types from.

use dc_core::{Brand, DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::huawei::evidence::{AGREED, What, agreed};
use dc_protocol::huawei::gestures::Kind;
use dc_protocol::huawei::models::{Maker, Second, model_by_name};
use dc_protocol::wire::Basis;

pub use dc_protocol::huawei::gestures::{GestureAction, Slot};
pub use dc_protocol::huawei::messages::{
    AwarenessTime, CancellingLevel, EqPreset, HoldAction, HoldModes, NoiseMode, Side, TapAction,
};
pub use dc_protocol::huawei::models::{Feature, HuaweiModel};

use crate::DeviceSnapshot;
use crate::input_devices::NOT_TRIED_START;
use crate::session::reading::{time_out, update};

/// The readings only Huawei and Honor earbuds have. What a model lacks is `Unsupported` with the
/// reason.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HuaweiReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// The noise cancelling level; `Unsupported` while noise cancelling is not on.
    pub cancelling_level: Reading<WriteState<CancellingLevel>>,
    /// Whether each earbud is worn. The earbuds say so only when it changes; until then it is
    /// `NotReported`.
    pub in_ear: Vec<PartReading<bool>>,
    /// Wearing detection: the earbuds pause the music when one is taken out.
    pub wear_detection: Reading<WriteState<bool>>,
    /// Low latency.
    pub low_latency: Reading<WriteState<bool>>,
    /// The touch controls: on, or locked.
    #[serde(default = "unread_switch")]
    pub touch_controls: Reading<WriteState<bool>>,
    /// The equalizer preset.
    pub eq_preset: Reading<WriteState<EqPreset>>,
    /// The numbers of the presets the earbuds say they offer; empty while they have not said.
    #[serde(default)]
    pub eq_offered: Vec<u8>,
    /// AI awareness, the double taps and press and hold: Honor alone.
    #[serde(default = "HonorReadings::not_read")]
    pub honor: HonorReadings,
    /// The gestures of Huawei earbuds, those the model has, in the order to show them.
    #[serde(default)]
    pub gestures: Vec<GestureReading>,
}

/// A switch that an older snapshot does not have.
fn unread_switch() -> Reading<WriteState<bool>> {
    Reading::Error(ReadError::NotReadYet)
}

/// One gesture of Huawei earbuds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GestureReading {
    /// Which one.
    pub slot: Slot,
    /// What it does.
    pub reading: Reading<WriteState<GestureAction>>,
    /// What it can do: Huawei's list for the model, and of it what the earbuds list. Empty while they have not answered.
    pub offered: Vec<GestureAction>,
}

/// The readings only some Honor earbuds have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HonorReadings {
    /// AI awareness: the earbuds go to awareness while you speak.
    pub ai_awareness: Reading<WriteState<bool>>,
    /// How long AI awareness lasts after you stop speaking.
    pub awareness_time: Reading<WriteState<AwarenessTime>>,
    /// The double tap of the left earbud.
    pub double_tap_left: Reading<WriteState<TapAction>>,
    /// The double tap of the right earbud.
    pub double_tap_right: Reading<WriteState<TapAction>>,
    /// The bytes of the double taps the earbuds say they offer; empty while they have not said.
    pub taps_offered: Vec<u8>,
    /// What press and hold does, on both earbuds alike.
    pub hold: Reading<WriteState<HoldAction>>,
    /// The noise control modes press and hold steps through, on both earbuds alike.
    pub hold_modes: Reading<WriteState<HoldModes>>,
}

/// A setting a front end can ask Huawei or Honor earbuds to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HuaweiSetting {
    /// Change the noise control mode.
    NoiseControl(NoiseMode),
    /// Change the noise cancelling level, while noise cancelling is on.
    CancellingLevel(CancellingLevel),
    /// Turn wearing detection on or off.
    WearDetection(bool),
    /// Turn low latency on or off.
    LowLatency(bool),
    /// Turn the touch controls on, or lock them.
    TouchControls(bool),
    /// Change the equalizer preset.
    Equalizer(EqPreset),
    /// Turn AI awareness on or off.
    AiAwareness(bool),
    /// Change how long AI awareness lasts.
    AwarenessTime(AwarenessTime),
    /// Change the double tap of one earbud.
    DoubleTap(Side, TapAction),
    /// Change what press and hold does.
    Hold(HoldAction),
    /// Change the noise control modes press and hold steps through.
    HoldModes(HoldModes),
    /// Change one gesture of Huawei earbuds.
    Gesture(Slot, GestureAction),
}

impl HuaweiSetting {
    /// The feature it changes.
    #[must_use]
    pub const fn feature(self) -> Feature {
        match self {
            Self::NoiseControl(_) => Feature::NoiseControl,
            Self::CancellingLevel(_) => Feature::CancellingLevel,
            Self::WearDetection(_) => Feature::WearDetection,
            Self::LowLatency(_) => Feature::LowLatency,
            Self::TouchControls(_) => Feature::TouchControls,
            Self::Equalizer(_) => Feature::Equalizer,
            Self::AiAwareness(_) => Feature::AiAwareness,
            Self::AwarenessTime(_) => Feature::AwarenessTime,
            Self::DoubleTap(..) => Feature::DoubleTap,
            Self::Hold(_) => Feature::Hold,
            Self::HoldModes(_) => Feature::HoldModes,
            Self::Gesture(..) => Feature::Gestures,
        }
    }
}

/// The parts that are worn.
const EARS: [Part; 2] = [Part::Left, Part::Right];

/// The Huawei or Honor model of this device, or `None` for a device of another family.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static HuaweiModel> {
    s.huawei.as_ref()?;
    model_by_name(s.model?)
}

/// Why the model never takes a change of `feature`, or `None` when it does. It is the reason the
/// session refuses the change for.
#[must_use]
pub fn refuses(model: &HuaweiModel, feature: Feature) -> Option<&'static str> {
    model
        .nothing_sent()
        .or_else(|| model.never_changes(feature))
}

/// Why a change is refused while the earbuds hold another value than this app can set.
const NO_WAY_BACK: &str =
    "the earbuds use a value device-center could not set again, so it does not replace it";

/// Why no preset can be chosen on earbuds that do not list theirs.
const NO_LIST: &str = "the earbuds did not say which equalizer presets they have";

/// The equalizer presets to offer: the model's, and of these only what the earbuds list themselves.
#[must_use]
pub fn presets(model: &HuaweiModel, readings: &HuaweiReadings) -> Vec<EqPreset> {
    let offered = &readings.eq_offered;
    model
        .presets
        .iter()
        .filter(|(_, number)| offered.is_empty() || offered.contains(number))
        .map(|(preset, _)| *preset)
        .collect()
}

/// The double taps to offer: those this app has a word for, and of these what the earbuds list.
#[must_use]
pub fn taps(readings: &HuaweiReadings) -> Vec<TapAction> {
    [
        TapAction::PlayPause,
        TapAction::Next,
        TapAction::Previous,
        TapAction::Assistant,
        TapAction::Nothing,
    ]
    .into_iter()
    .filter(|tap| {
        tap.byte()
            .is_some_and(|byte| readings.honor.taps_offered.contains(&byte))
    })
    .collect()
}

/// The times of AI awareness to offer.
pub const AWARENESS_TIMES: [AwarenessTime; 3] = [
    AwarenessTime::Seconds5,
    AwarenessTime::Seconds10,
    AwarenessTime::Seconds30,
];

/// What press and hold can do.
pub const HOLD_ACTIONS: [HoldAction; 2] = [HoldAction::NoiseControl, HoldAction::Nothing];

/// The modes press and hold can step through.
pub const HOLD_MODES: [HoldModes; 4] = [
    HoldModes::All,
    HoldModes::CancellingAwareness,
    HoldModes::CancellingOff,
    HoldModes::OffAwareness,
];

/// That nobody has tried some changes on this model, and that they come from the maker's own app where
/// that is so; `None` where a project saw each of them work on a real pair.
#[must_use]
pub fn settings_not_tried(model: &HuaweiModel) -> Option<String> {
    let gestures = gestures_not_tried(model);
    let new: Vec<_> = AGREED
        .iter()
        .filter(|a| a.model == model.name && !a.tried)
        .filter_map(|a| match a.what {
            What::Has(feature) => Some((name(feature)?, a.basis)),
            What::Batteries => None,
        })
        .collect();
    if new.is_empty() && gestures.is_empty() {
        return None;
    }
    let names: Vec<&str> = new.iter().map(|(name, _)| *name).chain(gestures).collect();
    let official = new
        .iter()
        .all(|(_, basis)| matches!(basis, Basis::Official { .. }));
    let from = if official {
        " They come from the maker's own app."
    } else {
        ""
    };
    Some(format!(
        "{NOT_TRIED_START} these changes on this model yet: {}.{from} A change counts only when the \
         earbuds confirm it.",
        names.join(", ")
    ))
}

/// The gestures nobody is known to have changed on this model. All of them come from Huawei's app.
fn gestures_not_tried(model: &HuaweiModel) -> Vec<&'static str> {
    let offers = model.gestures().map_or(&[][..], |row| row.offers);
    let new = offers.iter().filter(|offer| !offer.tried);
    new.map(|offer| match offer.kind {
        Kind::DoubleTap | Kind::DoubleTapBoth => "double tap",
        Kind::TripleTap => "triple tap",
        Kind::Hold | Kind::HoldOne | Kind::HoldCycle => "press and hold",
        Kind::Steps | Kind::StepsOne => "noise modes of press and hold",
        Kind::Swipe | Kind::SwipeSides => "swipe",
        Kind::Pinch => "pinch",
        Kind::PinchHold => "pinch and hold",
    })
    .collect()
}

/// Why the noise modes of a press and hold that does something else are not changed.
const NOT_NOISE: &str = "available while press and hold is set to noise control";

/// What `slot` does by the last answer, or was asked to do.
fn gesture(readings: &HuaweiReadings, slot: Slot) -> Option<GestureAction> {
    let one = readings.gestures.iter().find(|g| g.slot == slot)?;
    shown(&one.reading).copied()
}

/// Why this gesture cannot be changed now, or `None`: it has a value this app could not put back, or it is the noise modes of a press
/// and hold that does something else.
#[must_use]
pub fn gesture_no_way_back(
    model: &HuaweiModel,
    readings: &HuaweiReadings,
    slot: Slot,
) -> Option<&'static str> {
    let row = model.gestures()?;
    let unknown = |byte| matches!(row.action(slot, byte), GestureAction::Unknown(_));
    let stuck = match gesture(readings, slot) {
        Some(GestureAction::Unknown(_)) => true,
        Some(GestureAction::Differs(left, right)) => unknown(left) || unknown(right),
        // Where only the list of the earbuds is offered, a value that is not in it could not be set again.
        Some(now) => {
            row.listed_only(slot.ask())
                && readings
                    .gestures
                    .iter()
                    .any(|one| one.slot == slot && !one.offered.contains(&now))
        }
        None => false,
    };
    if stuck {
        return Some(NO_WAY_BACK);
    }
    let hold = gesture(readings, slot.steps_of()?);
    (hold != Some(GestureAction::NoiseControl)).then_some(NOT_NOISE)
}

/// The name of a gesture's row.
#[must_use]
pub const fn gesture_title(slot: Slot) -> &'static str {
    match slot {
        Slot::DoubleTap => "Double tap",
        Slot::DoubleTapLeft => "Double tap, left",
        Slot::DoubleTapRight => "Double tap, right",
        Slot::TripleTapLeft => "Triple tap, left",
        Slot::TripleTapRight => "Triple tap, right",
        Slot::Hold | Slot::HoldCycle => "Press and hold",
        Slot::HoldLeft => "Press and hold, left",
        Slot::HoldRight => "Press and hold, right",
        Slot::Steps => "Noise modes to step through",
        Slot::StepsLeft => "Noise modes to step through, left",
        Slot::StepsRight => "Noise modes to step through, right",
        Slot::Swipe => "Swipe",
        Slot::SwipeLeft => "Swipe, left",
        Slot::SwipeRight => "Swipe, right",
        Slot::PinchOnce => "Pinch once",
        Slot::PinchTwice => "Pinch twice",
        Slot::PinchThreeTimes => "Pinch three times",
        Slot::PinchHoldLeft => "Pinch and hold, left",
        Slot::PinchHoldRight => "Pinch and hold, right",
    }
}

/// An action in the words of the page.
#[must_use]
pub fn gesture_words(action: GestureAction) -> String {
    let words = match action {
        GestureAction::PlayPause => "Play or pause",
        GestureAction::Next => "Next track",
        GestureAction::Previous => "Previous track",
        GestureAction::Assistant => "Voice assistant",
        GestureAction::NoiseControl => "Noise control",
        GestureAction::VolumeUp => "Volume up",
        GestureAction::VolumeDown => "Volume down",
        GestureAction::GameMode => "Game mode",
        GestureAction::Volume => "Volume",
        GestureAction::Track => "Next or previous track",
        GestureAction::CancellingOff => "Noise cancelling and off",
        GestureAction::AllModes => "Noise cancelling, awareness and off",
        GestureAction::CancellingAwareness => "Noise cancelling and awareness",
        GestureAction::OffAwareness => "Awareness and off",
        GestureAction::Nothing => "Nothing",
        GestureAction::Differs(..) => "Not the same on both earbuds",
        GestureAction::Unknown(raw) => return format!("Not recognised (0x{raw:02X})"),
    };
    words.to_owned()
}

/// What `slot` does, in the words of the page: one setting for both earbuds with two values names both.
#[must_use]
pub fn gesture_said(slot: Slot, action: GestureAction) -> String {
    if let GestureAction::Differs(left, right) = action {
        let [left, right] = [left, right].map(|byte| gesture_words(slot.meaning(byte)));
        return format!("Left: {left}. Right: {right}");
    }
    gesture_words(action)
}

/// A setting in the words of the page; which earbud is worn is none.
const fn name(feature: Feature) -> Option<&'static str> {
    match feature {
        Feature::NoiseControl => Some("noise control"),
        Feature::CancellingLevel => Some("noise cancelling level"),
        Feature::InEar => None,
        Feature::WearDetection => Some("wearing detection"),
        Feature::LowLatency => Some("low latency"),
        Feature::TouchControls => Some("touch controls"),
        Feature::Equalizer => Some("equalizer"),
        Feature::AiAwareness => Some("AI awareness"),
        Feature::AwarenessTime => Some("time of AI awareness"),
        Feature::DoubleTap => Some("double tap"),
        Feature::Hold => Some("press and hold"),
        Feature::HoldModes => Some("noise modes of press and hold"),
        Feature::Gestures => Some("gestures"),
    }
}

/// Why `feature` cannot be changed while the device reports these readings, or `None`. A change
/// without frames recorded from the model is made only from a value this app can also put back, so not
/// from a curve of the user's own, and a preset only where the earbuds list theirs.
#[must_use]
pub fn no_way_back(
    model: &HuaweiModel,
    feature: Feature,
    readings: &HuaweiReadings,
) -> Option<&'static str> {
    let honor = &readings.honor;
    let unknown = match feature {
        Feature::AwarenessTime => no_byte(&honor.awareness_time, |t| t.byte()),
        Feature::Hold => no_byte(&honor.hold, |h| h.byte()),
        Feature::HoldModes => no_byte(&honor.hold_modes, |m| m.byte()),
        Feature::NoiseControl
        | Feature::CancellingLevel
        | Feature::InEar
        | Feature::WearDetection
        | Feature::LowLatency
        | Feature::TouchControls
        | Feature::Equalizer
        | Feature::AiAwareness
        // One at a time: `tap_no_way_back` and `gesture_no_way_back`.
        | Feature::DoubleTap
        | Feature::Gestures => false,
    };
    if unknown {
        return Some(NO_WAY_BACK);
    }
    agreed(model.name, What::Has(feature))?;
    let unlisted = feature == Feature::Equalizer
        && shown(&readings.eq_preset).is_some()
        && readings.eq_offered.is_empty();
    if unlisted {
        return Some(NO_LIST);
    }
    let stuck = match feature {
        Feature::Equalizer => {
            shown(&readings.eq_preset).is_some_and(|p| model.preset_number(*p).is_none())
        }
        Feature::CancellingLevel => {
            shown(&readings.cancelling_level).is_some_and(|level| !model.levels.contains(level))
        }
        // Every mode and both positions of a switch are there; the rest is above.
        Feature::NoiseControl
        | Feature::InEar
        | Feature::WearDetection
        | Feature::LowLatency
        | Feature::TouchControls
        | Feature::AiAwareness
        | Feature::AwarenessTime
        | Feature::DoubleTap
        | Feature::Hold
        | Feature::HoldModes
        | Feature::Gestures => false,
    };
    stuck.then_some(NO_WAY_BACK)
}

/// Whether the device holds a value that has no byte to send.
fn no_byte<T>(reading: &Reading<WriteState<T>>, byte: impl Fn(&T) -> Option<u8>) -> bool {
    shown(reading).is_some_and(|value| byte(value).is_none())
}

fn shown<T>(reading: &Reading<WriteState<T>>) -> Option<&T> {
    reading.value().map(WriteState::shown)
}

/// Why the double tap of this earbud cannot be changed now: it has a value this app could not put back.
#[must_use]
pub fn tap_no_way_back(readings: &HuaweiReadings, side: Side) -> Option<&'static str> {
    let reading = match side {
        Side::Left => &readings.honor.double_tap_left,
        Side::Right => &readings.honor.double_tap_right,
    };
    no_byte(reading, |t| t.byte()).then_some(NO_WAY_BACK)
}

/// The noise control modes the model takes, in the order to show them.
#[must_use]
pub fn settable_modes(model: &HuaweiModel) -> &'static [NoiseMode] {
    match model.noise.map(|noise| noise.awareness) {
        Some(Some(_)) => &[
            NoiseMode::NoiseCancelling,
            NoiseMode::Off,
            NoiseMode::Awareness,
        ],
        Some(None) => &[NoiseMode::NoiseCancelling, NoiseMode::Off],
        None => &[],
    }
}

/// Whether a change of the mode repeats the level last reported in any mode, as Honor's app does.
pub(crate) fn repeats_level(model: &HuaweiModel) -> bool {
    model
        .noise
        .is_some_and(|noise| noise.cancelling == Second::Reported)
}

/// Whether every change of the mode carries the level last reported while noise cancelling was on.
pub(crate) fn keeps_level(model: &HuaweiModel) -> bool {
    model
        .noise
        .is_some_and(|noise| noise.cancelling == Second::Kept)
}

/// Why another mode than off is not asked for while no strength of noise cancelling was ever heard (the coordinator approved the
/// words under the owner's delegation, 2027-01-02).
pub(crate) const STRENGTH_UNKNOWN: &str = "These earbuds have not said yet how strong their noise cancelling is. Turn noise \
    cancelling on at the earbuds once, then change it here.";

/// Whether the model is told the strength heard with noise cancelling with its changes of the mode.
pub(crate) fn sends_strength(model: &HuaweiModel) -> bool {
    model
        .noise
        .is_some_and(|noise| matches!(noise.cancelling, Second::InUse | Second::OrDynamic))
}

/// Where the strength of noise cancelling that goes with a change comes from, on the models that are sent one.
#[must_use]
pub fn strength_note(model: &HuaweiModel) -> Option<&'static str> {
    const HEARD: &str = "Turning noise cancelling on uses the strength last heard on this computer, which may be older than \
        one set on the phone.";
    // The X10 Pro is sent 3 where none was heard: what `OpenFreebuds` sends them (`honor_earbuds_x10_pro.py`), tried on a real
    // pair. It is not known to be what the maker's app sends.
    const OR_DYNAMIC: &str = "Where this computer has heard no strength, 3 (dynamic) is sent. Turning \
        noise cancelling on uses the strength last heard on this computer, which may be older than one set on the phone.";
    let noise = model.noise?;
    sends_strength(model).then_some(if noise.cancelling == Second::OrDynamic {
        OR_DYNAMIC
    } else {
        HEARD
    })
}

/// [`strength_note`] for the earbuds of `snapshot`, after a change that turns a noise control mode other than off on.
#[must_use]
pub fn strength_note_after(
    snapshot: &DeviceSnapshot,
    setting: crate::Setting,
) -> Option<&'static str> {
    let crate::Setting::Huawei(HuaweiSetting::NoiseControl(mode)) = setting else {
        return None;
    };
    if mode == NoiseMode::Off {
        return None;
    }
    model_of(snapshot).and_then(strength_note)
}

/// What to say where a change of noise control was not confirmed on earbuds that take it only while worn (`OpenFreebuds`,
/// the Earbuds S2 and X10 Pro).
#[must_use]
pub fn worn_only_note(snapshot: &DeviceSnapshot) -> Option<&'static str> {
    const WORN_ONLY: &str = "These earbuds take the change only while they are worn.";
    let not_confirmed = snapshot.huawei.as_ref().is_some_and(|h| {
        matches!(
            h.noise_control.value(),
            Some(dc_core::WriteState::NotConfirmed { .. })
        )
    });
    let model = model_of(snapshot)?;
    (not_confirmed && ["HONOR Earbuds S2", "HONOR Earbuds X10 Pro"].contains(&model.name))
        .then_some(WORN_ONLY)
}

/// Whether the model's noise control is asked both ways and written to in the form that answers.
pub(crate) fn either(model: &HuaweiModel) -> bool {
    model
        .noise
        .is_some_and(|noise| noise.cancelling == Second::Either)
}

/// Whether the model's noise control has one of the oldest forms.
pub(crate) fn oldest_form(model: &HuaweiModel) -> bool {
    model
        .noise
        .is_some_and(|noise| matches!(noise.cancelling, Second::Scalar | Second::Either))
}

/// What the app can do with a model once it is listed.
pub(crate) fn support(model: &HuaweiModel) -> crate::Support {
    if model.has_settings() {
        crate::Support::CliOnly
    } else {
        crate::Support::NotPorted
    }
}

/// The brand of a model.
pub(crate) const fn brand(model: &HuaweiModel) -> Brand {
    match model.maker {
        Maker::Huawei => Brand::Huawei,
        Maker::Honor => Brand::Honor,
    }
}

/// The class of a model.
pub(crate) const fn class(model: &HuaweiModel) -> DeviceClass {
    model.class
}

/// The battery parts of a model.
pub(crate) const fn parts(model: &HuaweiModel) -> &'static [Part] {
    if model.one_battery {
        &[Part::Single]
    } else {
        &[Part::Left, Part::Right, Part::Case]
    }
}

impl HuaweiReadings {
    /// The readings when each the model has is `why`.
    pub(crate) fn unread(model: &HuaweiModel, why: &ReadError) -> Self {
        fn of<T>(model: &HuaweiModel, feature: Feature, why: &ReadError) -> Reading<T> {
            match model.nothing_sent().or_else(|| model.lacks(feature)) {
                Some(reason) => Reading::Unsupported {
                    reason: reason.to_owned(),
                },
                None => Reading::Error(why.clone()),
            }
        }
        Self {
            noise_control: of(model, Feature::NoiseControl, why),
            cancelling_level: of(model, Feature::CancellingLevel, why),
            in_ear: EARS
                .map(|part| PartReading {
                    part,
                    reading: of(model, Feature::InEar, why),
                })
                .to_vec(),
            wear_detection: of(model, Feature::WearDetection, why),
            low_latency: of(model, Feature::LowLatency, why),
            touch_controls: of(model, Feature::TouchControls, why),
            eq_preset: of(model, Feature::Equalizer, why),
            eq_offered: Vec::new(),
            honor: HonorReadings {
                ai_awareness: of(model, Feature::AiAwareness, why),
                awareness_time: of(model, Feature::AwarenessTime, why),
                double_tap_left: of(model, Feature::DoubleTap, why),
                double_tap_right: of(model, Feature::DoubleTap, why),
                taps_offered: Vec::new(),
                hold: of(model, Feature::Hold, why),
                hold_modes: of(model, Feature::HoldModes, why),
            },
            gestures: model.gestures().map_or_else(Vec::new, |row| {
                row.slots()
                    .map(|slot| GestureReading {
                        slot,
                        reading: of(model, Feature::Gestures, why),
                        offered: Vec::new(),
                    })
                    .collect()
            }),
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        fn stale<T>(r: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
            update(r, |old| {
                if end_writes { time_out(old) } else { old }.make_stale(since)
            });
        }
        let Self {
            noise_control,
            cancelling_level,
            in_ear,
            wear_detection,
            low_latency,
            touch_controls,
            eq_preset,
            eq_offered: _,
            honor,
            gestures,
        } = self;
        stale(noise_control, since, end_writes);
        stale(cancelling_level, since, end_writes);
        for ear in in_ear {
            update(&mut ear.reading, |old| old.make_stale(since));
        }
        stale(wear_detection, since, end_writes);
        stale(low_latency, since, end_writes);
        stale(touch_controls, since, end_writes);
        stale(eq_preset, since, end_writes);
        let HonorReadings {
            ai_awareness,
            awareness_time,
            double_tap_left,
            double_tap_right,
            taps_offered: _,
            hold,
            hold_modes,
        } = honor;
        stale(ai_awareness, since, end_writes);
        stale(awareness_time, since, end_writes);
        stale(double_tap_left, since, end_writes);
        stale(double_tap_right, since, end_writes);
        stale(hold, since, end_writes);
        stale(hold_modes, since, end_writes);
        for one in gestures {
            stale(&mut one.reading, since, end_writes);
        }
    }
}

impl HonorReadings {
    /// For a snapshot written before these readings were there.
    fn not_read() -> Self {
        fn no<T>() -> Reading<T> {
            Reading::Error(ReadError::NotReadYet)
        }
        Self {
            ai_awareness: no(),
            awareness_time: no(),
            double_tap_left: no(),
            double_tap_right: no(),
            taps_offered: Vec::new(),
            hold: no(),
            hold_modes: no(),
        }
    }
}

/// Fills the snapshot of a device that no session is reading: what the model has is `why`.
pub(crate) fn huawei_unreadable(s: &mut DeviceSnapshot, model: &HuaweiModel, why: &ReadError) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on Huawei and Honor earbuds".to_owned(),
        }
    }
    s.listening = no();
    s.equalizer = no();
    s.speak_to_chat = no();
    s.speak_to_chat_config = no();
    s.touch_functions = no();
    s.nc_cycle = no();
    s.dsee = no();
    s.pause_when_taken_off = no();
    s.auto_power_off = no();
    s.voice_notifications = no();
    s.paired_hosts = no();
    s.parts = parts(model);
    s.battery = parts(model)
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: unread(model, why),
        })
        .collect();
    s.firmware = unread(model, why);
    s.huawei = Some(Box::new(HuaweiReadings::unread(model, why)));
}

/// A reading every model has, unless nothing is sent to it.
fn unread<T>(model: &HuaweiModel, why: &ReadError) -> Reading<T> {
    match model.nothing_sent() {
        Some(reason) => Reading::Unsupported {
            reason: reason.to_owned(),
        },
        None => Reading::Error(why.clone()),
    }
}
