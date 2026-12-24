//! The I/O of an open BlueZ link: connecting the RFCOMM profile, and the tasks that move bytes
//! between the socket and the `Link` channels (RFCOMM streams and L2CAP packets). Moved out of
//! `bluez.rs` unchanged.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bluer::Device;
use bluer::Uuid;
use bluer::l2cap::SeqPacket;
use bluer::rfcomm::stream::{OwnedReadHalf, OwnedWriteHalf};
use bluer::rfcomm::{ReqError, Stream};
use dc_core::steps::{LinkEnd, LinkNotes, LinkStep, SystemCall, SystemCode};
use futures_util::FutureExt as _;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep, sleep_until, timeout};

use super::profiles::Registration;
use super::{
    CONNECT_GRACE, ConnectState, PACKET_MAX, READ_CHUNK, Stage, map_bluer_error, no_stream_error,
};
use crate::TransportError;

/// How long to wait before asking a busy BlueZ again.
const BUSY_RETRY: Duration = Duration::from_millis(500);
/// How long shutting the stream down may take before nobody waits for it any more.
const CLOSE_LIMIT: Duration = Duration::from_secs(1);

/// Tells `notes` the number of an I/O error.
fn failed(notes: &LinkNotes, call: SystemCall, error: &std::io::Error) {
    if let Some(number) = error.raw_os_error() {
        let code = SystemCode::Number(i64::from(number));
        notes.note(LinkStep::Status { call, code });
    }
}

/// The messages BlueZ answers a failed connect with.
///
/// derived-doc: bluez `fc302ab` src/error.h, the `ERR_BREDR_CONN_*` texts.
const BLUEZ_MESSAGES: [&str; 20] = [
    "br-connection-already-connected",
    "br-connection-page-timeout",
    "br-connection-profile-unavailable",
    "br-connection-sdp-search",
    "br-connection-create-socket",
    "br-connection-invalid-argument",
    "br-connection-adapter-not-powered",
    "br-connection-not-supported",
    "br-connection-bad-socket",
    "br-connection-memory-allocation",
    "br-connection-busy",
    "br-connection-concurrent-connection-limit",
    "br-connection-timeout",
    "br-connection-refused",
    "br-connection-aborted-by-remote",
    "br-connection-aborted-by-local",
    "br-connection-lmp-protocol-error",
    "br-connection-canceled",
    "br-connection-key-missing",
    "br-connection-unknown",
];

/// BlueZ's answer as one of its known messages. Any other text can hold a device's path, so it is
/// only "another BlueZ error" (rule D7).
fn code_of(error: &bluer::Error) -> SystemCode {
    let known = BLUEZ_MESSAGES.iter().find(|m| error.message.contains(**m));
    SystemCode::Named(known.copied().unwrap_or("another BlueZ error"))
}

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
    notes: &LinkNotes,
) -> Result<(Stream, Registration), TransportError> {
    let conn_err = |e: bluer::Error| {
        let (call, code) = (SystemCall::Open, code_of(&e));
        notes.note(LinkStep::Status { call, code });
        map_bluer_error(&e, Stage::Connect)
    };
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
    notes: LinkNotes,
) {
    let (reader, writer) = stream.into_split();
    let mut reading = tokio::spawn(read_loop(Quiet::new(reader), to_host, notes.clone()));
    let (stop, stopped) = oneshot::channel();
    let mut writing = tokio::spawn(write_loop(writer, from_host, stopped, notes));
    let mut read = false;
    let mut written = None;
    loop {
        tokio::select! {
            _ = &mut reading => {
                read = true;
                break;
            }
            writer = &mut writing => {
                written = Some(writer);
                break;
            }
            request = profile.next() => match request {
                Some(request) => request.reject(ReqError::Rejected),
                None => break,
            },
        }
    }
    // The reader goes first, so that the writer's half is the last to hold the socket and the
    // shutdown and the close both happen in `bounded`.
    if !read {
        reading.abort();
        let _ = reading.await;
    }
    drop(stop);
    let writer = match written {
        Some(writer) => writer,
        None => writing.await,
    };
    if let Ok(mut writer) = writer {
        bounded(move || {
            let _ = writer.shutdown().now_or_never();
        })
        .await;
    }
    drop(profile);
}

/// A read half that can be given up without shutting the socket down.
trait Forget {
    fn forget(self);
}

impl Forget for OwnedReadHalf {
    fn forget(self) {
        Self::forget(self);
    }
}

/// A read half that never shuts the socket down, however its task ends.
///
/// Dropped as it is, bluer's half calls `shutdown` where it is dropped, on a worker of the runtime,
/// and for RFCOMM any shutdown closes the whole channel and can block for good (see [`bounded`]).
/// derived-doc: bluer 0.17.4 `src/stream_util.rs` `OwnedReadHalf`; Linux net/bluetooth/rfcomm/sock.c
/// `rfcomm_sock_shutdown`.
struct Quiet<R: Forget>(Option<R>);

impl<R: Forget> Quiet<R> {
    fn new(reader: R) -> Self {
        Self(Some(reader))
    }
}

impl<R: Forget> Drop for Quiet<R> {
    fn drop(&mut self) {
        if let Some(reader) = self.0.take() {
            reader.forget();
        }
    }
}

/// Device to host: chunks of up to [`READ_CHUNK`] bytes, until EOF, an error or `rx` closing.
async fn read_loop<R>(mut half: Quiet<R>, to_host: mpsc::Sender<Vec<u8>>, notes: LinkNotes)
where
    R: AsyncRead + Forget + Unpin,
{
    let Some(reader) = half.0.as_mut() else {
        return;
    };
    let mut buf = [0u8; READ_CHUNK];
    loop {
        tokio::select! {
            () = to_host.closed() => break,
            read = reader.read(&mut buf) => {
                let n = match read {
                    Ok(n) => n,
                    Err(e) => {
                        failed(&notes, SystemCall::Read, &e);
                        notes.note(LinkStep::Ended(LinkEnd::ReadFailed));
                        break;
                    }
                };
                let Some(chunk) = buf.get(..n).filter(|c| !c.is_empty()) else {
                    notes.note(LinkStep::Ended(LinkEnd::ByDevice));
                    break;
                };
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

/// Host to device, until `tx` is dropped, a write fails or `stopped` resolves. Gives the half
/// back, to be shut down (see [`bounded`]).
async fn write_loop(
    mut writer: OwnedWriteHalf,
    mut from_host: mpsc::Receiver<Vec<u8>>,
    stopped: oneshot::Receiver<()>,
    notes: LinkNotes,
) -> OwnedWriteHalf {
    let write = async {
        while let Some(chunk) = from_host.recv().await {
            if let Err(e) = writer.write_all(&chunk).await {
                failed(&notes, SystemCall::Write, &e);
                notes.note(LinkStep::Ended(LinkEnd::WriteFailed));
                break;
            }
        }
    };
    tokio::select! {
        () = write => {}
        _ = stopped => {}
    }
    writer
}

/// Runs `close` on a thread of its own and waits [`CLOSE_LIMIT`] for it.
///
/// The kernel's `shutdown` of an RFCOMM socket can block for good on a wedged link
/// (maniacx/BudsLink issue 95, Realme Buds Air 7, BlueZ 5.72, read 2026-12-21). On a worker of
/// the runtime it would take the device manager with it, and no timeout ends it there.
async fn bounded(close: impl FnOnce() + Send + 'static) {
    let _ = timeout(CLOSE_LIMIT, tokio::task::spawn_blocking(close)).await;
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

    /// A read half that says how it was given up.
    struct Fake(Option<std::sync::mpsc::Sender<&'static str>>);

    impl tokio::io::AsyncRead for Fake {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            _: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Pending
        }
    }

    impl Forget for Fake {
        fn forget(mut self) {
            let _ = self.0.take().unwrap().send("forgotten");
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            if let Some(tx) = self.0.take() {
                let _ = tx.send("shut down");
            }
        }
    }

    // provenance: derived-doc, bluer 0.17.4 src/stream_util.rs `OwnedReadHalf` (dropped it shuts the
    // socket down, `forget` does not) and Linux net/bluetooth/rfcomm/sock.c `rfcomm_sock_shutdown`
    // (any shutdown closes the channel, and can block).
    #[tokio::test]
    async fn a_reader_that_ends_or_is_stopped_never_shuts_the_socket_down() {
        // Stopped while it waits for bytes.
        let (tx, given_up) = std::sync::mpsc::channel();
        let (to_host, _rx) = mpsc::channel(1);
        let reading = tokio::spawn(read_loop(
            Quiet::new(Fake(Some(tx))),
            to_host,
            LinkNotes::none(),
        ));
        tokio::task::yield_now().await;
        reading.abort();
        assert!(reading.await.is_err());
        assert_eq!(given_up.recv(), Ok("forgotten"));

        // Ended because nobody reads the link any more.
        let (tx, given_up) = std::sync::mpsc::channel();
        let (to_host, rx) = mpsc::channel(1);
        drop(rx);
        read_loop(Quiet::new(Fake(Some(tx))), to_host, LinkNotes::none()).await;
        assert_eq!(given_up.recv(), Ok("forgotten"));
    }

    #[tokio::test]
    async fn a_shutdown_that_never_returns_holds_nothing_up() {
        // Behaviour defined here (see `bounded`). Real time: a blocking thread stops the paused
        // clock.
        let (release, stuck) = std::sync::mpsc::channel::<()>();
        let start = std::time::Instant::now();
        bounded(move || {
            let _ = stuck.recv_timeout(Duration::from_secs(20));
        })
        .await;
        assert!(start.elapsed() < Duration::from_secs(10));
        drop(release);
    }
}
