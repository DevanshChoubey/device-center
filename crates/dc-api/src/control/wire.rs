//! The messages, as JSON behind a four-byte big-endian length.

use std::io::{Error, ErrorKind, Result};

use dc_core::DeviceId;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};

use crate::check::Report;
use crate::{ApiError, DeviceSnapshot, LinkChange, Setting, WriteOutcome};

/// The longest message.
pub(super) const MAX_BYTES: usize = 64 * 1024;

/// The first message each end sends.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Hello {
    pub(super) version: String,
}

impl Hello {
    pub(super) fn ours() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
}

/// Everything a client can ask for. There is no call that sends bytes to a device.
#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Call {
    Set(DeviceId, Setting),
    Connect(DeviceId),
    Disconnect(DeviceId),
    /// Chooses or drops the link to AirPods where it is not opened by itself.
    AppleLink(DeviceId, bool),
    /// Checks a device on the app's own link (`dcx check`). It changes nothing.
    Check(DeviceId),
    /// Brings the app's window to the front.
    Show,
    /// The headphones the app's Connect shortcut uses (`dcx shortcut connect`).
    LastConnected,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Request {
    pub(super) id: u32,
    pub(super) call: Call,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Reply {
    Write(WriteOutcome),
    Link(LinkChange),
    Report(Box<Report>),
    Done,
    /// The headphones the app's Connect shortcut uses, if any.
    Last(Option<DeviceId>),
}

/// What the app sends after its hello.
#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Update {
    /// A device as it is now.
    Device(Box<DeviceSnapshot>),
    /// A device that is no longer paired.
    Gone(DeviceId),
    /// Every device has been sent once, or the listing failed. Sent again when that changes.
    Listed(std::result::Result<(), ApiError>),
    Answer(u32, std::result::Result<Reply, ApiError>),
}

pub(super) async fn write<T: Serialize>(
    out: &mut (impl AsyncWrite + Unpin),
    message: &T,
) -> Result<()> {
    let body = serde_json::to_vec(message)?;
    let length = u32::try_from(body.len())
        .ok()
        .filter(|_| body.len() <= MAX_BYTES)
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "the message is too long"))?;
    out.write_all(&length.to_be_bytes()).await?;
    out.write_all(&body).await?;
    out.flush().await
}

async fn read_bytes(from: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let mut length = [0; 4];
    from.read_exact(&mut length).await?;
    let length = usize::try_from(u32::from_be_bytes(length))
        .ok()
        .filter(|l| *l <= MAX_BYTES)
        .ok_or_else(|| Error::new(ErrorKind::InvalidData, "the message is too long"))?;
    let mut body = vec![0; length];
    from.read_exact(&mut body).await?;
    Ok(body)
}

pub(super) async fn read<T: DeserializeOwned>(from: &mut (impl AsyncRead + Unpin)) -> Result<T> {
    Ok(serde_json::from_slice(&read_bytes(from).await?)?)
}

/// Reads a request. One with a raw `Unknown` value is refused: those name what a device reported
/// and this version does not know, and no front end can ask for them.
pub(super) async fn read_request(from: &mut (impl AsyncRead + Unpin)) -> Result<Request> {
    let value: serde_json::Value = serde_json::from_slice(&read_bytes(from).await?)?;
    if has_unknown(&value) {
        return Err(Error::new(ErrorKind::InvalidData, "a raw device value"));
    }
    Ok(serde_json::from_value(value)?)
}

fn has_unknown(value: &serde_json::Value) -> bool {
    use serde_json::Value;
    match value {
        Value::Object(map) => map.iter().any(|(k, v)| k == "Unknown" || has_unknown(v)),
        Value::Array(list) => list.iter().any(has_unknown),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        /// Damaged requests are refused or read as another request, and never panic (rule D5).
        #[test]
        fn any_bytes_can_be_read(
            at in any::<prop::sample::Index>(),
            put in prop::collection::vec(any::<u8>(), 0..8),
            cut in any::<bool>(),
        ) {
            let call = Call::Set(DeviceId::from_bytes([7; 16]), Setting::EqBands([1; 6]));
            let mut bytes = serde_json::to_vec(&Request { id: 1, call }).unwrap();
            let at = at.index(bytes.len());
            if cut {
                bytes.truncate(at);
            }
            let end = at.saturating_add(put.len()).min(bytes.len());
            bytes.splice(at..end, put);
            let mut message = u32::try_from(bytes.len()).unwrap().to_be_bytes().to_vec();
            message.extend(bytes);
            let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
            let _ = runtime.block_on(read_request(&mut message.as_slice()));
        }
    }
}
