// Ported from BudsLink src/lib/devices/senhBuds/senhBudsSocket.js (c7d169b), GPL-3.0-or-later.
// Copyright (C) maniacx and BudsLink contributors.

//! The Sennheiser session. This first step only learns the model: it asks for the model id,
//! names the model, class and parts from the reply, and ends with the link. Reads and confirmed
//! writes follow.
//!
//! Deviation from upstream: the model is learned from the device after connect, never from the
//! name (owner ruling 1). A reply that names no ported model leaves the readings
//! `Error(ModelNotRecognised)`.

use dc_core::{Clock, LinkState, ReadError};
use dc_protocol::sennheiser::frame::Decoder;
use dc_protocol::sennheiser::message::{Message, decode};
use dc_protocol::sennheiser::model::model_from_id;
use dc_protocol::sennheiser::request::Request;
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tracing::{debug, info};

use super::SessionCommand;
use super::sony_v1::SessionEnd;
use crate::sennheiser::{class, parts, sennheiser_unreadable};
use crate::{ApiError, DeviceSnapshot};

/// Why a Sennheiser setting cannot be written yet.
const NOT_YET: &str = "Sennheiser settings are not ported yet";

/// Drives one Sennheiser device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives. On return every value is stale and queued writes are refused with
/// [`ApiError::NotConnected`].
pub(crate) async fn run_sennheiser(
    link: Link,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    mut commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let (mut rx, tx) = (link.rx, link.tx);
    let now = clock.now();
    state.send_modify(|s| {
        s.link = LinkState::Connected { since: now };
        sennheiser_unreadable(s, &ReadError::NotReadYet);
    });
    let mut initialised = false;
    let mut lost = false;
    if let Ok(bytes) = Request::ModelId.encode() {
        lost = tx.send(bytes).await.is_err();
    }
    let mut decoder = Decoder::new();
    while !lost {
        tokio::select! {
            chunk = rx.recv() => {
                let Some(bytes) = chunk else {
                    lost = true;
                    continue;
                };
                for result in decoder.push(&bytes) {
                    let Ok(frame) = result else { continue };
                    if let Ok((_, Message::ModelId(id))) = decode(&frame) {
                        initialised = true;
                        state.send_modify(|s| name_model(s, &id));
                    }
                }
            }
            command = commands.recv() => match command {
                Some(SessionCommand::Set(_, reply)) => {
                    let _ = reply.send(Err(ApiError::NotSupported { reason: NOT_YET }));
                }
                Some(SessionCommand::Refresh) => {}
                Some(SessionCommand::Close) | None => break,
            },
        }
    }
    let now = clock.now();
    state.send_modify(|s| {
        s.link = if lost {
            LinkState::Lost { at: now }
        } else {
            LinkState::NotConnected {
                last_seen: Some(now),
            }
        };
        s.make_stale(now);
    });
    commands.close();
    while let Ok(command) = commands.try_recv() {
        if let SessionCommand::Set(_, reply) = command {
            let _ = reply.send(Err(ApiError::NotConnected));
        }
    }
    info!(?lost, "session ended");
    SessionEnd { initialised }
}

/// The model-id reply names the model: the snapshot takes its name, class and parts, and every
/// reading is "not read yet" for that model's features.
fn name_model(s: &mut DeviceSnapshot, id: &[u8]) {
    if let Ok(Some(model)) = model_from_id(id) {
        s.model = Some(model.name);
        s.class = Some(class(model));
        s.parts = parts(model);
        sennheiser_unreadable(s, &ReadError::NotReadYet);
    } else {
        debug!("model id names no ported model");
        sennheiser_unreadable(s, &ReadError::ModelNotRecognised);
    }
}
