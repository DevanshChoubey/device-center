// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsSocket.js (processData
// :142-218, postConnectInitialization :220-222, _sendManagerInfo :692-696), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! What a push of the earbuds reports, and which pushes a write in flight holds.

use dc_protocol::galaxy::messages::{Message, Request};
use dc_protocol::galaxy::models::GalaxyModel;

use super::values::pushed_mode;

/// The pushes a write in flight holds while it waits for the answer to its own 0x61.
pub(super) fn is_held_push(message: &Message) -> bool {
    matches!(
        message,
        Message::NoiseControl(_)
            | Message::AmbientOn(_)
            | Message::NoiseReduction(_)
            | Message::AmbientLevel(_)
            | Message::TouchLock(_)
            | Message::Touch(_)
    )
}

/// The setting a push reports, as the request that writes it. An on/off push (0x81, 0x9B) reports
/// the noise control mode only on a model whose noise control it is (see [`pushed_mode`]).
pub(super) fn pushed_setting(model: &GalaxyModel, message: &Message) -> Option<Request> {
    match message {
        Message::NoiseControl(mode) if model.caps.noise_control => {
            Some(Request::SetNoiseControl(*mode))
        }
        Message::AmbientOn(_) | Message::NoiseReduction(_) => {
            pushed_mode(model, message).map(Request::SetNoiseControl)
        }
        Message::AmbientLevel(level) => Some(Request::SetAmbientLevel(*level)),
        Message::TouchLock(locked) => Some(Request::SetTouchLock(*locked)),
        Message::Touch(raw) => Some(Request::SetTouch(*raw)),
        Message::NoiseControl(_)
        | Message::ExtendedStatus(_)
        | Message::Status(_)
        | Message::Firmware(_)
        | Message::FirmwareRead(_)
        | Message::Curve(_)
        | Message::FindStopped
        | Message::Ack { .. }
        | Message::Unknown { .. } => None,
    }
}
