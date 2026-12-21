// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsDevice.js
// (battery :267-325, firmware :291-321, noise modes :197-266 and :333-336, the preset :392-401)
// and googleBuds/googleBudsSocket.js (read replies :90-196, settings changes :484-496), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The pure mapping from decoded Pixel Buds messages to snapshot readings, and the passes the
//! session runs over every reading (new link, no reply, refused). No I/O, no clock: the caller says when.
//!
//! Rules (plan calls 6 to 9, 12 and 13):
//! - A battery level of 0, or a part a push does not carry, is `Error(NotReported)`; above 100 it
//!   is `Error(InvalidValue)`. Charging is only what the device says (2 charging, 1 not).
//! - A read reply with a status other than OK is `Unsupported` with the status in the reason; one
//!   without the setting is `Error(NotReported)`; one that does not decode is
//!   `Error(InvalidValue)`.
//! - The noise modes are derived from the gesture loop and the ANC state, the EQ preset from the
//!   current and the last saved EQ, and both are recomputed after every change to an input
//!   (rule C5).

use dc_core::{Battery, Freshness, Part, PartReading, Percent, ReadError, Reading, WriteState};
use dc_protocol::pixel::messages::{
    AncState, ChargeState, EqBands, EqPreset, GestureLoop, MessageError, NoiseMode, PartBattery,
    PixelSwitch, RuntimeBattery, SettingId, SettingValue, SettingsChange,
};
use dc_protocol::pixel::models::PixelModel;
use dc_protocol::pixel::rpc::Status;

use super::write::Expected;
use crate::DeviceSnapshot;
use crate::pixel::{PixelEqPreset, PixelReadings};
use crate::pixel_snapshot::{Visit, visit_pixel};
use crate::session::reading::{time_out, update};

/// Why a reading has no value, when it is not one of the link's own errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Gap {
    /// The buds refused or do not report this setting.
    Unsupported(String),
    /// The reading failed.
    Error(ReadError),
}

impl Gap {
    fn reading<T>(&self) -> Reading<T> {
        match self {
            Self::Unsupported(reason) => Reading::Unsupported {
                reason: reason.clone(),
            },
            Self::Error(error) => Reading::Error(error.clone()),
        }
    }
}

/// The name of a setting, for a reason or an invalid-value error.
pub(super) fn setting_name(id: SettingId) -> &'static str {
    match id {
        SettingId::AncGestureLoop => "noise control gesture loop",
        SettingId::CurrentAncState => "noise control",
        SettingId::VolumeEqEnable => "volume EQ",
        SettingId::CurrentUserEq => "equalizer",
        SettingId::LastSavedUserEq => "last saved equalizer",
        SettingId::HoldActions => "press and hold",
        SettingId::Balance => "balance",
        SettingId::Switch(switch) => switch_name(switch),
    }
}

fn switch_name(switch: PixelSwitch) -> &'static str {
    match switch {
        PixelSwitch::InEarDetection => "in-ear detection",
        PixelSwitch::TouchControls => "touch controls",
        PixelSwitch::Multipoint => "multipoint",
        PixelSwitch::Mono => "mono audio",
        PixelSwitch::VolumeNotifications => "volume notifications",
        PixelSwitch::ConversationDetection => "conversation detection",
        PixelSwitch::CaseAlerts => "case alerts",
        PixelSwitch::CaseReturnSound => "the case's return sound",
        PixelSwitch::HeadGestures => "head gestures",
    }
}

/// The buds refused the runtime-info subscription: each battery with no value on this link says
/// so, with the status.
pub(super) fn apply_runtime_refused(s: &mut DeviceSnapshot, status: Status) {
    let reason = format!(
        "the buds refused battery updates (status {})",
        status_number(status)
    );
    for part in &mut s.battery {
        Refused(&reason).reading(&mut part.reading);
    }
}

/// The number of a status, as a reason shows it.
fn status_number(status: Status) -> u64 {
    match status {
        Status::Ok => 0,
        Status::FailedPrecondition => 9,
        Status::Other(value) => value,
    }
}

/// The gap a read reply with a bad status leaves (plan call 7).
pub(super) fn refused(id: SettingId, status: Status) -> Gap {
    Gap::Unsupported(format!(
        "the buds do not report {} (status {})",
        setting_name(id),
        status_number(status)
    ))
}

/// The gap a reply that does not decode leaves. The raw value is the offending flag, or the
/// length of the payload that did not parse.
pub(super) fn undecodable(id: SettingId, error: &MessageError, payload_len: usize) -> Gap {
    let raw = match error {
        MessageError::BoolOutOfRange(value) | MessageError::BalanceOutOfRange(value) => {
            u32::try_from(*value).unwrap_or(u32::MAX)
        }
        MessageError::Proto(_) | MessageError::NotFinite | MessageError::GainOutOfRange => {
            u32::try_from(payload_len).unwrap_or(u32::MAX)
        }
    };
    Gap::Error(ReadError::InvalidValue {
        what: setting_name(id),
        raw,
    })
}

/// The gap a reply that does not carry its setting leaves.
pub(super) fn not_reported() -> Gap {
    Gap::Error(ReadError::NotReported)
}

/// One part's battery from a push (plan call 8).
fn part_reading(part: Option<PartBattery>, freshness: Freshness) -> Reading<Battery> {
    match part {
        None | Some(PartBattery::NoLevel | PartBattery::ZeroLevel) => {
            Reading::Error(ReadError::NotReported)
        }
        Some(PartBattery::LevelOutOfRange(raw)) => Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::try_from(raw).unwrap_or(u32::MAX),
        }),
        Some(PartBattery::Level { percent, state }) => match Percent::new(percent) {
            Some(percent) => Reading::Value {
                value: Battery {
                    percent,
                    charging: match state {
                        ChargeState::Charging => Some(true),
                        ChargeState::NotCharging => Some(false),
                        ChargeState::Unknown | ChargeState::Other(_) => None,
                    },
                },
                freshness,
            },
            None => Reading::Error(ReadError::InvalidValue {
                what: "battery level",
                raw: u32::from(percent),
            }),
        },
    }
}

/// A runtime-info push with a battery: every part of the model is replaced, and a part the push
/// does not carry becomes `Error(NotReported)`, never its old value (plan call 8).
pub(super) fn apply_battery(
    s: &mut DeviceSnapshot,
    model: &PixelModel,
    battery: &RuntimeBattery,
    freshness: Freshness,
) {
    s.battery = model
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: part_reading(
                match part {
                    Part::Left => battery.left,
                    Part::Right => battery.right,
                    Part::Case => battery.case,
                    Part::Single => None,
                },
                freshness,
            ),
        })
        .collect();
}

/// The software info's firmware: the most frequent version, the first on a tie.
pub(super) fn apply_firmware(
    s: &mut DeviceSnapshot,
    versions: &Result<Vec<String>, MessageError>,
    payload_len: usize,
    freshness: Freshness,
) {
    s.firmware = match versions {
        Ok(versions) => match dc_protocol::pixel::messages::pick_firmware(versions) {
            Some(version) => Reading::Value {
                value: version.to_owned(),
                freshness,
            },
            None => Reading::Error(ReadError::NotReported),
        },
        Err(_) => Reading::Error(ReadError::InvalidValue {
            what: "software info",
            raw: u32::try_from(payload_len).unwrap_or(u32::MAX),
        }),
    };
}

/// A setting the device reported, by a read or a push: it is the confirmed value now.
pub(super) fn apply_value(
    p: &mut PixelReadings,
    gesture: &mut Reading<GestureLoop>,
    value: SettingValue,
    freshness: Freshness,
) {
    match value {
        SettingValue::GestureLoop(loop_) => {
            *gesture = Reading::Value {
                value: loop_,
                freshness,
            };
            report(&mut p.hold_modes, loop_, freshness);
        }
        SettingValue::AncState(state) => report(&mut p.noise_control, state, freshness),
        SettingValue::VolumeEq(on) => report(&mut p.volume_eq, on, freshness),
        SettingValue::CurrentEq(bands) => report(&mut p.eq, bands, freshness),
        SettingValue::LastSavedEq(bands) => {
            p.last_saved_eq = Reading::Value {
                value: bands,
                freshness,
            };
        }
        SettingValue::HoldActions(actions) => report(&mut p.hold_actions, actions, freshness),
        SettingValue::Balance(balance) => report(&mut p.balance, balance, freshness),
        SettingValue::Switch(switch, on) => report(p.switch_mut(switch), on, freshness),
    }
    derive(p, gesture);
}

/// A settings-change push: the settings it carries are `Live`, the rest is untouched.
pub(super) fn apply_change(
    p: &mut PixelReadings,
    gesture: &mut Reading<GestureLoop>,
    change: &SettingsChange,
    freshness: Freshness,
) {
    if let Some(state) = change.anc {
        apply_value(p, gesture, SettingValue::AncState(state), freshness);
    }
    if let Some(on) = change.volume_eq {
        apply_value(p, gesture, SettingValue::VolumeEq(on), freshness);
    }
    if let Some(bands) = change.eq {
        apply_value(p, gesture, SettingValue::CurrentEq(bands), freshness);
    }
    if let Some(value) = change.other {
        apply_value(p, gesture, value, freshness);
    }
}

/// A setting that has no value: its reading says why.
pub(super) fn apply_gap(
    p: &mut PixelReadings,
    gesture: &mut Reading<GestureLoop>,
    id: SettingId,
    gap: &Gap,
) {
    match id {
        SettingId::AncGestureLoop => {
            *gesture = gap.reading();
            p.hold_modes = gap.reading();
        }
        SettingId::CurrentAncState => p.noise_control = gap.reading(),
        SettingId::VolumeEqEnable => p.volume_eq = gap.reading(),
        SettingId::CurrentUserEq => p.eq = gap.reading(),
        SettingId::LastSavedUserEq => p.last_saved_eq = gap.reading(),
        SettingId::HoldActions => p.hold_actions = gap.reading(),
        SettingId::Balance => p.balance = gap.reading(),
        SettingId::Switch(switch) => *p.switch_mut(switch) = gap.reading(),
    }
    derive(p, gesture);
}

/// A read that got no reply in time: the reading says so unless it already has a value of this
/// link (a refresh that is not answered leaves the value as it was).
pub(super) fn apply_no_reply(
    p: &mut PixelReadings,
    gesture: &mut Reading<GestureLoop>,
    id: SettingId,
) {
    match id {
        SettingId::AncGestureLoop => {
            NoReply.reading(gesture);
            NoReply.write(&mut p.hold_modes);
        }
        SettingId::CurrentAncState => NoReply.write(&mut p.noise_control),
        SettingId::VolumeEqEnable => NoReply.write(&mut p.volume_eq),
        SettingId::CurrentUserEq => NoReply.write(&mut p.eq),
        SettingId::LastSavedUserEq => NoReply.reading(&mut p.last_saved_eq),
        SettingId::HoldActions => NoReply.write(&mut p.hold_actions),
        SettingId::Balance => NoReply.write(&mut p.balance),
        SettingId::Switch(switch) => NoReply.write(p.switch_mut(switch)),
    }
    derive(p, gesture);
}

/// Recomputes the readings derived from others: the noise modes and the EQ preset.
pub(super) fn derive(p: &mut PixelReadings, gesture: &Reading<GestureLoop>) {
    p.noise_modes = modes(gesture, &p.noise_control);
    p.eq_preset = preset(&p.eq, &p.last_saved_eq);
}

/// The modes offered: Off, Transparency and Noise Cancelling always, in upstream's order, and
/// Adaptive when the gesture loop lists it or the buds are in it now (plan call 6).
fn modes(
    gesture: &Reading<GestureLoop>,
    anc: &Reading<WriteState<AncState>>,
) -> Reading<Vec<NoiseMode>> {
    match gesture {
        Reading::Value { value, freshness } => {
            let adaptive_now = anc
                .value()
                .is_some_and(|w| *w.shown() == AncState::Known(NoiseMode::Adaptive));
            let mut modes = vec![
                NoiseMode::Off,
                NoiseMode::Transparency,
                NoiseMode::NoiseCancelling,
            ];
            if value.adaptive || adaptive_now {
                modes.push(NoiseMode::Adaptive);
            }
            Reading::Value {
                value: modes,
                freshness: *freshness,
            }
        }
        Reading::Unsupported { reason } => Reading::Unsupported {
            reason: reason.clone(),
        },
        Reading::Error(error) => Reading::Error(error.clone()),
    }
}

fn static_preset(preset: EqPreset) -> PixelEqPreset {
    match preset {
        EqPreset::Default => PixelEqPreset::Default,
        EqPreset::BassBoost => PixelEqPreset::BassBoost,
        EqPreset::BassReducer => PixelEqPreset::BassReducer,
        EqPreset::Balanced => PixelEqPreset::Balanced,
        EqPreset::VocalBoost => PixelEqPreset::VocalBoost,
        EqPreset::Clarity => PixelEqPreset::Clarity,
    }
}

/// The preset of the bands the buds have confirmed: a static preset first, then Last Saved
/// (`googleBudsDevice.js:392-401`). With no static match and a last saved EQ the buds have not
/// reported (not read yet, no reply), whether it is Last Saved is not known, so the preset says
/// that reading's error. Where the buds refuse to report one, it can only be Custom.
fn preset(
    eq: &Reading<WriteState<EqBands>>,
    last_saved: &Reading<EqBands>,
) -> Reading<PixelEqPreset> {
    let (state, freshness) = match eq {
        Reading::Value { value, freshness } => (value, *freshness),
        Reading::Unsupported { reason } => {
            return Reading::Unsupported {
                reason: reason.clone(),
            };
        }
        Reading::Error(error) => return Reading::Error(error.clone()),
    };
    let bands = *state.shown();
    let named = |preset| Reading::Value {
        value: preset,
        freshness,
    };
    if let Some(preset) = EqPreset::of(bands) {
        return named(static_preset(preset));
    }
    match last_saved {
        Reading::Value { value, .. } if *value == bands => named(PixelEqPreset::LastSaved),
        Reading::Value { .. } | Reading::Unsupported { .. } => named(PixelEqPreset::Custom),
        Reading::Error(error) => Reading::Error(error.clone()),
    }
}

/// Runs `v` over every reading of `s` the session owns: the batteries, the firmware and the
/// Pixel readings. The Sony-only fields of a Pixel device are `Unsupported` for good.
pub(super) fn visit(s: &mut DeviceSnapshot, v: &mut impl Visit) {
    for part in &mut s.battery {
        v.reading(&mut part.reading);
    }
    v.reading(&mut s.firmware);
    if let Some(p) = s.pixel.as_mut() {
        visit_pixel(p, v);
    }
}

/// A new link is up and this session has not been answered yet, so what an earlier link left is
/// about an earlier state (rule A1, cross-brand ruling "reset per-link errors at link start").
/// A reading that says the device was not connected, that another app held the channel, that it
/// did not reply, that it did not report the value, that the value was invalid or that the buds
/// refused it goes back to "not read on this link yet". A value stays (it was made stale just
/// before). Only what the model can never have stays: `ModelNotRecognised` and
/// `FeatureNotOnModel`.
pub(super) struct NewLink;

impl Visit for NewLink {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        let earlier = match reading {
            Reading::Value { .. } => false,
            Reading::Unsupported { .. } => true,
            Reading::Error(error) => match error {
                ReadError::NotConnected
                | ReadError::ControlChannelBusy
                | ReadError::NotReadYet
                | ReadError::LinkDropped
                | ReadError::NoReply
                | ReadError::NotReported
                | ReadError::InvalidValue { .. } => true,
                ReadError::ModelNotRecognised | ReadError::FeatureNotOnModel => false,
            },
        };
        if earlier {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
    }
}

/// The buds refused the runtime-info subscription: the batteries that have no value on this link
/// say so (`reason` names the status).
pub(super) struct Refused<'a>(pub(super) &'a str);

impl Visit for Refused<'_> {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        if unanswered(reading) {
            *reading = Reading::Unsupported {
                reason: self.0.to_owned(),
            };
        }
    }
}

/// Whether a reading has no current value of this link and no reason that is about the device
/// rather than the link (not reported, invalid value, unsupported).
fn unanswered<T>(reading: &Reading<T>) -> bool {
    match reading {
        Reading::Value { freshness, .. } => matches!(freshness, Freshness::Stale { .. }),
        Reading::Error(error) => match error {
            ReadError::NotConnected
            | ReadError::ControlChannelBusy
            | ReadError::NotReadYet
            | ReadError::LinkDropped
            | ReadError::NoReply => true,
            ReadError::ModelNotRecognised
            | ReadError::FeatureNotOnModel
            | ReadError::NotReported
            | ReadError::InvalidValue { .. } => false,
        },
        Reading::Unsupported { .. } => false,
    }
}

/// The device did not answer: every reading that has no current value of this link becomes
/// `Error(NoReply)`. A value a push already delivered stays, and so does a reason that is not
/// about the link (not reported, invalid value, unsupported).
pub(super) struct NoReply;

impl Visit for NoReply {
    fn reading<T>(&mut self, reading: &mut Reading<T>) {
        if unanswered(reading) {
            *reading = Reading::Error(ReadError::NoReply);
        }
    }
}

/// The device reported `value` for a setting. Outside a write it is the confirmed value; while a
/// write is pending it is only what the device last reported, and the write stays pending until
/// its own read-back says (plan call 4).
fn report<T>(reading: &mut Reading<WriteState<T>>, value: T, freshness: Freshness) {
    update(reading, |old| match old {
        Reading::Value {
            value: WriteState::Pending {
                requested, since, ..
            },
            ..
        } => Reading::Value {
            value: WriteState::Pending {
                requested,
                last_confirmed: value,
                since,
            },
            freshness,
        },
        Reading::Value { value: state, .. } => Reading::Value {
            value: state.observe(value),
            freshness,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => Reading::Value {
            value: WriteState::Confirmed(value),
            freshness,
        },
    });
}

/// A write ended: confirmed (the read-back held the requested value), or not.
pub(super) fn finish_write(
    p: &mut PixelReadings,
    gesture: &Reading<GestureLoop>,
    expected: Expected,
    confirmed: bool,
) {
    fn settle<T: Clone>(reading: &mut Reading<WriteState<T>>, want: &T, confirmed: bool) {
        update(reading, |old| {
            if let Reading::Value { freshness, .. } = &old
                && confirmed
            {
                return Reading::Value {
                    value: WriteState::Confirmed(want.clone()),
                    freshness: *freshness,
                };
            }
            time_out(old)
        });
    }
    match expected {
        Expected::Anc(want) => settle(&mut p.noise_control, &want, confirmed),
        Expected::VolumeEq(want) => settle(&mut p.volume_eq, &want, confirmed),
        Expected::Eq(want) => settle(&mut p.eq, &want, confirmed),
        Expected::HoldModes(want) => settle(&mut p.hold_modes, &want, confirmed),
        Expected::HoldActions(want) => settle(&mut p.hold_actions, &want, confirmed),
        Expected::Balance(want) => settle(&mut p.balance, &want, confirmed),
        Expected::Switch(switch, want) => settle(p.switch_mut(switch), &want, confirmed),
    }
    derive(p, gesture);
}
