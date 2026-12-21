// Ported from BudsLink (https://github.com/maniacx/BudsLink), gfpsSocket.js (_parseData :84-150) and
// gfpsDevice.js (mode buttons :177-224), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! What the Fast Pair session's messages mean for the snapshot's readings.

use dc_core::{
    Battery as CoreBattery, Freshness, Part, PartReading, Percent, ReadError, Reading, WriteState,
};
use dc_protocol::gfps::messages::{AncState, AncStatus, Level};

use crate::DeviceSnapshot;
use crate::gfps_snapshot::{GfpsReadings, gfps_unreadable};
use crate::session::reading::observe;

/// Left, right and case all at zero. Earbuds that flat would be off, not connected; `JLab` `JBuds`
/// Lux ANC headphones sent it when full (`docs/gfps-id-audit.md`).
pub(super) fn no_level_at_all(levels: &[Level]) -> bool {
    let zero = Level::Percent {
        percent: 0,
        charging: false,
    };
    levels.len() > 1 && levels.iter().all(|level| *level == zero)
}

/// The battery readings of `parts` from `levels`, all `Live` at `freshness`.
pub(super) fn readings_of(
    parts: &[Part],
    levels: &[Level],
    freshness: Freshness,
) -> Vec<PartReading<CoreBattery>> {
    let no_level = no_level_at_all(levels);
    parts
        .iter()
        .zip(levels)
        .map(|(part, level)| PartReading {
            part: *part,
            reading: if no_level {
                Reading::Error(ReadError::NotReported)
            } else {
                level_reading(*level, freshness)
            },
        })
        .collect()
}

fn level_reading(level: Level, freshness: Freshness) -> Reading<CoreBattery> {
    match level {
        Level::Percent { percent, charging } => match Percent::new(percent) {
            Some(percent) => Reading::Value {
                value: CoreBattery {
                    percent,
                    charging: Some(charging),
                },
                freshness,
            },
            None => Reading::Error(ReadError::InvalidValue {
                what: "battery level",
                raw: u32::from(percent),
            }),
        },
        Level::Unknown { .. } => Reading::Error(ReadError::NotReported),
        Level::Invalid { raw } => Reading::Error(ReadError::InvalidValue {
            what: "battery level",
            raw: u32::from(raw),
        }),
    }
}

/// The noise control notification into the readings.
pub(super) fn apply_anc(g: &mut GfpsReadings, status: AncStatus, freshness: Freshness) {
    match status.state {
        AncState::Unknown(raw) => {
            g.noise_control = Reading::Error(ReadError::InvalidValue {
                what: "noise control state",
                raw: u32::from(raw),
            });
        }
        AncState::Off | AncState::Transparency | AncState::Adaptive | AncState::NoiseCancelling => {
            observe(&mut g.noise_control, status.state, freshness);
        }
    }
    g.noise_modes = Reading::Value {
        value: status.ui_toggles.listed(),
        freshness,
    };
    g.noise_modes_now = Reading::Value {
        value: status.settable_now(),
        freshness,
    };
}

/// A late reply while a write is pending: the noise control reading keeps showing the write as
/// pending, with what the device reports as the last confirmed value.
pub(super) fn apply_anc_keep_pending(
    g: &mut GfpsReadings,
    status: AncStatus,
    freshness: Freshness,
) {
    let pending = match &g.noise_control {
        Reading::Value {
            value: WriteState::Pending {
                requested, since, ..
            },
            ..
        } if !matches!(status.state, AncState::Unknown(_)) => Some((*requested, *since)),
        Reading::Value { .. } | Reading::Unsupported { .. } | Reading::Error(_) => None,
    };
    apply_anc(g, status, freshness);
    if let Some((requested, since)) = pending {
        g.noise_control = Reading::Value {
            value: WriteState::Pending {
                requested,
                last_confirmed: status.state,
                since,
            },
            freshness,
        };
    }
}

/// Firmware and model ID are only ever pushed: once init has settled without them they are
/// `NotReported` for this link (a later push still replaces that).
pub(super) fn not_reported_push_only(s: &mut DeviceSnapshot) {
    fn fix<T>(reading: &mut Reading<T>) {
        if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
            *reading = Reading::Error(ReadError::NotReported);
        }
    }
    fix(&mut s.firmware);
    if let Some(g) = s.gfps.as_mut() {
        fix(&mut g.model_id);
    }
}

/// Firmware and model ID are only ever pushed, so the last link's values are not this link's:
/// they are "not read yet" until a push arrives or init settles without one.
pub(super) fn push_only_not_read_yet(s: &mut DeviceSnapshot) {
    s.firmware = Reading::Error(ReadError::NotReadYet);
    if let Some(g) = s.gfps.as_mut() {
        g.model_id = Reading::Error(ReadError::NotReadYet);
    }
}

/// A reading that said the device was not connected, that another app held the channel or that
/// it did not reply is "not read yet" on a fresh link.
pub(super) fn not_read_yet(s: &mut DeviceSnapshot) {
    fn fix<T>(reading: &mut Reading<T>) {
        if matches!(
            reading,
            Reading::Error(
                ReadError::NotConnected
                    | ReadError::ControlChannelBusy
                    | ReadError::HeldBySystem
                    | ReadError::ConnectionRefused
                    | ReadError::NoReply
                    | ReadError::NotReported
            )
        ) {
            *reading = Reading::Error(ReadError::NotReadYet);
        }
    }
    for part in &mut s.battery {
        fix(&mut part.reading);
    }
    fix(&mut s.firmware);
    if s.gfps.is_none() {
        gfps_unreadable(s, &ReadError::NotReadYet);
        return;
    }
    if let Some(g) = s.gfps.as_mut() {
        fix(&mut g.noise_control);
        fix(&mut g.noise_modes);
        fix(&mut g.noise_modes_now);
        fix(&mut g.model_id);
    }
}

/// The readings nothing has filled say the device did not reply.
pub(super) fn no_reply(s: &mut DeviceSnapshot) {
    fn fix<T>(reading: &mut Reading<T>) {
        if matches!(reading, Reading::Error(ReadError::NotReadYet)) {
            *reading = Reading::Error(ReadError::NoReply);
        }
    }
    for part in &mut s.battery {
        fix(&mut part.reading);
    }
    if let Some(g) = s.gfps.as_mut() {
        fix(&mut g.noise_control);
        fix(&mut g.noise_modes);
        fix(&mut g.noise_modes_now);
    }
}
