//! The Galaxy Buds part of a device snapshot: the readings only Galaxy Buds have, the settings a
//! front end can ask for, and how a Galaxy device's snapshot is filled when no session reads it.
//!
//! Battery, parts and firmware of a Galaxy device live in the generic [`DeviceSnapshot`] fields,
//! so there is no second battery anywhere. Every Sony-only field of a Galaxy device is
//! `Unsupported`, and every Galaxy-only reading of any other device is absent
//! ([`DeviceSnapshot::galaxy`] is `None`).

use std::collections::BTreeMap;

use dc_core::{Freshness, Part, PartReading, ReadError, Reading, WriteState};
use dc_protocol::galaxy::messages::{Beside, Kept, gestures_known, has_curve};
use dc_protocol::galaxy::models::GalaxyModel;

pub use dc_protocol::galaxy::messages::{
    AmbientCustom, CURVE_BANDS as GALAXY_CURVE_BANDS, CURVE_HZ as GALAXY_CURVE_HZ,
    CURVE_LIMIT as GALAXY_CURVE_LIMIT, ConversationTimeout, CycleSet, GalaxyCurve, GalaxyEq,
    GalaxySwitch, NoiseControl, NoiseCycle, WearState,
};
pub use dc_protocol::galaxy::models::TouchAction;

use crate::DeviceSnapshot;
use crate::find_sound::FindSound;
use crate::manager::EVENTS_CLOSED_HINT;
use crate::oppo::FindAction;

/// The touch-and-hold action of each earbud, mapped through the model's touch table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TouchHold {
    /// What touch and hold does on the left earbud.
    pub left: TouchAction,
    /// What touch and hold does on the right earbud.
    pub right: TouchAction,
}

/// The readings only Galaxy Buds have. Battery, parts and firmware are in the generic
/// [`DeviceSnapshot`] fields.
///
/// Every reading says why it has no value when it has none (rule A1). A setting that can be
/// changed is a [`WriteState`]: the value shown is the last one the device confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GalaxyReadings {
    /// Whether each earbud is worn, in the order left, right.
    pub wear: Vec<PartReading<WearState>>,
    /// The noise control mode.
    pub noise_control: Reading<WriteState<NoiseControl>>,
    /// The ambient sound level.
    pub ambient_level: Reading<WriteState<u8>>,
    /// The noise-cancelling level.
    pub anc_level: Reading<WriteState<u8>>,
    /// The modes touch and hold cycles through, per earbud.
    pub noise_cycle: Reading<WriteState<NoiseCycle>>,
    /// Voice detection (detect conversations) on or off.
    pub detect_conversations: Reading<WriteState<bool>>,
    /// How long voice detection waits before it ends.
    pub conversation_timeout: Reading<WriteState<ConversationTimeout>>,
    /// The equalizer.
    pub eq: Reading<WriteState<GalaxyEq>>,
    /// Stereo balance, 0 to 32.
    pub stereo_balance: Reading<WriteState<u8>>,
    /// The touchpad lock.
    pub touch_lock: Reading<WriteState<bool>>,
    /// What touch and hold does on each earbud.
    pub touch_and_hold: Reading<WriteState<TouchHold>>,
    /// Sidetone on or off.
    pub sidetone: Reading<WriteState<bool>>,
    /// Noise control with one earbud on or off.
    pub one_earbud: Reading<WriteState<bool>>,
    /// Double tap on the outside edge for volume, on or off.
    pub outside_double_tap: Reading<WriteState<bool>>,
    /// Custom ambient sound.
    pub ambient_custom: Reading<WriteState<AmbientCustom>>,
    /// Low latency (Samsung's "Gaming mode") on or off: the switch the earbuds keep. It does not
    /// say what the delay is.
    pub low_latency: Reading<WriteState<bool>>,
    /// The settings of the newer models that only Samsung's own apps show.
    #[serde(default)]
    pub more: GalaxyMore,
    /// The find-my-earbuds sound this app started. Not a reading: the earbuds report no ringing
    /// state, so it only says what was sent and whether they said they stopped. Kept when the link
    /// ends, as they may go on ringing.
    #[serde(default)]
    pub find: FindSound,
}

/// The settings of the newer models that only Samsung's own apps show. A model without one has no entry for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GalaxyMore {
    /// The on/off settings the model has.
    pub switches: BTreeMap<GalaxySwitch, Reading<WriteState<bool>>>,
    /// The own equalizer curve, on a model that has one. The earbuds use it while the preset is [`GalaxyEq::Custom`].
    pub curve: Option<Reading<WriteState<GalaxyCurve>>>,
    /// Bytes of the last status that go back unchanged with a setting of the same message.
    #[serde(skip)]
    pub(crate) kept: Kept,
}

impl GalaxyMore {
    fn for_model(model: &GalaxyModel, why: Why<'_>) -> Self {
        Self {
            switches: GalaxySwitch::ALL
                .into_iter()
                .filter(|s| s.on_model(model.id))
                .map(|s| (s, fill(why)))
                .collect(),
            curve: has_curve(model.id).then(|| fill(why)),
            kept: Kept::default(),
        }
    }
}

/// The key of a switch in `dcx --json`, and with dashes in `dcx`.
#[must_use]
pub const fn galaxy_switch_key(switch: GalaxySwitch) -> &'static str {
    match switch {
        GalaxySwitch::PauseMedia => "pause_when_taken_out",
        GalaxySwitch::CallsInEar => "calls_when_worn",
        GalaxySwitch::ClearCalls => "clearer_calls",
        GalaxySwitch::Siren => "siren_detection",
        GalaxySwitch::AdaptiveVolume => "adaptive_volume",
        GalaxySwitch::SoundFit => "fit_sound_to_ear",
        GalaxySwitch::VoiceBoost => "voice_boost",
        GalaxySwitch::EvenVolume => "even_volume",
        GalaxySwitch::ConversationBoost => "conversation_boost",
        GalaxySwitch::SingleTap => "single_tap",
        GalaxySwitch::DoubleTap => "double_tap",
        GalaxySwitch::TripleTap => "triple_tap",
        GalaxySwitch::TouchHold => "touch_and_hold_gesture",
        GalaxySwitch::DoubleTapCalls => "double_tap_in_calls",
        GalaxySwitch::TouchHoldCalls => "touch_and_hold_in_calls",
        GalaxySwitch::Swipe => "swipe",
    }
}

/// A setting as the earbuds last said it is on this link; `None` when that is not known.
fn current<T: Copy>(reading: &Reading<WriteState<T>>) -> Option<T> {
    match reading {
        Reading::Value { value, freshness } => match freshness {
            Freshness::Live { .. } | Freshness::Snapshot { .. } => Some(*value.shown()),
            Freshness::Stale { .. } => None,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

impl GalaxyReadings {
    /// What the earbuds last reported about the settings that travel together in one message.
    pub(crate) fn beside(&self) -> Beside {
        let first = Beside::new(
            current(&self.touch_lock).map(|locked| !locked),
            current(&self.ambient_custom),
            self.more.kept,
        );
        self.more
            .switches
            .iter()
            .fold(first, |all, (switch, reading)| {
                all.with(*switch, current(reading))
            })
    }
}

/// Why a start of find my earbuds is refused while an earbud is in an ear.
pub const GALAXY_FIND_WORN: &str =
    "an earbud is in your ear, and the tone is loud; take both earbuds out and try again";
/// Why a start of find my earbuds is refused when an earbud does not say whether it is in an ear.
pub const GALAXY_FIND_WEAR_NOT_KNOWN: &str = "it is not known whether both earbuds are out of \
     your ears (one is not connected or did not say), and the tone is loud; nothing was sent";

/// Whether the earbuds are out of the ears, as a start of find my earbuds asks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindWear {
    /// Both earbuds reported on this link that they are not worn: a start is taken.
    Out,
    /// At least one is in an ear ([`GALAXY_FIND_WORN`]).
    Worn {
        /// The left one is.
        left: bool,
        /// The right one is.
        right: bool,
    },
    /// Neither is known to be worn, and at least one is not known to be out
    /// ([`GALAXY_FIND_WEAR_NOT_KNOWN`]).
    NotKnown {
        /// The left one reported that it is not connected.
        left_away: bool,
        /// The right one reported that it is not connected.
        right_away: bool,
    },
}

impl FindWear {
    /// The answer for the wear readings of a device ([`GalaxyReadings::wear`]). The session refuses
    /// a start by this same answer.
    #[must_use]
    pub fn of(wear: &[PartReading<WearState>]) -> Self {
        let now = |part: Part| {
            let reading = &wear.iter().find(|w| w.part == part)?.reading;
            match reading {
                Reading::Value { value, freshness } => match freshness {
                    Freshness::Live { .. } | Freshness::Snapshot { .. } => Some(*value),
                    Freshness::Stale { .. } => None,
                },
                Reading::Unsupported { .. } | Reading::Error(_) => None,
            }
        };
        let [left, right] = EARBUDS.map(now);
        let [left_worn, right_worn] = [left, right].map(|w| w.and_then(WearState::worn));
        if left_worn == Some(true) || right_worn == Some(true) {
            Self::Worn {
                left: left_worn == Some(true),
                right: right_worn == Some(true),
            }
        } else if left_worn == Some(false) && right_worn == Some(false) {
            Self::Out
        } else {
            Self::NotKnown {
                left_away: left == Some(WearState::Disconnected),
                right_away: right == Some(WearState::Disconnected),
            }
        }
    }
}

/// A Galaxy Buds setting a front end can ask the device to change. One variant per writable
/// reading of [`GalaxyReadings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GalaxySetting {
    /// Set the noise control mode.
    NoiseControl(NoiseControl),
    /// Set the ambient sound level.
    AmbientLevel(u8),
    /// Set the noise-cancelling level.
    AncLevel(u8),
    /// Set the modes touch and hold cycles through.
    NoiseCycle(NoiseCycle),
    /// Turn voice detection on or off.
    DetectConversations(bool),
    /// Set how long voice detection waits before it ends.
    ConversationTimeout(ConversationTimeout),
    /// Set the equalizer.
    Eq(GalaxyEq),
    /// Set the stereo balance, 0 to 32.
    StereoBalance(u8),
    /// Lock or unlock the touchpad.
    TouchLock(bool),
    /// Set what touch and hold does. A side left `None` keeps what the device last reported for
    /// it; that is taken from a `Live` or `Snapshot` value only, never from a stale or missing
    /// one, and the write is refused if there is none.
    TouchAndHold {
        /// The left earbud's action, or `None` to keep it.
        left: Option<TouchAction>,
        /// The right earbud's action, or `None` to keep it.
        right: Option<TouchAction>,
    },
    /// Turn sidetone on or off.
    Sidetone(bool),
    /// Turn noise control with one earbud on or off.
    OneEarbud(bool),
    /// Turn double tap on the outside edge for volume on or off.
    OutsideDoubleTap(bool),
    /// Set the custom ambient sound.
    AmbientCustom(AmbientCustom),
    /// Turn low latency (Samsung's "Gaming mode") on or off.
    LowLatency(bool),
    /// Turn a setting of [`GalaxyMore::switches`] on or off. Beside it goes what the earbuds last reported, where one message
    /// carries several settings; the write is refused if that is not known.
    Switch(GalaxySwitch, bool),
    /// Set the own equalizer curve, and with it the preset [`GalaxyEq::Custom`], as Samsung's own app does.
    Curve(GalaxyCurve),
    /// Find my earbuds: make both earbuds beep, or stop it. It has no reading, and nothing is sent
    /// again. A start is a sensitive action (rule A4): [`crate::DeviceManager::set`] refuses it
    /// ([`crate::oppo::FIND_NEEDS_CONFIRMATION`]) and only [`crate::DeviceManager::find_earbuds`]
    /// sends it, while both earbuds report that they are not worn. The session stops the beeping
    /// when an earbud goes into an ear and when it closes.
    Find(FindAction),
}

const PARTS_WITH_CASE: [Part; 3] = [Part::Left, Part::Right, Part::Case];
const PARTS_WITHOUT_CASE: [Part; 2] = [Part::Left, Part::Right];
const EARBUDS: [Part; 2] = [Part::Left, Part::Right];

/// The battery parts a Galaxy model reports (derived-upstream: `caseBattery` in its config).
pub(crate) fn parts(model: &GalaxyModel) -> &'static [Part] {
    if model.caps.case_battery {
        &PARTS_WITH_CASE
    } else {
        &PARTS_WITHOUT_CASE
    }
}

/// Why a Galaxy reading has no value.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Why<'a> {
    /// A read failed or cannot be made right now.
    Error(&'a ReadError),
    /// The OS refused to open the channel, with this user-facing text.
    Refused(&'a str),
}

fn fill<T>(why: Why<'_>) -> Reading<T> {
    match why {
        Why::Error(error) => Reading::Error(error.clone()),
        Why::Refused(reason) => Reading::Unsupported {
            reason: reason.to_owned(),
        },
    }
}

/// `fill`, unless the model lacks the feature.
fn gated<T>(has: bool, model: &GalaxyModel, why: Why<'_>) -> Reading<T> {
    if has { fill(why) } else { unsupported(model) }
}

/// Whether a session can read the touch lock of this model: the plain one, or the one with a switch for each gesture where its
/// message is known.
pub(crate) fn touch_lock_ported(model: &GalaxyModel) -> bool {
    let caps = &model.caps;
    !(caps.advanced_touch_lock || caps.advanced_touch_is_pinch) || gestures_known(model.id)
}

/// The touch lock reading: `Unsupported` as "not supported yet" when the model has the advanced touch
/// lock (the feature exists, only its wire form is missing), else `fill`.
fn touch_lock<T>(model: &GalaxyModel, why: Why<'_>) -> Reading<T> {
    if touch_lock_ported(model) {
        fill(why)
    } else {
        Reading::Unsupported {
            reason: format!(
                "the advanced touch lock on {} is not supported yet",
                model.name
            ),
        }
    }
}

fn unsupported<T>(model: &GalaxyModel) -> Reading<T> {
    Reading::Unsupported {
        reason: format!("not available on {}", model.name),
    }
}

/// Which Galaxy-only readings a model has, from its capability table. One definition for the
/// snapshot a model starts from and for the session that fills it, so the two cannot drift.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per Galaxy-only reading; this is a capability table"
)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Has {
    /// The model has a noise control mode to read and set, by any of its three wire forms: the
    /// mode byte, ambient sound on or off (Buds, Buds+) or noise cancelling on or off (Buds Live).
    pub(crate) noise_control: bool,
    pub(crate) ambient_level: bool,
    pub(crate) anc_level: bool,
    pub(crate) noise_cycle: bool,
    pub(crate) detect_conversations: bool,
    pub(crate) conversation_timeout: bool,
    pub(crate) stereo_balance: bool,
    pub(crate) sidetone: bool,
    pub(crate) one_earbud: bool,
    pub(crate) outside_double_tap: bool,
    pub(crate) ambient_custom: bool,
    pub(crate) low_latency: bool,
}

impl Has {
    pub(crate) fn of(model: &GalaxyModel) -> Self {
        let caps = &model.caps;
        Self {
            noise_control: caps.has_noise_modes(),
            ambient_level: caps.ambient_sound_volume,
            anc_level: caps.noise_reduction_adjustments,
            // The cycle is set with the mode byte's message only.
            noise_cycle: caps.noise_control,
            detect_conversations: caps.detect_conversations,
            conversation_timeout: caps.detect_conversations,
            stereo_balance: caps.stereo_pan,
            sidetone: caps.ambient_sidetone,
            one_earbud: caps.noise_controls_with_one_earbud,
            outside_double_tap: caps.double_tap_volume,
            ambient_custom: caps.ambient_customize,
            low_latency: caps.low_latency,
        }
    }
}

impl GalaxyReadings {
    /// Every reading for `why`, except those the model lacks (rule A1).
    fn for_model(model: &GalaxyModel, why: Why<'_>) -> Self {
        let has = Has::of(model);
        Self {
            wear: wear(why),
            noise_control: gated(has.noise_control, model, why),
            ambient_level: gated(has.ambient_level, model, why),
            anc_level: gated(has.anc_level, model, why),
            noise_cycle: gated(has.noise_cycle, model, why),
            detect_conversations: gated(has.detect_conversations, model, why),
            conversation_timeout: gated(has.conversation_timeout, model, why),
            eq: fill(why),
            stereo_balance: gated(has.stereo_balance, model, why),
            touch_lock: touch_lock(model, why),
            touch_and_hold: fill(why),
            sidetone: gated(has.sidetone, model, why),
            one_earbud: gated(has.one_earbud, model, why),
            outside_double_tap: gated(has.outside_double_tap, model, why),
            ambient_custom: gated(has.ambient_custom, model, why),
            low_latency: gated(has.low_latency, model, why),
            more: GalaxyMore::for_model(model, why),
            find: FindSound::Quiet,
        }
    }
}

fn wear(why: Why<'_>) -> Vec<PartReading<WearState>> {
    EARBUDS
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: fill(why),
        })
        .collect()
}

/// Fills the snapshot of a Galaxy device that no session is reading: its parts and battery, the
/// firmware, the Galaxy readings and the Sony fields.
///
/// Every model has a session, so every reading the model has says `why`; a reading the model lacks
/// is `Unsupported` with a sentence naming the model.
pub(crate) fn apply(s: &mut DeviceSnapshot, model: &GalaxyModel, why: Why<'_>) {
    s.listening = unsupported(model);
    s.equalizer = unsupported(model);
    s.speak_to_chat = unsupported(model);
    s.speak_to_chat_config = unsupported(model);
    s.touch_functions = unsupported(model);
    s.nc_cycle = unsupported(model);
    s.dsee = unsupported(model);
    s.pause_when_taken_off = unsupported(model);
    s.auto_power_off = unsupported(model);
    s.voice_notifications = unsupported(model);
    s.paired_hosts = unsupported(model);
    s.parts = parts(model);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: fill(why),
        })
        .collect();
    s.firmware = fill(why);
    // The earbuds may go on ringing though nothing can be read from them.
    let find = s.galaxy.as_ref().map_or_default(|g| g.find);
    s.galaxy = Some(Box::new(GalaxyReadings {
        find,
        ..GalaxyReadings::for_model(model, why)
    }));
}

/// Every reading of a Galaxy device becomes `error`, except those the model lacks (see
/// [`apply`]). Used while no session can run: the control channel is busy, the device went away,
/// or nothing has connected yet.
pub(crate) fn galaxy_unreadable(s: &mut DeviceSnapshot, model: &GalaxyModel, error: &ReadError) {
    apply(s, model, Why::Error(error));
}

/// Like [`galaxy_unreadable`], but the OS refused the open: every reading the model has becomes
/// `Unsupported` with `text`, as [`crate::session::sony_v1::refused`] does.
pub(crate) fn galaxy_refused(s: &mut DeviceSnapshot, model: &GalaxyModel, text: &str) {
    apply(s, model, Why::Refused(text));
}

/// Like [`galaxy_refused`], but the Bluetooth event stream has ended too: the reason carries
/// `EVENTS_CLOSED_HINT` instead of the retry hint.
pub(crate) fn galaxy_refused_events_closed(
    s: &mut DeviceSnapshot,
    model: &GalaxyModel,
    reason: &str,
) {
    let text = format!("{reason} {EVENTS_CLOSED_HINT}");
    apply(s, model, Why::Refused(&text));
}

#[cfg(test)]
mod tests {
    use dc_core::{DeviceId, LinkState};
    use dc_protocol::galaxy::models::{GALAXY_MODELS, GalaxyModelId};

    use super::*;

    fn model(id: GalaxyModelId) -> GalaxyModel {
        *GALAXY_MODELS.iter().find(|m| m.id == id).unwrap()
    }

    fn reason<T>(r: &Reading<T>) -> Option<&str> {
        match r {
            Reading::Unsupported { reason } => Some(reason),
            Reading::Value { .. } | Reading::Error(_) => None,
        }
    }

    fn snapshot() -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            None,
            Some("Galaxy Buds Pro"),
            Some(dc_core::DeviceClass::Earbuds),
        )
    }

    // derived-upstream: galaxyBudsSocket.js set* encoders, c7d169b: each request is built only
    // when the model's `features` flag is set (mirrored by `Request::frame`'s `needs` checks), so
    // a reading the model lacks is `Unsupported` and the rest carry the error.
    #[test]
    fn a_feature_the_model_lacks_is_unsupported() {
        let mut pro = model(GalaxyModelId::BudsPro);
        pro.caps.stereo_pan = false;
        pro.caps.ambient_sidetone = false;
        let mut s = snapshot();
        galaxy_unreadable(&mut s, &pro, &ReadError::NotConnected);
        let g = s.galaxy.unwrap();
        let lacks = |r: Option<&str>| r == Some("not available on Galaxy Buds Pro");
        assert!(lacks(reason(&g.stereo_balance)));
        assert!(lacks(reason(&g.sidetone)));
        assert_eq!(g.eq, Reading::Error(ReadError::NotConnected));
        assert_eq!(g.noise_control, Reading::Error(ReadError::NotConnected));
        assert_eq!(s.link, LinkState::NotConnected { last_seen: None });
    }

    // derived-upstream: galaxyBudsSocket.js :212 (`advancedTouchLock || advancedTouchIsPinch`
    // takes the advanced path in processData) and :584-602 (the advanced bit layout), c7d169b.
    // The model has the feature; `Request::SetTouchLock` and `decode` of 0x90 answer `MessageError::NotPorted { what: "advanced touch lock" }` (messages.rs), so
    // the reading says "not supported yet", not "not available on the model".
    #[test]
    fn an_advanced_touch_lock_is_not_ported_rather_than_missing() {
        let copy = Some("the advanced touch lock on Galaxy Buds Pro is not supported yet");
        let mut lock = model(GalaxyModelId::BudsPro);
        lock.caps.advanced_touch_lock = true;
        let mut pinch = model(GalaxyModelId::BudsPro);
        pinch.caps.advanced_touch_is_pinch = true;
        for pro in [lock, pinch] {
            let mut s = snapshot();
            galaxy_unreadable(&mut s, &pro, &ReadError::NotConnected);
            assert_eq!(reason(&s.galaxy.unwrap().touch_lock), copy);
        }
        // a model with the plain touch lock reads it
        let mut s = snapshot();
        galaxy_unreadable(
            &mut s,
            &model(GalaxyModelId::BudsPro),
            &ReadError::NotConnected,
        );
        assert_eq!(
            s.galaxy.unwrap().touch_lock,
            Reading::Error(ReadError::NotConnected)
        );
    }

    #[test]
    fn the_case_is_a_part_only_with_a_case_battery() {
        // derived-upstream: deviceConfigs/GalaxyBudsPro.js caseBattery, GalaxyBuds.js (none), c7d169b
        assert_eq!(
            parts(&model(GalaxyModelId::BudsPro)),
            &[Part::Left, Part::Right, Part::Case]
        );
        assert_eq!(
            parts(&model(GalaxyModelId::Buds)),
            &[Part::Left, Part::Right]
        );
    }

    // Rewritten from `an_unported_layout_ignores_the_error`: every layout is decoded now, so no
    // model says "support is not ported yet"; each model's readings say why they have no value
    // (here: the link is not up), and only what the model lacks is `Unsupported`.
    // derived-upstream: deviceConfigs/*.js `features` (noiseControl, ambientSound, noiseCancellation),
    // c7d169b.
    #[test]
    fn every_model_has_readings_that_say_why_they_are_missing() {
        fn busy<T>(r: &Reading<T>) -> bool {
            matches!(r, Reading::Error(ReadError::ControlChannelBusy))
        }
        for entry in &GALAXY_MODELS {
            let mut s = snapshot();
            galaxy_unreadable(&mut s, entry, &ReadError::ControlChannelBusy);
            let g = s.galaxy.as_ref().unwrap();
            assert!(busy(&s.firmware), "{}", entry.name);
            assert!(busy(&g.eq), "{}", entry.name);
            assert_eq!(parts(entry).len(), s.battery.len(), "{}", entry.name);
            assert!(s.battery.iter().all(|p| busy(&p.reading)), "{}", entry.name);
            // the mode is a reading on a model with any of the three forms, else unsupported
            if entry.caps.has_noise_modes() {
                assert!(busy(&g.noise_control), "{}", entry.name);
            } else {
                let lacks = format!("not available on {}", entry.name);
                assert_eq!(reason(&g.noise_control), Some(lacks.as_str()));
            }
            // the cycle belongs to the mode byte only
            if entry.caps.noise_control {
                assert!(busy(&g.noise_cycle), "{}", entry.name);
            } else {
                assert!(reason(&g.noise_cycle).is_some(), "{}", entry.name);
            }
        }
    }

    // derived-upstream: deviceConfigs/GalaxyBuds.js, GalaxyBudsPlus.js (`ambientSound`),
    // GalaxyBudsLive.js (`noiseCancellation`), none of them with `noiseControl`, c7d169b.
    #[test]
    fn a_model_with_only_an_on_off_form_has_a_mode_and_no_cycle() {
        for id in [
            GalaxyModelId::Buds,
            GalaxyModelId::BudsPlus,
            GalaxyModelId::BudsLive,
        ] {
            let m = model(id);
            let has = Has::of(&m);
            assert!(has.noise_control, "{}", m.name);
            assert!(!has.noise_cycle, "{}", m.name);
        }
    }
}
