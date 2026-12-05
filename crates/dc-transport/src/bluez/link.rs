//! The I/O of an open BlueZ link: connecting the RFCOMM profile, and the tasks that move bytes
//! between the socket and the `Link` channels (RFCOMM streams and L2CAP packets). Moved out of
//! `bluez.rs` unchanged.

use std::sync::Arc;

use bluer::Device;
use bluer::Uuid;
use bluer::l2cap::SeqPacket;
use bluer::rfcomm::stream::{OwnedReadHalf, OwnedWriteHalf};
use bluer::rfcomm::{ProfileHandle, ReqError, Stream};
use futures_util::stream::StreamExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};

use super::{
    CONNECT_GRACE, ConnectState, PACKET_MAX, READ_CHUNK, Stage, map_bluer_error, no_stream_error,
};
use crate::TransportError;

/// Calls `ConnectProfile` and accepts our `NewConnection`, by `deadline`.
///
/// Both run together: bluer answers BlueZ's `NewConnection` only after we accept or reject, and
/// BlueZ holds the `ConnectProfile` reply until then. Requests for other devices are rejected.
pub(super) async fn connect_and_accept(
    device: &Device,
    mut handle: ProfileHandle,
    uuid: Uuid,
    deadline: Instant,
) -> Result<(Stream, ProfileHandle), TransportError> {
    let address = device.address();
    let conn_err = |e: bluer::Error| map_bluer_error(&e, Stage::Connect);
    let connect = device.connect_profile(&uuid);
    tokio::pin!(connect);
    let mut state = ConnectState::Pending;
    let give_up = sleep_until(deadline);
    tokio::pin!(give_up);
    loop {
        tokio::select! {
            result = &mut connect, if state == ConnectState::Pending => {
                result.map_err(conn_err)?;
                state = ConnectState::Succeeded;
                // Our request, if any, is already queued; allow a short grace for ordering.
                let grace = Instant::now().checked_add(CONNECT_GRACE).unwrap_or(deadline);
                give_up.as_mut().reset(grace.min(deadline));
            }
            request = handle.next() => {
                let Some(request) = request else {
                    return Err(TransportError::Os("BlueZ released the profile".to_owned()));
                };
                if request.device() != address {
                    request.reject(ReqError::Rejected);
                    continue;
                }
                let stream = request.accept().map_err(conn_err)?;
                return Ok((stream, handle));
            }
            () = &mut give_up => return Err(no_stream_error(state)),
        }
    }
}

/// Runs a link: one task reads, one writes, and this supervisor owns the profile registration.
///
/// The link ends when the device closes the stream, on an I/O error, or when either half of the
/// `Link` is dropped (the reader watches `rx` closing even while blocked, the writer ends when
/// `tx` is dropped). The supervisor then aborts both tasks, which drops the socket halves, and
/// drops the profile, which unregisters it. Further `NewConnection` requests to this profile are
/// rejected so BlueZ never waits on them.
pub(super) async fn supervise(
    stream: Stream,
    mut profile: ProfileHandle,
    from_host: mpsc::Receiver<Vec<u8>>,
    to_host: mpsc::Sender<Vec<u8>>,
) {
    let (reader, writer) = stream.into_split();
    let mut reading = tokio::spawn(read_loop(reader, to_host));
    let mut writing = tokio::spawn(write_loop(writer, from_host));
    loop {
        tokio::select! {
            _ = &mut reading => break,
            _ = &mut writing => break,
            request = profile.next() => match request {
                Some(request) => request.reject(ReqError::Rejected),
                None => break,
            },
        }
    }
    reading.abort();
    writing.abort();
    drop(profile);
}

/// Device to host: chunks of up to [`READ_CHUNK`] bytes, until EOF, an error or `rx` closing.
async fn read_loop(mut reader: OwnedReadHalf, to_host: mpsc::Sender<Vec<u8>>) {
    let mut buf = [0u8; READ_CHUNK];
    loop {
        tokio::select! {
            () = to_host.closed() => break,
            read = reader.read(&mut buf) => {
                let Ok(n) = read else { break };
                let Some(chunk) = buf.get(..n).filter(|c| !c.is_empty()) else { break };
                // Fails as soon as `rx` is dropped, even while the queue is full.
                if to_host.send(chunk.to_vec()).await.is_err() {
                    break;
                }
            }
        }
    }
}

/// Runs an L2CAP link: one task receives, one sends, each chunk one packet. It ends as
/// [`supervise`] does, and dropping both tasks closes the channel.
pub(super) async fn supervise_packets(
    packets: Arc<SeqPacket>,
    from_host: mpsc::Receiver<Vec<u8>>,
    to_host: mpsc::Sender<Vec<u8>>,
) {
    let mut receiving = tokio::spawn(receive_packets(Arc::clone(&packets), to_host));
    let mut sending = tokio::spawn(send_packets(packets, from_host));
    tokio::select! {
        _ = &mut receiving => {}
        _ = &mut sending => {}
    }
    receiving.abort();
    sending.abort();
}

/// Device to host: one packet per chunk, until the channel closes, an error or `rx` closing.
async fn receive_packets(packets: Arc<SeqPacket>, to_host: mpsc::Sender<Vec<u8>>) {
    let mut buf = vec![0u8; PACKET_MAX];
    loop {
        tokio::select! {
            () = to_host.closed() => break,
            received = packets.recv(&mut buf) => {
                let Ok(n) = received else { break };
                let Some(packet) = buf.get(..n).filter(|p| !p.is_empty()) else { break };
                if to_host.send(packet.to_vec()).await.is_err() {
                    break;
                }
            }
        }
    }
}

/// Host to device: each chunk is sent as one packet, until `tx` is dropped or a send fails.
async fn send_packets(packets: Arc<SeqPacket>, mut from_host: mpsc::Receiver<Vec<u8>>) {
    while let Some(chunk) = from_host.recv().await {
        if packets.send(&chunk).await.is_err() {
            break;
        }
    }
}

/// Host to device, until `tx` is dropped or a write fails.
async fn write_loop(mut writer: OwnedWriteHalf, mut from_host: mpsc::Receiver<Vec<u8>>) {
    while let Some(chunk) = from_host.recv().await {
        if writer.write_all(&chunk).await.is_err() {
            break;
        }
    }
    let _ = writer.shutdown().await;
}
