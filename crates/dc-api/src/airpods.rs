//! The AirPods and Beats part of a device snapshot: the readings only these devices have, the
//! settings a front end can ask for, and how the snapshot is filled when no session reads them.
//!
//! The model comes from the Apple product id in the modalias, so it is known when the device is
//! listed. Battery and parts are in the generic [`DeviceSnapshot`] fields; the firmware and every
//! Sony field are `Unsupported`. This module is the only place a front end imports AirPods types
//! from.

use dc_core::{DeviceClass, Part, PartReading, ReadError, Reading, Timestamp, WriteState};

pub use dc_protocol::airpods::messages::{NoiseMode, Placement};
pub use dc_protocol::airpods::models::{AIRPODS_MODELS, AirpodsModel, Body, Off};
pub use dc_protocol::airpods::send::{Cycle, OneWay, OneWayKind};
pub use dc_protocol::airpods::tune::{PressSpeed, SwipeLength, Tune, TuneKind};

pub use crate::apple_link::AppleLink;

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};
use crate::snapshot::SettingsSupport;

/// The readings only AirPods and Beats have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AirpodsReadings {
    /// The noise control mode. Adaptive is read, never set.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// Conversational awareness. It, noise cancelling with one earbud, press speed and the three
    /// volume settings are reported when the accessory link opens and not when they change
    /// elsewhere, so they are dated (`Snapshot`), never `Live`.
    pub conversational_awareness: Reading<WriteState<Tune>>,
    /// Whether noise cancelling stays on with one earbud in.
    pub one_bud_noise_cancelling: Reading<WriteState<Tune>>,
    /// How quickly presses have to follow each other.
    pub press_speed: Reading<WriteState<Tune>>,
    /// Where the two earbuds are, the most worn first. The device does not say which of them is the
    /// left one, so neither does this. It is reported on a change; until the first report it is
    /// `NotReadYet`.
    pub ear_detection: Reading<[Placement; 2]>,
    /// Personalized volume.
    pub personalized_volume: Reading<WriteState<Tune>>,
    /// Whether swiping the stem changes the volume.
    pub volume_swipe: Reading<WriteState<Tune>>,
    /// The time to wait between two swipes.
    pub volume_swipe_length: Reading<WriteState<Tune>>,
    /// The modes press and hold can step through on this model; empty when it cannot be chosen.
    pub press_and_hold: Vec<NoiseMode>,
    /// Whether automatic ear detection can be switched on this model.
    pub ear_detection_switch: bool,
    /// What was sent of the settings the earbuds never say, the last of each. It is not their
    /// state.
    pub sent: Vec<OneWaySent>,
    /// Where Device Center's link stands where it is opened only when the person chose it
    /// (macOS); `None` where it opens by itself.
    #[serde(default)]
    pub link: Option<AppleLink>,
}

/// Something sent that the earbuds never say back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OneWaySent {
    /// What it was.
    pub what: OneWay,
    /// When it went out.
    pub at: Timestamp,
}

/// A setting a front end can ask AirPods or Beats to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AirpodsSetting {
    /// Change the noise control mode: off, noise cancelling or transparency.
    NoiseControl(NoiseMode),
    /// Change one of the settings the earbuds report when the link opens. The accessory link, not
    /// the audio, is closed and opened again to read it back.
    Tune(Tune),
    /// Send a setting the earbuds never say back. It ends as not confirmed, and is listed in
    /// [`AirpodsReadings::sent`].
    Send(OneWay),
}

/// What `kind` is called in a sentence.
#[must_use]
pub const fn one_way_name(kind: OneWayKind) -> &'static str {
    match kind {
        OneWayKind::PressAndHold => "press and hold",
        OneWayKind::EarDetection => "automatic ear detection",
    }
}

/// What `kind` is called in a sentence.
#[must_use]
pub const fn tune_name(kind: TuneKind) -> &'static str {
    match kind {
        TuneKind::ConversationalAwareness => "conversational awareness",
        TuneKind::OneBudNoiseCancelling => "noise cancelling with one earbud",
        TuneKind::PressSpeed => "press speed",
        TuneKind::PersonalizedVolume => "personalized volume",
        TuneKind::VolumeSwipe => "volume swipe",
        TuneKind::VolumeSwipeLength => "volume swipe length",
    }
}

const SINGLE: [Part; 1] = [Part::Single];
const EARBUDS: [Part; 3] = [Part::Left, Part::Right, Part::Case];

/// The model the snapshot names, if it names one of the table.
#[must_use]
pub fn model_of(s: &DeviceSnapshot) -> Option<&'static AirpodsModel> {
    let name = s.model?;
    AIRPODS_MODELS.iter().find(|m| m.name == name)
}

/// The noise control modes a front end may ask `model` for, in the order to show them.
#[must_use]
pub fn settable_modes(model: &AirpodsModel) -> &'static [NoiseMode] {
    match model.noise_control {
        Some(Off::Offered) => &[
            NoiseMode::Off,
            NoiseMode::NoiseCancelling,
            NoiseMode::Transparency,
        ],
        Some(Off::NeedsListeningMode) => &[NoiseMode::NoiseCancelling, NoiseMode::Transparency],
        None => &[],
    }
}

/// Why a mode the model has cannot be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeRefusal {
    /// Off works only while the earbuds' "Off Listening Mode" setting is on, and they do not
    /// report that setting.
    OffNeedsListeningMode,
    /// Adaptive needs a packet the sources give different bytes for, so it is never sent.
    AdaptiveNotSent,
}

/// A noise control mode a model has, and whether a front end may ask for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeChoice {
    /// The mode.
    pub mode: NoiseMode,
    /// Why it cannot be asked for; `None` when it can.
    pub refused: Option<ModeRefusal>,
}

/// The noise control modes `model` has, in the order to show them, each with why the session
/// refuses it, if it does. Empty for a model without noise control. A mode is offered here exactly
/// when it is in [`settable_modes`], which is what the session checks.
#[must_use]
pub fn mode_choices(model: &AirpodsModel) -> Vec<ModeChoice> {
    if model.noise_control.is_none() {
        return Vec::new();
    }
    [
        NoiseMode::Off,
        NoiseMode::Transparency,
        NoiseMode::NoiseCancelling,
        NoiseMode::Adaptive,
    ]
    .into_iter()
    .filter_map(|mode| {
        if settable_modes(model).contains(&mode) {
            return Some(ModeChoice {
                mode,
                refused: None,
            });
        }
        let refused = match mode {
            NoiseMode::Off => match model.noise_control {
                Some(Off::NeedsListeningMode) => Some(ModeRefusal::OffNeedsListeningMode),
                Some(Off::Offered) | None => None,
            },
            NoiseMode::Adaptive => model.has_adaptive().then_some(ModeRefusal::AdaptiveNotSent),
            NoiseMode::NoiseCancelling | NoiseMode::Transparency => None,
        }?;
        Some(ModeChoice {
            mode,
            refused: Some(refused),
        })
    })
    .collect()
}

/// What a front end can do with the settings of `model`: noise control in `dcx`, or only the
/// readings.
pub(crate) fn settings_support(model: &AirpodsModel) -> SettingsSupport {
    let any = TuneKind::ALL.into_iter().any(|kind| model.has(kind))
        || [OneWayKind::PressAndHold, OneWayKind::EarDetection]
            .into_iter()
            .any(|kind| model.has_one_way(kind));
    match model.noise_control {
        Some(Off::Offered | Off::NeedsListeningMode) => SettingsSupport::CliOnly,
        None if any => SettingsSupport::CliOnly,
        None => SettingsSupport::ReadingsOnly,
    }
}

/// The battery parts of a model.
pub(crate) fn parts(model: &AirpodsModel) -> &'static [Part] {
    match model.body {
        Body::Earbuds => &EARBUDS,
        Body::Headphones | Body::Neckband => &SINGLE,
    }
}

/// The class of a model.
pub(crate) fn class(model: &AirpodsModel) -> DeviceClass {
    match model.body {
        Body::Headphones => DeviceClass::Headphones,
        Body::Earbuds => DeviceClass::Earbuds,
        Body::Neckband => DeviceClass::Other,
    }
}

/// Every battery of `parts` is `why`.
pub(crate) fn batteries(
    parts: &'static [Part],
    why: &ReadError,
) -> Vec<PartReading<dc_core::Battery>> {
    parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(why.clone()),
        })
        .collect()
}

impl AirpodsReadings {
    /// The readings of `model` when each is `why`; what the model lacks is `Unsupported`.
    pub(crate) fn for_model(model: &AirpodsModel, why: &ReadError) -> Self {
        fn lacks<T>(model: &AirpodsModel, what: &str) -> Reading<T> {
            Reading::Unsupported {
                reason: format!("{} has no {what}", model.name),
            }
        }
        let tune = |kind| {
            if model.has(kind) {
                Reading::Error(why.clone())
            } else {
                Reading::Unsupported {
                    reason: format!("{} is not known to have {}", model.name, tune_name(kind)),
                }
            }
        };
        Self {
            link: None,
            personalized_volume: tune(TuneKind::PersonalizedVolume),
            volume_swipe: tune(TuneKind::VolumeSwipe),
            volume_swipe_length: tune(TuneKind::VolumeSwipeLength),
            noise_control: match model.noise_control {
                Some(Off::Offered | Off::NeedsListeningMode) => Reading::Error(why.clone()),
                None if model.unread_noise_control() => Reading::Unsupported {
                    reason: format!(
                        "how {} reports and changes its noise control is not confirmed",
                        model.name
                    ),
                },
                None => lacks(model, "noise control"),
            },
            conversational_awareness: tune(TuneKind::ConversationalAwareness),
            one_bud_noise_cancelling: tune(TuneKind::OneBudNoiseCancelling),
            press_speed: tune(TuneKind::PressSpeed),
            press_and_hold: model.cycle_modes(),
            ear_detection_switch: model.has_one_way(OneWayKind::EarDetection),
            sent: Vec::new(),
            ear_detection: if model.ear_detection {
                Reading::Error(why.clone())
            } else {
                Reading::Unsupported {
                    reason: format!("{} is not known to report ear detection", model.name),
                }
            },
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        update(&mut self.noise_control, |old| {
            if end_writes { time_out(old) } else { old }.make_stale(since)
        });
        update(&mut self.ear_detection, |old| old.make_stale(since));
        for kind in TuneKind::ALL {
            update(self.tune_mut(kind), |old| {
                if end_writes { time_out(old) } else { old }.make_stale(since)
            });
        }
    }

    /// The reading of one of the settings reported when the link opens.
    #[must_use]
    pub fn tune(&self, kind: TuneKind) -> &Reading<WriteState<Tune>> {
        match kind {
            TuneKind::ConversationalAwareness => &self.conversational_awareness,
            TuneKind::OneBudNoiseCancelling => &self.one_bud_noise_cancelling,
            TuneKind::PressSpeed => &self.press_speed,
            TuneKind::PersonalizedVolume => &self.personalized_volume,
            TuneKind::VolumeSwipe => &self.volume_swipe,
            TuneKind::VolumeSwipeLength => &self.volume_swipe_length,
        }
    }

    pub(crate) fn tune_mut(&mut self, kind: TuneKind) -> &mut Reading<WriteState<Tune>> {
        match kind {
            TuneKind::ConversationalAwareness => &mut self.conversational_awareness,
            TuneKind::OneBudNoiseCancelling => &mut self.one_bud_noise_cancelling,
            TuneKind::PressSpeed => &mut self.press_speed,
            TuneKind::PersonalizedVolume => &mut self.personalized_volume,
            TuneKind::VolumeSwipe => &mut self.volume_swipe,
            TuneKind::VolumeSwipeLength => &mut self.volume_swipe_length,
        }
    }
}

/// Fills the snapshot of a device that no session is reading: what it reports is `why`.
pub(crate) fn airpods_unreadable(s: &mut DeviceSnapshot, model: &AirpodsModel, why: &ReadError) {
    fill_sony_fields(s);
    s.parts = parts(model);
    s.battery = batteries(s.parts, why);
    let link = s.airpods.as_ref().and_then(|a| a.link.clone());
    let mut readings = AirpodsReadings::for_model(model, why);
    readings.link = link;
    s.airpods = Some(readings);
}

/// Every reading of `model` that this app reads is `Unsupported` with `reason`: no link to read it
/// over.
pub(crate) fn airpods_closed(s: &mut DeviceSnapshot, model: &AirpodsModel, reason: &str) {
    airpods_unreadable(s, model, &ReadError::NotReadYet);
    crate::refused::errors_to_refusal(s, reason);
}

/// The firmware and every Sony-only field are `Unsupported`.
pub(crate) fn fill_sony_fields(s: &mut DeviceSnapshot) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on AirPods and Beats".to_owned(),
        }
    }
    s.firmware = Reading::Unsupported {
        reason: "device-center does not read it on AirPods and Beats".to_owned(),
    };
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
}

#[cfg(test)]
mod tests {
    use super::*;

    // provenance: derived-doc: docs/airpods-id-audit.md "Models" and "Never sent" (which modes each
    // model has and which are never sent), 2026-12-05; Adaptive per model as in
    // `dc_protocol::airpods::models` `six_models_have_adaptive`.
    #[test]
    fn each_mode_is_offered_or_says_why_not() {
        let choices = |name: &str| {
            let model = AIRPODS_MODELS.iter().find(|m| m.name == name).unwrap();
            mode_choices(model)
                .into_iter()
                .map(|c| (c.mode, c.refused))
                .collect::<Vec<_>>()
        };
        let free = [
            (NoiseMode::Off, None),
            (NoiseMode::Transparency, None),
            (NoiseMode::NoiseCancelling, None),
        ];
        assert_eq!(choices("AirPods Max"), free);
        // The sources disagree on Adaptive for this one, so it is not claimed.
        assert_eq!(choices("AirPods Max 2"), free);
        let adaptive = (NoiseMode::Adaptive, Some(ModeRefusal::AdaptiveNotSent));
        let mut anc = free.to_vec();
        anc.push(adaptive);
        assert_eq!(choices("AirPods 4th Gen with ANC"), anc);
        assert_eq!(
            choices("AirPods Pro 2nd Gen"),
            [
                (NoiseMode::Off, Some(ModeRefusal::OffNeedsListeningMode)),
                (NoiseMode::Transparency, None),
                (NoiseMode::NoiseCancelling, None),
                adaptive,
            ]
        );
        assert_eq!(choices("Beats Studio Buds"), []);
    }

    // provenance: our rule C5 (one source of truth): the choices and the session agree.
    #[test]
    fn a_choice_is_open_exactly_when_the_session_takes_it() {
        for model in AIRPODS_MODELS {
            let open: Vec<_> = mode_choices(model)
                .into_iter()
                .filter(|c| c.refused.is_none())
                .map(|c| c.mode)
                .collect();
            assert_eq!(open.len(), settable_modes(model).len(), "{}", model.name);
            assert!(settable_modes(model).iter().all(|m| open.contains(m)));
        }
    }
}
