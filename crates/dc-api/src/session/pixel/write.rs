// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsSocket.js
// (writes :325-370, read-back :372-398, call ids :17-25, timeouts :26-27), googleBuds/googleBudsConfig.js (the
// preset bands :62-71), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Writes in the Pixel Buds session: refuse, mark pending, send once, confirm by read-back.
//!
//! Behaviour ported from upstream: a write is a `WriteSetting` request with call id 101, then 103
//! and so on; its answer, a response or a server error, is followed by a `ReadSetting` of the same
//! setting with the next call id (102, 104, ...), and the value that comes back is what the buds
//! hold (`googleBudsSocket.js:198-207`, `:372-398`).
//!
//! Our deviations (rule A5 and friends), not upstream (plan call 4):
//! - A write is `Confirmed` only when the write reply has status OK and the read-back holds
//!   exactly the requested value. A non-OK status or a server error still gets the read-back, and
//!   its value is shown, but the write ends as refused (an answer with a status) or `NotConfirmed`.
//! - Each wait, for the reply and for the read-back, is 3 s (upstream's refresh timeout). Either
//!   running out is `NotConfirmed`, and nothing is sent again.
//! - A settings push while a write is pending updates what the device last reported; it does not
//!   finish the write.
//! - One write at a time. Upstream queues writes; a queue would send one the user may have
//!   abandoned. A second one is answered with `WritePending`.
//! - Every refusal happens before a byte is sent, on the readings the buds last reported on this
//!   link.

use std::time::Duration;

use dc_core::{Freshness, Reading, WriteState};
use dc_protocol::pixel::messages::{
    AncState, EqBands, EqPreset, GestureLoop, HoldAction, HoldActions, NoiseMode, PixelSide,
    PixelSwitch, Request, SettingId, SettingValue, decode_setting,
};
use dc_protocol::pixel::models::PixelModel;
use dc_protocol::pixel::rpc::{PacketType, Status};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::values::{apply_value, finish_write, setting_name};
use super::{Awaited, Session, Stop};
use crate::pixel::{NOT_CONFIRMED, PixelEqPreset, PixelReadings, PixelSetting};
use crate::{ApiError, Setting, WriteOutcome};

/// The feature named when a Pixel session is asked for a Sony setting.
const FEATURE_SONY: &str = "Sony headphone settings";
/// The feature named when a Pixel session is asked for a Galaxy setting.
const FEATURE_GALAXY: &str = "Galaxy Buds settings";
/// The feature named when a Pixel session is asked for a setting of any other brand.
const FEATURE_OTHER: &str = "settings of another brand";
/// Why a change the wire guard refuses is not sent.
const NOT_SENT: &str = "this app does not send that change";
/// Why Adaptive is not sent. The buds do not say which modes they have, so this does not either.
const NO_ADAPTIVE: &str =
    "these buds have not shown Adaptive, neither as their mode nor in their press-and-hold modes";

/// Why a setting the buds refused to report cannot be written.
const NOT_REPORTED: &str =
    "these buds do not report this setting, so a change could not be confirmed";

/// Why the settings that differ between models are not written on buds whose model is not known.
const MODEL_NOT_KNOWN: &str =
    "this app could not tell which Pixel Buds model this is, and models differ here";
/// Why the loud-sound notice is never changed.
const SAFETY_NOTICE: &str = "this notice protects your hearing, so Device Center only shows it";
/// Why one bud's action cannot be sent alone, when the other's is one this app cannot send back.
const OTHER_BUD_UNKNOWN: &str =
    "these buds take both sides at once, and the other bud has an action this app does not know";

/// Feature names in [`ApiError::StateUnknown`] (lower case, they sit inside a sentence).
const NOISE_CONTROL: &str = "noise control";
const NOISE_MODES: &str = "noise control modes";
const VOLUME_EQ: &str = "volume EQ";
const EQUALIZER: &str = "equalizer";
const LAST_SAVED: &str = "last saved equalizer";

/// How long to wait for the reply to a write, and then for the read-back (upstream's refresh
/// timeout, `googleBudsSocket.js:26-27`).
const WRITE_WAIT: Duration = Duration::from_secs(3);
/// The call id of the first write (`googleBudsSocket.js:25`).
pub(super) const FIRST_WRITE_CALL_ID: u32 = 101;

/// Why the buds refused a write, from the status of their answer. Noise control answers 9 while its
/// state is "none" (a Pixel Buds Pro 2 that nobody wears, `docs/pixel-id-audit.md`). The buds do not say
/// why, so neither do we.
fn refusal(id: SettingId, status: Status) -> &'static str {
    if id == SettingId::CurrentAncState && status == Status::FailedPrecondition {
        "noise control is not available right now; the buds may have to be worn"
    } else {
        "the buds refused the change"
    }
}

/// The value a read-back must show to confirm a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Expected {
    /// The noise mode.
    Anc(AncState),
    /// Volume EQ.
    VolumeEq(bool),
    /// The current EQ.
    Eq(EqBands),
    /// The press-and-hold modes.
    HoldModes(GestureLoop),
    /// The press-and-hold actions of both buds.
    HoldActions(HoldActions),
    /// The balance.
    Balance(i8),
    /// A setting that is on or off.
    Switch(PixelSwitch, bool),
}

impl Expected {
    /// Whether `value`, read back, is exactly this.
    fn is(self, value: &SettingValue) -> bool {
        match self {
            Self::Anc(want) => matches!(value, SettingValue::AncState(got) if *got == want),
            Self::VolumeEq(want) => matches!(value, SettingValue::VolumeEq(got) if *got == want),
            Self::Eq(want) => matches!(value, SettingValue::CurrentEq(got) if *got == want),
            Self::HoldModes(want) => {
                matches!(value, SettingValue::GestureLoop(got) if *got == want)
            }
            Self::HoldActions(want) => {
                matches!(value, SettingValue::HoldActions(got) if *got == want)
            }
            Self::Balance(want) => matches!(value, SettingValue::Balance(got) if *got == want),
            Self::Switch(switch, want) => {
                matches!(value, SettingValue::Switch(id, got) if *id == switch && *got == want)
            }
        }
    }
}

/// The write in flight.
#[derive(Debug)]
pub(super) struct PendingWrite {
    /// What a read-back must show.
    expected: Expected,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

/// The confirmed state of a reading a write can be built on: a value the device reported on this
/// link, with no write waiting.
fn usable<T>(reading: &Reading<WriteState<T>>, feature: &'static str) -> Result<(), ApiError> {
    match reading {
        Reading::Value { value, freshness } => match freshness {
            Freshness::Stale { .. } => Err(ApiError::StateUnknown { feature }),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => match value {
                WriteState::Pending { .. } => Err(ApiError::WritePending),
                WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => Ok(()),
            },
        },
        Reading::Unsupported { .. } => Err(ApiError::NotSupported {
            reason: NOT_REPORTED,
        }),
        Reading::Error(_) => Err(ApiError::StateUnknown { feature }),
    }
}

/// The static preset for a name, if it is one of the six.
fn static_of(preset: PixelEqPreset) -> Option<EqPreset> {
    match preset {
        PixelEqPreset::Default => Some(EqPreset::Default),
        PixelEqPreset::BassBoost => Some(EqPreset::BassBoost),
        PixelEqPreset::BassReducer => Some(EqPreset::BassReducer),
        PixelEqPreset::Balanced => Some(EqPreset::Balanced),
        PixelEqPreset::VocalBoost => Some(EqPreset::VocalBoost),
        PixelEqPreset::Clarity => Some(EqPreset::Clarity),
        PixelEqPreset::LastSaved | PixelEqPreset::Custom => None,
    }
}

/// The bands of a preset: its table row, or the buds' last saved bands.
fn bands_of(preset: PixelEqPreset, current: &PixelReadings) -> Result<EqBands, ApiError> {
    if let Some(table) = static_of(preset) {
        return Ok(table.bands());
    }
    match preset {
        PixelEqPreset::LastSaved => match &current.last_saved_eq {
            Reading::Value {
                value,
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
            } => Ok(*value),
            Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => {
                Err(ApiError::StateUnknown {
                    feature: LAST_SAVED,
                })
            }
        },
        // `Custom` is only ever derived; write bands to get one.
        PixelEqPreset::Custom => Err(ApiError::InvalidValue {
            what: "equalizer preset (custom is set with bands)",
        }),
        PixelEqPreset::Default
        | PixelEqPreset::BassBoost
        | PixelEqPreset::BassReducer
        | PixelEqPreset::Balanced
        | PixelEqPreset::VocalBoost
        | PixelEqPreset::Clarity => Err(ApiError::InvalidValue { what: "setting" }),
    }
}

/// Whether the noise modes offered include Adaptive.
fn adaptive_offered(current: &PixelReadings) -> Result<(), ApiError> {
    match &current.noise_modes {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => {
            if value.contains(&NoiseMode::Adaptive) {
                Ok(())
            } else {
                Err(ApiError::NotSupported {
                    reason: NO_ADAPTIVE,
                })
            }
        }
        Reading::Value { .. } | Reading::Error(_) => Err(ApiError::StateUnknown {
            feature: NOISE_MODES,
        }),
        Reading::Unsupported { .. } => Err(ApiError::NotSupported {
            reason: NOT_REPORTED,
        }),
    }
}

/// Whether `id`, a setting beyond upstream's three, may be written on `model`.
fn writable(model: &PixelModel, id: SettingId) -> Result<(), ApiError> {
    if id == SettingId::Switch(PixelSwitch::VolumeNotifications) {
        return Err(ApiError::NotSupported {
            reason: SAFETY_NOTICE,
        });
    }
    if model.more_writes.contains(&id) {
        Ok(())
    } else {
        Err(ApiError::NotSupported {
            reason: if model.product_id.is_some() {
                NOT_CONFIRMED
            } else {
                MODEL_NOT_KNOWN
            },
        })
    }
}

/// The write of one bud's press-and-hold action, and what both hold after it.
fn hold_request(
    model: &PixelModel,
    side: PixelSide,
    action: HoldAction,
    current: &PixelReadings,
) -> Result<(Request, HoldActions), ApiError> {
    if matches!(action, HoldAction::Unknown(_)) {
        return Err(ApiError::InvalidValue {
            what: "press-and-hold action",
        });
    }
    let feature = setting_name(SettingId::HoldActions);
    usable(&current.hold_actions, feature)?;
    let Some(now) = current.hold_actions.value().map(|w| *w.shown()) else {
        return Err(ApiError::StateUnknown { feature });
    };
    let (want, other) = match side {
        PixelSide::Left => (
            HoldActions {
                left: action,
                ..now
            },
            now.right,
        ),
        PixelSide::Right => (
            HoldActions {
                right: action,
                ..now
            },
            now.left,
        ),
    };
    let both = model.hold_names_both;
    if both && matches!(other, HoldAction::Unknown(_)) {
        return Err(ApiError::NotSupported {
            reason: OTHER_BUD_UNKNOWN,
        });
    }
    let request = Request::WriteHold {
        left: (both || side == PixelSide::Left).then_some(want.left),
        right: (both || side == PixelSide::Right).then_some(want.right),
    };
    Ok((request, want))
}

/// The write of the modes a press-and-hold goes through: at least two.
fn hold_modes_request(
    model: &PixelModel,
    cycle: GestureLoop,
    current: &PixelReadings,
) -> Result<(Request, SettingId, Expected), ApiError> {
    let id = SettingId::AncGestureLoop;
    writable(model, id)?;
    let flags = [cycle.active, cycle.off, cycle.aware, cycle.adaptive];
    if flags.into_iter().filter(|on| *on).count() < 2 {
        return Err(ApiError::InvalidValue {
            what: "press-and-hold modes (at least two are needed)",
        });
    }
    usable(&current.hold_modes, setting_name(id))?;
    Ok((
        Request::WriteGestureLoop(cycle),
        id,
        Expected::HoldModes(cycle),
    ))
}

/// Checks `setting` against the model and the readings and builds its request, the setting it
/// writes and the value a read-back must show. Nothing is sent and nothing is changed.
///
/// # Errors
/// - [`ApiError::NotSupported`] when Adaptive is asked for and the buds have not shown it.
/// - [`ApiError::StateUnknown`] when the modes (for Adaptive), the last saved EQ (for `LastSaved`)
///   or the reading to write has not been reported on this link.
/// - [`ApiError::NotSupported`] when nothing shows the change working on this model.
/// - [`ApiError::InvalidValue`] for the `Custom` preset, fewer than two press-and-hold modes, an
///   unknown press-and-hold action or a balance outside -100 to 100.
/// - [`ApiError::NotSupported`] when the buds refuse to report the setting, so a change could not
///   be confirmed.
/// - [`ApiError::WritePending`] when a write to this setting waits for the device.
pub(crate) fn request_for(
    model: &PixelModel,
    setting: PixelSetting,
    current: &PixelReadings,
) -> Result<(Request, SettingId, Expected), ApiError> {
    match setting {
        PixelSetting::NoiseControl(mode) => {
            if mode == NoiseMode::Adaptive {
                adaptive_offered(current)?;
            }
            usable(&current.noise_control, NOISE_CONTROL)?;
            Ok((
                Request::WriteAncState(mode),
                SettingId::CurrentAncState,
                Expected::Anc(AncState::Known(mode)),
            ))
        }
        PixelSetting::VolumeEq(on) => {
            usable(&current.volume_eq, VOLUME_EQ)?;
            Ok((
                Request::WriteVolumeEq(on),
                SettingId::VolumeEqEnable,
                Expected::VolumeEq(on),
            ))
        }
        PixelSetting::EqBands(bands) => {
            usable(&current.eq, EQUALIZER)?;
            Ok((
                Request::WriteEq(bands),
                SettingId::CurrentUserEq,
                Expected::Eq(bands),
            ))
        }
        PixelSetting::EqPreset(preset) => {
            let bands = bands_of(preset, current)?;
            usable(&current.eq, EQUALIZER)?;
            Ok((
                Request::WriteEq(bands),
                SettingId::CurrentUserEq,
                Expected::Eq(bands),
            ))
        }
        PixelSetting::Switch(switch, on) => {
            let id = SettingId::Switch(switch);
            writable(model, id)?;
            usable(current.switch(switch), setting_name(id))?;
            let request = Request::WriteSwitch(switch, on);
            Ok((request, id, Expected::Switch(switch, on)))
        }
        PixelSetting::HoldAction(side, action) => {
            let id = SettingId::HoldActions;
            writable(model, id)?;
            let (request, want) = hold_request(model, side, action, current)?;
            Ok((request, id, Expected::HoldActions(want)))
        }
        PixelSetting::HoldModes(cycle) => hold_modes_request(model, cycle, current),
        PixelSetting::Balance(balance) => {
            let id = SettingId::Balance;
            writable(model, id)?;
            if !(-100..=100).contains(&balance) {
                return Err(ApiError::InvalidValue {
                    what: "balance (-100 to 100)",
                });
            }
            usable(&current.balance, setting_name(id))?;
            Ok((
                Request::WriteBalance(balance),
                id,
                Expected::Balance(balance),
            ))
        }
    }
}

/// Marks the reading `expected` writes as pending.
fn start(
    p: &mut PixelReadings,
    expected: Expected,
    now: dc_core::Timestamp,
) -> Result<(), ApiError> {
    fn pending<T: Clone>(
        reading: &mut Reading<WriteState<T>>,
        want: T,
        now: dc_core::Timestamp,
        feature: &'static str,
    ) -> Result<(), ApiError> {
        match reading {
            Reading::Value { value, .. } => {
                *value = value
                    .clone()
                    .request(want, now)
                    .map_err(|_| ApiError::WritePending)?;
                Ok(())
            }
            Reading::Unsupported { .. } | Reading::Error(_) => {
                Err(ApiError::StateUnknown { feature })
            }
        }
    }
    match expected {
        Expected::Anc(want) => pending(&mut p.noise_control, want, now, NOISE_CONTROL),
        Expected::VolumeEq(want) => pending(&mut p.volume_eq, want, now, VOLUME_EQ),
        Expected::Eq(want) => pending(&mut p.eq, want, now, EQUALIZER),
        Expected::HoldModes(want) => {
            let name = setting_name(SettingId::AncGestureLoop);
            pending(&mut p.hold_modes, want, now, name)
        }
        Expected::HoldActions(want) => {
            let name = setting_name(SettingId::HoldActions);
            pending(&mut p.hold_actions, want, now, name)
        }
        Expected::Balance(want) => {
            pending(&mut p.balance, want, now, setting_name(SettingId::Balance))
        }
        Expected::Switch(switch, want) => {
            let name = setting_name(SettingId::Switch(switch));
            pending(p.switch_mut(switch), want, now, name)
        }
    }
}

impl Session {
    /// One write: refuse it, or mark it pending, send the write once and then one read-back, and
    /// answer when the read-back says what the buds hold or a wait has run out.
    pub(super) async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // Whatever the buds already sent is handled first, so the checks below and the request
        // are built on what they last reported (cross-brand ruling: drain, then `begin`).
        self.drain().await?;
        let (request, id, expected) = match self.begin(setting) {
            Ok(begun) => begun,
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        self.write = Some(PendingWrite { expected, reply });
        let call_id = self.fresh_ids();
        let outcome = self.run_write(request, id, expected, call_id).await?;
        self.conclude(outcome);
        Ok(())
    }

    /// Checks the setting and, if it can be written, marks it pending, in one step.
    fn begin(&self, setting: Setting) -> Result<(Request, SettingId, Expected), ApiError> {
        let pixel = match setting {
            Setting::Pixel(pixel) => pixel,
            // A Pixel session has no Galaxy settings.
            Setting::Galaxy(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: FEATURE_GALAXY,
                    model: self.model.name,
                });
            }
            Setting::Nothing(_)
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
            | Setting::Jabra(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: FEATURE_OTHER,
                    model: self.model.name,
                });
            }
            // A Pixel session has no Sony settings.
            Setting::Listening(_)
            | Setting::EqPreset(_)
            | Setting::EqBands(_)
            | Setting::TenBandEqBands(_)
            | Setting::TenBandEqPreset(_)
            | Setting::SpeakToChat(_)
            | Setting::SpeakToChatConfig(_)
            | Setting::TouchFunctions(_)
            | Setting::NcCycle(_)
            | Setting::Listed(..)
            | Setting::Dsee(_)
            | Setting::PauseWhenTakenOff(_)
            | Setting::AutoPowerOff(_)
            | Setting::VoiceNotifications(_) => {
                return Err(ApiError::FeatureNotOnModel {
                    feature: FEATURE_SONY,
                    model: self.model.name,
                });
            }
        };
        let Some(channel) = self.channel else {
            return Err(ApiError::StateUnknown {
                feature: "settings",
            });
        };
        let now = self.clock.now();
        let model = self.model;
        let mut result = Err(ApiError::StateUnknown {
            feature: "settings",
        });
        self.state.send_if_modified(|s| {
            let Some(p) = s.pixel.as_mut() else {
                return false;
            };
            result = request_for(model, pixel, p).and_then(|(request, id, expected)| {
                // What the guard refuses is never marked pending (no setting here is: rule H1).
                request
                    .frame(channel, FIRST_WRITE_CALL_ID)
                    .map_err(|_| ApiError::NotSupported { reason: NOT_SENT })?;
                start(p, expected, now)?;
                Ok((request, id, expected))
            });
            result.is_ok()
        });
        debug!(ok = result.is_ok(), "write requested");
        result
    }

    /// Sends the write once and waits for its reply, then reads the setting back. Returns how the
    /// write ended. Nothing is sent again, whatever the answers.
    async fn run_write(
        &mut self,
        request: Request,
        id: SettingId,
        expected: Expected,
        call_id: u32,
    ) -> Result<Result<WriteOutcome, ApiError>, Stop> {
        // `set` drained just before `begin`: nothing is handled between `begin` and the send.
        let Some(answer) = self.exchange(request, call_id, false).await? else {
            debug!("no reply to the write");
            return Ok(Ok(WriteOutcome::NotConfirmed));
        };
        // A non-OK status or a server error still gets the read-back (`:204-206`), but the write
        // is not confirmed.
        let held = self.read_back(id, call_id.wrapping_add(1)).await?;
        let ok = answer.status == Status::Ok;
        Ok(match answer.kind {
            PacketType::Response if !ok => Err(ApiError::Refused {
                reason: refusal(id, answer.status),
            }),
            PacketType::Response if held.is_some_and(|v| expected.is(&v)) => {
                Ok(WriteOutcome::Confirmed)
            }
            PacketType::Response
            | PacketType::Request
            | PacketType::ClientError
            | PacketType::ServerError
            | PacketType::ServerStream
            | PacketType::Unknown(_) => Ok(WriteOutcome::NotConfirmed),
        })
    }

    /// Reads a setting after its write and shows what the buds hold now, the write pending or not.
    async fn read_back(
        &mut self,
        id: SettingId,
        call_id: u32,
    ) -> Result<Option<SettingValue>, Stop> {
        let Some(answer) = self.exchange(Request::Read(id), call_id, true).await? else {
            debug!("no read-back");
            return Ok(None);
        };
        // A SERVER_ERROR read-back is a refusal: no value, and no waiting for one.
        let value = if answer.status == Status::Ok && answer.kind != PacketType::ServerError {
            decode_setting(&answer.payload, id).ok().flatten()
        } else {
            None
        };
        let Some(value) = value else {
            debug!("read-back without a value");
            return Ok(None);
        };
        let freshness = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        let gesture = &mut self.gesture;
        self.state.send_modify(|s| {
            if let Some(p) = s.pixel.as_mut() {
                apply_value(p, gesture, value, freshness);
            }
        });
        Ok(Some(value))
    }

    /// Sends one request and waits up to 3 s for the reply to its call id. With `drain`, whatever
    /// already arrived is handled first.
    async fn exchange(
        &mut self,
        request: Request,
        call_id: u32,
        drain: bool,
    ) -> Result<Option<dc_protocol::pixel::rpc::RpcPacket>, Stop> {
        if drain {
            self.drain().await?;
        }
        self.reply = None;
        let awaited = if matches!(request, Request::Read(_)) {
            Awaited::Read
        } else {
            Awaited::Write
        };
        self.awaiting = Some((call_id, awaited));
        self.send(request, call_id).await?;
        let deadline = Instant::now()
            .checked_add(WRITE_WAIT)
            .unwrap_or_else(Instant::now);
        self.pump_until(deadline, |s| s.reply.is_some()).await?;
        self.awaiting = None;
        Ok(self.reply.take())
    }

    /// Answers the write in flight. It is `Confirmed` only if the read-back held the requested value.
    fn conclude(&mut self, outcome: Result<WriteOutcome, ApiError>) {
        let Some(write) = self.write.take() else {
            return;
        };
        let gesture = &self.gesture;
        let confirmed = matches!(outcome, Ok(WriteOutcome::Confirmed));
        self.state.send_modify(|s| {
            if let Some(p) = s.pixel.as_mut() {
                finish_write(p, gesture, write.expected, confirmed);
            }
        });
        debug!(?outcome, "write finished");
        let _ = write.reply.send(outcome);
    }

    /// The write in flight is not confirmed: the session ends.
    pub(super) fn abandon_write(&mut self) {
        if let Some(write) = self.write.take() {
            let _ = write.reply.send(Ok(WriteOutcome::NotConfirmed));
        }
    }
}
