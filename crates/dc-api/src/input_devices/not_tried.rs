//! The sentences about changes that two separate sources describe and that nobody was seen to make on this model, the same
//! in the app and in `dcx`.

use dc_protocol::input::Family;

use super::{
    InputField, InputKeys, InputSettings, InputSnapshot, InputState, KeyJob, KeyPosition, KeysFor,
    LightEffect, LightZone, LitWhile, SleepTimer, lock_name,
};
use crate::ApiError;
use crate::peripherals::Kind;

/// How each of these sentences starts.
pub(crate) const NOT_TRIED_START: &str = "As far as we know, nobody has tried";

/// Said beside "Keep it in the keyboard" and by `dcx` before it does so. Only the Huntsman V3 Pro family has it.
const KEEP_WRITES: &str = "This writes the keyboard's own memory, and as far as we know nobody has tried it on this model. \
                           It counts only when the keyboard confirms it.";

/// Said in the app and by `dcx`.
const LAYER_UNSURE: &str = "Layer 2 is not shown and not changed: some mice of this kind answer for layer 1 when they are asked about \
                            layer 2.";

/// Said in the app and by `dcx`.
const CUT_OFF: &str = "A change of several keys was cut off, so what the keyboard says of them may not be in effect. Change the keys \
                       again, or put the originals back.";

impl InputSnapshot {
    /// One of the USB modes of the wired Wooting 60HE+. The firmware and current
    /// jobs still determine whether a By depth change is available.
    #[must_use]
    pub fn is_wired_60he_plus(&self) -> bool {
        self.by_cable && super::keys::wired_60he_plus(self.ids)
    }

    pub(crate) fn is_wired_ironclaw(&self) -> bool {
        let (vendor, product) = self.ids;
        self.by_cable
            && dc_protocol::input::find(vendor, product)
                .is_some_and(dc_protocol::input::corsair::ironclaw::is_wired)
    }

    /// Why the wired Ironclaw is awaiting recovery after a return to hardware mode could not be confirmed.
    #[must_use]
    pub fn software_mode_recovery_notice(&self) -> Option<&'static str> {
        let notice = self.settings.as_ref()?.left_out?;
        (notice == super::ironclaw::RESTORE).then_some(notice)
    }

    /// What can happen to the mouse's buttons when a wired Ironclaw change is available.
    #[must_use]
    pub fn settings_change_notice(&self) -> Option<&'static str> {
        let available = self.state == InputState::On
            && self.is_wired_ironclaw()
            && self.settings.as_ref().is_some_and(|settings| {
                settings
                    .offers
                    .iter()
                    .any(|offer| offer.read_only.is_none())
            });
        available.then_some(
            "The mouse briefly switches to software mode to change brightness or the DPI stage. \
             Clicks may stop until it returns to hardware mode.",
        )
    }

    /// That a change of several keys did not come to its end.
    #[must_use]
    pub fn cut_off(&self) -> Option<&'static str> {
        self.keys.as_ref()?.cut_off.then_some(CUT_OFF)
    }

    /// What to know about keys that can be another way than asked: which keys of changes that were not confirmed are not known to be
    /// whole since, and that a change of several did not come to its end ([`Self::cut_off`]).
    #[must_use]
    pub fn may_be_wrong(&self) -> Option<String> {
        let keys = self.keys.as_ref()?;
        let open = keys.more.unfinished;
        let named: Vec<_> = keys
            .offers
            .iter()
            .filter(|o| open.contains(o.position))
            .collect();
        let said = match named.as_slice() {
            [] => None,
            [one] => {
                let what = way_back_of(keys, one.position);
                Some(format!(
                    "A change of {} was not confirmed, so it may be wrong now. {what}",
                    one.name
                ))
            }
            [first @ .., last] => {
                let every: Vec<&str> = named.iter().map(|o| o.name.as_str()).collect();
                // From five on, three are named and the others counted.
                let listed = match every.as_slice() {
                    [one, two, three, more @ ..] if more.len() > 1 => {
                        format!("{one}, {two}, {three} and {} more", more.len())
                    }
                    _ => {
                        let first: Vec<&str> = first.iter().map(|o| o.name.as_str()).collect();
                        format!("{} and {}", first.join(", "), last.name)
                    }
                };
                Some(format!(
                    "A change of {listed} was not confirmed, so they may be wrong now. {} on the keys page puts them back.",
                    quoted("Put all back")
                ))
            }
        };
        match (said, self.cut_off()) {
            (Some(said), Some(cut_off)) => Some(format!("{said} {cut_off}")),
            (said, cut_off) => said.or_else(|| cut_off.map(str::to_owned)),
        }
    }

    /// That another program reads the keyboard, so that nothing is asked and changed. Without a capital letter and a full stop, as the reasons of errors.
    #[must_use]
    pub fn read_by_another(&self) -> Option<&'static str> {
        self.keys.as_ref()?.read_by_another
    }

    /// Whether `error` says that another program reads the keyboard ([`Self::read_by_another`]) and that is over: the keys were read again since.
    #[must_use]
    pub fn was_read_by_another(&self, error: &ApiError) -> bool {
        let of = [Family::Wooting, Family::MchoseHe].map(super::settings::read_by_another);
        let said = matches!(error, ApiError::Refused { reason } if of.contains(reason));
        said && self.read_by_another().is_none()
    }

    /// That nobody has tried some changes of the settings on this model; `None` when each that can be made was seen.
    #[must_use]
    pub fn settings_not_tried(&self) -> Option<String> {
        let settings = self.settings.as_ref()?;
        let can = settings.offers.iter().filter(|o| o.read_only.is_none());
        let (new, seen): (Vec<_>, Vec<_>) = can
            .map(|o| o.field)
            .partition(|f| settings.not_tried.contains(f));
        // A light that nobody changed at all is named already.
        let lit = |f: &InputField| matches!(f, InputField::Light(_));
        let effects = settings.new_effects.iter().filter(|_| seen.iter().any(lit));
        let effects: Vec<String> = effects.map(|e| effect(*e)).collect();
        if new.is_empty() && effects.is_empty() {
            return None;
        }
        if self.settings_change_notice().is_some() {
            return Some(
                "These changes have not been tested on this model with Device Center. A change counts only when the mouse confirms it."
                    .to_owned(),
            );
        }
        let which = if seen.is_empty() {
            String::new()
        } else {
            format!(": {}", [names(settings, &new), effects].concat().join(", "))
        };
        Some(self.told(&format!("these changes on this model yet{which}")))
    }

    /// The same for what its keys or buttons do.
    #[must_use]
    pub fn keys_not_tried(&self) -> Option<String> {
        let keys = self.keys.as_ref()?;
        let can = keys.offers.iter().any(|o| o.read_only.is_none());
        let part = if self.peripheral.kind == Kind::Mouse {
            "button"
        } else {
            "key"
        };
        (can && keys.not_tried).then(|| self.told(&format!("to change a {part} of this model yet")))
    }

    /// The same for what its buttons do in the second layer, when changes in the first were seen.
    #[must_use]
    pub fn layer_not_tried(&self) -> Option<String> {
        let keys = self.keys.as_ref()?;
        keys.layer_not_tried
            .then(|| self.told("to change layer 2 of this model yet"))
    }

    /// Why the second layer of this mouse is neither shown nor changed, when that is for what others saw.
    #[must_use]
    pub fn layer_unsure(&self) -> Option<&'static str> {
        let keys = self.keys.as_ref()?;
        keys.layer_unsure.then_some(LAYER_UNSURE)
    }

    /// The same for turning a key off and for media keys, when only another key was seen to be put on one. Of a mouse,
    /// for keys on its buttons.
    #[must_use]
    pub fn media_not_tried(&self) -> Option<String> {
        let keys = self.keys.as_ref()?;
        let can = keys.offers.iter().any(|o| o.read_only.is_none());
        let tried = if self.peripheral.kind == Kind::Mouse {
            "to put a key or a media key on a button of this model yet"
        } else {
            "to turn a key off or make it a media key on this model yet"
        };
        (can && keys.media_not_tried).then(|| self.told(tried))
    }

    /// The same for several keys at once and for a mouse button on a key of a keyboard.
    #[must_use]
    pub fn more_not_tried(&self) -> Option<String> {
        let more = self.keys.as_ref()?.more;
        let what = match (more.held > 0, more.mouse) {
            (true, true) => "several keys at once or a mouse button on a key of this model yet",
            (true, false) => "several keys at once on a key of this model yet",
            (false, true) => "a mouse button on a key of this model yet",
            (false, false) if more.layers.is_some() => {
                "layer keys or tap and hold on this model yet"
            }
            (false, false) => return None,
        };
        more.not_tried.then(|| self.told(what))
    }

    /// The same for how far its keys are pressed.
    #[must_use]
    pub fn depths_not_tried(&self) -> Option<String> {
        let keys = self.keys.as_ref()?;
        ((keys.limits.is_some() || keys.profile_depth.is_some()) && keys.depths_not_tried)
            .then(|| self.told("to change how deep a key of this model must go yet"))
    }

    /// The same for storing how the keys react in the keyboard, and that this writes its memory. Said before the first time.
    #[must_use]
    pub fn keep_not_tried(&self) -> Option<String> {
        let keys = self.keys.as_ref()?;
        keys.to_keep.is_some().then(|| KEEP_WRITES.to_owned())
    }

    /// The same for rapid trigger.
    #[must_use]
    pub fn rapid_not_tried(&self) -> Option<String> {
        let keys = self.keys.as_ref()?;
        (keys.limits.is_some() && keys.rapid_not_tried)
            .then(|| self.told("to change rapid trigger of this model yet"))
    }

    /// The same for the dead zone at the bottom of its keys: nobody is known to have said that a change of it works.
    #[must_use]
    pub fn bottoms_not_tried(&self) -> Option<String> {
        self.has_bottoms()
            .then(|| self.told("to change the dead zone at the bottom of a key of this model yet"))
    }

    fn has_bottoms(&self) -> bool {
        let keys = self.keys.as_ref();
        keys.is_some_and(|k| k.limits.is_some() && k.depths.iter().any(|d| d.ends.is_some()))
    }

    /// The same for the second press of its keys and the guard against slips; where these were seen, for how much deeper and how long.
    #[must_use]
    pub fn deeper_not_tried(&self) -> Option<String> {
        let deeper = self.keys.as_ref()?.deeper.as_ref()?;
        Some(self.told(if deeper.not_tried {
            "to change a second press or a guard against slips on this model yet"
        } else {
            "to change how much deeper a guarded key must go, or for how long, on this model yet"
        }))
    }

    /// The same for the second jobs of a key: how they work when somebody types.
    #[must_use]
    pub fn jobs_not_tried(&self) -> Option<String> {
        let jobs = self.keys.as_ref()?.jobs;
        (jobs.any() && jobs.not_tried).then(|| {
            if jobs.by_depth.is_some() && self.is_wired_60he_plus() {
                self.told("how second jobs of a key work on this model with Device Center yet")
            } else {
                self.told("how second jobs of a key work on this model yet")
            }
        })
    }

    /// The same for pairs of keys that count by letter.
    #[must_use]
    pub fn pairs_not_tried(&self) -> Option<String> {
        let jobs = self.keys.as_ref()?.jobs;
        (jobs.by_letter.is_some() && jobs.not_tried).then(|| self.told("this on this model yet"))
    }

    /// The same for storing a macro; on a model where that was seen, for what nobody was seen to put in one.
    #[must_use]
    pub fn macros_not_tried(&self) -> Option<String> {
        let macros = self.macros.as_ref()?.value()?;
        let what = match (macros.not_tried, macros.combos_not_tried) {
            (true, _) => "to store a macro on this model yet",
            (false, true) => "a macro with Ctrl, Shift, Alt, Win or a click on this model yet",
            (false, false) => return None,
        };
        Some(format!(
            "{NOT_TRIED_START} {what}. It counts only when the mouse gives the macro back unchanged."
        ))
    }

    /// One sentence for all of them, for a page that has them all.
    #[must_use]
    pub fn depth_page_not_tried(&self) -> Option<String> {
        let deeper = self.keys.as_ref().and_then(|k| k.deeper.as_ref());
        if deeper.is_some_and(|d| d.not_tried) && self.depths_not_tried().is_some() {
            return Some(self.told(
                "to change how deep a key of this model must go, its rapid trigger, a second press or a guard against slips, yet",
            ));
        }
        if deeper.is_some() {
            return self.deeper_not_tried();
        }
        let bottoms = self.has_bottoms();
        if let Some(keys) = self
            .keys
            .as_ref()
            .filter(|k| bottoms && (k.let_go || k.top))
        {
            // What the person opened with a trial stands here, too.
            let zones = if keys.top {
                "the dead zones"
            } else {
                "the dead zone at the bottom"
            };
            let all = [
                (self.depths_not_tried().is_some(), "the depth"),
                (self.rapid_not_tried().is_some(), "rapid trigger"),
                (true, zones),
                (keys.let_go, "the number for letting go"),
            ];
            let all: Vec<&str> = all.iter().filter(|a| a.0).map(|a| a.1).collect();
            let (last, first) = all.split_last()?;
            let what = if first.is_empty() {
                (*last).to_owned()
            } else {
                format!("{} or {last}", first.join(", "))
            };
            return Some(self.told(&format!("to change {what} of a key of this model yet")));
        }
        let what = match (self.depths_not_tried(), self.rapid_not_tried()) {
            (Some(_), Some(_)) if bottoms => {
                "to change how deep a key of this model must go, its rapid trigger or its dead zone yet"
            }
            (Some(_), Some(_)) => {
                "to change how deep a key of this model must go, or its rapid trigger, yet"
            }
            (Some(_), None) if bottoms => {
                "to change how deep a key of this model must go, or its dead zone, yet"
            }
            (None, Some(_)) if bottoms => {
                "to change rapid trigger or the dead zone of a key of this model yet"
            }
            (None, None) => return self.bottoms_not_tried(),
            (one, other) => return one.or(other),
        };
        Some(self.told(what))
    }

    fn told(&self, what: &str) -> String {
        let it = match self.peripheral.kind {
            Kind::Mouse => "mouse",
            Kind::Keyboard => "keyboard",
            Kind::Headset
            | Kind::GameController
            | Kind::Stylus
            | Kind::Tablet
            | Kind::Speaker
            | Kind::Phone
            | Kind::Other => "device",
        };
        format!("{NOT_TRIED_START} {what}. A change counts only when the {it} confirms it.")
    }
}

/// An effect, in words that fit beside the names of settings.
fn effect(effect: LightEffect) -> String {
    match effect {
        LightEffect::Wave => "light as a wave".to_owned(),
        LightEffect::Reactive => "light when a key is pressed".to_owned(),
        LightEffect::BreathingTwo => "light that breathes in two colours".to_owned(),
        LightEffect::BreathingRandom => "light that breathes in all colours".to_owned(),
        LightEffect::WaveBack => "light as a wave the other way".to_owned(),
        LightEffect::Starlight => "light as stars".to_owned(),
        LightEffect::Ripple => "light as a ring around a key".to_owned(),
        LightEffect::Off
        | LightEffect::Static
        | LightEffect::Breathing
        | LightEffect::Spectrum
        | LightEffect::Other
        | LightEffect::Unknown(_) => format!("light {}", super::effect_word(effect)),
    }
}

const fn is_light(field: InputField) -> bool {
    matches!(field, InputField::Light(_) | InputField::Brightness(_))
}

/// The names of `new`, in the order of the page. When it has every light, they are one.
fn names(settings: &InputSettings, new: &[InputField]) -> Vec<String> {
    let mut lights = settings.offers.iter().filter(|o| is_light(o.field));
    let every = lights.all(|o| o.read_only.is_some() || new.contains(&o.field));
    let mut names: Vec<String> = Vec::new();
    for field in new {
        let name = if every && is_light(*field) {
            "lights".to_owned()
        } else {
            name(*field)
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn name(field: InputField) -> String {
    match field {
        InputField::Dpi => "DPI",
        InputField::DpiStages => "DPI stages",
        InputField::StageColours => "colours of the stages",
        InputField::DpiShift => "shift DPI",
        InputField::DpiStart => "DPI at the start",
        InputField::DpiActive => "Profile 1 DPI stage",
        InputField::LiftOff => "lift-off distance",
        InputField::PollingRate => "polling rate",
        InputField::SleepAfter => "sleep",
        InputField::Sleep(timer) => match timer {
            SleepTimer::LightsReceiver => "lights off with the receiver",
            SleepTimer::LightsBluetooth => "lights off by Bluetooth",
            SleepTimer::DeepReceiver => "sleep with the receiver",
            SleepTimer::DeepBluetooth => "sleep by Bluetooth",
        },
        InputField::ArrowSwap => "swapping W A S D and the arrow keys",
        InputField::Layers => "layers",
        InputField::LayoutOptions => "layout options",
        InputField::Debounce => "debounce",
        InputField::Wheel => "how the wheel turns",
        InputField::WheelAcceleration => "acceleration",
        InputField::SmartReel => "smart reel",
        InputField::StraightLines => "straight lines",
        InputField::MotionSync => "motion sync",
        InputField::RippleControl => "ripple control",
        InputField::WheelRelease => "when the wheel turns freely",
        InputField::WheelForce => "wheel force",
        InputField::KeysLit => "switching the light of the keys on and off",
        InputField::PerformanceMode | InputField::SensorMode => "performance mode",
        InputField::WheelStage => "wheel stage",
        InputField::KeyLight => "light of the keys",
        InputField::ScrollReversed => "scroll direction",
        InputField::ThumbWheelReversed => "direction of the thumb wheel",
        InputField::PointerSpeed => "pointer speed",
        InputField::FnKeysFirst => "what F1 to F12 do",
        InputField::KeyOff(key) => return format!("switching off {}", lock_name(key)),
        InputField::KeySystem => "the system the keys are for",
        InputField::LitFor(LitWhile::HandsAway) => "how long the light stays on, hands away",
        InputField::LitFor(LitWhile::HandsNear) => "how long the light stays on, hands near",
        InputField::LitFor(LitWhile::Charging) => "how long the light stays on, on the cable",
        InputField::Haptics => "vibration",
        InputField::RapidAllTheWay => "rapid trigger all the way",
        InputField::Rotation => "rotation of the sensor",
        InputField::DynamicSensitivity => "dynamic sensitivity",
        InputField::SensitivityCurve => "the curve of dynamic sensitivity",
        InputField::ReceiverLamp => "lamp of the receiver",
        InputField::ReceiverLamps => "lamps of the receiver",
        InputField::ScreenBrightness => "brightness of the screen",
        InputField::More(more) => more.within(),
        InputField::CrownSmooth => "how the crown turns",
        InputField::Profile => "profile",
        InputField::OnboardProfiles => "onboard profiles",
        InputField::Light(LightZone::Below) => "light below the keys",
        InputField::Brightness(LightZone::Below) => "brightness of the light below the keys",
        InputField::Light(zone) => return format!("light of the {}", zone_name(zone)),
        InputField::Brightness(zone) => return format!("brightness of the {}", zone_name(zone)),
    }
    .to_owned()
}

const fn zone_name(zone: LightZone) -> &'static str {
    match zone {
        LightZone::Whole => "whole device",
        LightZone::Logo => "logo",
        LightZone::Wheel => "wheel",
        LightZone::Strip => "strip",
        LightZone::Keys => "keys",
        LightZone::Sides => "sides",
        LightZone::Below => "below the keys",
        LightZone::Stages => "DPI lights",
    }
}

/// A button by its name, as it is written in a sentence.
fn quoted(button: &str) -> String {
    format!("\u{201c}{button}\u{201d}")
}

/// What puts one key back whose change was not confirmed: only what works in the state it is in.
fn way_back_of(keys: &InputKeys, at: KeyPosition) -> String {
    let mut depths = keys.depths.iter();
    let job = depths.find(|d| d.position == at).and_then(|d| d.job);
    let changed_job = keys.changed_jobs.iter().any(|(p, _)| *p == at);
    // The saved copy has the same half, and nothing says what a key of the keys for a Mac did when new.
    if keys.more.keys_for == KeysFor::Mac && keys.more.half.contains(&Some(at)) && !changed_job {
        return "Give it a key on the keys page.".to_owned();
    }
    let button = match job {
        // "Original" is refused while a key has a whole second job. Taking it off puts it back only where the copy does not have it.
        Some(job) if job != KeyJob::None && job != KeyJob::Other => {
            if changed_job {
                "Take it off"
            } else {
                "Put all back"
            }
        }
        Some(_) | None => "Original",
    };
    format!("{} on the keys page puts it back.", quoted(button))
}
