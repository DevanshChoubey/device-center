// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonySocketV1.js, sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! What the session reads on this link, as the device's support list decides it.
//!
//! On v1 the support list only picks the noise-control type. On v2 it also decides which
//! battery parts and whether noise control can be asked at all (`sonySocketV2.js`
//! `_getCurrentState` :1383-1395, :1421-1435), and an empty list stops every read but the
//! firmware (:1370-1371). A reading the list rules out is `Unsupported` with a reason naming the
//! device's list (rule A1), never asked, and never overwritten by a missing reply.

use dc_core::{Freshness, Part, PartReading, ReadError, Reading};
use dc_protocol::model::ModelEntry;
use dc_protocol::sony::firmware::noise_control_fault;
use dc_protocol::sony::v1::{BatteryKind, ListeningMode, NcAsmSetting, asm_type_for};
use dc_protocol::sony::v2::{self, PowerOffListing, TouchListing, VoiceListing};

use super::protocol::Protocol;
use super::values::{Want, battery_kinds, parts_of, unsupported};
use super::{FEATURE_EQUALIZER, Session, has_setting};
use crate::snapshot::keep_modes;
use crate::{ApiError, DeviceSnapshot, Setting};

/// An empty v2 support list (`_getCurrentState` :1370-1371 reads nothing more).
pub(super) const NOTHING_LISTED: &str = "the device reported no supported functions";
/// A part of the model whose battery kind the v2 list names no function for (:1383-1395).
pub(super) const NO_BATTERY_FUNCTION: &str = "the device lists no battery function for this part";
/// The v2 list names no ambient-sound type (:1421-1435).
pub(super) const NO_NC_FUNCTION: &str = "the device lists no noise-control function";
/// The v2 list does not name the touch sensor setting (`ASSIGNABLE_SETTING`, 0xF3). Our
/// deviation: upstream reads it on the model flag alone (:1442).
pub(crate) const NO_TOUCH_FUNCTION: &str = v2::NO_TOUCH;
/// The v2 list names only the limited touch sensor setting (0xFE), and the device has not said which functions it offers.
pub(crate) const LIMITED_TOUCH: &str = v2::LIMITED_TOUCH;
/// The v2 list does not name the noise control cycle (0x69). Our deviation: upstream reads it
/// whenever the model has the speak-to-chat configuration (:1448).
pub(crate) const NO_NC_CYCLE: &str = v2::NO_NC_CYCLE;
/// The v2 list names neither form of automatic power off (0x24, 0x25). Our deviation: upstream
/// reads it on the model flags alone.
pub(crate) const NO_POWER_OFF: &str = v2::NO_POWER_OFF;
/// The v2 T2 list names no voice notifications this app knows (0x41, 0x42).
pub(crate) const NO_VOICE: &str = v2::NO_VOICE;
/// The v2 list names no equalizer the model can use (a ten-band model, or one that goes by its list).
pub(crate) const NO_EQUALIZER: &str = v2::NO_EQUALIZER;
/// The v2 list does not name DSEE, on a model that goes by its list.
pub(crate) const NO_DSEE: &str = v2::NO_DSEE;
/// The six-band equalizer of a ten-band model whose presets have two sources: the ten bands have
/// their own reading and settings.
pub(super) const TEN_BANDS_APART: &str = "This model has a ten-band equalizer instead.";
/// The six-band equalizer of any other ten-band model: its presets are another set, and only one
/// source says how to choose one (`docs/sony-id-audit.md`), so the ten bands have their own reading
/// and setting.
pub(super) const TEN_BANDS: &str =
    "Choosing a preset of this model's ten-band equalizer is not supported yet.";

/// Why the six-band equalizer of the ten-band model `model` is not one.
pub(super) fn ten_bands_reason(model: &ModelEntry) -> &'static str {
    if model.caps.ten_band_preset_types.is_empty() {
        TEN_BANDS
    } else {
        TEN_BANDS_APART
    }
}

fn unsupported_because<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// Whether `reading` is `Unsupported` for a reason the previous link's support list gave.
fn is_list_reason<T>(reading: &Reading<T>) -> bool {
    matches!(
        reading,
        Reading::Unsupported { reason }
            if [
                NOTHING_LISTED,
                NO_BATTERY_FUNCTION,
                NO_NC_FUNCTION,
                NO_TOUCH_FUNCTION,
                LIMITED_TOUCH,
                NO_NC_CYCLE,
                NO_POWER_OFF,
                NO_VOICE,
                NO_EQUALIZER,
                NO_DSEE,
            ]
            .contains(&reason.as_str())
    )
}

fn forget<T>(reading: &mut Reading<T>) {
    if is_list_reason(reading) {
        *reading = Reading::Error(ReadError::NotConnected);
    }
}

/// A new link has not seen its support list yet, so what the last link's list ruled out is not
/// known (rule A2). Each such reading goes back to `Error(NotConnected)` and a battery part it
/// ruled out is dropped; the session's `reset_for_new_link` then makes every `NotConnected`
/// reading `Error(NotReadYet)`, which is what a live link shows. The model's own gates
/// (`TEN_BANDS`, features the model lacks) are not list reasons and stay.
pub(super) fn forget_list_reasons(s: &mut DeviceSnapshot) {
    s.battery.retain(|p| !is_list_reason(&p.reading));
    forget(&mut s.listening);
    forget(&mut s.equalizer);
    if let Some(reading) = s.ten_band_equalizer.as_mut() {
        forget(reading);
    }
    forget(&mut s.speak_to_chat);
    forget(&mut s.speak_to_chat_config);
    forget(&mut s.dsee);
    forget(&mut s.pause_when_taken_off);
    forget(&mut s.auto_power_off);
    forget(&mut s.voice_notifications);
    forget(&mut s.paired_hosts);
    forget(&mut s.touch_functions);
    forget(&mut s.nc_cycle);
}

/// Every reading but the firmware: the device listed nothing.
fn nothing_listed(s: &mut DeviceSnapshot, model: &ModelEntry) {
    s.battery = model
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: unsupported_because(NOTHING_LISTED),
        })
        .collect();
    s.listening = unsupported_because(NOTHING_LISTED);
    s.equalizer = unsupported_because(NOTHING_LISTED);
    if let Some(reading) = s.ten_band_equalizer.as_mut() {
        *reading = unsupported_because(NOTHING_LISTED);
    }
    s.speak_to_chat = unsupported_because(NOTHING_LISTED);
    s.speak_to_chat_config = unsupported_because(NOTHING_LISTED);
    s.dsee = unsupported_because(NOTHING_LISTED);
    s.pause_when_taken_off = unsupported_because(NOTHING_LISTED);
    s.auto_power_off = unsupported_because(NOTHING_LISTED);
    s.voice_notifications = unsupported_because(NOTHING_LISTED);
    s.paired_hosts = unsupported_because(NOTHING_LISTED);
    s.touch_functions = unsupported_because(NOTHING_LISTED);
    s.nc_cycle = unsupported_because(NOTHING_LISTED);
    s.listed.clear();
}

impl Session {
    /// Whether the model's noise control can be read on this link: the model has it and, on v2
    /// once the list is known, the device listed an ambient-sound type.
    pub(super) fn listening_on(&self) -> bool {
        self.model.caps.ambient_sound_control
            && self
                .protocol
                .context()
                .is_none_or(|context| context.asm_type.is_some())
    }

    /// Whether the setting behind `want` is read on this link: the model has it and, for the
    /// touch settings, the link is v2 and (once the list is known) the device listed it. On v2 it
    /// must list automatic power off too.
    pub(super) fn setting_on(&self, want: Want) -> bool {
        if !self.has_setting(want) {
            return false;
        }
        let context = match self.protocol {
            Protocol::V1 => {
                return !matches!(want, Want::TouchFunctions | Want::NcCycle);
            }
            Protocol::V2 { ref context } => context.as_ref(),
        };
        match want {
            Want::TouchFunctions => {
                context.is_none_or(|c| c.touch == TouchListing::Listed || c.touch_choices.is_some())
            }
            Want::NcCycle => context.is_none_or(|c| c.nc_cycle),
            Want::Dsee => context.is_none_or(|c| c.has_dsee(&self.model.caps)),
            Want::AutoPowerOff => context.is_none_or(|c| c.power_off != PowerOffListing::NotListed),
            // On any other model the request itself is refused, with the reason.
            Want::VoiceNotifications if self.model.caps.voice_guidance => {
                context.is_none_or(|c| c.voice != VoiceListing::NotListed)
            }
            Want::Protocol
            | Want::Support
            | Want::Support2
            | Want::Firmware
            | Want::Battery(_)
            | Want::Listening
            | Want::Equalizer
            | Want::SpeakToChat
            | Want::SpeakToChatConfig
            | Want::PauseWhenTakenOff
            | Want::VoiceNotifications
            | Want::PairedHosts
            | Want::Listed(_)
            | Want::TouchChoices
            | Want::GeneralName(_)
            | Want::ListedAvailable(_) => true,
        }
    }

    /// Whether the v2 list, once known, has the equalizer of this model (v1 has no such rule).
    fn equalizer_listed(&self) -> bool {
        self.protocol
            .context()
            .is_none_or(|c| c.has_equalizer(&self.model.caps))
    }

    /// Whether the model's ten-band equalizer is read on this link (protocol v2 only).
    pub(super) fn ten_bands_on(&self) -> bool {
        matches!(self.protocol, Protocol::V2 { .. })
            && self.model.caps.equalizer_ten_bands
            && self.equalizer_listed()
    }

    /// Whether the model's six-band equalizer is read (on v2, a ten-band model has none).
    pub(super) fn equalizer_on(&self) -> bool {
        let caps = &self.model.caps;
        match self.protocol {
            Protocol::V1 => caps.equalizer_six_bands,
            Protocol::V2 { .. } => {
                caps.equalizer_six_bands && !caps.equalizer_ten_bands && self.equalizer_listed()
            }
        }
    }

    /// The equalizer reading when [`Self::equalizer_on`] is false.
    pub(super) fn equalizer_unsupported<T>(&self) -> Reading<T> {
        match self.protocol {
            Protocol::V2 { .. } if self.model.caps.equalizer_ten_bands => {
                unsupported_because(ten_bands_reason(self.model))
            }
            Protocol::V1 | Protocol::V2 { .. } => unsupported(FEATURE_EQUALIZER, self.model),
        }
    }

    /// Whether the device listed anything: false only for an empty v2 list.
    pub(super) fn listed(&self) -> bool {
        self.protocol.context().is_none_or(|context| context.listed)
    }

    /// Whether this link got what init needs, so a refresh reads instead of re-running init. On
    /// v1 that is the support list; on v2 it is a completed init (both lists), so a refresh after
    /// a failed init runs init again, as on v1, and `initialised` can still become true.
    pub(super) fn learned(&self) -> bool {
        match self.protocol {
            Protocol::V1 => self.asm_type.is_some(),
            Protocol::V2 { .. } => self.initialised,
        }
    }

    /// The battery kinds of the model that can be asked on this link: on v2 once the list is
    /// known, only those it names a function for.
    pub(super) fn askable_kinds(&self) -> Vec<BatteryKind> {
        let context = self.protocol.context();
        battery_kinds(self.model.parts)
            .into_iter()
            .filter(|kind| context.is_none_or(|c| c.battery_code(*kind).is_some()))
            .collect()
    }

    /// The T1 support list arrived: keep what it decides, and mark the readings it rules out.
    pub(super) fn learn_support(&mut self, ids: &[u8]) {
        match self.protocol {
            Protocol::V1 => self.asm_type = Some(asm_type_for(ids)),
            Protocol::V2 { .. } => {
                self.protocol.learn(ids, &self.model.caps);
                self.mark_unlisted();
                self.publish_listed();
                self.offer_modes();
            }
        }
    }

    /// Offers the modes a write is accepted for (v2, once the T1 list is known). Asked again when
    /// the firmware version arrives, which can decide them, and after each report of the
    /// adaptive-ambient type: its SET is refused until the device has reported the bytes it carries.
    pub(super) fn offer_modes(&self) {
        if self.protocol.context().is_some() {
            let modes = keep_modes(self.accepted_modes());
            self.state.send_if_modified(|s| {
                let changed = s.listening_modes != modes;
                s.listening_modes = modes;
                changed
            });
        }
    }

    /// Refuses a noise-control change on a firmware that confirms changes it does not make, and,
    /// on a model with such a firmware, until the version was read on this link.
    pub(super) fn check_noise_control_firmware(&self) -> Result<(), ApiError> {
        let Some(fault) = noise_control_fault(self.model.name) else {
            return Ok(());
        };
        let snapshot = self.state.borrow();
        let version = match &snapshot.firmware {
            Reading::Value {
                value,
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            } => Some(value.as_str()),
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
            | Reading::Unsupported { .. }
            | Reading::Error(_) => None,
        };
        match fault.refuses(version) {
            Some(reason) => Err(ApiError::NotSupported { reason }),
            None => Ok(()),
        }
    }

    /// The listening modes a write is accepted for on this link, in the order the front ends list
    /// them. Asked of the write path itself, so what is offered is what would be sent: empty when
    /// the device listed no noise control, or a type whose write is refused.
    fn accepted_modes(&self) -> Vec<ListeningMode> {
        use ListeningMode::{Ambient, NoiseCancelling, Off, Wind};
        if !self.listed() || !self.listening_on() {
            return Vec::new();
        }
        [NoiseCancelling, Wind, Ambient, Off]
            .into_iter()
            .filter(|mode| {
                let setting = NcAsmSetting {
                    mode: *mode,
                    focus_on_voice: false,
                    ambient_level: 1,
                };
                self.prepare(Setting::Listening(setting)).is_ok()
            })
            .collect()
    }

    /// Marks `Unsupported` what the v2 list rules out (nothing on v1 or before the list).
    fn mark_unlisted(&mut self) {
        let Some(context) = self.protocol.context().cloned() else {
            return;
        };
        let model = self.model;
        if !context.listed {
            self.state.send_modify(|s| nothing_listed(s, model));
            return;
        }
        for kind in battery_kinds(model.parts) {
            if context.battery_code(kind).is_none() {
                for part in parts_of(kind) {
                    self.mark_part(*part);
                }
            }
        }
        if model.caps.ambient_sound_control && context.asm_type.is_none() {
            self.state
                .send_modify(|s| s.listening = unsupported_because(NO_NC_FUNCTION));
        }
        if has_setting(model, Want::TouchFunctions) {
            let reason = match context.touch {
                TouchListing::Listed => None,
                TouchListing::LimitedOnly => Some(LIMITED_TOUCH),
                TouchListing::NotListed => Some(NO_TOUCH_FUNCTION),
            };
            if let Some(reason) = reason {
                self.state
                    .send_modify(|s| s.touch_functions = unsupported_because(reason));
            }
        }
        if model.caps.nc_cycle && !context.nc_cycle {
            self.state
                .send_modify(|s| s.nc_cycle = unsupported_because(NO_NC_CYCLE));
        }
        if !context.has_equalizer(&model.caps) {
            self.state.send_modify(|s| {
                if let Some(reading) = s.ten_band_equalizer.as_mut() {
                    *reading = unsupported_because(NO_EQUALIZER);
                } else if model.caps.equalizer_six_bands {
                    s.equalizer = unsupported_because(NO_EQUALIZER);
                }
            });
        }
        if has_setting(model, Want::Dsee) && !context.has_dsee(&model.caps) {
            self.state
                .send_modify(|s| s.dsee = unsupported_because(NO_DSEE));
        }
        if has_setting(model, Want::AutoPowerOff) && context.power_off == PowerOffListing::NotListed
        {
            self.state
                .send_modify(|s| s.auto_power_off = unsupported_because(NO_POWER_OFF));
        }
    }

    /// The T2 support list arrived: keep what it decides, and mark the voice notifications when it
    /// does not name them.
    pub(super) fn learn_support2(&mut self, ids: &[u8]) {
        self.protocol.learn_t2(ids);
        let ruled_out = self
            .protocol
            .context()
            .is_some_and(|c| c.voice == VoiceListing::NotListed);
        if ruled_out && self.listed() {
            self.state
                .send_modify(|s| s.voice_notifications = unsupported_because(NO_VOICE));
        }
    }

    fn mark_part(&mut self, part: Part) {
        if self.model.parts.contains(&part) {
            self.set_part(part, unsupported_because(NO_BATTERY_FUNCTION));
        }
    }
}
