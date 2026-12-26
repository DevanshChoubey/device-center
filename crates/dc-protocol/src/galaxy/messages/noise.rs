// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsSocket.js (setAmbientSoundOnOff,
// setNCOnOff, setNCModes, setNcCycleLegacy, :703-813) and galaxyBudsDevice.js (_toggle1ButtonClicked,
// :877-882), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The noise control requests: which wire form a model gets, and the touch-and-hold cycle.

use super::send_gate;
use super::values::{CycleSet, NoiseControl, NoiseCycle};
use super::{GalaxyCaps, GalaxyModel, MessageError, id, needs};

fn mode_needs(caps: &GalaxyCaps, mode: NoiseControl) -> Result<(), MessageError> {
    needs(caps.noise_control, "noise control")?;
    match mode {
        NoiseControl::Off => Ok(()),
        NoiseControl::NoiseReduction => needs(caps.noise_cancellation, "noise cancelling"),
        NoiseControl::Ambient => needs(caps.ambient_sound, "ambient sound"),
        NoiseControl::Adaptive => needs(caps.adaptive_noise_control, "adaptive noise control"),
        NoiseControl::Unknown(raw) => Err(MessageError::Unknown {
            what: "noise control",
            raw,
        }),
    }
}

/// The id and payload that set a noise control mode on `model`: the mode byte (0x78) where the
/// model has one, else the on/off form its caps leave (0x80 ambient sound, 0x98 noise cancelling).
pub(super) fn noise_frame(
    model: &GalaxyModel,
    mode: NoiseControl,
) -> Result<(u8, Vec<u8>), MessageError> {
    let caps = &model.caps;
    send_gate::disputes(model.id).noise_mode(mode)?;
    if caps.noise_control {
        mode_needs(caps, mode)?;
        return Ok((id::NOISE_CONTROL, vec![mode.code()]));
    }
    // `SET_AMBIENT_MODE` and `SET_NOISE_REDUCTION` take one byte, 1 on and 0 off
    // (`setAmbientSoundOnOff`, `setNCOnOff`, `galaxyBudsSocket.js:703-725`); the choice between the
    // three forms follows `_toggle1ButtonClicked` (`galaxyBudsDevice.js:877-882`).
    let (wire_id, on) = if caps.ambient_sound {
        (id::SET_AMBIENT_MODE, NoiseControl::Ambient)
    } else if caps.noise_cancellation {
        (id::SET_NOISE_REDUCTION, NoiseControl::NoiseReduction)
    } else {
        return Err(MessageError::NotOnModel {
            what: "noise control",
        });
    };
    match mode {
        NoiseControl::Off => Ok((wire_id, vec![0])),
        NoiseControl::Unknown(raw) => Err(MessageError::Unknown {
            what: "noise control",
            raw,
        }),
        NoiseControl::NoiseReduction | NoiseControl::Ambient | NoiseControl::Adaptive => {
            if mode == on {
                Ok((wire_id, vec![1]))
            } else {
                Err(MessageError::NotOnModel {
                    what: "this noise control mode",
                })
            }
        }
    }
}

/// A side of a cycle in the newer layout, if it has two modes or more. GalaxyBudsClient says only such cycles are valid
/// (`Constants.cs:380-385`, 9896f5e), and so does Samsung's app for the Buds3 Pro (shu-vro/openbuds 80cc97a,
/// `re/vendors/samsung/PROTOCOL.md` L187).
fn two_or_more(set: CycleSet) -> Result<u8, MessageError> {
    let bits = set.new_bits();
    if bits.count_ones() < 2 {
        Err(MessageError::OutOfRange {
            what: "noise cycle with fewer than two modes on a side",
            raw: bits,
        })
    } else {
        Ok(bits)
    }
}

/// The newer noise cycle: one byte per side, left then right (BudsLink `setNcCycle`,
/// `galaxyBudsSocket.js:815-848`, a7fce99; GalaxyBudsClient `TouchAndHoldNoiseControlsEncoder.cs:16-22`,
/// 9896f5e; PairFree `SamsungSession.kt:565-576`, 0ebba78, from Samsung's plugin).
fn new_cycle_payload(cycle: NoiseCycle) -> Result<Vec<u8>, MessageError> {
    Ok(vec![two_or_more(cycle.left)?, two_or_more(cycle.right)?])
}

pub(super) fn cycle_payload(
    model: &GalaxyModel,
    cycle: NoiseCycle,
) -> Result<Vec<u8>, MessageError> {
    let caps = &model.caps;
    needs(caps.noise_control, "noise control")?;
    if send_gate::writes_new_cycle(model.id) {
        return new_cycle_payload(cycle);
    }
    send_gate::disputes(model.id).cycle_layout()?;
    if caps.noise_touch_and_hold_new_version {
        return Err(MessageError::NotPorted {
            what: "noise cycle of this model's newer touch-and-hold",
        });
    }
    if !caps.noise_control_dual_side {
        return Err(MessageError::NotPorted {
            what: "single-side noise cycle",
        });
    }
    if cycle.left.adaptive || cycle.right.adaptive {
        return Err(MessageError::NotOnModel {
            what: "adaptive in the noise cycle",
        });
    }
    let (left, right) = (cycle.left.bytes(), cycle.right.bytes());
    if [left, right].contains(&[0, 0, 0]) {
        return Err(MessageError::OutOfRange {
            what: "noise cycle with no mode on a side",
            raw: 0,
        });
    }
    // Refused before 2026-12-25 too: no source sends a side with noise cancelling or off alone.
    if [left, right]
        .iter()
        .any(|side| matches!(side, [1, 0, 0] | [0, 0, 1]))
    {
        return Err(MessageError::NotPorted {
            what: "a noise cycle of off alone, or noise cancelling alone",
        });
    }
    let mut out = Vec::with_capacity(6);
    out.extend_from_slice(&left);
    out.extend_from_slice(&right);
    Ok(out)
}
