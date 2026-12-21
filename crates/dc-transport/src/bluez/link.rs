//! The I/O of an open BlueZ link: connecting the RFCOMM profile, and the tasks that move bytes
//! between the socket and the `Link` channels (RFCOMM streams and L2CAP packets). Moved out of
//! `bluez.rs` unchanged.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bluer::Device;
use bluer::Uuid;
use bluer::l2cap::{SeqPacket, Socket, SocketAddr};
use bluer::rfcomm::stream::{OwnedReadHalf, OwnedWriteHalf};
use bluer::rfcomm::{ReqError, Stream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep, sleep_until, timeout, timeout_at};

use super::profiles::Registration;
use super::{
    CONNECT_GRACE, ConnectState, PACKET_MAX, READ_CHUNK, Stage, map_bluer_error, no_stream_error,
};
use crate::TransportError;
use crate::redact::sanitize;

/// How long to wait before asking a busy BlueZ again.
const BUSY_RETRY: Duration = Duration::from_millis(500);
/// How often a connecting L2CAP channel is looked at.
const CHANNEL_POLL: Duration = Duration::from_millis(20);
/// How long the writer may take to shut the stream down at the end of a link.
const CLOSE_LIMIT: Duration = Duration::from_secs(1);

/// Whether BlueZ refused `ConnectProfile` because it is still connecting something else on this
/// device, its audio for example. Nothing was started, so asking again is safe.
///
/// derived-doc: bluez `fc302ab` src/device.c `device_connect_profiles` answers `InProgress`,
/// `br-connection-busy`, before it does anything. Seen on real devices right after they connect:
/// Oppzippy/OpenSCQ30 issues 433 (Liberty 4 NC, BlueZ 5.87) and 462 (R60i NC, BlueZ 5.88), read
/// 2026-12-21.
fn still_connecting(error: &bluer::Error) -> bool {
    error.kind == bluer::ErrorKind::InProgress || error.message.contains("br-connection-busy")
}

/// Makes `call` until its answer is not "busy". `busy` is true while it waits to ask again.
async fn while_busy<F>(mut call: impl FnMut() -> F, busy: &AtomicBool) -> bluer::Result<()>
where
    F: Future<Output = bluer::Result<()>>,
{
    loop {
        match call().await {
            Err(e) if still_connecting(&e) => {
                busy.store(true, Ordering::Relaxed);
                sleep(BUSY_RETRY).await;
                busy.store(false, Ordering::Relaxed);
            }
            answer => return answer,
        }
    }
}

/// Calls `ConnectProfile` and accepts our `NewConnection`, by `deadline`.
///
/// Both run together: bluer answers BlueZ's `NewConnection` only after we accept or reject, and
/// BlueZ holds the `ConnectProfile` reply until then. A BlueZ that is busy until `deadline` is
/// `ProfileBusy`.
pub(super) async fn connect_and_accept(
    device: &Device,
    mut handle: Registration,
    uuid: Uuid,
    deadline: Instant,
) -> Result<(Stream, Registration), TransportError> {
    let conn_err = |e: bluer::Error| map_bluer_error(&e, Stage::Connect);
    let busy = AtomicBool::new(false);
    let connect = while_busy(|| device.connect_profile(&uuid), &busy);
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
                let stream = request.accept().map_err(conn_err)?;
                return Ok((stream, handle));
            }
            () = &mut give_up => {
                return Err(if busy.load(Ordering::Relaxed) {
                    TransportError::ProfileBusy
                } else {
                    no_stream_error(state)
                });
            }
        }
    }
}

/// Runs a link: one task reads, one writes, and this supervisor owns the profile registration.
///
/// The link ends when the device closes the stream, on an I/O error, or when either half of the
/// `Link` is dropped (the reader watches `rx` closing even while blocked, the writer ends when
/// `tx` is dropped). The supervisor then ends both tasks and drops its share of the profile. The
/// stream is shut down explicitly: BlueZ keeps a descriptor of its own for the connection, so
/// closing ours would not end it while another device keeps the profile registered. Further
/// `NewConnection` requests to this link are rejected so BlueZ never waits on them.
pub(super) async fn supervise(
    stream: Stream,
    mut profile: Registration,
    from_host: mpsc::Receiver<Vec<u8>>,
    to_host: mpsc::Sender<Vec<u8>>,
) {
    let (reader, writer) = stream.into_split();
    let mut reading = tokio::spawn(read_loop(reader, to_host));
    let (stop, stopped) = oneshot::channel();
    let mut writing = tokio::spawn(write_loop(writer, from_host, stopped));
    let mut written = false;
    loop {
        tokio::select! {
            _ = &mut reading => break,
            _ = &mut writing => {
                written = true;
                break;
            }
            request = profile.next() => match request {
                Some(request) => request.reject(ReqError::Rejected),
                None => break,
            },
        }
    }
    reading.abort();
    drop(stop);
    if !written && timeout(CLOSE_LIMIT, &mut writing).await.is_err() {
        writing.abort();
    }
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

/// Host to device, until `tx` is dropped, a write fails or `stopped` resolves; then the stream is
/// shut down.
async fn write_loop(
    mut writer: OwnedWriteHalf,
    mut from_host: mpsc::Receiver<Vec<u8>>,
    stopped: oneshot::Receiver<()>,
) {
    let write = async {
        while let Some(chunk) = from_host.recv().await {
            if writer.write_all(&chunk).await.is_err() {
                break;
            }
        }
    };
    tokio::select! {
        () = write => {}
        _ = stopped => {}
    }
    let _ = writer.shutdown().await;
}

/// What the kernel says about an L2CAP channel being connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Channel {
    Connected,
    Connecting,
    Closed,
}

/// Connects an L2CAP channel between the two addresses, by `deadline`.
///
/// bluer can report the connect done while the channel is still connecting, and the first packet
/// then fails with "not connected" (bluez/bluer issue 163, AirPods, bluer 0.17.4, kernel 7.2;
/// issue 167, read 2026-12-21), so the channel's own state is waited for.
pub(super) async fn connect_packets(
    from: SocketAddr,
    to: SocketAddr,
    deadline: Instant,
) -> Result<SeqPacket, TransportError> {
    let io_err = |e: std::io::Error| TransportError::Os(sanitize(&e.to_string()));
    let connect = async {
        let socket = Socket::new_seq_packet().map_err(io_err)?;
        socket.bind(from).map_err(io_err)?;
        let packets = socket.connect(to).await.map_err(io_err)?;
        let open = until_connected(|| {
            // Both read the state: the first works only once connected, the second also while
            // connecting.
            if packets.as_ref().conn_info().is_ok() {
                Channel::Connected
            } else if packets.peer_addr().is_ok() {
                Channel::Connecting
            } else {
                Channel::Closed
            }
        });
        if open.await {
            Ok(packets)
        } else {
            Err(TransportError::Os(
                "the device refused the channel".to_owned(),
            ))
        }
    };
    timeout_at(deadline, connect)
        .await
        .map_err(|_| TransportError::Timeout)?
}

/// Waits while the channel is connecting; whether it connected.
async fn until_connected(mut state: impl FnMut() -> Channel) -> bool {
    loop {
        match state() {
            Channel::Connected => return true,
            Channel::Closed => return false,
            Channel::Connecting => sleep(CHANNEL_POLL).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use bluer::{Error, ErrorKind};

    use super::*;

    fn refused(kind: ErrorKind, message: &str) -> bluer::Result<()> {
        Err(Error {
            kind,
            message: message.to_owned(),
        })
    }

    #[tokio::test(start_paused = true)]
    async fn a_busy_bluez_is_asked_again_until_it_answers() {
        // provenance: observed by the reporters of Oppzippy/OpenSCQ30 issues 433 and 462 (error
        // name and message; see `still_connecting`). The waits are defined here.
        let start = Instant::now();
        let calls = Cell::new(0);
        let busy = AtomicBool::new(false);
        let answer = while_busy(
            || {
                calls.set(calls.get() + 1);
                let n = calls.get();
                async move {
                    if n < 3 {
                        refused(ErrorKind::InProgress, "br-connection-busy")
                    } else {
                        Ok(())
                    }
                }
            },
            &busy,
        )
        .await;
        assert!(answer.is_ok());
        assert_eq!(calls.get(), 3);
        assert_eq!(start.elapsed(), BUSY_RETRY * 2);
        assert!(!busy.load(Ordering::Relaxed));
    }

    #[tokio::test(start_paused = true)]
    async fn a_bluez_that_stays_busy_is_known_as_busy_at_the_deadline() {
        let busy = AtomicBool::new(false);
        let call = while_busy(
            || async { refused(ErrorKind::InProgress, "br-connection-busy") },
            &busy,
        );
        assert!(timeout(BUSY_RETRY * 5 / 2, call).await.is_err());
        assert!(busy.load(Ordering::Relaxed));
    }

    #[tokio::test(start_paused = true)]
    async fn any_other_answer_is_not_asked_again() {
        let calls = Cell::new(0);
        let answer = while_busy(
            || {
                calls.set(calls.get() + 1);
                async { refused(ErrorKind::Failed, "br-connection-refused") }
            },
            &AtomicBool::new(false),
        )
        .await;
        assert!(answer.is_err());
        assert_eq!(calls.get(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_channel_reported_connected_too_early_is_waited_for() {
        // Behaviour of bluez/bluer issue 163 (see `connect_packets`): connect answered while the
        // channel was still connecting.
        let mut states = [Channel::Connecting, Channel::Connecting, Channel::Connected].into_iter();
        let start = Instant::now();
        assert!(until_connected(|| states.next().unwrap()).await);
        assert_eq!(start.elapsed(), CHANNEL_POLL * 2);
        let mut states = [Channel::Connecting, Channel::Closed].into_iter();
        assert!(!until_connected(|| states.next().unwrap()).await);
    }
}
