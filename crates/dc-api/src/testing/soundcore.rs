//! A Soundcore snapshot from one recorded state, for the view tests of a front end.

use dc_core::{Brand, DeviceId, Freshness, LinkState, ReadError, Timestamp};
use dc_protocol::soundcore::frame::Frame;
use dc_protocol::soundcore::messages::{Message, decode};
use dc_protocol::soundcore::models::SOUNDCORE_MODELS;

use crate::session::soundcore::state_applied;
use crate::soundcore::{class, soundcore_unreadable};
use crate::{DeviceSnapshot, SettingsSupport};

/// The device named `model` in the model table, connected since `at`, with the state that `body` (the body of a
/// `01 01` reply) says, read at `at`. Without a body nothing is read yet. `None` for a model that is not in the
/// table and a body its row does not read.
#[must_use]
pub fn soundcore_state(
    model: &str,
    name: &str,
    body: Option<&[u8]>,
    at: Timestamp,
) -> Option<DeviceSnapshot> {
    let model = SOUNDCORE_MODELS.iter().find(|m| m.name == model)?;
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([0x5c; 16]),
        Some(name.to_owned()),
        Some(model.name),
        Some(class(model)),
    );
    s.brand = Some(Brand::Soundcore);
    s.settings = SettingsSupport::CliOnly;
    s.link = LinkState::Connected { since: at };
    soundcore_unreadable(&mut s, model, &ReadError::NotReadYet);
    let Some(body) = body else {
        return Some(s);
    };
    let frame = Frame {
        command: 0x0101,
        body: body.to_vec(),
    };
    let Ok(Message::State(state)) = decode(&frame, model) else {
        return None;
    };
    state_applied(&mut s, model, &state, Freshness::Snapshot { read_at: at });
    Some(s)
}
