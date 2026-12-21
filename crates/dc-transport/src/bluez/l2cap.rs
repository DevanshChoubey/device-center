//! Connecting an L2CAP channel, and waiting until it is really up.
//!
//! bluer 0.17.4 can report a connect done while the channel is still connecting
//! (<https://github.com/bluez/bluer/issues/163>, open): a fresh socket polls writable, and
//! `connect_priv` (`src/sock.rs`) takes that, with no `SO_ERROR`, for connected. Every send then
//! fails with `ENOTCONN`. A pending socket that is closed is worse: the kernel deletes its channel
//! without telling the device, which completes it, and the next channel gets the same local
//! number, so the device answers on the first and its close takes the second down.
//!
//! Observed by another client on AirPods Pro 3 and Pro 2 USB-C (kernel 7.2.11, 2026-10-29): 13 of
//! 19 connects came back early and were up 133 to 567 ms later
//! (<https://github.com/mstroecker/LinuxPods> at 9b46bf0, `docs/protocol/linux/l2cap.md`). So:
//!
//! - a channel is handed over only once `L2CAP_CONNINFO` reads back;
//! - the connect runs in a task of its own, which the caller's timeout or cancel does not reach. A
//!   channel that comes up with nobody waiting is then closed normally, and the device is told;
//! - while a connect to a device is pending, another is refused with [`TransportError::Timeout`].

use std::collections::BTreeSet;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bluer::Address;
use bluer::l2cap::{SeqPacket, Socket, SocketAddr};
use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep, timeout};

use crate::TransportError;
use crate::redact::sanitize;

/// How often a channel still connecting is looked at.
const POLL: Duration = Duration::from_millis(10);
/// When a connect is given up here. The kernel gives up after 40 s (`L2CAP_CONN_TIMEOUT`) and
/// closes the channel, so this is only for one that never ends.
const LIMIT: Duration = Duration::from_secs(50);
/// How long the reason of a closed channel is waited for; it is there at once.
const REASON: Duration = Duration::from_secs(1);

/// The devices a connect is pending to.
#[derive(Debug, Clone, Default)]
pub(super) struct Pending(Arc<Mutex<BTreeSet<Address>>>);

impl Pending {
    /// Claims `address`, or `None` while a connect to it is pending.
    fn claim(&self, address: Address) -> Option<Claim> {
        let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        pending.insert(address).then(|| Claim {
            pending: self.clone(),
            address,
        })
    }
}

/// One pending connect; dropping it ends the claim.
#[derive(Debug)]
struct Claim {
    pending: Pending,
    address: Address,
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut pending = self
            .pending
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        pending.remove(&self.address);
    }
}

/// Connects from the adapter at `from` to `target`. Dropping the future only stops the wait (see the module documentation).
pub(super) async fn connect(
    runtime: &Handle,
    pending: &Pending,
    from: SocketAddr,
    target: SocketAddr,
) -> Result<SeqPacket, TransportError> {
    run_apart(runtime, pending, target.addr, establish(from, target)).await
}

/// Runs `connecting` in a task of its own, one at a time per `address`.
async fn run_apart<T: Send + 'static>(
    runtime: &Handle,
    pending: &Pending,
    address: Address,
    connecting: impl Future<Output = Result<T, TransportError>> + Send + 'static,
) -> Result<T, TransportError> {
    let claim = pending.claim(address).ok_or(TransportError::Timeout)?;
    let (answer, answered) = oneshot::channel();
    runtime.spawn(async move {
        // With nobody waiting the channel comes back, and is closed before the claim ends.
        drop(answer.send(connecting.await));
        drop(claim);
    });
    // The task ends without an answer only when the runtime shuts down.
    answered.await.unwrap_or(Err(TransportError::Timeout))
}

async fn establish(from: SocketAddr, target: SocketAddr) -> Result<SeqPacket, TransportError> {
    let socket = Socket::new_seq_packet().map_err(|e| os(&e))?;
    socket.bind(from).map_err(|e| os(&e))?;
    let packets = socket.connect(target).await.map_err(|e| os(&e))?;
    match wait_until_up(|| channel(&packets)).await {
        Channel::Up => Ok(packets),
        Channel::Connecting => Err(TransportError::Timeout),
        Channel::Closed => Err(reason(&packets).await),
    }
}

/// Where a channel is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Channel {
    Connecting,
    Up,
    Closed,
}

/// The kernel gives `L2CAP_CONNINFO` only for a connected channel, and a peer address only for one
/// connected or connecting (Linux `net/bluetooth/l2cap_sock.c`).
fn channel(packets: &SeqPacket) -> Channel {
    if packets.as_ref().conn_info().is_ok() {
        Channel::Up
    } else if packets.peer_addr().is_ok() {
        Channel::Connecting
    } else {
        Channel::Closed
    }
}

/// Looks until the channel is up or closed; `Connecting` when neither happened in [`LIMIT`].
async fn wait_until_up(mut look: impl FnMut() -> Channel) -> Channel {
    let start = Instant::now();
    loop {
        let now = look();
        if now != Channel::Connecting || start.elapsed() >= LIMIT {
            return now;
        }
        sleep(POLL).await;
    }
}

/// Why the channel closed: a receive on a closed socket returns its pending error.
async fn reason(packets: &SeqPacket) -> TransportError {
    match timeout(REASON, packets.recv(&mut [0u8; 1])).await {
        Ok(Err(error)) => os(&error),
        Ok(Ok(_)) | Err(_) => {
            TransportError::Os("the channel closed while it was connecting".to_owned())
        }
    }
}

/// `ECONNREFUSED` is the device's refusal (see `is_refused` in the parent module); the kernel's own
/// connect timeout gives it too, but only after 40 s, when nobody waits any more.
fn os(error: &io::Error) -> TransportError {
    if error.kind() == io::ErrorKind::ConnectionRefused {
        return TransportError::ConnectionRefused;
    }
    TransportError::Os(sanitize(&error.to_string()))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    const DEVICE: Address = Address([2, 0, 0, 0, 0, 1]);
    const OTHER: Address = Address([2, 0, 0, 0, 0, 2]);

    // provenance: observed by mstroecker/LinuxPods at 9b46bf0, docs/protocol/linux/l2cap.md "Runs"
    // (AirPods Pro 3 and Pro 2 USB-C, Linux 7.2.11, 2026-10-29): a connect bluer reported done was
    // up only 463 ms later.
    #[tokio::test(start_paused = true)]
    async fn a_channel_still_connecting_is_waited_for() {
        let start = Instant::now();
        let up = wait_until_up(|| {
            if start.elapsed() < Duration::from_millis(463) {
                Channel::Connecting
            } else {
                Channel::Up
            }
        })
        .await;
        assert_eq!(up, Channel::Up);
        assert!(start.elapsed() >= Duration::from_millis(463));
        assert!(start.elapsed() < Duration::from_millis(500));
    }

    #[tokio::test(start_paused = true)]
    async fn a_channel_that_closes_or_never_comes_up_ends_the_wait() {
        let looks = Cell::new(0);
        let closed = wait_until_up(|| {
            looks.set(looks.get() + 1);
            if looks.get() < 3 {
                Channel::Connecting
            } else {
                Channel::Closed
            }
        })
        .await;
        assert_eq!(closed, Channel::Closed);

        let start = Instant::now();
        let never = wait_until_up(|| Channel::Connecting).await;
        assert_eq!(never, Channel::Connecting);
        // Past the kernel's own 40 s.
        assert!(start.elapsed() >= Duration::from_secs(40));
    }

    /// Notes when it is dropped, as a socket is closed.
    struct Socket(Arc<AtomicBool>);

    impl Drop for Socket {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn giving_up_leaves_the_pending_socket_open_and_refuses_a_second() {
        let runtime = Handle::current();
        let pending = Pending::default();
        let closed = Arc::new(AtomicBool::new(false));
        let socket = Socket(Arc::clone(&closed));
        let slow = async move {
            sleep(Duration::from_secs(20)).await;
            Ok(socket)
        };
        let given_up = timeout(
            Duration::from_secs(10),
            run_apart(&runtime, &pending, DEVICE, slow),
        )
        .await;
        assert!(given_up.is_err());
        assert!(!closed.load(Ordering::SeqCst));

        let second = run_apart(&runtime, &pending, DEVICE, async { Ok(()) }).await;
        assert!(matches!(second, Err(TransportError::Timeout)));
        // Another device is not held up.
        let other = run_apart(&runtime, &pending, OTHER, async { Ok(()) }).await;
        assert!(other.is_ok());

        // It came up with nobody waiting: closed, and the device is free again.
        sleep(Duration::from_secs(11)).await;
        assert!(closed.load(Ordering::SeqCst));
        let third = run_apart(&runtime, &pending, DEVICE, async { Ok(()) }).await;
        assert!(third.is_ok());
    }
}
