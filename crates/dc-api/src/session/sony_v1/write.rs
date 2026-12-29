// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonySocketV1.js, sonySocketV2.js, sonySocketBase.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Sony v1 session: refuse, mark pending, send once, confirm by read-back.

use dc_core::{Freshness, Reading, Timestamp, WriteError, WriteState};
use dc_protocol::model::NcCycle;
use dc_protocol::sony::frame::MessageType;
use dc_protocol::sony::listed::Listed;
use dc_protocol::sony::v1::{
    AutoPowerOff, ListeningMode, MessageError, NcAsmSetting, Request, SpeakToChatConfig,
};
use dc_protocol::sony::v2;
use tokio::sync::oneshot;
use tracing::debug;

use super::protocol::Protocol;
use super::reads::ten_bands_reason;
use super::values::Want;
use super::{
    FEATURE_AUTO_POWER_OFF, FEATURE_DSEE, FEATURE_EQUALIZER, FEATURE_LISTENING, FEATURE_NC_CYCLE,
    FEATURE_NOISE_CANCELLING, FEATURE_PAUSE, FEATURE_SPEAK_TO_CHAT, FEATURE_SPEAK_TO_CHAT_CONFIG,
    FEATURE_TOUCH, FEATURE_VOICE_NOTIFICATIONS, Session, Stage, Stop, WriteGate,
};
use crate::session::reading::{time_out, update};
use crate::{
    ApiError, EqPreset, Equalizer, Setting, TenBandEqualizer, TenBandPreset, TouchFunctions,
    WriteOutcome,
};

/// The feature named when a Sony session is asked for a Galaxy Buds setting.
const FEATURE_GALAXY: &str = "Galaxy Buds settings";
/// The feature named when a Sony session is asked for a Pixel Buds setting.
const FEATURE_PIXEL: &str = "Pixel Buds settings";
/// The feature named when a Sony session is asked for a Nothing setting.
const FEATURE_NOTHING: &str = "Nothing settings";
/// The feature named when a Sony session is asked for a Soundcore setting.
const FEATURE_SOUNDCORE: &str = "Soundcore settings";
const FEATURE_BOSE: &str = "Bose settings";
/// The feature named when a Sony session is asked for a Fast Pair setting.
const FEATURE_GFPS: &str = "Fast Pair settings";
/// The feature named when a Sony session is asked for an OPPO-family setting.
const FEATURE_OPPO: &str = "OPPO-family settings";
/// The feature named when a Sony session is asked for a Cambridge Audio setting.
const FEATURE_CAMBRIDGE: &str = "Cambridge Audio settings";
/// The feature named when this session is asked for a Xiaomi or Redmi setting.
const FEATURE_XIAOMI: &str = "Xiaomi or Redmi settings";
/// The feature named when this session is asked for a Sennheiser setting.
const FEATURE_SENNHEISER: &str = "Sennheiser settings";
const FEATURE_AIRPODS: &str = "AirPods and Beats settings";
const FEATURE_EDIFIER: &str = "Edifier settings";
const FEATURE_VIVO: &str = "vivo and iQOO settings";
const FEATURE_EARBUDS: &str = "settings of another brand";
const FEATURE_JBL: &str = "JBL settings";
const FEATURE_HUAWEI: &str = "Huawei and Honor settings";
const FEATURE_JABRA: &str = "Jabra settings";

/// The feature named when a model has no ten-band equalizer.
const FEATURE_TEN_BANDS: &str = "Ten-band equalizer";

/// Feature names in [`ApiError::StateUnknown`] (lower case, they sit inside a sentence).
const STATE_LISTENING: &str = "noise control";
const STATE_EQUALIZER: &str = "equalizer";
const STATE_SPEAK_TO_CHAT: &str = "speak-to-chat";
const STATE_SPEAK_TO_CHAT_CONFIG: &str = "speak-to-chat configuration";
const STATE_DSEE: &str = "DSEE";
const STATE_PAUSE: &str = "pause when taken off";
const STATE_AUTO_POWER_OFF: &str = "auto power off";
const STATE_VOICE_NOTIFICATIONS: &str = "voice notifications";
const STATE_TOUCH: &str = "touch sensor functions";
const STATE_NC_CYCLE: &str = "noise control cycle";
const STATE_LISTED: &str = "this setting";

/// The feature `setting` writes, as [`ApiError::StateUnknown`] names it.
fn state_name(setting: Setting) -> &'static str {
    match setting {
        Setting::Listening(_) => STATE_LISTENING,
        Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::TenBandEqBands(_)
        | Setting::TenBandEqPreset(_) => STATE_EQUALIZER,
        Setting::SpeakToChat(_) => STATE_SPEAK_TO_CHAT,
        Setting::SpeakToChatConfig(_) => STATE_SPEAK_TO_CHAT_CONFIG,
        Setting::Dsee(_) => STATE_DSEE,
        Setting::PauseWhenTakenOff(_) => STATE_PAUSE,
        Setting::AutoPowerOff(_) => STATE_AUTO_POWER_OFF,
        Setting::VoiceNotifications(_) => STATE_VOICE_NOTIFICATIONS,
        Setting::TouchFunctions(_) => STATE_TOUCH,
        Setting::NcCycle(_) => STATE_NC_CYCLE,
        Setting::Listed(..) => STATE_LISTED,
        Setting::Galaxy(_) => FEATURE_GALAXY,
        Setting::Pixel(_) => FEATURE_PIXEL,
        Setting::Nothing(_) => FEATURE_NOTHING,
        Setting::Soundcore(_) => FEATURE_SOUNDCORE,
        Setting::Bose(_) => FEATURE_BOSE,
        Setting::Gfps(_) => FEATURE_GFPS,
        Setting::Oppo(_) => FEATURE_OPPO,
        Setting::Cambridge(_) => FEATURE_CAMBRIDGE,
        Setting::Xiaomi(_) => FEATURE_XIAOMI,
        Setting::Sennheiser(_) => FEATURE_SENNHEISER,
        Setting::Airpods(_) => FEATURE_AIRPODS,
        Setting::Edifier(_) => FEATURE_EDIFIER,
        Setting::Vivo(_) => FEATURE_VIVO,
        Setting::Earbuds(_) => FEATURE_EARBUDS,
        Setting::Jbl(_) => FEATURE_JBL,
        Setting::Huawei(_) => FEATURE_HUAWEI,
        Setting::Jabra(_) => FEATURE_JABRA,
    }
}

/// What a write asked for, and so what a report must show to confirm it.
#[derive(Debug, Clone, Copy)]
pub(super) enum Target {
    /// This exact noise-control setting (normalised to what the SET carries).
    Listening(NcAsmSetting),
    /// This preset; the bands follow the preset and are not compared.
    EqPreset(EqPreset),
    /// This preset with these bands.
    EqBands(Equalizer),
    /// These ten bands; the preset the device then reports is not compared.
    TenBands([i8; 10]),
    /// This preset of a ten-band equalizer; the bands follow it and are not compared.
    TenBandPreset(TenBandPreset),
    /// Speak-to-chat on or off.
    SpeakToChat(bool),
    /// This whole speak-to-chat configuration.
    SpeakToChatConfig(SpeakToChatConfig),
    /// DSEE on or off.
    Dsee(bool),
    /// Pause when taken off, on or off.
    PauseWhenTakenOff(bool),
    /// This automatic power off setting.
    AutoPowerOff(AutoPowerOff),
    /// Voice notifications on or off.
    VoiceNotifications(bool),
    /// Both earbuds' touch sensor functions.
    TouchFunctions(TouchFunctions),
    /// This noise control cycle.
    NcCycle(NcCycle),
    /// This value of a setting the device lists itself.
    Listed(Listed, u8),
}

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    pub(super) target: Target,
    pub(super) reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

impl Session {
    /// One write: refuse it, or mark it pending, send the SET once, read it back and answer.
    ///
    /// Order (rule A5): drain what the device already sent, then build the SET from the
    /// readings, mark it pending and send it, with nothing handled in between. Owed replies
    /// never hold or refuse the write. It is decided only by the reply to its own read-back GET,
    /// which is the one after every reply owed when the SET went out; reports before it, pushed
    /// or late replies, do not change the reading. If the window closes first the write ends
    /// `NotConfirmed`.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        if let Err(stop) = self.drain().await {
            // The write is not in flight yet, so `finish` cannot answer it: say why it will never
            // run (a lost link is not a shutdown).
            let _ = reply.send(Err(match stop {
                Stop::LinkLost => ApiError::NotConnected,
                Stop::Closed => ApiError::Shutdown,
            }));
            return Err(stop);
        }
        if let Setting::Listed(listed, value) = setting
            && let Err(error) = self.check_available(listed, value).await?
        {
            let _ = reply.send(Err(error));
            return Ok(());
        }
        // Built from the readings as they are now; nothing is awaited from here to the send.
        let (target, payload, kind, want) = match self.prepare(setting) {
            Ok(prepared) => prepared,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        if let Err(error) = self.mark_pending(target) {
            let _ = reply.send(Err(error));
            return Ok(());
        }
        self.write = Some(PendingWrite { target, reply });
        self.gate = Some(WriteGate {
            want,
            mark: self.replies.mark(),
            stage: Stage::Sent,
            paid: false,
            quarantined: false,
        });
        let due = self.send_payload(kind, payload).await?;
        // The read-back is asked, and waited for, only after the first ACK that follows the SET:
        // a device still busy with an older request answers that one first, and its late reply
        // would otherwise be taken for the answer to ours. No ACK within the 5 s: the SET is not
        // known to have arrived, and the write ends `NotConfirmed`.
        if !self.acked && !self.pump_until(due, |s| s.acked).await? {
            debug!("no ACK for the SET: no read-back asked");
            self.conclude(false);
            return Ok(());
        }
        let read_back = match want {
            Want::Equalizer => Request::Equalizer,
            Want::Protocol
            | Want::Support
            | Want::Support2
            | Want::Firmware
            | Want::Battery(_)
            | Want::Listening => self.nc_asm_read(),
            Want::SpeakToChat => Request::SpeakToChat,
            Want::SpeakToChatConfig => Request::SpeakToChatConfig,
            Want::Dsee => Request::Dsee,
            Want::PauseWhenTakenOff => Request::PauseWhenTakenOff,
            Want::AutoPowerOff => Request::AutoPowerOff,
            Want::VoiceNotifications => Request::VoiceNotifications,
            Want::PairedHosts => Request::PairedHosts,
            Want::TouchFunctions => Request::TouchFunctions,
            Want::TouchChoices => Request::TouchChoices,
            Want::NcCycle => Request::NcCycle,
            // Only a value is ever written; the other two are questions.
            Want::Listed(setting) | Want::ListedAvailable(setting) => Request::Listed(setting),
            Want::GeneralName(slot) => Request::GeneralName(slot),
        };
        // The read-back GET goes out after the SET's ACK window. Only the reply to it decides.
        self.replies.expect(want);
        if let Some(gate) = self.gate.as_mut() {
            gate.stage = Stage::Armed;
        }
        let deadline = self.send_request(&read_back).await?;
        let decided = self
            .pump_until(deadline, |s| {
                s.gate.as_ref().is_some_and(|g| g.stage == Stage::Decided)
            })
            .await?;
        self.conclude(decided);
        Ok(())
    }

    fn prepare_ten_preset(
        &self,
        preset: TenBandPreset,
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        self.prepare_ten(
            &Request::SetTenBandPreset(preset),
            Target::TenBandPreset(preset),
        )
    }

    /// Checks a write against the model and the protocol and builds its SET payload.
    ///
    /// Returns the target, the SET payload, the message type it goes out as (the request's own:
    /// voice notifications are Command 2) and the reply that confirms it.
    pub(super) fn prepare(
        &self,
        setting: Setting,
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        // A v2 SET is built from what the support list decided; before it was seen there is
        // nothing to build it from.
        if matches!(self.protocol, Protocol::V2 { context: None }) {
            return Err(Self::current_unknown(state_name(setting)));
        }
        match setting {
            Setting::Listening(requested) => self.prepare_listening(requested),
            Setting::EqPreset(preset) => {
                self.prepare_eq(&Request::SetEqPreset(preset), Target::EqPreset(preset))
            }
            Setting::EqBands(bands) => self.prepare_eq_bands(bands),
            Setting::TenBandEqBands(bands) => {
                self.prepare_ten(&Request::SetTenBands(bands), Target::TenBands(bands))
            }
            Setting::TenBandEqPreset(preset) => self.prepare_ten_preset(preset),
            Setting::SpeakToChat(on) => self.prepare_setting(
                Want::SpeakToChat,
                FEATURE_SPEAK_TO_CHAT,
                &Request::SetSpeakToChat(on),
                Target::SpeakToChat(on),
            ),
            Setting::SpeakToChatConfig(config) => self.prepare_setting(
                Want::SpeakToChatConfig,
                FEATURE_SPEAK_TO_CHAT_CONFIG,
                &Request::SetSpeakToChatConfig {
                    config,
                    focus_on_voice: self.current_speak_to_chat_focus(),
                },
                Target::SpeakToChatConfig(config),
            ),
            Setting::Dsee(on) => self.prepare_setting(
                Want::Dsee,
                FEATURE_DSEE,
                &Request::SetDsee(on),
                Target::Dsee(on),
            ),
            Setting::PauseWhenTakenOff(on) => self.prepare_setting(
                Want::PauseWhenTakenOff,
                FEATURE_PAUSE,
                &Request::SetPauseWhenTakenOff(on),
                Target::PauseWhenTakenOff(on),
            ),
            Setting::AutoPowerOff(requested) => self.prepare_setting(
                Want::AutoPowerOff,
                FEATURE_AUTO_POWER_OFF,
                &Request::SetAutoPowerOff(requested),
                Target::AutoPowerOff(requested),
            ),
            Setting::VoiceNotifications(on) => self.prepare_setting(
                Want::VoiceNotifications,
                FEATURE_VOICE_NOTIFICATIONS,
                &Request::SetVoiceNotifications(on),
                Target::VoiceNotifications(on),
            ),
            Setting::TouchFunctions(functions) => self.prepare_touch(functions),
            Setting::NcCycle(cycle) => self.prepare_setting(
                Want::NcCycle,
                FEATURE_NC_CYCLE,
                &Request::SetNcCycle(cycle),
                Target::NcCycle(cycle),
            ),
            Setting::Listed(listed, value) => self.prepare_listed(listed, value),
            // Another brand's settings belong to that brand's session; a Sony device has none.
            // `state_name` names each brand's settings.
            Setting::Galaxy(_)
            | Setting::Pixel(_)
            | Setting::Nothing(_)
            | Setting::Soundcore(_)
            | Setting::Bose(_)
            | Setting::Gfps(_)
            | Setting::Oppo(_)
            | Setting::Cambridge(_)
            | Setting::Xiaomi(_)
            | Setting::Sennheiser(_)
            | Setting::Airpods(_)
            | Setting::Edifier(_)
            | Setting::Vivo(_)
            | Setting::Earbuds(_)
            | Setting::Huawei(_)
            | Setting::Jbl(_)
            | Setting::Jabra(_) => Err(self.not_on_model(state_name(setting))),
        }
    }

    /// A write of an equalizer preset, or of bands with `request` and `target` built.
    fn prepare_eq(
        &self,
        request: &Request,
        target: Target,
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        self.check_equalizer()?;
        let payload = self
            .protocol
            .payload(request, &self.model.caps)
            .map_err(|error| refusal(&error, self.model.name))?;
        Ok((
            target,
            payload,
            self.protocol.message_type(request),
            Want::Equalizer,
        ))
    }

    /// A write of the six bands, under the current preset.
    fn prepare_eq_bands(
        &self,
        bands: [i8; 6],
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        self.check_equalizer()?;
        // derived-upstream: sonyDevice.js:_setEqualizerCustomBands stores the bands under the
        // current preset. A preset from the previous link is not current (rule A2), so it is not
        // used.
        let current = self.current_eq_preset()?;
        // On v1 the SET names no preset, and the device selects Manual itself (`v1.rs`,
        // `Request::payload`).
        let preset = match self.protocol {
            Protocol::V1 => EqPreset::Manual,
            Protocol::V2 { .. } => current,
        };
        self.prepare_eq(
            &Request::SetEqBands { preset, bands },
            Target::EqBands(Equalizer { preset, bands }),
        )
    }

    /// A write of the ten bands, as the custom preset, or of a preset of a ten-band equalizer.
    fn prepare_ten(
        &self,
        request: &Request,
        target: Target,
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        if !self.model.caps.equalizer_ten_bands {
            return Err(self.not_on_model(FEATURE_TEN_BANDS));
        }
        let payload = self
            .protocol
            .payload(request, &self.model.caps)
            .map_err(|error| refusal(&error, self.model.name))?;
        Ok((
            target,
            payload,
            self.protocol.message_type(request),
            Want::Equalizer,
        ))
    }

    /// The setting asked for, with the ambient level this link last confirmed in Ambient when the
    /// request carries none. Every front end changes the mode of the reading it shows, and a
    /// device may report level 0 outside Ambient; 0 is never sent, so without this the level
    /// would fall to 1. Off carries it too, or the report that follows would lose it.
    fn with_ambient_level(&self, requested: NcAsmSetting) -> NcAsmSetting {
        let carries_level = matches!(requested.mode, ListeningMode::Ambient | ListeningMode::Off);
        let from_ambient = self
            .state
            .borrow()
            .listening
            .value()
            .is_some_and(|w| w.shown().mode == ListeningMode::Ambient);
        match self.ambient_level_seen {
            Some(ambient_level)
                if carries_level && requested.ambient_level == 0 && !from_ambient =>
            {
                NcAsmSetting {
                    ambient_level,
                    ..requested
                }
            }
            Some(_) | None => requested,
        }
    }

    fn prepare_listening(
        &self,
        requested: NcAsmSetting,
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        let caps = self.model.caps;
        if !caps.ambient_sound_control {
            return Err(self.not_on_model(FEATURE_LISTENING));
        }
        self.check_noise_control_firmware()?;
        if caps.no_noise_cancelling && requested.mode == ListeningMode::NoiseCancelling {
            return Err(self.not_on_model(FEATURE_NOISE_CANCELLING));
        }
        // The adaptive-ambient bytes the SET carries are the ones reported on this link (rule A2).
        if caps.adaptive_ambient_writes
            && self
                .protocol
                .context()
                .is_some_and(v2::Context::awaits_adaptive)
        {
            return Err(Self::current_unknown(STATE_LISTENING));
        }
        let requested = self.with_ambient_level(requested);
        let request = Request::SetNcAsm(requested);
        let payload = self
            .protocol
            .payload(&request, &caps)
            .map_err(|error| refusal(&error, self.model.name))?;
        Ok((
            Target::Listening(self.protocol.as_sent(requested)),
            payload,
            self.protocol.message_type(&request),
            Want::Listening,
        ))
    }

    /// The model must have the six-band equalizer; a ten-band model on v2 has another one, which
    /// is a different refusal from a model that has no equalizer.
    fn check_equalizer(&self) -> Result<(), ApiError> {
        let caps = &self.model.caps;
        if matches!(self.protocol, Protocol::V2 { .. }) && caps.equalizer_ten_bands {
            return Err(ApiError::NotSupported {
                reason: ten_bands_reason(self.model),
            });
        }
        if !caps.equalizer_six_bands {
            return Err(self.not_on_model(FEATURE_EQUALIZER));
        }
        Ok(())
    }

    /// The equalizer preset the device last reported on this link.
    fn current_eq_preset(&self) -> Result<EqPreset, ApiError> {
        match &self.state.borrow().equalizer {
            Reading::Value {
                value,
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            } => Ok(value.shown().preset),
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
            | Reading::Unsupported { .. }
            | Reading::Error(_) => Err(Self::current_unknown(STATE_EQUALIZER)),
        }
    }

    /// A write of both earbuds' touch sensor functions.
    fn prepare_touch(
        &self,
        functions: TouchFunctions,
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        let prepared = self.prepare_setting(
            Want::TouchFunctions,
            FEATURE_TOUCH,
            &Request::SetTouchFunctions {
                left: functions.left,
                right: functions.right,
            },
            Target::TouchFunctions(functions),
        )?;
        // The SET carries both earbuds, so the side the caller did not change is written too: it
        // must be what the device reported on this link, not an earlier link's value (rule A2),
        // as the equalizer bands keep the current preset.
        self.check_touch_current()?;
        Ok(prepared)
    }

    /// Voice focus as reported with the speak-to-chat configuration on this link, while that
    /// reading holds a value that is not stale; `None` otherwise (the v1 write is then refused).
    fn current_speak_to_chat_focus(&self) -> Option<bool> {
        match &self.state.borrow().speak_to_chat_config {
            Reading::Value {
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                ..
            } => self.speak_to_chat_focus,
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
            | Reading::Unsupported { .. }
            | Reading::Error(_) => None,
        }
    }

    /// The touch sensor functions were reported on this link (not stale).
    fn check_touch_current(&self) -> Result<(), ApiError> {
        match &self.state.borrow().touch_functions {
            Reading::Value {
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                ..
            } => Ok(()),
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
            | Reading::Unsupported { .. }
            | Reading::Error(_) => Err(Self::current_unknown(STATE_TOUCH)),
        }
    }

    /// A write of one of the settings read after the state: the model must have the feature, and
    /// the protocol must accept the value on it. `want` is both the feature check and the reply
    /// that confirms the write.
    fn prepare_setting(
        &self,
        want: Want,
        feature: &'static str,
        request: &Request,
        target: Target,
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        if !self.has_setting(want) {
            return Err(self.not_on_model(feature));
        }
        let payload = self
            .protocol
            .payload(request, &self.model.caps)
            .map_err(|error| refusal(&error, self.model.name))?;
        Ok((target, payload, self.protocol.message_type(request), want))
    }

    pub(super) fn not_on_model(&self, feature: &'static str) -> ApiError {
        ApiError::FeatureNotOnModel {
            feature,
            model: self.model.name,
        }
    }

    pub(super) fn current_unknown(feature: &'static str) -> ApiError {
        ApiError::StateUnknown { feature }
    }

    /// Marks the target setting pending (`WriteState::request`).
    fn mark_pending(&mut self, target: Target) -> Result<(), ApiError> {
        let now = self.clock.now();
        let mut result = Ok(());
        let (feature, state) = names(target);
        let unknown = Self::current_unknown(state);
        self.state.send_if_modified(|s| {
            result = match target {
                Target::Listening(requested) => request(&mut s.listening, |_| requested, now),
                Target::EqPreset(preset) => request(
                    &mut s.equalizer,
                    |current| Equalizer {
                        preset,
                        bands: current.bands,
                    },
                    now,
                ),
                Target::EqBands(requested) => request(&mut s.equalizer, |_| requested, now),
                Target::TenBands(bands) => match s.ten_band_equalizer.as_mut() {
                    Some(reading) => request(
                        reading,
                        |_| TenBandEqualizer {
                            preset: TenBandPreset::Custom,
                            bands,
                        },
                        now,
                    ),
                    None => Err(Refused::NoValue),
                },
                Target::TenBandPreset(preset) => match s.ten_band_equalizer.as_mut() {
                    Some(reading) => request(
                        reading,
                        |current| TenBandEqualizer {
                            preset,
                            bands: current.bands,
                        },
                        now,
                    ),
                    None => Err(Refused::NoValue),
                },
                Target::SpeakToChat(on) => request(&mut s.speak_to_chat, |_| on, now),
                Target::SpeakToChatConfig(config) => {
                    request(&mut s.speak_to_chat_config, |_| config, now)
                }
                Target::Dsee(on) => request(&mut s.dsee, |_| on, now),
                Target::PauseWhenTakenOff(on) => request(&mut s.pause_when_taken_off, |_| on, now),
                Target::AutoPowerOff(setting) => request(&mut s.auto_power_off, |_| setting, now),
                Target::VoiceNotifications(on) => request(&mut s.voice_notifications, |_| on, now),
                Target::TouchFunctions(functions) => {
                    request(&mut s.touch_functions, |_| functions, now)
                }
                Target::NcCycle(cycle) => request(&mut s.nc_cycle, |_| cycle, now),
                Target::Listed(listed, value) => match s.listed.get_mut(&listed) {
                    Some(reading) => request(reading, |_| value, now),
                    None => Err(Refused::NoValue),
                },
            }
            .map_err(|missing| match missing {
                Refused::Pending => ApiError::WritePending,
                Refused::NoValue => unknown.clone(),
            });
            result.is_ok()
        });
        debug!(feature, ok = result.is_ok(), "write requested");
        result
    }

    /// Answers the write in flight: `reported` says whether a report arrived in time.
    fn conclude(&mut self, reported: bool) {
        let Some(write) = self.write.take() else {
            return;
        };
        if let Some(gate) = self.gate.take()
            && gate.stage != Stage::Decided
        {
            if gate.quarantined {
                // Its reply was quarantined, so it owes no debt (3b-c); its own late reply must
                // not confirm the next write either, so a short ghost lives one reply timeout
                // (Ruling 3b-d).
                self.replies.ghost(gate.want);
            }
            if gate.paid {
                // A reply was paid off but none answered the read-back: the device dropped one
                // of the requests. The read-back is given up so that it does not stay owed for
                // the link: one write ended `NotConfirmed`, the next works normally.
                self.replies.forgive(gate.want, gate.mark);
            }
        }
        let outcome = if reported {
            let v1 = matches!(self.protocol, Protocol::V1);
            if reports(&self.state.borrow(), &write.target, v1) {
                WriteOutcome::Confirmed
            } else {
                WriteOutcome::NotConfirmed
            }
        } else {
            self.state.send_modify(|s| match write.target {
                Target::Listening(_) => update(&mut s.listening, time_out),
                Target::EqPreset(_) | Target::EqBands(_) => update(&mut s.equalizer, time_out),
                Target::TenBands(_) | Target::TenBandPreset(_) => {
                    if let Some(reading) = s.ten_band_equalizer.as_mut() {
                        update(reading, time_out);
                    }
                }
                Target::SpeakToChat(_) => update(&mut s.speak_to_chat, time_out),
                Target::SpeakToChatConfig(_) => update(&mut s.speak_to_chat_config, time_out),
                Target::Dsee(_) => update(&mut s.dsee, time_out),
                Target::PauseWhenTakenOff(_) => update(&mut s.pause_when_taken_off, time_out),
                Target::AutoPowerOff(_) => update(&mut s.auto_power_off, time_out),
                Target::VoiceNotifications(_) => update(&mut s.voice_notifications, time_out),
                Target::TouchFunctions(_) => update(&mut s.touch_functions, time_out),
                Target::NcCycle(_) => update(&mut s.nc_cycle, time_out),
                Target::Listed(listed, _) => {
                    if let Some(reading) = s.listed.get_mut(&listed) {
                        update(reading, time_out);
                    }
                }
            });
            WriteOutcome::NotConfirmed
        };
        debug!(?outcome, "write finished");
        let _ = write.reply.send(Ok(outcome));
    }
}

/// The feature a write changes, as a log line and as [`ApiError::StateUnknown`] name it.
fn names(target: Target) -> (&'static str, &'static str) {
    match target {
        Target::Listening(_) => (FEATURE_LISTENING, STATE_LISTENING),
        Target::EqPreset(_)
        | Target::EqBands(_)
        | Target::TenBands(_)
        | Target::TenBandPreset(_) => (FEATURE_EQUALIZER, STATE_EQUALIZER),
        Target::SpeakToChat(_) => (FEATURE_SPEAK_TO_CHAT, STATE_SPEAK_TO_CHAT),
        Target::SpeakToChatConfig(_) => (FEATURE_SPEAK_TO_CHAT_CONFIG, STATE_SPEAK_TO_CHAT_CONFIG),
        Target::Dsee(_) => (FEATURE_DSEE, STATE_DSEE),
        Target::PauseWhenTakenOff(_) => (FEATURE_PAUSE, STATE_PAUSE),
        Target::AutoPowerOff(_) => (FEATURE_AUTO_POWER_OFF, STATE_AUTO_POWER_OFF),
        Target::VoiceNotifications(_) => (FEATURE_VOICE_NOTIFICATIONS, STATE_VOICE_NOTIFICATIONS),
        Target::TouchFunctions(_) => (FEATURE_TOUCH, STATE_TOUCH),
        Target::NcCycle(_) => (FEATURE_NC_CYCLE, STATE_NC_CYCLE),
        Target::Listed(..) => (super::listed::FEATURE_LISTED, STATE_LISTED),
    }
}

/// Whether the equalizer the device reported is what `target` asked for.
pub(super) fn equalizer_met(target: Target, v1: bool, reported: Equalizer) -> bool {
    match target {
        Target::EqPreset(preset) => reported.preset == preset,
        // On v1 the SET named no preset (`prepare_eq_bands`), so only the bands decide.
        Target::EqBands(requested) => {
            reported.bands == requested.bands && (v1 || reported.preset == requested.preset)
        }
        Target::Listening(_)
        | Target::TenBands(_)
        | Target::TenBandPreset(_)
        | Target::SpeakToChat(_)
        | Target::SpeakToChatConfig(_)
        | Target::Dsee(_)
        | Target::PauseWhenTakenOff(_)
        | Target::AutoPowerOff(_)
        | Target::VoiceNotifications(_)
        | Target::TouchFunctions(_)
        | Target::NcCycle(_)
        | Target::Listed(..) => false,
    }
}

/// Why a write could not be marked pending.
enum Refused {
    Pending,
    NoValue,
}

/// Starts a write on a reading: `make` builds the requested value from the last confirmed one.
fn request<T: Clone>(
    reading: &mut Reading<WriteState<T>>,
    make: impl FnOnce(&T) -> T,
    now: Timestamp,
) -> Result<(), Refused> {
    match reading {
        Reading::Value { value, .. } => {
            let requested = make(value.shown());
            *value = value
                .clone()
                .request(requested, now)
                .map_err(|WriteError::AlreadyPending| Refused::Pending)?;
            Ok(())
        }
        Reading::Unsupported { .. } | Reading::Error(_) => Err(Refused::NoValue),
    }
}

pub(super) fn confirmed_value<T>(reading: &Reading<WriteState<T>>) -> Option<&T> {
    match reading {
        Reading::Value {
            value: WriteState::Confirmed(value),
            ..
        } => Some(value),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// A write the protocol refuses to encode.
pub(super) fn refusal(error: &MessageError, model: &'static str) -> ApiError {
    match error {
        MessageError::NotOnModel { what } => ApiError::FeatureNotOnModel {
            feature: what,
            model,
        },
        MessageError::NotListed { what } | MessageError::NotPorted { what } => {
            ApiError::NotSupported { reason: what }
        }
        MessageError::Disabled { reason } => ApiError::NotSupported { reason },
        MessageError::NeverSent { .. } | MessageError::NotSent => ApiError::NotSupported {
            reason: "this command is never sent by this app",
        },
        MessageError::OutOfRange { what, .. } => ApiError::InvalidValue { what },
        MessageError::CurrentUnknown { what } => ApiError::StateUnknown { feature: what },
        MessageError::Empty
        | MessageError::TooShort { .. }
        | MessageError::UnknownMode { .. }
        | MessageError::BadUtf8 => ApiError::InvalidValue { what: "setting" },
    }
}

/// Whether the readings show, confirmed, the value `target` asked for. `v1`: the link speaks the first
/// protocol.
fn reports(snapshot: &crate::DeviceSnapshot, target: &Target, v1: bool) -> bool {
    match *target {
        Target::Listening(requested) => confirmed_value(&snapshot.listening) == Some(&requested),
        Target::EqPreset(_) | Target::EqBands(_) => {
            confirmed_value(&snapshot.equalizer).is_some_and(|e| equalizer_met(*target, v1, *e))
        }
        Target::TenBands(bands) => {
            snapshot
                .ten_band_equalizer
                .as_ref()
                .and_then(confirmed_value)
                .map(|e| e.bands)
                == Some(bands)
        }
        Target::TenBandPreset(preset) => {
            snapshot
                .ten_band_equalizer
                .as_ref()
                .and_then(confirmed_value)
                .map(|e| e.preset)
                == Some(preset)
        }
        Target::SpeakToChat(on) => confirmed_value(&snapshot.speak_to_chat) == Some(&on),
        Target::SpeakToChatConfig(config) => {
            confirmed_value(&snapshot.speak_to_chat_config) == Some(&config)
        }
        Target::Dsee(on) => confirmed_value(&snapshot.dsee) == Some(&on),
        Target::PauseWhenTakenOff(on) => {
            confirmed_value(&snapshot.pause_when_taken_off) == Some(&on)
        }
        Target::AutoPowerOff(setting) => {
            confirmed_value(&snapshot.auto_power_off) == Some(&setting)
        }
        Target::VoiceNotifications(on) => {
            confirmed_value(&snapshot.voice_notifications) == Some(&on)
        }
        Target::TouchFunctions(functions) => {
            confirmed_value(&snapshot.touch_functions) == Some(&functions)
        }
        Target::NcCycle(cycle) => confirmed_value(&snapshot.nc_cycle) == Some(&cycle),
        Target::Listed(listed, value) => {
            snapshot.listed.get(&listed).and_then(confirmed_value) == Some(&value)
        }
    }
}
