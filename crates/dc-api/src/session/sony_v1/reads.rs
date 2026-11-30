// Ported from BudsLink (https://github.com/maniacx/BudsLink), sonySocketV1.js, sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! What the session reads on this link, as the device's support list decides it.
//!
//! On v1 the support list only picks the noise-control type. On v2 it also decides which
//! battery parts and whether noise control can be asked at all (`sonySocketV2.js`
//! `_getCurrentState` :1383-1395, :1421-1435), and an empty list stops every read but the
//! firmware (:1370-1371). A reading the list rules out is `Unsupported` with a reason naming the
//! device's list (rule A1), never asked, and never overwritten by a missing reply.

use dc_core::{Part, PartReading, ReadError, Reading};
use dc_protocol::model::ModelEntry;
use dc_protocol::sony::v1::{BatteryKind, asm_type_for};

use super::protocol::Protocol;
use super::values::{battery_kinds, parts_of, unsupported};
use super::{FEATURE_EQUALIZER, Session};
use crate::DeviceSnapshot;

/// An empty v2 support list (`_getCurrentState` :1370-1371 reads nothing more).
pub(super) const NOTHING_LISTED: &str = "the device reported no supported functions";
/// A part of the model whose battery kind the v2 list names no function for (:1383-1395).
pub(super) const NO_BATTERY_FUNCTION: &str = "the device lists no battery function for this part";
/// The v2 list names no ambient-sound type (:1421-1435).
pub(super) const NO_NC_FUNCTION: &str = "the device lists no noise-control function";
/// Our deviation: upstream reads the ten-band equalizer (:1414-1415); it is not ported.
pub(super) const TEN_BANDS: &str = "the ten-band equalizer is not ported yet";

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
            if [NOTHING_LISTED, NO_BATTERY_FUNCTION, NO_NC_FUNCTION].contains(&reason.as_str())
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
    forget(&mut s.speak_to_chat);
    forget(&mut s.speak_to_chat_config);
    forget(&mut s.dsee);
    forget(&mut s.pause_when_taken_off);
    forget(&mut s.auto_power_off);
    forget(&mut s.voice_notifications);
    forget(&mut s.paired_hosts);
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
    s.speak_to_chat = unsupported_because(NOTHING_LISTED);
    s.speak_to_chat_config = unsupported_because(NOTHING_LISTED);
    s.dsee = unsupported_because(NOTHING_LISTED);
    s.pause_when_taken_off = unsupported_because(NOTHING_LISTED);
    s.auto_power_off = unsupported_because(NOTHING_LISTED);
    s.voice_notifications = unsupported_because(NOTHING_LISTED);
    s.paired_hosts = unsupported_because(NOTHING_LISTED);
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

    /// Whether the model's equalizer is read: the six-band one (on v2, a ten-band model's
    /// equalizer is not ported).
    pub(super) fn equalizer_on(&self) -> bool {
        let caps = &self.model.caps;
        match self.protocol {
            Protocol::V1 => caps.equalizer_six_bands,
            Protocol::V2 { .. } => caps.equalizer_six_bands && !caps.equalizer_ten_bands,
        }
    }

    /// The equalizer reading when [`Self::equalizer_on`] is false.
    pub(super) fn equalizer_unsupported<T>(&self) -> Reading<T> {
        match self.protocol {
            Protocol::V2 { .. } if self.model.caps.equalizer_ten_bands => {
                unsupported_because(TEN_BANDS)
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
                self.protocol.learn(ids);
                self.mark_unlisted();
            }
        }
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
    }

    fn mark_part(&mut self, part: Part) {
        if self.model.parts.contains(&part) {
            self.set_part(part, unsupported_because(NO_BATTERY_FUNCTION));
        }
    }
}
