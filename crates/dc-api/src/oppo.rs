//! The OPPO-family part of a device snapshot (`OnePlus` and Realme earbuds): the readings only
//! these earbuds have, the settings a front end can ask for, and how an OPPO-family device's
//! snapshot is filled when no session reads it.
//!
//! The family is recognised by its service UUID alone; the model (and with it the brand) comes
//! from the product id the earbuds report, so a snapshot starts as [`FAMILY_LABEL`] with no brand
//! and every reading an error, and the session fills in model, brand and parts once the earbuds
//! have said which they are.
//!
//! Battery, parts and firmware live in the generic [`DeviceSnapshot`] fields, so there is no
//! second battery anywhere. Every Sony-only field of an OPPO-family device is `Unsupported`, and
//! every OPPO-only reading of any other device is absent ([`DeviceSnapshot::oppo`] is `None`).
//!
//! This module is the only place a front end imports OPPO types from (`dc_api::oppo`).

use dc_core::{LinkState, Part, PartReading, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::oppo::bitmap::Capabilities;
use dc_protocol::oppo::guard::{
    CAPS_NOT_READ, every_change_off, set_eq_preset, untried, write_off, write_off_on_link,
};
use dc_protocol::oppo::messages::Request;

pub use dc_protocol::oppo::bass::{BassRange, Tone, Tones};
use dc_protocol::oppo::custom_eq::change_payload;
pub use dc_protocol::oppo::custom_eq::{CustomBand, CustomPreset};
pub use dc_protocol::oppo::gestures::{Gesture, GestureAction, GestureRow, Hold, Side};
use dc_protocol::oppo::guard::encode_custom_eq;
pub use dc_protocol::oppo::hosts::{Host, HostState};
pub use dc_protocol::oppo::models::{
    AncLevel, Bass, FAMILY_LABEL, Feature, NoiseMode, OppoEqPreset, OppoModel,
    SPEAKER_NOT_SUPPORTED, Speaker, model_by_full_name, model_by_label, model_by_product_id,
    speaker_by_label, unconfirmed_models,
};

use crate::DeviceSnapshot;
use crate::find_sound::FindSound;
use crate::input_devices::NOT_TRIED_START;
use crate::session::reading::time_out;

/// The readings only OPPO-family earbuds have. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). A setting that can be
/// changed is a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OppoReadings {
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// The equaliser preset.
    pub eq_preset: Reading<WriteState<OppoEqPreset>>,
    /// The bass level, in the model's own steps.
    pub bass_level: Reading<WriteState<i8>>,
    /// The three bass levels, on the models that have three.
    pub bass_tones: Reading<WriteState<Tones>>,
    /// The lowest and highest step the earbuds reported for their bass on this link; `None` before they did, and where the
    /// answer makes no sense: then the bass is not changed.
    pub bass_range: Option<BassRange>,
    /// In-ear detection on or off.
    pub in_ear_detection: Reading<WriteState<bool>>,
    /// Low-latency game mode on or off.
    pub game_mode: Reading<WriteState<bool>>,
    /// Dual connection on or off.
    pub dual_connection: Reading<WriteState<bool>>,
    /// Wind noise reduction on or off.
    pub wind_noise: Reading<WriteState<bool>>,
    /// Vocal enhancement on or off.
    pub vocal_enhancement: Reading<WriteState<bool>>,
    /// Spatial audio on or off.
    pub spatial_audio: Reading<WriteState<bool>>,
    /// High-res audio on or off.
    pub high_res: Reading<WriteState<bool>>,
    /// Dynamic bass on or off.
    pub dynamic_bass: Reading<WriteState<bool>>,
    /// Auto answer on or off.
    pub auto_answer: Reading<WriteState<bool>>,
    /// The hearing profile on or off: whether the earbuds apply the hearing record they hold.
    /// Missing in a snapshot saved before it was read: then "not read yet".
    #[serde(default = "not_read_yet")]
    pub hearing_profile: Reading<WriteState<bool>>,
    /// The custom equalizer presets the earbuds keep, as their list read on the link says.
    /// Missing in a snapshot saved before it was read: then "not read yet".
    #[serde(default = "not_read_yet")]
    pub custom_eq: Reading<Vec<CustomPreset>>,
    /// The curves as they were before this app first changed them, kept on this computer: what
    /// can be put back. Not a reading of the earbuds.
    #[serde(default)]
    pub custom_before: Vec<CustomCurve>,
    /// The devices the earbuds list for dual connection, in their order, as the list read on the
    /// link or their last push says. No address is kept. Read only. Missing in a snapshot saved
    /// before it was read: then "not read yet".
    #[serde(default = "not_read_yet")]
    pub hosts: Reading<Vec<Host>>,
    /// What each gesture of each bud does, as the gesture table read on this link says. Missing
    /// in a snapshot saved before gestures were read: then every gesture is "not read yet".
    #[serde(default)]
    pub gestures: OppoGestures,
    /// The product id of the model's row, once the earbuds have named their model: two models can
    /// share a name, so the model is found by this id. `None` while the model is not known, and in a
    /// snapshot saved before the id was kept.
    #[serde(default)]
    pub product_id: Option<u32>,
    /// The product id of the model the earbuds are only *taken for*, because their Bluetooth name is
    /// that model's full name and they have not said which model they are ([`recognised_by_name`]).
    /// The readings are then read as that model's; [`changed_by_name`] says whether any is changed.
    /// `None` once they said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_name: Option<u32>,
    /// The last link delivered no byte at all and was ended for it, and this one has delivered none
    /// yet: the earbuds are connected and not responding.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent_link: bool,
    /// The bytes of the last noise control report, while it names no mode of the model: what a person has to
    /// send us so that the mode can be added. The start of the report as the earbuds sent it, at most
    /// [`MAX_UNREAD_NOISE`] bytes; no name or address is in such a report. Empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub noise_unread: Vec<u8>,
    /// What the capabilities read on this link say about the switches that wait for them (game mode,
    /// 3D audio and dual connection, where the model's row leaves it to the link). Empty until they are read, and
    /// again once the link ends: another link's say nothing. Read it with [`switch_refusal`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub link_switches: Vec<LinkSwitch>,
    /// The find-my-earbuds sound this app started. Not a reading: the earbuds report no ringing
    /// state, so it only says what was sent and what they answered. Kept when the link ends, as
    /// they may go on ringing.
    #[serde(default)]
    pub find: FindSound,
}

/// The most bytes of [`OppoReadings::noise_unread`]: a report of one mode has at most six.
pub const MAX_UNREAD_NOISE: usize = 8;

/// Whether the earbuds' capabilities, read on this link, let a switch be changed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LinkSwitch {
    /// The switch.
    pub feature: Feature,
    /// Why a change is refused on this link; `None` where it is sent.
    pub refused: Option<String>,
}

/// An OPPO-family setting a front end can ask the device to change. One variant per writable
/// reading of [`OppoReadings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OppoSetting {
    /// Set the noise control mode.
    NoiseControl(NoiseMode),
    /// Select an equaliser preset of the model's table.
    EqPreset(OppoEqPreset),
    /// Set the bass level; refused unless dynamic bass is confirmed on and a ready-made EQ preset is in use.
    BassLevel(i8),
    /// Set one of the three bass levels, under the same conditions.
    BassTone(Tone, i8),
    /// Turn an on/off feature on or off.
    Switch(Feature, bool),
    /// Make one bud's gesture do an action the model offers for it.
    Gesture(Side, Gesture, GestureAction),
    /// Give a custom equalizer preset the earbuds already keep these gains; it also selects that
    /// preset. The curve as it was is kept on this computer first, and the change is confirmed only
    /// when the list read again shows it with every other curve unchanged. No preset is added or
    /// deleted.
    CustomEq(CustomCurve),
    /// Find my earbuds: make both buds play a tone, or stop it. It has no reading: the earbuds'
    /// acknowledgement is the confirmation, and nothing is sent again. A start is a sensitive action
    /// (rule A4): [`crate::DeviceManager::set`] refuses it ([`FIND_NEEDS_CONFIRMATION`]) and only
    /// [`crate::DeviceManager::find_earbuds`] sends it. Sent only where an owner line names it
    /// ([`dc_protocol::oppo::guard::FIND_NOT_NAMED`]) and the link's bitmap lists it.
    Find(FindAction),
}

/// What find my earbuds does. The command has no side byte, so both buds always ring together
/// (derived-private: PN-OPPO-420). Also the action of
/// [`GalaxySetting::Find`](crate::GalaxySetting::Find), which rings both earbuds too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FindAction {
    /// Both buds start playing a tone.
    Start,
    /// Both buds stop it.
    Stop,
}

/// Why [`crate::DeviceManager::set`] does not start find my earbuds: a start needs the user's
/// confirmation, through [`crate::DeviceManager::find_earbuds`].
pub const FIND_NEEDS_CONFIRMATION: &str =
    "ringing the earbuds needs a confirmation; nothing was sent";

/// The most bands a custom curve has (the ten-band models, derived-private: PN-OPPO-371).
pub const MAX_CUSTOM_BANDS: usize = 10;

/// The gains asked for one custom equalizer preset, band by band in the earbuds' order, in the
/// earbuds' own steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CustomCurve {
    preset: u8,
    gains: [i8; MAX_CUSTOM_BANDS],
    bands: u8,
    /// These gains are the ones kept from before: they go only onto the curve they were kept from.
    #[serde(default)]
    back: bool,
}

impl CustomCurve {
    /// The curve of preset `preset` with `gains`, one per band; `None` for no band or more than
    /// [`MAX_CUSTOM_BANDS`].
    #[must_use]
    pub fn new(preset: u8, gains: &[i8]) -> Option<Self> {
        let bands = u8::try_from(gains.len()).ok()?;
        if gains.is_empty() || gains.len() > MAX_CUSTOM_BANDS {
            return None;
        }
        let mut all = [0; MAX_CUSTOM_BANDS];
        for (slot, gain) in all.iter_mut().zip(gains) {
            *slot = *gain;
        }
        Some(Self {
            preset,
            gains: all,
            bands,
            back: false,
        })
    }

    /// The same curve as a put back: it is sent only while the preset is the one these gains were kept from, by number and
    /// name, and holds what this app left there.
    #[must_use]
    pub const fn put_back(mut self) -> Self {
        self.back = true;
        self
    }

    /// Whether this is a put back.
    #[must_use]
    pub const fn is_put_back(&self) -> bool {
        self.back
    }

    /// The preset's id.
    #[must_use]
    pub const fn preset(&self) -> u8 {
        self.preset
    }

    /// The gains, one per band.
    #[must_use]
    pub fn gains(&self) -> &[i8] {
        self.gains.get(..usize::from(self.bands)).unwrap_or(&[])
    }
}

/// Why no curve is changed where the earbuds keep none: this app does not add one.
pub const CUSTOM_EQ_NONE_SAVED: &str = "these earbuds keep no curve of your own, and Device Center does not add one. Save one in the maker's app first";

/// Why no curve is changed where two saved curves have one number: a change could reach the other.
pub const CUSTOM_EQ_SAME_NUMBER: &str =
    "the earbuds list two curves under one number, so Device Center only shows them";

/// Why nothing is put back where nothing is kept for the curve as it is now.
pub const CUSTOM_EQ_NOTHING_BACK: &str =
    "nothing is kept from before for this curve as it is now, so nothing was sent";

/// Why a curve is not changed that differs from the one shown when the change was asked for.
pub const CUSTOM_EQ_CHANGED: &str =
    "this curve changed on the earbuds meanwhile, so nothing was sent. Look at it again";

/// Why a curve is not changed whose name leaves no room for the curve in one message.
pub const CUSTOM_EQ_NAME_LONG: &str =
    "this curve's name is too long to send back, so Device Center only shows it";

/// Why no curve is changed while the curve as it is cannot be saved on this computer.
pub const CUSTOM_EQ_NOT_SAVED_HERE: &str =
    "the curve as it is now could not be saved on this computer, so nothing was sent";

/// Why a curve is not changed that has other bands, or a wider range, than its model is known to have.
pub const CUSTOM_EQ_BANDS_NOT_KNOWN: &str = "the earbuds report other bands or another range for this curve than their model is known to have, so Device Center only shows it";

/// Why a curve is not changed whose name cannot be sent back byte for byte.
pub const CUSTOM_EQ_NAME: &str =
    "this curve's name cannot be sent back unchanged, so Device Center only shows it";

/// What the app and `dcx` say beside a change of a curve.
pub const CUSTOM_EQ_UNTRIED: &str =
    "As far as we know, nobody has tried this change on these earbuds.";

/// Why the custom equalizer is not read on a link whose command bitmap does not list it (bit 34).
/// The next link reads it again where its bitmap allows.
pub const CUSTOM_EQ_NOT_LISTED: &str =
    "the earbuds do not list custom equalizer curves in their capabilities, so they are not read";

/// Why the custom equalizer is not read on a link where no command bitmap says anything of it (no
/// answer, another status, or too few bytes): the source reads it only where the bitmap lists it,
/// so nothing is asked without one.
pub const CUSTOM_EQ_CAPS_NOT_READ: &str =
    "the earbuds' capabilities are not read yet, so custom equalizer curves are not read";

/// Why the dual connection device list is not read on a link whose command bitmap does not list it
/// (bit 29). The next link reads it again where its bitmap allows.
pub const HOSTS_NOT_LISTED: &str = "the earbuds do not list their dual connection devices in their capabilities, so they are not read";

/// Why the dual connection device list is not read on a link where no command bitmap says anything
/// of it: the source reads it only where the bitmap lists it, so nothing is asked without one.
pub const HOSTS_CAPS_NOT_READ: &str =
    "the earbuds' capabilities are not read yet, so their dual connection devices are not read";

fn not_read_yet<T>() -> Reading<T> {
    Reading::Error(ReadError::NotReadYet)
}

/// The gestures of one bud.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BudGestures {
    /// One tap.
    pub single_tap: Reading<WriteState<GestureAction>>,
    /// Two taps.
    pub double_tap: Reading<WriteState<GestureAction>>,
    /// Three taps.
    pub triple_tap: Reading<WriteState<GestureAction>>,
    /// Touch and hold.
    pub long_press: Reading<WriteState<GestureAction>>,
}

/// The gestures of both buds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OppoGestures {
    /// The left bud.
    pub left: BudGestures,
    /// The right bud.
    pub right: BudGestures,
}

impl Default for OppoGestures {
    /// Every gesture "not read yet": nothing has been read, and nothing stands in for it.
    fn default() -> Self {
        Self::each(|_, _| Reading::Error(ReadError::NotReadYet))
    }
}

impl OppoGestures {
    /// Every gesture of both buds from `make`, called left bud first, in [`Gesture::ALL`] order.
    pub fn each(mut make: impl FnMut(Side, Gesture) -> Reading<WriteState<GestureAction>>) -> Self {
        let mut bud = |side| BudGestures {
            single_tap: make(side, Gesture::SingleTap),
            double_tap: make(side, Gesture::DoubleTap),
            triple_tap: make(side, Gesture::TripleTap),
            long_press: make(side, Gesture::LongPress),
        };
        Self {
            left: bud(Side::Left),
            right: bud(Side::Right),
        }
    }

    /// The reading of `side`'s `gesture`.
    #[must_use]
    pub fn get(&self, side: Side, gesture: Gesture) -> &Reading<WriteState<GestureAction>> {
        let bud = match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        };
        match gesture {
            Gesture::SingleTap => &bud.single_tap,
            Gesture::DoubleTap => &bud.double_tap,
            Gesture::TripleTap => &bud.triple_tap,
            Gesture::LongPress => &bud.long_press,
        }
    }

    /// Every reading with its bud and gesture, left bud first, in [`Gesture::ALL`] order.
    pub fn all(
        &self,
    ) -> impl Iterator<Item = (Side, Gesture, &Reading<WriteState<GestureAction>>)> {
        Side::ALL.into_iter().flat_map(move |side| {
            Gesture::ALL
                .into_iter()
                .map(move |gesture| (side, gesture, self.get(side, gesture)))
        })
    }

    /// The reading of `side`'s `gesture`, mutably.
    pub(crate) fn get_mut(
        &mut self,
        side: Side,
        gesture: Gesture,
    ) -> &mut Reading<WriteState<GestureAction>> {
        let bud = match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        };
        match gesture {
            Gesture::SingleTap => &mut bud.single_tap,
            Gesture::DoubleTap => &mut bud.double_tap,
            Gesture::TripleTap => &mut bud.triple_tap,
            Gesture::LongPress => &mut bud.long_press,
        }
    }

    /// Every reading, mutably, with its bud and gesture.
    pub(crate) fn each_mut(
        &mut self,
        mut each: impl FnMut(Side, Gesture, &mut Reading<WriteState<GestureAction>>),
    ) {
        for side in Side::ALL {
            for gesture in Gesture::ALL {
                each(side, gesture, self.get_mut(side, gesture));
            }
        }
    }
}

/// Whether a model has a gesture of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GestureGap {
    /// The model has it.
    Has,
    /// The model has no such gesture.
    NotOnModel,
    /// The source lists it and this app leaves it out on purpose: a neckband's one button, the Buds
    /// Air Pro's table, a hold for both buds at once ([`NOT_PORTED`]).
    NotPorted,
}

/// Whether `model` has `gesture`.
pub(crate) fn gesture_gap(model: &OppoModel, gesture: Gesture) -> GestureGap {
    if model.gestures_not_ported() {
        return GestureGap::NotPorted;
    }
    let Some(row) = model.gestures() else {
        return GestureGap::NotOnModel;
    };
    if row.has(gesture) {
        return GestureGap::Has;
    }
    match (gesture, row.hold) {
        (Gesture::LongPress, Hold::BothBuds) => GestureGap::NotPorted,
        (
            Gesture::SingleTap | Gesture::DoubleTap | Gesture::TripleTap | Gesture::LongPress,
            Hold::None | Hold::Options(_) | Hold::NoiseCycle | Hold::PerBud(_) | Hold::BothBuds,
        ) => GestureGap::NotOnModel,
    }
}

/// The request that would change `side`'s `gesture` to `action` on `model`, with the buttons of a
/// table yet to be read (one button: the guard's checks do not depend on which); `None` where the
/// model does not offer it.
pub(crate) fn gesture_request(
    model: &OppoModel,
    side: Side,
    gesture: Gesture,
    action: GestureAction,
    buttons: u8,
) -> Option<Request> {
    let row = model.gestures()?;
    if model.gestures_not_ported() || !row.offered(gesture).contains(&action) {
        return None;
    }
    Some(Request::SetGesture {
        side,
        gesture,
        buttons,
        function: action.byte(model.old_track_bytes()),
    })
}

const WITH_CASE: [Part; 3] = [Part::Left, Part::Right, Part::Case];
const LEFT_RIGHT: [Part; 2] = [Part::Left, Part::Right];
const LEFT_CASE: [Part; 2] = [Part::Left, Part::Case];
const RIGHT_CASE: [Part; 2] = [Part::Right, Part::Case];
const SINGLE: [Part; 1] = [Part::Single];
const NONE: [Part; 0] = [];

/// The battery parts of a model: both earbuds and the case, or one battery; none while the model
/// is not known. A model whose parts come from its battery reply starts as one battery, a reading
/// with no value until the reply names its parts ([`parts_carried`]).
pub(crate) fn parts(model: Option<&OppoModel>) -> &'static [Part] {
    match model {
        None => &NONE,
        Some(m) if m.parts_from_reply() => &SINGLE,
        Some(m) if m.left_right_case => &WITH_CASE,
        Some(_) => &SINGLE,
    }
}

/// The parts of a model whose parts come from its battery reply, once a battery list has named
/// `carried` (left, right, case): the named parts shown so far and those carried, in left, right,
/// case order. While at most one part has been named it stays one battery. The parts only grow: a
/// part a later list leaves out stays, and reads as that list says.
pub(crate) fn parts_carried(shown: &[Part], carried: [bool; 3]) -> &'static [Part] {
    let [left, right, case] = carried;
    let has = |part: Part, now: bool| now || shown.contains(&part);
    match (
        has(Part::Left, left),
        has(Part::Right, right),
        has(Part::Case, case),
    ) {
        (true, true, true) => &WITH_CASE,
        (true, true, false) => &LEFT_RIGHT,
        (true, false, true) => &LEFT_CASE,
        (false, true, true) => &RIGHT_CASE,
        (true | false, false, false) | (false, true, false) | (false, false, true) => &SINGLE,
    }
}

/// The model a snapshot names: its brand and model name, both set only once the product id has
/// been read.
pub(crate) fn model_of(s: &DeviceSnapshot) -> Option<&'static OppoModel> {
    let brand = s.brand?;
    let name = s.model?;
    match s.oppo.as_ref().and_then(|o| o.product_id) {
        // The id names the row; a row of another name means the snapshot is not that model.
        Some(id) => model_by_product_id(id).filter(|m| m.brand == brand && m.name == name),
        // No id kept: the name, which finds nothing when two rows share it.
        None => model_by_label(brand, name),
    }
}

/// The OPPO-family model of a device, once its earbuds have said which they are; `None` before
/// that and for every other family.
#[must_use]
pub fn model(s: &DeviceSnapshot) -> Option<&'static OppoModel> {
    s.oppo.as_ref()?;
    model_of(s)
}

/// The model earbuds are only taken for by their Bluetooth name, while they have not said which they
/// are ([`OppoReadings::by_name`]). Once they name their model [`model`] has it and this is `None`.
/// Whether anything is changed meanwhile says [`changed_by_name`].
#[must_use]
pub fn recognised_by_name(s: &DeviceSnapshot) -> Option<&'static OppoModel> {
    let id = s.oppo.as_ref()?.by_name?;
    if model_of(s).is_some() {
        return None;
    }
    model_by_product_id(id)
}

/// [`recognised_by_name`], where a setting the earbuds reported on this link is changed as on earbuds that
/// named the model: one an owner has confirmed, with a setting this app changes. Every other model
/// is only read until the earbuds say which they are.
#[must_use]
pub fn changed_by_name(s: &DeviceSnapshot) -> Option<&'static OppoModel> {
    recognised_by_name(s).filter(|m| takes_changes_by_name(m))
}

/// The rule of [`changed_by_name`] for a model. The session asks it too, and then checks every change as
/// it does on a model that named itself.
pub(crate) fn takes_changes_by_name(model: &OppoModel) -> bool {
    let switch = |f: &Feature| {
        changes_switch(model, *f)
            || write_off(model, &Request::SetFeatureSwitch(*f, true)) == Some(CAPS_NOT_READ)
    };
    let gesture = |g: Gesture| {
        [Side::Left, Side::Right]
            .into_iter()
            .any(|side| changes_gesture(model, side, g))
    };
    !model.is_unconfirmed()
        && (!reads_only(model)
            || model.features.iter().any(switch)
            || Gesture::ALL.into_iter().any(gesture))
}

/// The speaker a snapshot names, set once the product id has been read: recognised, and nothing of it
/// is read or changed ([`SPEAKER_NOT_SUPPORTED`]). `None` for every model of the table.
#[must_use]
pub fn speaker_of(s: &DeviceSnapshot) -> Option<&'static Speaker> {
    s.oppo.as_ref()?;
    speaker_by_label(s.brand?, s.model?)
}

/// A range for the checks that only ask whether the bass of a model is changed at all; a real change takes the earbuds' own.
const ANY_BASS_RANGE: Option<BassRange> = BassRange::new(-5, 5);

/// The request that sets the bass in the form `tone` says; `None` where the model has another form or none.
pub(crate) fn bass_request(
    model: &OppoModel,
    range: BassRange,
    level: i8,
    tone: Option<Tone>,
) -> Option<Request> {
    let form = if tone.is_some() {
        Bass::Tones
    } else {
        Bass::Level
    };
    (model.bass() == Some(form)).then_some(Request::SetBass { range, level, tone })
}

/// The request that changes `setting` on `model`; `None` where the model does not have it, does not
/// list the value, or it has no request of its own (a custom curve). A gesture's names
/// one button: the guard's checks do not depend on which.
fn request_of(model: &OppoModel, setting: OppoSetting) -> Option<Request> {
    match setting {
        OppoSetting::NoiseControl(mode) => {
            Some(Request::SetNoiseControl(model.noise_of(mode)?.set))
        }
        OppoSetting::EqPreset(preset) => Some(set_eq_preset(model, model.preset_id(preset)?)),
        OppoSetting::BassLevel(level) => bass_request(model, ANY_BASS_RANGE?, level, None),
        OppoSetting::BassTone(tone, level) => {
            bass_request(model, ANY_BASS_RANGE?, level, Some(tone))
        }
        OppoSetting::Switch(feature, on) => model
            .has(feature)
            .then_some(Request::SetFeatureSwitch(feature, on)),
        OppoSetting::Find(action) => Some(Request::Find(action == FindAction::Start)),
        OppoSetting::Gesture(side, gesture, action) => {
            gesture_request(model, side, gesture, action, 0b10)
        }
        OppoSetting::CustomEq(_) => None,
    }
}

/// Whether two of `list` have one number: then none of them is changed ([`CUSTOM_EQ_SAME_NUMBER`]).
#[must_use]
pub fn same_number(list: &[CustomPreset]) -> bool {
    let mut ids: Vec<u8> = list.iter().map(|p| p.id).collect();
    ids.sort_unstable();
    ids.windows(2).any(|w| matches!(w, [a, b] if a == b))
}

/// Whether this app changes the saved curve `preset` of `model`: it has the bands and a range the
/// model is known to have, and a name that can be sent back unchanged.
#[must_use]
pub fn curve_changeable(model: &OppoModel, preset: &CustomPreset) -> bool {
    let gains: Vec<i8> = preset.bands.iter().map(|b| b.gain).collect();
    change_payload(preset, &gains)
        .is_some_and(|payload| encode_custom_eq(model.product_id, 0, &payload).is_ok())
}

/// Whether this app sends `setting` to `model`: the model has it, and it is not on the protocol's
/// list of changes not made (`docs/oppo-id-audit.md`), whose reason `dcx` shows and a write is
/// refused with. [`change_refusal`] gives that reason. The value itself is not checked against the
/// readings (a write still needs a current one).
#[must_use]
pub fn changes(model: &OppoModel, setting: OppoSetting) -> bool {
    let Some(request) = request_of(model, setting) else {
        return false;
    };
    // The guard also refuses a function byte it does not send (voice assistant).
    let sent = !matches!(setting, OppoSetting::Gesture(..)) || request.encode(0).is_ok();
    sent && write_off(model, &request).is_none()
}

/// Why the bass is not changed while a person's own equalizer is in use: the earbuds keep the bass with the equalizer in
/// use, so a change would go to theirs (`docs/oppo-id-audit.md`, "The bass level").
pub const BASS_OWN_EQUALIZER: &str =
    "your own equalizer is in use and keeps its own bass. Choose an EQ preset to change it";
/// [`BASS_OWN_EQUALIZER`] on a model with three levels.
pub const LEVELS_OWN_EQUALIZER: &str =
    "your own equalizer is in use and keeps its own levels. Choose an EQ preset to change them";
/// Why the bass is not changed while the preset in use has a number this app does not know, or was not read.
pub const BASS_PRESET_NOT_KNOWN: &str =
    "Device Center does not know which EQ preset is in use, so it only shows the bass";

/// Why the bass is not changed where the earbuds report no range that makes sense: the write carries the one they
/// reported (Sony-Sound-Studio `docs/research/bass-controls.md` L34-36, c089ec8).
pub const BASS_NO_RANGE: &str =
    "these earbuds do not say how far their bass goes, so Device Center only shows it";

/// Why the bass is only shown while the earbuds report these readings; `None` while a ready-made preset of the model is
/// in use. The session asks the earbuds for the preset right before a change and again after it.
#[must_use]
pub fn bass_locked(o: &OppoReadings) -> Option<&'static str> {
    let raw = match &o.eq_preset {
        // A preset is a value only where the model's table lists it. One it lists by its number alone may still be a person's own.
        Reading::Value { value, .. } => {
            let OppoEqPreset::Unknown(id) = value.shown() else {
                return None;
            };
            Some(u32::from(*id))
        }
        Reading::Error(ReadError::InvalidValue { raw, .. }) => Some(*raw),
        Reading::Error(_) | Reading::Unsupported { .. } => None,
    };
    let own = o
        .custom_eq
        .value()
        .is_some_and(|list| list.iter().any(|preset| raw == Some(u32::from(preset.id))));
    if !own && o.eq_preset.value().is_some() {
        return None;
    }
    let three = !matches!(o.bass_tones, Reading::Unsupported { .. });
    Some(match (own, three) {
        (true, true) => LEVELS_OWN_EQUALIZER,
        (true, false) => BASS_OWN_EQUALIZER,
        (false, _) => BASS_PRESET_NOT_KNOWN,
    })
}

/// Whether this app changes the bass of `model`, in the form it has.
#[must_use]
pub fn changes_bass(model: &OppoModel) -> bool {
    changes(model, OppoSetting::BassLevel(0)) || changes(model, OppoSetting::BassTone(Tone::Low, 0))
}

/// Whether this app changes `setting` on `model` on some link: at once ([`changes`]), or once the
/// earbuds' capabilities read on the link allow it.
#[must_use]
pub fn may_change(model: &OppoModel, setting: OppoSetting) -> bool {
    changes(model, setting) || change_refusal(model, setting) == Some(CAPS_NOT_READ)
}

/// The settings of `model`, gestures aside, with a change this app offers though, as far as we know,
/// nobody has tried it on this model: the maker's app lists it for the model. Each is named as on the
/// page, and "some" says that other values of it were tried.
#[must_use]
pub fn not_tried(model: &OppoModel) -> Vec<&'static str> {
    let new = |setting| request_of(model, setting).is_some_and(|r| untried(model, &r));
    let split = |settings: Vec<OppoSetting>, every: &'static str, some: &'static str| {
        let offered = settings.into_iter().filter(|s| changes(model, *s));
        let (new, tried): (Vec<OppoSetting>, Vec<OppoSetting>) = offered.partition(|s| new(*s));
        match (new.is_empty(), tried.is_empty()) {
            (true, _) => None,
            (false, true) => Some(every),
            (false, false) => Some(some),
        }
    };
    let noise = model.noise.iter();
    let noise = noise.map(|n| OppoSetting::NoiseControl(n.mode)).collect();
    let presets = model.eq_presets.iter();
    let presets = presets.map(|(p, _)| OppoSetting::EqPreset(*p)).collect();
    let switches = Feature::ALL.into_iter().filter(|f| {
        let switch = OppoSetting::Switch(*f, true);
        new(switch) && may_change(model, switch)
    });
    let bass = match model.bass() {
        Some(Bass::Level) => Some((OppoSetting::BassLevel(0), "the bass level")),
        Some(Bass::Tones) => Some((
            OppoSetting::BassTone(Tone::Low, 0),
            "the dynamic bass levels",
        )),
        None => None,
    };
    let bass = bass
        .filter(|(setting, _)| changes(model, *setting) && new(*setting))
        .map(|(_, name)| name);
    split(noise, "noise control", "some noise control modes")
        .into_iter()
        .chain(split(presets, "the EQ preset", "some EQ presets"))
        .chain(bass)
        .chain(switches.map(|f| match f {
            Feature::HearingProfile => "the hearing profile",
            Feature::InEarDetection
            | Feature::GameMode
            | Feature::DualConnection
            | Feature::WindNoise
            | Feature::VocalEnhancement
            | Feature::SpatialAudio
            | Feature::HighRes
            | Feature::DynamicBass
            | Feature::AutoAnswer => f.name(),
        }))
        .collect()
}

/// That, as far as we know, nobody has tried the changes of [`not_tried`] on `model`, though the maker's
/// app lists them, and that a change of dual connection may cut the link for a moment. `None` where there is none.
#[must_use]
pub fn settings_not_tried(model: &OppoModel) -> Option<String> {
    let new = not_tried(model);
    let what = match new.as_slice() {
        [] => return None,
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
    // Turning it on restarted one model (docs/oppo-id-audit.md, "What stays closed, and why").
    let dual = if new.contains(&Feature::DualConnection.name()) {
        " When dual connection is changed, the earbuds may disconnect for a moment."
    } else {
        ""
    };
    Some(format!(
        "{NOT_TRIED_START} these changes on this model yet: {what}. They come from the maker's own list for this \
         model. A change counts only when the earbuds confirm it.{dual}"
    ))
}

/// That, as far as we know, nobody has tried to change a gesture of `model`, though two separate
/// sources agree how and this app offers it. `None` for every other model.
#[must_use]
pub fn gestures_not_tried(model: &OppoModel) -> Option<String> {
    let new = Gesture::ALL.into_iter().any(|gesture| {
        offered(model, gesture).into_iter().any(|action| {
            gesture_request(model, Side::Left, gesture, action, 0b10)
                .is_some_and(|request| untried(model, &request))
        })
    });
    new.then(|| {
        format!(
            "{NOT_TRIED_START} to change a gesture of this model yet. A change counts only when the earbuds \
             confirm it."
        )
    })
}

/// Why this app only reads `setting` on `model`, as a sentence without its capital and full stop.
/// `None` where it changes it, and where the model does not have it.
#[must_use]
pub fn change_refusal(model: &OppoModel, setting: OppoSetting) -> Option<&'static str> {
    write_off(model, &request_of(model, setting)?)
}

/// Whether one reason covers every setting of `model` (the Buds Wireless 3 of `200005`): nothing
/// shows how the model confirms a change. [`reads_only`] is also true for a model whose settings
/// each have a reason of their own.
#[must_use]
pub fn changes_nothing(model: &OppoModel) -> bool {
    every_change_off(model).is_some()
}

/// Whether `model` has anything besides its battery and firmware to show: a setting this app reads,
/// an equalizer whose presets it cannot name yet, or gestures.
#[must_use]
pub fn has_settings(model: &OppoModel) -> bool {
    !model.noise.is_empty()
        || !model.eq_presets.is_empty()
        || model.eq_not_ported()
        || model.bass().is_some()
        || model.has_custom_eq()
        || Feature::ALL.into_iter().any(|f| model.has(f))
        || (model.gestures().is_some() && !model.gestures_not_ported())
}

/// Why this app does not ring `model` (find my earbuds), or `None` where an owner line names it.
/// The link's bitmap is checked when it is sent: a `None` here can still be refused then.
#[must_use]
pub fn find_refusal(model: &OppoModel) -> Option<&'static str> {
    write_off(model, &Request::Find(true))
}

/// Whether this app changes `feature` on `model`, either way. `false` for a switch it only reads.
#[must_use]
pub fn changes_switch(model: &OppoModel, feature: Feature) -> bool {
    changes(model, OppoSetting::Switch(feature, true))
        && changes(model, OppoSetting::Switch(feature, false))
}

/// Why `feature` cannot be changed on `model` now, as a sentence without its capital and full stop,
/// or `None` where a change is accepted. Game mode, 3D audio and dual connection of the models whose row leaves
/// them to the link follow the capabilities read on it ([`OppoReadings::link_switches`]), by the check the
/// session makes again before it sends; every other switch is as [`changes_switch`] says: the
/// hearing profile keeps the answer it has with no link.
#[must_use]
pub fn switch_refusal(s: &DeviceSnapshot, model: &OppoModel, feature: Feature) -> Option<String> {
    if changes_switch(model, feature) {
        return None;
    }
    let linked = matches!(s.link, LinkState::Connected { .. });
    let on_link = s
        .oppo
        .as_ref()
        .filter(|_| linked)
        .and_then(|o| o.link_switches.iter().find(|l| l.feature == feature));
    if let Some(found) = on_link {
        return found.refused.clone();
    }
    let why = [true, false]
        .into_iter()
        .find_map(|on| change_refusal(model, OppoSetting::Switch(feature, on)));
    Some(why.unwrap_or(NOT_ON_MODEL).to_owned())
}

/// What `caps`, the capabilities read on a link, say about each switch of `model` that waits for
/// them; none while they are not read.
pub(crate) fn link_switches(model: &OppoModel, caps: Option<&Capabilities>) -> Vec<LinkSwitch> {
    let Some(caps) = caps else {
        return Vec::new();
    };
    let off = |feature, caps: Option<&Capabilities>| {
        [true, false]
            .into_iter()
            .find_map(|on| write_off_on_link(model, &Request::SetFeatureSwitch(feature, on), caps))
    };
    [
        Feature::GameMode,
        Feature::SpatialAudio,
        Feature::DualConnection,
    ]
    .into_iter()
    .filter(|f| model.has(*f) && off(*f, None) == Some(CAPS_NOT_READ))
    .map(|feature| LinkSwitch {
        feature,
        refused: off(feature, Some(caps)).map(str::to_owned),
    })
    .collect()
}

/// Whether this app changes `side`'s `gesture` on `model` to any action. `false` where it only reads
/// it (the bitmap read on a link can still refuse it there).
#[must_use]
pub fn changes_gesture(model: &OppoModel, side: Side, gesture: Gesture) -> bool {
    offered(model, gesture)
        .iter()
        .any(|a| changes(model, OppoSetting::Gesture(side, gesture, *a)))
}

/// The actions `model` offers for `gesture`, in the source's order; none where it has no such
/// gesture or its gestures are not ported.
#[must_use]
pub fn offered(model: &OppoModel, gesture: Gesture) -> Vec<GestureAction> {
    match model.gestures() {
        Some(row) if !model.gestures_not_ported() => row.offered(gesture),
        Some(_) | None => Vec::new(),
    }
}

/// Whether this app only reads every setting of `model` the app's page shows (the Buds Wireless 3):
/// no change of any of them is sent to it. Gestures are not counted: they have a page of their own
/// ([`changes_gesture`] says whether they are changed).
#[must_use]
pub fn reads_only(model: &OppoModel) -> bool {
    let noise = model
        .noise
        .iter()
        .any(|n| changes(model, OppoSetting::NoiseControl(n.mode)));
    let eq = model
        .eq_presets
        .iter()
        .any(|(p, _)| changes(model, OppoSetting::EqPreset(*p)));
    let bass = changes_bass(model);
    let switch = model.features.iter().any(|f| changes_switch(model, *f));
    !(noise || eq || bass || switch)
}

/// Why a switch the model does not have is not changed.
const NOT_ON_MODEL: &str = "these earbuds do not have it";

fn error<T>(why: &ReadError) -> Reading<T> {
    Reading::Error(why.clone())
}

/// Why a setting of an unconfirmed model whose row gives nothing to read is not read: nothing
/// says the model lacks it, so it is not called missing (rule A1).
pub(crate) const NO_DATA: &str = "no data for this model yet";

fn unsupported<T>(model: &OppoModel) -> Reading<T> {
    let reason = if model.has_no_data() {
        NO_DATA.to_owned()
    } else {
        format!("not on {}", model.name)
    };
    Reading::Unsupported { reason }
}

/// Why the gestures are not read on a link whose bitmap has bit 3 (gestures) clear. The next link
/// reads them again where its bitmap allows.
pub(crate) const GESTURES_NOT_LISTED: &str =
    "the earbuds do not list gestures in their capabilities, so they are not read";

/// Why a setting the source lists for a model, and this app leaves out on purpose, is neither read
/// nor changed ([`OppoModel::switch_not_ported`]). It is not
/// called missing: the source says the model has it (rule A1).
pub(crate) const NOT_PORTED: &str = "not supported yet";

/// `Unsupported` as not ported where `out` says the model's setting is left out on purpose, else
/// as [`gate_by`].
fn not_ported_or<T>(
    model: Option<&OppoModel>,
    why: &ReadError,
    out: impl FnOnce(&OppoModel) -> bool,
    has: impl FnOnce(&OppoModel) -> bool,
) -> Reading<T> {
    match model {
        Some(m) if out(m) => Reading::Unsupported {
            reason: NOT_PORTED.to_owned(),
        },
        _ => gate_by(model, why, has),
    }
}

/// Why the equalizer of a model whose presets have no name of ours yet is neither read nor
/// changed. It is not called missing: the model has one (rule A1).
pub(crate) const EQ_NOT_PORTED: &str = "this model's equalizer presets are not supported yet";

/// The equalizer reading of a model: `error`, `Unsupported` as not ported where the model has an
/// equalizer with no preset of ours, or as not on the model.
fn eq_gated<T>(model: Option<&OppoModel>, why: &ReadError) -> Reading<T> {
    match model {
        Some(m) if m.eq_not_ported() => Reading::Unsupported {
            reason: EQ_NOT_PORTED.to_owned(),
        },
        _ => gate_by(model, why, |m| !m.eq_presets.is_empty()),
    }
}

/// `error`, unless the model lacks the thing.
fn gated<T>(has: bool, model: &OppoModel, why: &ReadError) -> Reading<T> {
    if has { error(why) } else { unsupported(model) }
}

/// `error`, or `Unsupported` when the model is known and `has` says it lacks the thing; with no
/// model, always `error`.
fn gate_by<T>(
    model: Option<&OppoModel>,
    why: &ReadError,
    has: impl FnOnce(&OppoModel) -> bool,
) -> Reading<T> {
    match model {
        Some(m) => gated(has(m), m, why),
        None => error(why),
    }
}

fn stale<T>(reading: &mut Reading<WriteState<T>>, since: Timestamp, end_writes: bool) {
    let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
    *reading = if end_writes { time_out(old) } else { old }.make_stale(since);
}

impl OppoReadings {
    /// Every reading for `why`, except those the model lacks or whose setting is not ported yet
    /// (rule A1); with no model, every reading is `why`.
    pub(crate) fn for_model(model: Option<&OppoModel>, why: &ReadError) -> Self {
        let switch =
            |f: Feature| not_ported_or(model, why, |m| m.switch_not_ported(f), |m| m.has(f));
        Self {
            noise_control: gate_by(model, why, |m| !m.noise.is_empty()),
            eq_preset: eq_gated(model, why),
            bass_level: gate_by(model, why, |m| m.bass() == Some(Bass::Level)),
            bass_tones: gate_by(model, why, |m| m.bass() == Some(Bass::Tones)),
            bass_range: None,
            in_ear_detection: switch(Feature::InEarDetection),
            game_mode: switch(Feature::GameMode),
            dual_connection: switch(Feature::DualConnection),
            wind_noise: switch(Feature::WindNoise),
            vocal_enhancement: switch(Feature::VocalEnhancement),
            spatial_audio: switch(Feature::SpatialAudio),
            high_res: switch(Feature::HighRes),
            dynamic_bass: switch(Feature::DynamicBass),
            auto_answer: switch(Feature::AutoAnswer),
            hearing_profile: switch(Feature::HearingProfile),
            custom_eq: gate_by(model, why, OppoModel::has_custom_eq),
            custom_before: Vec::new(),
            hosts: gate_by(model, why, |m| m.has(Feature::DualConnection)),
            gestures: OppoGestures::each(|_, gesture| match model {
                None => error(why),
                Some(m) => match gesture_gap(m, gesture) {
                    GestureGap::Has => error(why),
                    GestureGap::NotOnModel => unsupported(m),
                    GestureGap::NotPorted => Reading::Unsupported {
                        reason: NOT_PORTED.to_owned(),
                    },
                },
            }),
            product_id: model.map(|m| m.product_id),
            by_name: None,
            silent_link: false,
            noise_unread: Vec::new(),
            link_switches: Vec::new(),
            find: FindSound::Quiet,
        }
    }

    /// Every reading `Unsupported` for `reason`: the device named a model that is not in the
    /// table (or a speaker, which has a name and no row), so nothing here can be read or written.
    pub(crate) fn unrecognised(reason: &str) -> Self {
        let no = || reason.to_owned();
        Self {
            noise_control: Reading::Unsupported { reason: no() },
            eq_preset: Reading::Unsupported { reason: no() },
            bass_level: Reading::Unsupported { reason: no() },
            bass_tones: Reading::Unsupported { reason: no() },
            bass_range: None,
            in_ear_detection: Reading::Unsupported { reason: no() },
            game_mode: Reading::Unsupported { reason: no() },
            dual_connection: Reading::Unsupported { reason: no() },
            wind_noise: Reading::Unsupported { reason: no() },
            vocal_enhancement: Reading::Unsupported { reason: no() },
            spatial_audio: Reading::Unsupported { reason: no() },
            high_res: Reading::Unsupported { reason: no() },
            dynamic_bass: Reading::Unsupported { reason: no() },
            auto_answer: Reading::Unsupported { reason: no() },
            hearing_profile: Reading::Unsupported { reason: no() },
            custom_eq: Reading::Unsupported { reason: no() },
            custom_before: Vec::new(),
            hosts: Reading::Unsupported { reason: no() },
            gestures: OppoGestures::each(|_, _| Reading::Unsupported { reason: no() }),
            product_id: None,
            by_name: None,
            silent_link: false,
            noise_unread: Vec::new(),
            link_switches: Vec::new(),
            find: FindSound::Quiet,
        }
    }

    /// The reading of a feature switch.
    #[must_use]
    pub fn switch(&self, feature: Feature) -> &Reading<WriteState<bool>> {
        match feature {
            Feature::InEarDetection => &self.in_ear_detection,
            Feature::GameMode => &self.game_mode,
            Feature::DualConnection => &self.dual_connection,
            Feature::WindNoise => &self.wind_noise,
            Feature::VocalEnhancement => &self.vocal_enhancement,
            Feature::SpatialAudio => &self.spatial_audio,
            Feature::HighRes => &self.high_res,
            Feature::DynamicBass => &self.dynamic_bass,
            Feature::AutoAnswer => &self.auto_answer,
            Feature::HearingProfile => &self.hearing_profile,
        }
    }

    /// The reading of a feature switch, mutably.
    pub(crate) fn switch_mut(&mut self, feature: Feature) -> &mut Reading<WriteState<bool>> {
        match feature {
            Feature::InEarDetection => &mut self.in_ear_detection,
            Feature::GameMode => &mut self.game_mode,
            Feature::DualConnection => &mut self.dual_connection,
            Feature::WindNoise => &mut self.wind_noise,
            Feature::VocalEnhancement => &mut self.vocal_enhancement,
            Feature::SpatialAudio => &mut self.spatial_audio,
            Feature::HighRes => &mut self.high_res,
            Feature::DynamicBass => &mut self.dynamic_bass,
            Feature::AutoAnswer => &mut self.auto_answer,
            Feature::HearingProfile => &mut self.hearing_profile,
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` (the link dropped) a pending write
    /// is not confirmed first (rule A5); without it a pending write stays pending.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        stale(&mut self.noise_control, since, end_writes);
        stale(&mut self.eq_preset, since, end_writes);
        stale(&mut self.bass_level, since, end_writes);
        stale(&mut self.bass_tones, since, end_writes);
        self.bass_range = None;
        for feature in Feature::ALL {
            stale(self.switch_mut(feature), since, end_writes);
        }
        let curves = std::mem::replace(&mut self.custom_eq, Reading::Error(ReadError::LinkDropped));
        self.custom_eq = curves.make_stale(since);
        let hosts = std::mem::replace(&mut self.hosts, Reading::Error(ReadError::LinkDropped));
        self.hosts = hosts.make_stale(since);
        self.gestures
            .each_mut(|_, _, reading| stale(reading, since, end_writes));
        self.link_switches.clear();
    }
}

/// Fills the snapshot of an OPPO-family device that no session is reading: its parts and
/// battery, the firmware, the OPPO readings and the Sony fields. The model comes from the
/// snapshot itself (brand and model name); with none, nothing is known to be missing and every
/// reading carries `why`.
fn apply(s: &mut DeviceSnapshot, why: &ReadError) {
    let model = model_of(s);
    let speaker = speaker_of(s).is_some();
    fill_sony_fields(s, model);
    s.parts = parts(model);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: error(why),
        })
        .collect();
    s.firmware = error(why);
    let readings = if speaker {
        // Still true with no link: these are not failed reads.
        OppoReadings::unrecognised(SPEAKER_NOT_SUPPORTED)
    } else {
        OppoReadings::for_model(model, why)
    };
    put_readings(s, readings);
}

/// Gives the snapshot these readings. The earbuds may go on ringing whatever is read from them, so
/// what is known of their sound stays; so does what is known of the link.
pub(crate) fn put_readings(s: &mut DeviceSnapshot, readings: OppoReadings) {
    let (find, silent_link) = s.oppo.as_ref().map_or_default(|o| (o.find, o.silent_link));
    let custom_before = s
        .oppo
        .as_mut()
        .map_or_default(|o| std::mem::take(&mut o.custom_before));
    s.oppo = Some(Box::new(OppoReadings {
        custom_before,
        silent_link,
        find,
        ..readings
    }));
}

/// The Sony-only fields of an OPPO-family device: `Unsupported`, naming the model (or the family
/// while the model is not known).
pub(crate) fn fill_sony_fields(s: &mut DeviceSnapshot, model: Option<&OppoModel>) {
    let name = model
        .map(OppoModel::label)
        .or_else(|| speaker_of(s).map(|speaker| speaker.label.to_owned()))
        .unwrap_or_else(|| FAMILY_LABEL.to_owned());
    let not_available = || format!("not available on {name}");
    s.listening = Reading::Unsupported {
        reason: not_available(),
    };
    s.equalizer = Reading::Unsupported {
        reason: not_available(),
    };
    s.speak_to_chat = Reading::Unsupported {
        reason: not_available(),
    };
    s.speak_to_chat_config = Reading::Unsupported {
        reason: not_available(),
    };
    s.touch_functions = Reading::Unsupported {
        reason: not_available(),
    };
    s.nc_cycle = Reading::Unsupported {
        reason: not_available(),
    };
    s.dsee = Reading::Unsupported {
        reason: not_available(),
    };
    s.pause_when_taken_off = Reading::Unsupported {
        reason: not_available(),
    };
    s.auto_power_off = Reading::Unsupported {
        reason: not_available(),
    };
    s.voice_notifications = Reading::Unsupported {
        reason: not_available(),
    };
    s.paired_hosts = Reading::Unsupported {
        reason: not_available(),
    };
}

/// Every reading of an OPPO-family device becomes `why`, except those its model lacks. Used while
/// no session can run: the control channel is busy, the device went away, or nothing has
/// connected yet.
pub(crate) fn oppo_unreadable(s: &mut DeviceSnapshot, why: &ReadError) {
    apply(s, why);
}

#[cfg(test)]
mod tests;
