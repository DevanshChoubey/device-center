//! Replays a fixture as a [`Transport`](crate::Transport).
//!
//! Behaviour, as defined here:
//! - `open` starts a fresh link that replays the fixture from the start, timed (tokio time, so
//!   `start_paused` works) from the moment `open` returns. Earlier links stay independent.
//! - `in` lines are delivered in file order once their time has come **and** every `out` line
//!   before them in the file has been written (lockstep): a reply never arrives before its
//!   request. `out` lines carry no deadline; they are matched in order whenever written.
//! - Each chunk written is compared exactly with the next `out` line. A mismatch (including any
//!   write after the `out` lines run out) records a message and closes the link.
//! - `disconnect_at(ms)` applies per link, measured from that link's `open`. A second `open`
//!   afterwards works and replays again.
//! - Events: every `events()` call returns a fresh bounded subscriber (capacity 16) that sees
//!   later events only. `Connected` is sent on `open`, `Disconnected` whenever a link ends for any
//!   reason (disconnect time, mismatch, `Link` dropped). A subscriber whose queue is full misses
//!   events rather than blocking the transport.
//! - The fixture ending does not close the link; it idles until dropped or disconnected.
//! - Each link's loop is `biased`: when several things are due at once, the disconnect time wins,
//!   then the device going away ([`RecordedTransport::set_connected`]), then a write from the
//!   host, then the next `in` delivery. Ties are deterministic.
//! - "Connected per the OS" is separate from the link: `disconnect_at` drops only the byte link
//!   and the device stays connected (`paired_devices` says `connected: true`, `open` works
//!   again), as when the control channel drops while audio stays up. `set_connected(false)` models
//!   the device going away: open links close, `paired_devices` says `connected: false` and `open`
//!   fails with [`TransportError::NotConnected`] until `set_connected(true)`.
//! - `forget` unpairs the device: the first call for its address succeeds, drops every open link
//!   (as BlueZ disconnects a removed device), emits [`TransportEvent::Changed`], and from then on
//!   `paired_devices` is empty and `open` and `forget` fail with [`TransportError::NotPaired`].
//!   [`RecordedTransport::forgets`] counts the successful calls.
//! - `connect` and `disconnect` do what the OS would: they set "connected per the OS" as
//!   `set_connected` does, and emit `Connected` or `Disconnected`.
//! - State is shared behind a `std::sync::Mutex` that is never held across an `.await`; clones
//!   share it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};

use crate::fixture::hex;
use crate::{
    BoxFuture, BtAddr, Dir, Fixture, FixtureLine, Link, LinkProfile, PairedDevice, Transport,
    TransportError, TransportEvent,
};

const CHANNEL_CAPACITY: usize = 16;

#[derive(Debug, Default)]
struct Shared {
    mismatches: Vec<String>,
    /// Set once the device was forgotten (unpaired).
    forgotten: bool,
    /// How many forgets succeeded.
    forgets: usize,
    subscribers: Vec<mpsc::Sender<TransportEvent>>,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn emit(shared: &Mutex<Shared>, event: TransportEvent) {
    let mut state = lock(shared);
    state
        .subscribers
        .retain(|s| !matches!(s.try_send(event), Err(mpsc::error::TrySendError::Closed(_))));
}

/// A [`Transport`] that replays a recorded [`Fixture`] for one paired device.
///
/// Cheap to clone; clones share the recorded mismatches and event subscribers. See the module
/// documentation for the replay rules.
#[derive(Debug, Clone)]
pub struct RecordedTransport {
    device: PairedDevice,
    fixture: Arc<Fixture>,
    disconnect_ms: Option<u64>,
    busy: bool,
    shared: Arc<Mutex<Shared>>,
    /// Whether the OS reports the device as connected; shared by clones.
    connected: Arc<watch::Sender<bool>>,
}

impl RecordedTransport {
    /// A transport for `device` that replays `fixture` on every `open`.
    #[must_use]
    pub fn new(device: PairedDevice, fixture: Fixture) -> Self {
        Self {
            device,
            fixture: Arc::new(fixture),
            disconnect_ms: None,
            busy: false,
            shared: Arc::new(Mutex::new(Shared::default())),
            connected: Arc::new(watch::Sender::new(true)),
        }
    }

    /// Sets whether the OS reports the device as connected (it starts connected). `false` closes
    /// every open link, and `open` fails with [`TransportError::NotConnected`] until it is set
    /// back to `true`. Affects every clone.
    pub fn set_connected(&self, connected: bool) {
        self.connected.send_replace(connected);
    }

    fn os_link(&self, addr: BtAddr, connected: bool) -> Result<(), TransportError> {
        if addr != self.device.addr || lock(&self.shared).forgotten {
            return Err(TransportError::NotPaired);
        }
        self.set_connected(connected);
        Ok(())
    }

    /// Reports [`TransportEvent::Adapter`]: something about the adapter changed, and the devices are to be listed again.
    pub fn adapter_changed(&self) {
        emit(&self.shared, TransportEvent::Adapter);
    }

    /// Drops each link `ms` milliseconds after that link was opened.
    #[must_use]
    pub fn disconnect_at(mut self, ms: u64) -> Self {
        self.disconnect_ms = Some(ms);
        self
    }

    /// Makes `open` fail with [`TransportError::ProfileBusy`].
    #[must_use]
    pub fn busy(mut self) -> Self {
        self.busy = true;
        self
    }

    /// How many `forget` calls succeeded, across every clone.
    #[must_use]
    pub fn forgets(&self) -> usize {
        lock(&self.shared).forgets
    }

    /// Messages for every write that did not match the fixture, across all links.
    #[must_use]
    pub fn mismatches(&self) -> Vec<String> {
        lock(&self.shared).mismatches.clone()
    }
}

impl Transport for RecordedTransport {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            if lock(&self.shared).forgotten {
                return Ok(Vec::new());
            }
            let mut device = self.device.clone();
            device.connected = *self.connected.borrow();
            Ok(vec![device])
        })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            // Every kind replays the same fixture: one recorded chunk is one read (a packet, or a
            // GATT notification).
            let (LinkProfile::Rfcomm { .. }
            | LinkProfile::L2cap { .. }
            | LinkProfile::Gatt { .. }
            | LinkProfile::GattNamed { .. }) = profile;
            if self.busy {
                return Err(TransportError::ProfileBusy);
            }
            if addr != self.device.addr || lock(&self.shared).forgotten {
                return Err(TransportError::NotPaired);
            }
            if !*self.connected.borrow() {
                return Err(TransportError::NotConnected);
            }
            let (to_host, rx) = mpsc::channel(CHANNEL_CAPACITY);
            let (tx, from_host) = mpsc::channel(CHANNEL_CAPACITY);
            let start = Instant::now();
            let replay = Replay {
                fixture: Arc::clone(&self.fixture),
                shared: Arc::clone(&self.shared),
                addr,
                start,
                connected: self.connected.subscribe(),
                deadline: self
                    .disconnect_ms
                    .and_then(|ms| start.checked_add(Duration::from_millis(ms))),
            };
            emit(&self.shared, TransportEvent::Connected(addr));
            tokio::spawn(replay.run(from_host, to_host));
            Ok(Link { rx, tx })
        })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            {
                let mut state = lock(&self.shared);
                if addr != self.device.addr || state.forgotten {
                    return Err(TransportError::NotPaired);
                }
                state.forgotten = true;
                state.forgets = state.forgets.saturating_add(1);
            }
            // A removed device is disconnected too; open links end and say so.
            self.set_connected(false);
            emit(&self.shared, TransportEvent::Changed(addr));
            Ok(())
        })
    }

    fn connect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            self.os_link(addr, true)?;
            emit(&self.shared, TransportEvent::Connected(addr));
            Ok(())
        })
    }

    fn disconnect(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            self.os_link(addr, false)?;
            emit(&self.shared, TransportEvent::Disconnected(addr));
            Ok(())
        })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(CHANNEL_CAPACITY);
        lock(&self.shared).subscribers.push(tx);
        rx
    }
}

struct Replay {
    fixture: Arc<Fixture>,
    shared: Arc<Mutex<Shared>>,
    addr: BtAddr,
    start: Instant,
    connected: watch::Receiver<bool>,
    deadline: Option<Instant>,
}

/// Index of the first line at or after `from` going in direction `dir`.
fn next_of(lines: &[FixtureLine], from: usize, dir: Dir) -> Option<usize> {
    lines
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, l)| l.dir == dir)
        .map(|(i, _)| i)
}

impl Replay {
    async fn run(self, mut writes: mpsc::Receiver<Vec<u8>>, deliver: mpsc::Sender<Vec<u8>>) {
        let lines = &self.fixture.lines;
        let (mut next_in, mut next_out, mut write_no) = (0usize, 0usize, 0usize);
        // Never reached when `deadline` is None: the branch below is guarded.
        let deadline = self.deadline.unwrap_or(self.start);
        let mut connected = self.connected.clone();
        loop {
            let out_idx = next_of(lines, next_out, Dir::Out);
            let ready = next_of(lines, next_in, Dir::In)
                .filter(|i| out_idx.is_none_or(|o| o > *i))
                .and_then(|i| lines.get(i).map(|l| (i, l)));
            let (ready_idx, ready_line) = match ready {
                Some((i, l)) => (i, Some(l)),
                None => (0, None),
            };
            let due = ready_line.map_or(self.start, |l| {
                self.start
                    .checked_add(Duration::from_millis(l.at_ms))
                    .unwrap_or(self.start)
            });
            tokio::select! {
                biased;
                () = sleep_until(deadline), if self.deadline.is_some() => break,
                _ = connected.wait_for(|c| !*c) => break,
                chunk = writes.recv() => {
                    let Some(chunk) = chunk else { break };
                    write_no = write_no.saturating_add(1);
                    let expected = out_idx.and_then(|i| lines.get(i));
                    if expected.is_some_and(|l| l.bytes == chunk) {
                        next_out = out_idx.map_or(next_out, |i| i.saturating_add(1));
                    } else {
                        self.record_mismatch(write_no, expected, &chunk);
                        break;
                    }
                }
                sent = async {
                    sleep_until(due).await;
                    match ready_line {
                        Some(l) => deliver.send(l.bytes.clone()).await.is_ok(),
                        None => false,
                    }
                }, if ready_line.is_some() => {
                    if !sent { break }
                    next_in = ready_idx.saturating_add(1);
                }
            }
        }
        drop(deliver);
        emit(&self.shared, TransportEvent::Disconnected(self.addr));
    }

    fn record_mismatch(&self, write_no: usize, expected: Option<&FixtureLine>, got: &[u8]) {
        let message = match expected {
            Some(l) => format!(
                "write #{write_no} did not match the next out line: expected `{}`, got `{}`",
                hex(&l.bytes),
                hex(got)
            ),
            None => format!(
                "write #{write_no} came after the fixture's out lines were exhausted: got `{}`",
                hex(got)
            ),
        };
        lock(&self.shared).mismatches.push(message);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use dc_protocol::model::{SONY_V1_UUID, Uuid128};
    use tokio::sync::mpsc::error::TryRecvError;
    use tokio::time::{Instant, sleep};

    use super::*;
    use crate::{BtAddr, LinkProfile, Transport, TransportError, TransportEvent, parse};

    const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
    const PROFILE: LinkProfile = LinkProfile::Rfcomm {
        service: SONY_V1_UUID,
    };

    fn device() -> crate::PairedDevice {
        crate::PairedDevice {
            addr: ADDR,
            name: Some("Studio Cans".to_owned()),
            modalias: None,
            uuids: vec![SONY_V1_UUID],
            connected: true,
            identity_known: true,
        }
    }

    fn transport(text: &str) -> RecordedTransport {
        RecordedTransport::new(device(), parse(text).unwrap())
    }

    #[tokio::test(start_paused = true)]
    async fn forget_removes_device() {
        // our rule A5: forgetting unpairs the device, as BlueZ `Adapter1.RemoveDevice` does
        // (bluer 0.17.4 src/adapter.rs `remove_device`: "will remove also the pairing information"
        // and disconnect it); the model of that here is an unpaired, disconnected device.
        let t = transport("");
        let mut events = t.events();
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        assert_eq!(events.recv().await, Some(TransportEvent::Connected(ADDR)));
        assert_eq!(
            t.forget(BtAddr([9; 6])).await,
            Err(TransportError::NotPaired)
        );
        assert_eq!(t.forgets(), 0);
        assert_eq!(t.forget(ADDR).await, Ok(()));
        assert_eq!(t.forgets(), 1);
        assert_eq!(t.paired_devices().await.unwrap(), Vec::new());
        assert_eq!(link.rx.recv().await, None);
        // The link ending and the listing changing arrive in either order.
        let mut seen = vec![events.recv().await, events.recv().await];
        seen.sort_by_key(|e| matches!(e, Some(TransportEvent::Changed(_))));
        assert_eq!(
            seen,
            vec![
                Some(TransportEvent::Disconnected(ADDR)),
                Some(TransportEvent::Changed(ADDR))
            ]
        );
        assert!(matches!(
            t.open(ADDR, PROFILE).await,
            Err(TransportError::NotPaired)
        ));
        assert_eq!(t.forget(ADDR).await, Err(TransportError::NotPaired));
        assert_eq!(t.forgets(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn connect_and_disconnect_move_the_os_link_and_say_so() {
        // our rule A5: the event is what confirms; the model of `Device1.Connect`/`Disconnect`.
        let t = transport("");
        let mut events = t.events();
        assert_eq!(t.disconnect(ADDR).await, Ok(()));
        assert_eq!(
            events.recv().await,
            Some(TransportEvent::Disconnected(ADDR))
        );
        assert!(!t.paired_devices().await.unwrap()[0].connected);
        assert_eq!(t.connect(ADDR).await, Ok(()));
        assert_eq!(events.recv().await, Some(TransportEvent::Connected(ADDR)));
        assert!(t.paired_devices().await.unwrap()[0].connected);
        let other = BtAddr([9; 6]);
        assert_eq!(t.connect(other).await, Err(TransportError::NotPaired));
        assert_eq!(t.disconnect(other).await, Err(TransportError::NotPaired));
    }

    #[tokio::test(start_paused = true)]
    async fn replays_in_lines_on_time_and_checks_out() {
        let t = transport("0 out 3e 0c 00\n120 in 3e 01 3c\n");
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        let opened = Instant::now();
        link.tx.send(vec![0x3e, 0x0c, 0x00]).await.unwrap();
        assert_eq!(link.rx.recv().await, Some(vec![0x3e, 0x01, 0x3c]));
        assert!(opened.elapsed() >= Duration::from_millis(120));
        assert_eq!(t.mismatches(), Vec::<String>::new());
    }

    #[tokio::test(start_paused = true)]
    async fn an_l2cap_link_replays_each_line_as_one_packet() {
        let t = transport("0 out 01 02\n10 in 03\n10 in 04 05\n");
        let mut link = t
            .open(ADDR, LinkProfile::L2cap { psm: 0x1001 })
            .await
            .unwrap();
        link.tx.send(vec![0x01, 0x02]).await.unwrap();
        assert_eq!(link.rx.recv().await, Some(vec![0x03]));
        assert_eq!(link.rx.recv().await, Some(vec![0x04, 0x05]));
        assert_eq!(t.mismatches(), Vec::<String>::new());
    }

    #[tokio::test(start_paused = true)]
    async fn a_gatt_link_replays_each_line_as_one_notification() {
        let t = transport("0 out 01 02\n10 in 03\n10 in 04 05\n");
        let profile = LinkProfile::Gatt {
            claim: dc_protocol::address::AddressClaim::Starts(0x07E0),
            service: None,
            notify: Uuid128([1; 16]),
            write: Uuid128([2; 16]),
            asides: &[],
            discover: true,
        };
        let mut link = t.open(ADDR, profile).await.unwrap();
        link.tx.send(vec![0x01, 0x02]).await.unwrap();
        assert_eq!(link.rx.recv().await, Some(vec![0x03]));
        assert_eq!(link.rx.recv().await, Some(vec![0x04, 0x05]));
        assert_eq!(t.mismatches(), Vec::<String>::new());
    }

    #[tokio::test(start_paused = true)]
    async fn in_line_waits_for_preceding_out_lines() {
        let t = transport("0 out 01\n10 in 02\n");
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        sleep(Duration::from_millis(50)).await;
        assert_eq!(link.rx.try_recv().unwrap_err(), TryRecvError::Empty);
        link.tx.send(vec![0x01]).await.unwrap();
        assert_eq!(link.rx.recv().await, Some(vec![0x02]));
    }

    #[tokio::test(start_paused = true)]
    async fn wrong_write_is_recorded_and_closes() {
        let t = transport("0 out 01 02\n5 in 09\n");
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        link.tx.send(vec![0x01, 0x03]).await.unwrap();
        assert_eq!(link.rx.recv().await, None);
        let m = t.mismatches();
        assert_eq!(m.len(), 1);
        assert!(m[0].contains("01 02") && m[0].contains("01 03"), "{}", m[0]);
    }

    #[tokio::test(start_paused = true)]
    async fn extra_write_after_fixture_is_a_mismatch() {
        let t = transport("0 out 01\n");
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        link.tx.send(vec![0x01]).await.unwrap();
        link.tx.send(vec![0x02]).await.unwrap();
        assert_eq!(link.rx.recv().await, None);
        assert_eq!(t.mismatches().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn disconnect_at_closes_link_and_emits_event() {
        let t = transport("50 in 01\n").disconnect_at(100);
        let mut events = t.events();
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        assert_eq!(link.rx.recv().await, Some(vec![0x01]));
        assert_eq!(link.rx.recv().await, None);
        assert_eq!(events.recv().await, Some(TransportEvent::Connected(ADDR)));
        assert_eq!(
            events.recv().await,
            Some(TransportEvent::Disconnected(ADDR))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn reopen_after_disconnect_replays_from_start() {
        let t = transport("10 in 07\n").disconnect_at(100);
        for _ in 0..2 {
            let mut link = t.open(ADDR, PROFILE).await.unwrap();
            assert_eq!(link.rx.recv().await, Some(vec![0x07]));
            assert_eq!(link.rx.recv().await, None);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn clones_share_state_and_events_are_per_subscriber() {
        let t = transport("0 out 01\n");
        let observer = t.clone();
        let (mut a, mut b) = (t.events(), t.events());
        let shared: Arc<dyn Transport> = Arc::new(t);
        let mut link = shared.open(ADDR, PROFILE).await.unwrap();
        link.tx.send(vec![0x09]).await.unwrap();
        assert_eq!(link.rx.recv().await, None);
        assert_eq!(observer.mismatches().len(), 1);
        assert_eq!(a.recv().await, Some(TransportEvent::Connected(ADDR)));
        assert_eq!(b.recv().await, Some(TransportEvent::Connected(ADDR)));
    }

    #[tokio::test(start_paused = true)]
    async fn disconnect_deadline_wins_a_tie_with_a_delivery() {
        // Biased order: the deadline is checked before writes and deliveries.
        let t = transport("100 in 01\n").disconnect_at(100);
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        assert_eq!(link.rx.recv().await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn device_still_connected_after_link_drop_by_default() {
        let t = transport("").disconnect_at(100);
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        assert_eq!(link.rx.recv().await, None);
        assert!(t.paired_devices().await.unwrap()[0].connected);
        assert!(t.open(ADDR, PROFILE).await.is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn set_connected_false_models_device_gone() {
        let t = transport("");
        let observer = t.clone();
        let mut events = t.events();
        let mut link = t.open(ADDR, PROFILE).await.unwrap();
        assert_eq!(events.recv().await, Some(TransportEvent::Connected(ADDR)));
        observer.set_connected(false);
        assert_eq!(link.rx.recv().await, None);
        assert_eq!(
            events.recv().await,
            Some(TransportEvent::Disconnected(ADDR))
        );
        assert!(!t.paired_devices().await.unwrap()[0].connected);
        assert_eq!(
            t.open(ADDR, PROFILE).await.unwrap_err(),
            TransportError::NotConnected
        );
        observer.set_connected(true);
        assert!(t.paired_devices().await.unwrap()[0].connected);
        assert!(t.open(ADDR, PROFILE).await.is_ok());
    }

    #[tokio::test]
    async fn busy_open_fails() {
        let t = transport("").busy();
        assert_eq!(
            t.open(ADDR, PROFILE).await.unwrap_err(),
            TransportError::ProfileBusy
        );
    }

    #[tokio::test]
    async fn unknown_address_is_not_paired_and_paired_devices_lists_it() {
        let t = transport("");
        let other = BtAddr([2, 0, 0, 0, 0, 2]);
        assert_eq!(
            t.open(other, PROFILE).await.unwrap_err(),
            TransportError::NotPaired
        );
        assert_eq!(t.paired_devices().await.unwrap(), vec![device()]);
    }
}
