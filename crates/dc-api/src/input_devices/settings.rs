//! Reading and changing the settings of one mouse or keyboard, on the service's thread.
//!
//! What a device said is kept for a short time only: before a change it is asked again. A change counts only when
//! the device then says that it has the value that was asked for (rules A5, H5).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use dc_core::constants::{Constants, Text};
use dc_core::{Clock, DeviceId, Freshness, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::input::corsair::ironclaw::is_wired;
use dc_protocol::input::settings::WholeBlock;
use dc_protocol::input::settings::{self, Dialog, Glance, InUse, LightBytes, Settings};
use dc_protocol::input::trial::{Opened, Trial};
use dc_protocol::input::{Family, Model, unstored};
use dc_transport::input::{HidError, InputBus, Interface};

use super::check::{ChangeNote, changes_something};
use super::known::{not_requested, request};
use super::{
    InputField, InputSetting, InputSettings, InputSnapshot, InputState, Known, LightEffect, Limits,
    NO_ACCESS, NO_ACCESS_SETTINGS, Offer, Shared, VIA_NO_ACCESS, Worker, exchange, hear,
    why_no_access,
};
use crate::session::reading::{fail, observe, observe_as, update};
use crate::{ApiError, WriteOutcome};

/// How long what a device said of its settings may be used for a change. Its own buttons change them too.
pub(super) const FRESH: Duration = Duration::from_secs(10);

/// Its model has no known settings.
const NO_SETTINGS: &str = "Device Center knows no settings of this model yet";
pub(crate) const NO_ANSWER: &str = "the device gave no answer; it may be asleep or out of reach";
/// A change that ended before anything that changes the device went out.
pub(crate) const NOT_SENT: &str = "the change was not sent, because the device did not answer as expected before it; \
     it may be asleep or out of reach. Try again";
/// While another program asks a keyboard how deep its keys are, the keyboard tells everybody who has it open. Such an answer is not looked at, and ends
/// the conversation. This is what is said then, with the name of the maker's program.
pub(crate) fn read_by_another(family: Family) -> &'static str {
    match family {
        Family::MchoseHe => {
            "another program, such as M HUB, is reading this keyboard now. Close it, then try again"
        }
        // No other keyboard does this.
        Family::Wooting
        | Family::Razer
        | Family::RongYuan
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula => {
            "another program, such as Wootility, is reading this keyboard now. Close it, then try again"
        }
    }
}
/// It answered, or did not, and named no settings.
const NOTHING_NAMED: &str = "the device named no settings; it may be asleep, or be a model whose \
                             settings are not known yet";
/// The dialog takes less than the limits of an offer can say.
pub(super) const NO_COLOUR: &str = "this device needs a colour for this light effect";
pub(super) const A_COLOUR: &str = "this device takes no colour for this light effect";
/// How the model keeps a colour is not known for certain, so none is sent.
pub(super) const OWN_COLOUR: &str = "the colour of this device cannot be chosen yet";
pub(super) const A_SPEED: &str = "this device takes no speed for this light effect";
/// No two sources say how another stage is chosen on it.
const STAGE_BY_BUTTON: &str = "which DPI stage is used is changed with the button on this mouse. The values of the stages can be \
     changed here";
const STAGE_NOT_TOLD: &str = "this mouse does not tell which DPI stage is in use, so none is chosen from here. The \
     values of the stages can be changed here";
pub(super) const NOT_NOW: &str = "this device cannot be asked for this change";
const FAILED: &str = "the system reported an error while the device was asked; try again";
/// When the offer's own reason cannot be passed on.
const READ_ONLY: &str = "this setting can only be read";

type Change = fn(&'static Model, u8, &Settings, &InputSetting) -> Option<Box<dyn Dialog>>;

type ShortLook = fn(&'static Model, u8, &InUse, &[Offer]) -> Option<Box<dyn Glance>>;

/// Where the conversations about settings come from. Whatever they are, they can send only frames that the guard
/// made. In a build that ships it is always [`Dialogs::REAL`] for a real device.
#[derive(Debug, Clone, Copy)]
pub(super) struct Dialogs {
    pub(super) read: fn(&'static Model, u8) -> Option<Box<dyn Dialog>>,
    pub(super) change: Change,
    /// A change that the device does not store (`dc_protocol::input::unstored`).
    pub(super) for_now: Change,
    pub(super) glance: ShortLook,
    /// Whether an exchange sends something that changes the device.
    pub(super) alters: fn(&dc_protocol::input::Exchange) -> bool,
    /// How long an answer may be used for a change.
    pub(super) fresh: Duration,
    /// How often a followed device is looked at (`live.rs`).
    pub(super) pace: [Duration; 3],
}

impl Dialogs {
    pub(super) const REAL: Self = Self {
        read: settings::read,
        change: settings::change,
        for_now: unstored::change,
        glance: settings::glance,
        alters: changes_something,
        fresh: FRESH,
        pace: super::live::PACE,
    };
}

/// How long a change is to last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lasts {
    /// As the pages change it: a device that has a memory for it stores it.
    Usual,
    /// Until the device loses power: it must not store it. For a game, and for the program in front.
    UntilNoPower,
}

/// Why a change is not made when the device must not store it.
pub(super) const STORES: &str = "the device may store this, so it is changed by hand only";

/// What a device last said of its settings, and when.
pub(super) struct Read {
    pub(super) settings: Settings,
    /// For a report ([`Dialog::light_bytes`]).
    pub(super) light: Option<LightBytes>,
    at: Instant,
}

/// Why a conversation about settings gave nothing.
#[derive(PartialEq)]
pub(super) enum Fault {
    /// The device said, or its receiver did, that it is asleep or out of reach.
    Away,
    /// Nothing usable came.
    Silent,
    /// It could not be reached at all.
    Hid(HidError),
    /// The service is stopping.
    Stopping,
    /// It answered, and another program reads it, so nothing more was asked.
    ReadByAnother,
}

/// How a conversation went.
pub(super) struct Heard {
    pub(super) settings: Settings,
    light: Option<LightBytes>,
    /// What a person may try on it.
    trials: Vec<Trial>,
    /// What is open on it since a trial.
    opened: Vec<Opened>,
    /// How the device puts the value it was asked for and took ([`Dialog::taken_as`]).
    taken_as: Option<InputSetting>,
    /// Something was sent, or may have been: from here on the device may have taken a change.
    sent: bool,
    /// How many reports that change something were given to the system.
    pub(super) changes: usize,
    error: Option<HidError>,
    stopped: bool,
    /// Of a device that takes its settings in one block ([`Dialog::whole_block`]).
    pub(super) block: Option<WholeBlock>,
}

impl Heard {
    /// What the device said, when it said anything of use.
    pub(super) fn usable(&self) -> Result<(), Fault> {
        let values = || self.settings.values.iter().map(|(_, value)| value);
        if self.stopped {
            return Err(Fault::Stopping);
        }
        if values().any(|v| *v == Err(ReadError::NotConnected)) {
            return Err(Fault::Away);
        }
        let any = values().any(Result::is_ok);
        match &self.error {
            // One transfer failed: what was read before it stands.
            Some(HidError::Os(_)) if any => Ok(()),
            Some(error) => Err(Fault::Hid(error.clone())),
            None if values().all(|v| *v == Err(ReadError::NoReply)) => Err(Fault::Silent),
            None => Ok(()),
        }
    }

    /// Whether the conversation came to its end without a single setting.
    fn names_nothing(&self) -> bool {
        !self.stopped && self.error.is_none() && self.settings == Settings::default()
    }

    /// The value the device gave for `field`.
    pub(super) fn value(&self, field: InputField) -> Option<InputSetting> {
        let of_field = |(f, value): &(InputField, Result<InputSetting, ReadError>)| {
            let value = value.as_ref().ok()?;
            (*f == field && value.field() == field).then(|| value.clone())
        };
        self.settings.values.iter().rev().find_map(of_field)
    }
}

/// Whether a device of this family that names no setting can be one that has none we know. The others are asked only
/// for settings their model is known to have.
fn can_have_nothing(family: Family) -> bool {
    match family {
        // An ATK receiver can carry a mouse that the maker's list does not name, and an MCHOSE one a mouse of which only the
        // battery is known.
        // So can the Omni receiver of ASUS.
        Family::Logitech
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious | Family::Aula => true,
        Family::Razer
        | Family::RongYuan
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        // Of these only what the keys do is known.
        | Family::Wooting | Family::MchoseHe => false,
    }
}

/// Whether a change of `field` can change other settings too, which are then all read again.
pub(super) fn alters_others(family: Family, field: InputField) -> bool {
    match field {
        // One of these mice starts its sensor anew with it, and the DPI too: docs/input-id-audit.md, "SteelSeries".
        InputField::PollingRate if family == Family::SteelSeries => true,
        InputField::Dpi
        | InputField::DpiStages
        | InputField::DpiActive
        | InputField::Profile
        | InputField::OnboardProfiles
        // It can change how often the mouse reports.
        | InputField::KeyOff(_)
        | InputField::PerformanceMode
        | InputField::Wheel
        | InputField::SmartReel
        | InputField::Light(_)
        | InputField::Brightness(_) => true,
        InputField::PollingRate
        | InputField::StageColours
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::LiftOff
        | InputField::LitFor(_)
        | InputField::SleepAfter
        | InputField::Sleep(_)
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::ArrowSwap
        | InputField::Layers
        | InputField::KeySystem
        | InputField::LayoutOptions
        | InputField::Debounce
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::WheelStage
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::ThumbWheelReversed
        | InputField::Rotation
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::ReceiverLamp
        | InputField::ReceiverLamps
        | InputField::ScreenBrightness
        | InputField::More(_)
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst
        | InputField::WheelAcceleration => false,
    }
}

/// A setting as an error names it.
fn name_of(field: InputField) -> Text {
    match field {
        InputField::Dpi => "DPI",
        InputField::DpiStages => "list of DPI stages",
        InputField::DpiActive => "Profile 1 DPI stage",
        InputField::StageColours => "list of the colours of the stages",
        InputField::DpiShift | InputField::DpiStart => "number of a DPI stage",
        InputField::LiftOff => "lift-off distance",
        InputField::PollingRate => "polling rate",
        InputField::SleepAfter | InputField::Sleep(_) => "sleep time",
        InputField::Debounce => "debounce time",
        InputField::Wheel => "wheel mode",
        InputField::WheelAcceleration => "wheel acceleration",
        InputField::SmartReel => "smart reel",
        InputField::StraightLines => "straight lines",
        InputField::MotionSync => "motion sync",
        InputField::RippleControl => "ripple control",
        InputField::WheelRelease => "speed that frees the wheel",
        InputField::WheelForce => "wheel force",
        InputField::PerformanceMode | InputField::SensorMode => "performance mode",
        InputField::WheelStage => "wheel stage",
        InputField::KeyLight | InputField::KeysLit => "light of the keys",
        InputField::ScrollReversed => "scroll direction",
        InputField::ThumbWheelReversed => "direction of the thumb wheel",
        InputField::PointerSpeed => "pointer speed",
        InputField::FnKeysFirst => "mode of the F keys",
        InputField::KeyOff(_) => "keys that are switched off",
        InputField::KeySystem => "system the keys are for",
        InputField::LitFor(_) => "time the light stays on",
        InputField::Haptics => "vibration",
        InputField::RapidAllTheWay => "rapid trigger all the way",
        InputField::Rotation => "rotation of the sensor",
        InputField::DynamicSensitivity => "dynamic sensitivity",
        InputField::SensitivityCurve => "curve of dynamic sensitivity",
        InputField::ReceiverLamp => "lamp of the receiver",
        InputField::ReceiverLamps => "lamps of the receiver",
        InputField::ScreenBrightness => "brightness of the screen",
        InputField::More(more) => more.within(),
        InputField::CrownSmooth => "crown mode",
        InputField::Profile => "profile",
        InputField::OnboardProfiles => "onboard profiles",
        InputField::ArrowSwap => "arrow swap",
        InputField::Layers => "number of layers",
        InputField::LayoutOptions => "layout options",
        InputField::Light(_) => "light",
        InputField::Brightness(_) => "brightness",
    }
}

/// An offer's reason, for an error.
pub(super) fn reason(why: &str) -> Text {
    static REASONS: Constants<str> = Constants::new();
    REASONS.keep(why.into()).unwrap_or(READ_ONLY)
}

/// Whether `setting` can be asked for, from what the device offers.
fn allowed(offers: &[Offer], setting: &InputSetting, model: &Model) -> Result<(), ApiError> {
    let field = setting.field();
    let offer = offers
        .iter()
        .find(|o| o.field == field)
        .ok_or(ApiError::FeatureNotOnModel {
            feature: name_of(field),
            model: model.name,
        })?;
    if let Some(why) = &offer.read_only {
        return Err(ApiError::Refused {
            reason: reason(why),
        });
    }
    if let (dc_core::input::Limits::Light { colours: false, .. }, InputSetting::Light(_, light)) =
        (&offer.limits, setting)
        && light.colour.is_some()
    {
        return Err(ApiError::Refused { reason: OWN_COLOUR });
    }
    if !offer.takes(setting) {
        return Err(ApiError::InvalidValue {
            what: name_of(field),
        });
    }
    Ok(())
}

/// Why there is no conversation for a change that its offer takes. Nothing was sent.
pub(super) fn not_taken(setting: &InputSetting) -> ApiError {
    let reason = match setting {
        InputSetting::Light(_, light) if light.speed.is_some() => A_SPEED,
        InputSetting::Light(_, light) if light.colour.is_some() => A_COLOUR,
        InputSetting::Light(_, light) if light.effect != LightEffect::Off => NO_COLOUR,
        InputSetting::Light(..)
        | InputSetting::Dpi(_)
        | InputSetting::DpiStages(_)
        | InputSetting::StageColours(_)
        | InputSetting::DpiShift(_)
        | InputSetting::DpiStart(_)
        | InputSetting::DpiActive(_)
        | InputSetting::LiftOff(_)
        | InputSetting::PollingRate(_)
        | InputSetting::LitFor(..)
        | InputSetting::SleepAfter(_)
        | InputSetting::Sleep(..)
        | InputSetting::StraightLines(_)
        | InputSetting::MotionSync(_)
        | InputSetting::RippleControl(_)
        | InputSetting::SensorMode(_)
        | InputSetting::ArrowSwap(_)
        | InputSetting::OnboardProfiles(_)
        | InputSetting::Layers(_)
        | InputSetting::KeySystem(_)
        | InputSetting::LayoutOptions(_)
        | InputSetting::Debounce(_)
        | InputSetting::Wheel(_)
        | InputSetting::WheelAcceleration(_)
        | InputSetting::SmartReel(_)
        | InputSetting::Haptics(_)
        | InputSetting::WheelForce(_)
        | InputSetting::WheelRelease(_)
        | InputSetting::WheelStage(_)
        | InputSetting::KeyLight(_)
        | InputSetting::ScrollReversed(_)
        | InputSetting::KeysLit(_)
        | InputSetting::KeyOff(..)
        | InputSetting::PerformanceMode(_)
        | InputSetting::ThumbWheelReversed(_)
        | InputSetting::Rotation(_)
        | InputSetting::DynamicSensitivity(_)
        | InputSetting::SensitivityCurve(_)
        | InputSetting::ReceiverLamp(_)
        | InputSetting::ReceiverLamps(_)
        | InputSetting::ScreenBrightness(_)
        | InputSetting::More(..)
        | InputSetting::CrownSmooth(_)
        | InputSetting::PointerSpeed(_)
        | InputSetting::RapidAllTheWay(_)
        | InputSetting::FnKeysFirst(_)
        | InputSetting::Profile(_)
        | InputSetting::Brightness(..) => NOT_NOW,
    };
    ApiError::Refused { reason }
}

/// The lights of the profiles that `offers` has.
fn profile_lights(offers: &[Offer], model: &Model) -> BTreeMap<u8, &'static str> {
    let offer = offers.iter().find(|o| o.field == InputField::Profile);
    let numbers = match offer.map(|o| &o.limits) {
        Some(Limits::Choices(all)) => all.as_slice(),
        Some(Limits::Fixed | Limits::Range { .. } | Limits::Dpi { .. } | Limits::Light { .. })
        | None => &[],
    };
    let light = |n: &u16| {
        let number = u8::try_from(*n).ok()?;
        Some((number, dc_protocol::input::profile_light(model, number)?))
    };
    numbers.iter().filter_map(light).collect()
}

impl Shared {
    fn stored(&self) -> std::sync::MutexGuard<'_, BTreeSet<(DeviceId, InputField)>> {
        self.stored.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The device stored a change that it was not to store: this way of changing it is closed.
    fn did_store(&self, known: &mut Known, slot: u8, field: InputField) {
        if let Some(snapshot) = known.snapshots.get_mut(&slot) {
            self.stored().insert((snapshot.peripheral.id, field));
            self.leave_out_stored(snapshot);
        }
    }

    fn stored_it(&self, known: &Known, slot: u8, field: InputField) -> bool {
        let id = known.snapshots.get(&slot).map(|s| s.peripheral.id);
        id.is_some_and(|id| self.stored().contains(&(id, field)))
    }

    fn leave_out_stored(&self, snapshot: &mut InputSnapshot) {
        let id = snapshot.peripheral.id;
        if let Some(settings) = &mut snapshot.settings {
            let stored = self.stored();
            settings
                .unstored
                .retain(|(field, _)| !stored.contains(&(id, *field)));
        }
    }
}

impl InputSettings {
    /// The device cannot be asked as of `now`: nothing here is current any more (rule A2).
    pub(super) fn are_old(&mut self, now: Timestamp) {
        for reading in self.values.values_mut() {
            update(reading, |r| r.make_stale(now));
        }
    }

    /// The device answered: `said` at `now`.
    fn take_in(old: Option<Self>, said: &Settings, model: &Model, now: Timestamp) -> Self {
        let mut before = old.map_or_else(BTreeMap::new, |s| s.values);
        let mut values = BTreeMap::new();
        for offer in &said.offers {
            let field = offer.field;
            let mut reading = before
                .remove(&field)
                .unwrap_or(Reading::Error(ReadError::NotReadYet));
            match said.values.iter().rev().find(|(f, _)| *f == field) {
                Some((_, Ok(value))) if value.field() == field => {
                    observe(
                        &mut reading,
                        value.clone(),
                        Freshness::Snapshot { read_at: now },
                    );
                }
                Some((_, Err(error))) => reading = Reading::Error(error.clone()),
                Some((_, Ok(_))) | None => reading = Reading::Error(ReadError::NotReported),
            }
            values.insert(field, reading);
        }
        let unstored = unstored::of(model, said);
        let fields = unstored.iter().map(|(field, _)| *field);
        Self {
            unstored_tried: fields.filter(|f| unstored::was_tried(model, *f)).collect(),
            offers: said.offers.clone(),
            values,
            profile_lights: profile_lights(&said.offers, model),
            not_tried: said.not_tried.clone(),
            new_effects: said.new_effects.clone(),
            unstored,
            light_traits: settings::light_traits(model, said),
            left_out: settings::left_out(model),
            stage_unknown: dc_protocol::input::rapoo::settings::first_profile_only(model),
            by_hand_only: said.by_hand_only,
            kept_copy: None,
        }
    }
}

impl InputSnapshot {
    /// What it said of its settings and keys is not current as of `now`.
    pub(super) fn said_is_old(&mut self, now: Timestamp) {
        if let Some(settings) = &mut self.settings {
            settings.are_old(now);
        }
        if let Some(keys) = &mut self.keys {
            keys.are_old(now);
        }
        self.macros_are_old(now);
    }

    /// It uses the profile `now`. When that is another one, its other settings are not known before they are read: what
    /// is here belongs to the one before.
    pub(super) fn profile_is(&mut self, now: &InputSetting) {
        let before = self.reading(InputField::Profile).and_then(|r| r.value());
        if before.is_some_and(|b| b.shown() == now) {
            return;
        }
        for (field, reading) in self.settings.iter_mut().flat_map(|s| &mut s.values) {
            if *field != InputField::Profile {
                *reading = Reading::Error(ReadError::NotReadYet);
            }
        }
    }

    pub(super) fn reading(
        &mut self,
        field: InputField,
    ) -> Option<&mut Reading<WriteState<InputSetting>>> {
        self.settings.as_mut()?.values.get_mut(&field)
    }
}

impl Known {
    /// It was, or may have been, away: what it said of its settings is not current any more.
    pub(super) fn settings_are_old(&mut self, now: Timestamp) {
        self.read.clear();
        self.keys_read.clear();
        for snapshot in self.snapshots.values_mut() {
            snapshot.said_is_old(now);
        }
    }

    /// The device said this about one setting; the others stay as they are.
    fn offer_is(&mut self, slot: u8, new: &Offer) {
        let shown = self.snapshots.get_mut(&slot);
        let shown = shown.and_then(|s| s.settings.as_mut());
        let read = self.read.get_mut(&slot).map(|r| &mut r.settings.offers);
        for offers in shown.map(|s| &mut s.offers).into_iter().chain(read) {
            if let Some(offer) = offers.iter_mut().find(|o| o.field == new.field) {
                offer.clone_from(new);
            }
        }
    }

    pub(super) fn find(&self, id: DeviceId) -> Option<(u8, &InputSnapshot)> {
        let mut all = self.snapshots.iter();
        all.find(|(_, s)| s.peripheral.id == id)
            .map(|(slot, s)| (*slot, s))
    }
}

/// What the talk with one device needs.
pub(super) struct Desk<'a> {
    pub(super) bus: &'a dyn InputBus,
    pub(super) key: &'a [u8; 32],
    pub(super) clock: &'a Clock,
    pub(super) shared: &'a Shared,
    pub(super) dialogs: Dialogs,
    pub(super) corsair_wake: &'a std::cell::RefCell<crate::corsair_wake::WakeGuard>,
    /// Its page is open.
    pub(super) follows: bool,
    /// An order goes before what is done here.
    pub(super) yields: bool,
}

impl Worker {
    /// The one device `id` names, when it may be opened, and what is needed to talk with it.
    pub(super) fn at(&mut self, id: DeviceId) -> Result<(Desk<'_>, &mut Known), ApiError> {
        let gone = |k: &&mut Known| k.find(id).is_some() && !k.plugged;
        if self.known.iter_mut().find(gone).is_some() {
            // It may be back since the last look.
            self.rescan();
        }
        let known = self
            .known
            .iter_mut()
            .find(|k| k.find(id).is_some())
            .ok_or(ApiError::DeviceUnknown)?;
        if !self.open {
            return Err(ApiError::Refused {
                reason: crate::json::APP_NOT_RUNNING,
            });
        }
        if !known.plugged {
            return Err(ApiError::NotConnected);
        }
        // Held until the order is done (`Worker::run`).
        if self.turn.is_none() {
            self.turn = self.shared.turn_to_ask(known.interface.model)?;
        }
        let desk = Desk {
            bus: &*self.bus,
            key: &self.key,
            clock: &self.clock,
            shared: &self.shared,
            dialogs: self.dialogs,
            corsair_wake: &self.corsair_wake,
            follows: self.follow.as_ref().is_some_and(|f| f.is(id)),
            yields: false,
        };
        Ok((desk, known))
    }

    pub(super) fn read_settings(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        desk.read(known, slot)
    }

    /// [`InputDevices::put_settings_back`](super::InputDevices::put_settings_back).
    pub(super) fn put_back_block(
        &mut self,
        id: DeviceId,
        keep: bool,
    ) -> Result<WriteOutcome, ApiError> {
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let (desk, known) = self.at(id)?;
        // Keeping sends nothing, so a mouse that does not answer will do.
        let slot = if keep {
            known.find(id).ok_or(ApiError::DeviceUnknown)?.0
        } else {
            desk.awake(known, id)?
        };
        let outcome = if keep {
            desk.keep_settings(known, slot)
        } else {
            desk.put_settings_back(known, slot)
        };
        if outcome == Ok(WriteOutcome::Confirmed) {
            shared.was_changed(id);
        }
        outcome
    }

    pub(super) fn set(
        &mut self,
        id: DeviceId,
        setting: &InputSetting,
        lasts: Lasts,
    ) -> Result<WriteOutcome, ApiError> {
        let mut note = ChangeNote::of(setting);
        let outcome = self.set_noted(id, setting, lasts, &mut note);
        note.ended(&outcome);
        self.changes.insert(id, note);
        if outcome == Ok(WriteOutcome::Confirmed) {
            self.shared.was_changed(id);
        }
        outcome
    }

    fn set_noted(
        &mut self,
        id: DeviceId,
        setting: &InputSetting,
        lasts: Lasts,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let (desk, known) = self.at(id)?;
        let model = known.interface.model;
        // What it cannot take by what is known already is not worth waking it for.
        if !is_wired(model)
            && let Some(settings) = known.find(id).and_then(|(_, s)| s.settings.as_ref())
        {
            allowed(&settings.offers, setting, model)?;
        }
        let slot = desk.awake(known, id)?;
        if is_wired(model)
            && let Err(error) = desk.recover_ironclaw(&known.interface, id)
        {
            desk.ironclaw_recovery_pending(known, slot);
            return Err(error);
        }
        // A Logitech mouse stores its settings in one piece with its buttons.
        let has_macros = known.find(id).is_some_and(|(_, s)| s.stores_macros);
        let _turn = has_macros
            .then(|| shared.turn_if_there_is_one())
            .transpose()?;
        let fresh = |r: &Read| r.at.elapsed() < desk.dialogs.fresh;
        if !known.read.get(&slot).is_some_and(fresh) {
            desk.read(known, slot)?;
        }
        desk.change(known, slot, setting, lasts, note)
    }
}

impl Desk<'_> {
    pub(super) fn stop(&self) -> &AtomicBool {
        &self.shared.stop
    }

    pub(super) fn stopping(&self) -> bool {
        self.stop().load(Ordering::Relaxed)
    }

    /// Whether to break off between two reports.
    pub(super) fn pausing(&self) -> bool {
        self.stopping() || (self.yields && self.shared.busy())
    }

    /// The slot of `id`, once the device is known to be on. One that was not is asked for its battery first.
    pub(super) fn awake(&self, known: &mut Known, id: DeviceId) -> Result<u8, ApiError> {
        if known
            .find(id)
            .is_none_or(|(_, s)| s.state != InputState::On)
        {
            known.ask_battery(self.bus, self.key, self.clock, self.stop());
            self.shared.publish(known);
        }
        let (slot, snapshot) = known.find(id).ok_or(ApiError::DeviceUnknown)?;
        match away(&snapshot.state, known.interface.model) {
            None => Ok(slot),
            Some(error) => Err(error),
        }
    }

    /// Has one conversation about settings.
    fn talk(&self, interface: &Interface, dialog: Box<dyn Dialog>) -> Heard {
        self.talk_keeping(interface, dialog, &mut |_| true)
    }

    /// [`Self::talk`] that shows `keep` the block of a device that takes one, before the first report that changes
    /// something once another block is planned. Where `keep` says no, nothing more is sent.
    pub(super) fn talk_keeping(
        &self,
        interface: &Interface,
        mut dialog: Box<dyn Dialog>,
        keep: &mut dyn FnMut(&WholeBlock) -> bool,
    ) -> Heard {
        let mut kept = false;
        dialog.is_of(interface.ids);
        dialog.open(&self.shared.opened());
        let mut sent = false;
        let mut changes = 0usize;
        let mut error = None;
        match self.bus.open(interface) {
            Err(e) => error = Some(e),
            Ok(mut link) => {
                while !self.pausing()
                    && let Some(next) = dialog.next()
                {
                    if !kept
                        && (self.dialogs.alters)(&next)
                        && let Some(block) = dialog.whole_block()
                        && block.planned.is_some()
                    {
                        if !keep(&block) {
                            break;
                        }
                        kept = true;
                    }
                    // Also when sending fails: nobody knows how far it came.
                    sent |= next.frame.is_some();
                    changes = changes.saturating_add(usize::from((self.dialogs.alters)(&next)));
                    match exchange(&mut *link, &next, self.stop()) {
                        Ok(Some(report)) => hear(report, |r| dialog.answer(r)),
                        Ok(None) => {}
                        Err(e) => {
                            error = Some(e);
                            break;
                        }
                    }
                }
            }
        }
        Heard {
            settings: dialog.settings(),
            light: dialog.light_bytes(),
            trials: dialog.trials(),
            opened: dialog.opened_here(),
            taken_as: dialog.taken_as(),
            sent,
            changes,
            error,
            stopped: self.pausing(),
            block: dialog.whole_block(),
        }
    }

    /// Reads all settings of the device in `slot` and publishes them.
    pub(super) fn read(&self, known: &mut Known, slot: u8) -> Result<(), ApiError> {
        if is_wired(known.interface.model)
            && let Some(snapshot) = known.snapshots.get(&slot)
            && let Err(error) = self.recover_ironclaw(&known.interface, snapshot.peripheral.id)
        {
            self.ironclaw_recovery_pending(known, slot);
            return Err(error);
        }
        self.note_profile(known, slot);
        self.look_at_told(known, slot)?;
        let Some(dialog) = (self.dialogs.read)(known.interface.model, slot) else {
            return Err(ApiError::NotSupported {
                reason: NO_SETTINGS,
            });
        };
        let mut heard = self.talk(&known.interface, dialog);
        let family = known.interface.model.family;
        let nothing = heard.names_nothing() && can_have_nothing(family) && {
            // It says as little when it sleeps. So: is it there, and does it still name nothing?
            known.ask_battery(self.bus, self.key, self.clock, self.stop());
            let state = known.snapshots.get(&slot).map(|s| &s.state);
            let away = state.map_or(Some(ApiError::NotConnected), |s| {
                away(s, known.interface.model)
            });
            if let Some(error) = away {
                self.shared.publish(known);
                return Err(error);
            }
            if let Some(again) = (self.dialogs.read)(known.interface.model, slot) {
                heard = self.talk(&known.interface, again);
            }
            heard.names_nothing()
        };
        let usable = if nothing { Ok(()) } else { heard.usable() };
        let result = match usable {
            Ok(()) => {
                if let Some(snapshot) = known.snapshots.get_mut(&slot) {
                    self.shared
                        .can_try(snapshot.peripheral.id, heard.trials, heard.opened);
                    let old = snapshot.settings.take();
                    let now = self.clock.now();
                    snapshot.settings = Some(InputSettings::take_in(
                        old,
                        &heard.settings,
                        known.interface.model,
                        now,
                    ));
                    self.shared.leave_out_stored(snapshot);
                    let id = snapshot.peripheral.id;
                    if let (Some(block), Some(settings)) = (&heard.block, &mut snapshot.settings) {
                        settings.kept_copy = self.kept_copy(id, block);
                    }
                }
                let read = Read {
                    light: heard.light,
                    settings: heard.settings,
                    at: Instant::now(),
                };
                known.read.insert(slot, read);
                Ok(())
            }
            Err(fault) => {
                let nameless = matches!(fault, Fault::Silent) && heard.settings.offers.is_empty();
                let error = self.give_up(known, slot, fault);
                Err(if nameless {
                    ApiError::Refused {
                        reason: NOTHING_NAMED,
                    }
                } else {
                    error
                })
            }
        };
        self.shared.publish(known);
        result
    }

    /// The device could not be asked: what it said before is not current any more.
    pub(super) fn give_up(&self, known: &mut Known, slot: u8, fault: Fault) -> ApiError {
        let now = self.clock.now();
        known.read.remove(&slot);
        match fault {
            Fault::Stopping => ApiError::Shutdown,
            Fault::ReadByAnother => ApiError::Refused {
                reason: read_by_another(known.interface.model.family),
            },
            Fault::Silent => {
                if let Some(settings) = known
                    .snapshots
                    .get_mut(&slot)
                    .and_then(|s| s.settings.as_mut())
                {
                    settings.are_old(now);
                }
                // Whether it is there at all is for the next question for its battery, which is due now.
                known.next = None;
                ApiError::Refused { reason: NO_ANSWER }
            }
            Fault::Away => {
                if let Some(snapshot) = known.snapshots.get_mut(&slot) {
                    snapshot.leave(&InputState::Off, now);
                }
                known.next = Instant::now().checked_add(super::POLL_OFF);
                ApiError::NotConnected
            }
            Fault::Hid(error) => {
                let wait = known.take_in(Err(error), self.key, self.clock);
                known.read.clear();
                known.next = Instant::now().checked_add(wait);
                let state = known.snapshots.get(&slot).map(|s| &s.state);
                state
                    .and_then(|s| away(s, known.interface.model))
                    .unwrap_or(ApiError::NotConnected)
            }
        }
    }

    /// The device could not be reached.
    pub(super) fn lost(&self, known: &mut Known, slot: u8, error: HidError) -> ApiError {
        self.give_up(known, slot, Fault::Hid(error))
    }

    /// The conversation that changes `setting`, and whether it writes a stored profile.
    fn way(
        &self,
        known: &mut Known,
        slot: u8,
        setting: &InputSetting,
        lasts: Lasts,
    ) -> Result<(Box<dyn Dialog>, bool), ApiError> {
        let field = setting.field();
        let Some(read) = known.read.get(&slot) else {
            return Err(ApiError::StateUnknown {
                feature: name_of(field),
            });
        };
        let model = known.interface.model;
        if lasts == Lasts::UntilNoPower {
            let open = !self.shared.stored_it(known, slot, field);
            let dialog = open.then(|| (self.dialogs.for_now)(model, slot, &read.settings, setting));
            let dialog = dialog
                .flatten()
                .ok_or(ApiError::Refused { reason: STORES })?;
            return Ok((dialog, false));
        }
        if settings::is_stored(&read.settings, setting) {
            let settings = read.settings.clone();
            return Ok((self.stored_change(known, slot, &settings, setting)?, true));
        }
        if read.settings.moves_stage(setting) {
            // No source says that every one of these has a button for it.
            let reason = if dc_protocol::input::rapoo::settings::first_profile_only(model) {
                STAGE_NOT_TOLD
            } else {
                STAGE_BY_BUTTON
            };
            return Err(ApiError::Refused { reason });
        }
        let dialog = (self.dialogs.change)(model, slot, &read.settings, setting);
        Ok((dialog.ok_or(not_taken(setting))?, false))
    }

    fn change_ironclaw_setting(
        &self,
        known: &mut Known,
        slot: u8,
        setting: &InputSetting,
        lasts: Lasts,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let field = setting.field();
        if lasts == Lasts::UntilNoPower {
            return Err(ApiError::Refused { reason: STORES });
        }
        let id = known
            .snapshots
            .get(&slot)
            .ok_or(ApiError::NotConnected)?
            .peripheral
            .id;
        let mut writes = 0;
        let outcome = self.change_ironclaw(&known.interface, id, setting, &mut writes);
        note.sent = Some(writes);
        if writes != 0 {
            known.read.remove(&slot);
            if let Some(settings) = known
                .snapshots
                .get_mut(&slot)
                .and_then(|snapshot| snapshot.settings.as_mut())
            {
                settings.are_old(self.clock.now());
            }
            self.shared.publish(known);
        }
        if outcome
            == Err(ApiError::Refused {
                reason: super::ironclaw::RESTORE,
            })
        {
            self.ironclaw_recovery_pending(known, slot);
        }
        if outcome.is_ok() && self.read(known, slot).is_ok() {
            let now = known.read.get(&slot).and_then(|read| read.value(field));
            note.said(now.as_ref());
            if outcome == Ok(WriteOutcome::Confirmed) && now.as_ref() != Some(setting) {
                return Ok(WriteOutcome::NotConfirmed);
            }
        }
        outcome
    }

    /// Makes one change, which the device in `slot` offers by what it said a moment ago.
    fn change(
        &self,
        known: &mut Known,
        slot: u8,
        setting: &InputSetting,
        lasts: Lasts,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let (model, field) = (known.interface.model, setting.field());
        let Some(read) = known.read.get(&slot) else {
            return Err(ApiError::StateUnknown {
                feature: name_of(field),
            });
        };
        allowed(&read.settings.offers, setting, model)?;
        if model.family == Family::Aula {
            return self.change_block(known, slot, setting, lasts, note);
        }
        if dc_protocol::input::rapoo::settings::first_profile_only(model) {
            note.leave_out_the_stage(setting);
        }
        if is_wired(model) {
            return self.change_ironclaw_setting(known, slot, setting, lasts, note);
        }
        let (dialog, stored) = self.way(known, slot, setting, lasts)?;
        if let Some(reading) = known
            .snapshots
            .get_mut(&slot)
            .and_then(|s| s.reading(field))
        {
            request(reading, setting, self.clock.now());
        }
        self.shared.publish(known);
        let heard = self.talk(&known.interface, dialog);
        note.sent = Some(heard.changes);
        // From here on, what was asked for is what the device made of it.
        let setting = heard.taken_as.as_ref().unwrap_or(setting);
        let mut value = heard.value(field);
        note.said(value.as_ref());
        // The answer has the offer of this setting only, and it can say why nothing was written.
        let offer = heard.settings.offers.iter().find(|o| o.field == field);
        let refused = offer
            .filter(|_| value.as_ref() != Some(setting))
            .and_then(|o| o.read_only.as_deref().map(reason));
        if refused == Some(super::STORED_ALL_THE_SAME) {
            self.shared.did_store(known, slot, field);
        }
        // Then only the way that stores nothing is closed; by hand it is changed as before.
        if let Some(offer) = offer.filter(|_| lasts == Lasts::Usual) {
            known.offer_is(slot, offer);
        }
        if field == InputField::Profile
            && let (Some(now), Some(snapshot)) = (&value, known.snapshots.get_mut(&slot))
        {
            snapshot.profile_is(now);
        }
        // Nothing can be confirmed that never went out.
        let unsent = (heard.changes == 0 && value.as_ref() != Some(setting)).then_some(NOT_SENT);
        self.settle(known, slot, setting, value.as_ref(), refused.or(unsent));
        if field == InputField::Profile || refused.is_some() {
            // Each profile has keys of its own, and one that was refused can be for another profile than was shown.
            known.keys_are_old(slot, self.clock.now());
        }
        let fault = heard.usable().err();
        // One that did not answer may still have taken it, and then the others may be different too.
        let there = matches!(fault, None | Some(Fault::Silent));
        if stored && there && heard.changes != 0 {
            self.after_stored_change(known, slot);
        }
        if there && (alters_others(model.family, field) || refused.is_some()) {
            if self.read(known, slot).is_ok()
                && let Some(now) = known.read.get(&slot).and_then(|r| r.value(field))
            {
                self.settle(known, slot, setting, Some(&now), refused);
                value = Some(now);
                note.said(value.as_ref());
            }
        } else if let Some(fault) = fault {
            let error = self.give_up(known, slot, fault);
            if error == ApiError::Shutdown || !heard.sent {
                self.shared.publish(known);
                return Err(error);
            }
        }
        self.shared.publish(known);
        if let Some(reason) = refused.or(unsent) {
            return Err(ApiError::Refused { reason });
        }
        Ok(if value.as_ref() == Some(setting) {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        })
    }

    fn ironclaw_recovery_pending(&self, known: &mut Known, slot: u8) {
        known.read.remove(&slot);
        if let Some(settings) = known
            .snapshots
            .get_mut(&slot)
            .and_then(|s| s.settings.as_mut())
        {
            settings.are_old(self.clock.now());
            settings.left_out = Some(super::ironclaw::RESTORE);
            for offer in &mut settings.offers {
                if offer.read_only.is_none() {
                    offer.read_only = Some(super::ironclaw::RESTORE.to_owned());
                }
            }
        }
        self.shared.publish(known);
    }

    /// The change to `setting`, as the device puts it, has ended, and the device said that it has `value`, or did not
    /// say. `refused`: it was not written, for this reason.
    fn settle(
        &self,
        known: &mut Known,
        slot: u8,
        setting: &InputSetting,
        value: Option<&InputSetting>,
        refused: Option<Text>,
    ) {
        let field = setting.field();
        if let Some(reading) = known
            .snapshots
            .get_mut(&slot)
            .and_then(|s| s.reading(field))
        {
            if let Some(value) = value {
                let read_at = self.clock.now();
                let freshness = Freshness::Snapshot { read_at };
                observe_as(reading, value.clone(), freshness, |_, said| said == setting);
            }
            match refused {
                Some(_) => not_requested(reading),
                None => fail(reading, setting.clone()),
            }
        }
        // The next change is built on what the device said, or it is asked again.
        match (known.read.get_mut(&slot), value) {
            (Some(read), Some(value)) => read.put(value.clone()),
            (Some(_), None) => {
                known.read.remove(&slot);
            }
            (None, _) => {}
        }
    }
}

impl Read {
    pub(super) fn value(&self, field: InputField) -> Option<InputSetting> {
        let mut values = self.settings.values.iter().rev();
        let (_, value) = values.find(|(f, _)| *f == field)?;
        value.as_ref().ok().filter(|v| v.field() == field).cloned()
    }

    pub(super) fn put(&mut self, value: InputSetting) {
        let field = value.field();
        self.settings.values.retain(|(f, _)| *f != field);
        self.settings.values.push((field, Ok(value)));
    }
}

/// Why a device in this state cannot be asked for its settings; `None` when it can.
fn away(state: &InputState, model: &Model) -> Option<ApiError> {
    match state {
        InputState::On => None,
        InputState::Off | InputState::Unplugged | InputState::NotReadYet => {
            Some(ApiError::NotConnected)
        }
        InputState::NoAnswer => Some(ApiError::Refused { reason: NO_ANSWER }),
        InputState::NoAccess => Some(ApiError::Refused {
            // What opens the others does not open this one.
            reason: if model.family == Family::Via {
                VIA_NO_ACCESS
            } else if why_no_access(model) != NO_ACCESS {
                why_no_access(model)
            } else {
                NO_ACCESS_SETTINGS
            },
        }),
        InputState::Failed(_) => Some(ApiError::Refused { reason: FAILED }),
    }
}
