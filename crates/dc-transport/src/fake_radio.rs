//! `FakeRadio`: a scripted radio for tests of scanning and pairing (feature `fake`).
//!
//! It implements all of [`Transport`] from a [`RadioScript`], on the tokio clock, so tests run on
//! the paused clock and need no Bluetooth hardware. It is compiled only under the non-default
//! `fake` feature, which only dc-api's `fake-radio` feature enables, and that is enabled only from
//! `[dev-dependencies]`; it never ships in a release build.
//!
//! How a script runs:
//! - Every delay is in milliseconds after the previous step of the same list, on the tokio clock.
//!   The `adapter` and `scan` lists both start when [`Transport::scan`] is called and are merged
//!   by time; at the same instant an adapter step comes first.
//! - A pairing runs the steps of its [`PairScript`] in order, from the time of
//!   [`Transport::pair`]. It reads the control queue during every wait, so a cancel is seen at
//!   once. An answer that arrives while no answer is awaited is dropped, as the real agent has no
//!   open question to give it to.
//! - [`PairStep::Prompt`] emits the prompt. Unless it is [`Expect::Nothing`] it then waits for an
//!   answer; the right one continues the script, `Answer::No` to a `ConfirmNumber` ends with
//!   `Done(Err(Cancelled { CodesDidNotMatch }))` and any other answer with `Done(Err(Rejected))`.
//!   As with the BlueZ agent, an answered prompt emits no `PromptEnded` (the script has a
//!   [`PairStep::PromptEnded`] step for that), and a prompt still open when the pairing is
//!   cancelled emits one.
//! - A cancel (or a dropped [`PairSession`]) before `Bond` ends the pairing with no `Done`, as the
//!   BlueZ pair future is dropped and its result lost, and counts in [`FakeRadio::cancels`]. With
//!   a [`PairStep::BondOnCancel`] step the bond is still made and `BondedAfterCancel` is emitted
//!   after that step's delay, if the delay is shorter than [`BOND_WATCH`]. After `Bond`, an explicit
//!   `cancel()` is ignored: the bond exists, so trust and connect still run and `Done` is sent.
//!   Only a dropped [`PairSession`] stops the script, silently; neither is counted.
//! - `Bond` lists the device with the name its scan steps gave and the UUIDs and modalias of the
//!   `Uuids` and `Modalias` steps before it; later ones update the listing. Each emits
//!   `TransportEvent::Changed`.
//! - `PairedElsewhere` is applied when the radio is built, so the device is listed before `pair`
//!   is called; a `pair` of it then ends with `Done(Err(AlreadyPaired))`, as BlueZ answers
//!   `AlreadyExists`. A device with no `PairScript` gives `Err(NotReached)`, and a second `pair`
//!   while one is running gives `Err(Busy)`.
//! - Scanning behaves as BlueZ does: while discovery is not wanted (`set_discovering(false)`),
//!   while the last scripted adapter state is not `Ready`, and after a scripted `Stopped`,
//!   `scanning()` is false and no scripted `Found`, `Changed` or `Gone` is delivered. `Adapter` and
//!   `Stopped` events are always delivered. `Adapter(Ready)` or `set_discovering(true)` restarts
//!   discovery, and the fake then replays the difference between what the script says is present
//!   and what it has told the consumer: `Gone` for told devices that left, `Found` for present
//!   ones not told, `Changed` for told ones whose values changed. A scripted `Changed` for a
//!   device never told of goes out as `Found` and a `Gone` for one is dropped, so the consumer
//!   never sees a `Changed` or `Gone` for a device it was not told of. When the script ends the
//!   events channel closes and `scanning()` becomes false. Before the adapter script's first
//!   step with a delay, the adapter is `Ready`, unless a step with no delay says otherwise.
//! - A pause takes every told device's RSSI away, as BlueZ does when its last discovery client
//!   goes; every [`ADAPTER_POLL`] while paused the fake sweeps them as the BlueZ scan does, and
//!   under the I2 ruling (whole-branch review A) a paused sweep unlists none of them. A resume
//!   brings their RSSI back at once, so the grace after a resume never applies here.

use std::fmt;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dc_protocol::model::Uuid128;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, Sleep, sleep};

use crate::radio::{PairBackend, PairSession, ScanSession, pair_session};
use crate::{
    ADAPTER_POLL, AdapterState, Answer, BOND_WATCH, BoxFuture, BtAddr, CancelReason, Link,
    LinkProfile, Nearby, PairError, PairEvent, Paired, PairedDevice, Prompt, SCAN_EVENTS,
    ScanEvent, Transport, TransportError, TransportEvent,
};

/// Capacity of each [`Transport::events`] subscriber.
const EVENT_SUBSCRIBER: usize = 16;

/// What the user must answer to a [`PairStep::Prompt`].
#[derive(Clone, PartialEq, Eq)]
pub enum Expect {
    /// `Answer::Yes`.
    Yes,
    /// `Answer::Code` with exactly this code.
    Code(String),
    /// No answer: the script goes on after the next step's delay (a `ShowCode`).
    Nothing,
}

impl fmt::Debug for Expect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Yes => f.write_str("Yes"),
            Self::Code(_) => f.write_str("Code(***)"),
            Self::Nothing => f.write_str("Nothing"),
        }
    }
}

/// One step of a scripted pairing. Its delay comes with it in [`PairScript::steps`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairStep {
    /// Emit `prompt`, then wait for the answer `expect` names.
    Prompt {
        /// What the user is asked.
        prompt: Prompt,
        /// The answer that continues the script.
        expect: Expect,
    },
    /// Emit `PromptEnded`.
    PromptEnded,
    /// Emit `Bonded` and list the device as paired.
    Bond,
    /// A cancel before `Bond` still makes the bond and emits `BondedAfterCancel` after this
    /// step's delay (counted from the cancel). A script step only by position: it is not run in
    /// order.
    BondOnCancel,
    /// Whether the device is marked trusted; reported in `Done`.
    Trust(bool),
    /// Connect, finishing after this many milliseconds with `Done(Ok(..))`; `None` never
    /// finishes (a stalled connect).
    Connect(Option<u64>),
    /// End with `Done(Err(..))`.
    Fail(PairError),
    /// Emit `ServicesResolved`.
    ServicesResolved,
    /// Set the device's service UUIDs.
    Uuids(Vec<Uuid128>),
    /// Set the device's modalias.
    Modalias(String),
    /// Another app bonded the device between scan and pair: it is listed from the start.
    PairedElsewhere,
}

/// A scripted pairing: `(delay in ms after the previous step, step)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PairScript {
    /// The steps, in order.
    pub steps: Vec<(u64, PairStep)>,
}

/// Everything a [`FakeRadio`] does, scripted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RadioScript {
    /// Adapter changes during a scan: `(ms after the previous one, state)`.
    pub adapter: Vec<(u64, AdapterState)>,
    /// Scan events: `(ms after the previous one, event)`.
    pub scan: Vec<(u64, ScanEvent)>,
    /// A pairing script per device address.
    pub pairs: Vec<(BtAddr, PairScript)>,
    /// Devices that are paired from the start.
    pub paired: Vec<PairedDevice>,
}

#[derive(Debug, Default)]
struct State {
    paired: Vec<PairedDevice>,
    subscribers: Vec<mpsc::Sender<TransportEvent>>,
}

#[derive(Debug)]
struct Inner {
    script: RadioScript,
    state: Mutex<State>,
    discovering: AtomicUsize,
    pair_calls: AtomicUsize,
    cancels: AtomicUsize,
    forgets: AtomicUsize,
    pairing: AtomicBool,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn emit(&self, event: TransportEvent) {
        self.lock()
            .subscribers
            .retain(|s| !matches!(s.try_send(event), Err(mpsc::error::TrySendError::Closed(_))));
    }

    /// The name the scan script gives `addr`, from its last `Found` or `Changed`.
    fn scripted_name(&self, addr: BtAddr) -> Option<String> {
        self.script.scan.iter().rev().find_map(|(_, e)| match e {
            ScanEvent::Found(n) | ScanEvent::Changed(n) if n.addr == addr => n.name.clone(),
            ScanEvent::Found(_)
            | ScanEvent::Changed(_)
            | ScanEvent::Adapter(_)
            | ScanEvent::Gone(_)
            | ScanEvent::Stopped => None,
        })
    }

    /// Lists or updates the device `device` in the paired list.
    fn list(&self, device: PairedDevice) {
        let mut state = self.lock();
        match state.paired.iter_mut().find(|d| d.addr == device.addr) {
            Some(slot) => *slot = device,
            None => state.paired.push(device),
        }
    }
}

/// A scripted [`Transport`] with a radio: scanning, pairing, a paired list and forget. See the
/// module documentation for how a [`RadioScript`] runs. Cheap to clone; clones share everything.
#[derive(Clone)]
pub struct FakeRadio {
    inner: Arc<Inner>,
}

impl fmt::Debug for FakeRadio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeRadio")
            .field("scanning", &self.scanning())
            .field("pair_calls", &self.pair_calls())
            .field("cancels", &self.cancels())
            .field("forget_calls", &self.forget_calls())
            .finish_non_exhaustive()
    }
}

impl FakeRadio {
    /// A radio that runs `script`. Devices in `script.paired`, and those a pairing script marks
    /// [`PairStep::PairedElsewhere`], are listed from the start.
    #[must_use]
    pub fn new(script: RadioScript) -> Self {
        let inner = Inner {
            state: Mutex::new(State::default()),
            discovering: AtomicUsize::new(0),
            pair_calls: AtomicUsize::new(0),
            cancels: AtomicUsize::new(0),
            forgets: AtomicUsize::new(0),
            pairing: AtomicBool::new(false),
            script,
        };
        let mut listed = inner.script.paired.clone();
        for (addr, pair) in &inner.script.pairs {
            if pair
                .steps
                .iter()
                .any(|(_, s)| matches!(s, PairStep::PairedElsewhere))
            {
                let mut facts = Facts::new(inner.scripted_name(*addr));
                for (_, step) in &pair.steps {
                    facts.learn(step);
                }
                listed.retain(|d| d.addr != *addr);
                listed.push(facts.device(*addr));
            }
        }
        inner.lock().paired = listed;
        Self {
            inner: Arc::new(inner),
        }
    }

    /// Whether discovery is on: a scan is running and not paused with `set_discovering(false)`.
    #[must_use]
    pub fn scanning(&self) -> bool {
        self.inner.discovering.load(Ordering::SeqCst) > 0
    }

    /// How many times [`Transport::pair`] was called, including the ones that failed.
    #[must_use]
    pub fn pair_calls(&self) -> usize {
        self.inner.pair_calls.load(Ordering::SeqCst)
    }

    /// How many pairings were cancelled before `Bonded`, by `cancel` or by dropping the session.
    #[must_use]
    pub fn cancels(&self) -> usize {
        self.inner.cancels.load(Ordering::SeqCst)
    }

    /// How many times [`Transport::forget`] was called, including the ones that failed.
    #[must_use]
    pub fn forget_calls(&self) -> usize {
        self.inner.forgets.load(Ordering::SeqCst)
    }
}

impl Transport for FakeRadio {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move { Ok(self.inner.lock().paired.clone()) })
    }

    fn open(
        &self,
        _addr: BtAddr,
        _profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async { Err(TransportError::NotConnected) })
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async move {
            self.inner.forgets.fetch_add(1, Ordering::SeqCst);
            {
                let mut state = self.inner.lock();
                let before = state.paired.len();
                state.paired.retain(|d| d.addr != addr);
                if state.paired.len() == before {
                    return Err(TransportError::NotPaired);
                }
            }
            self.inner.emit(TransportEvent::Changed(addr));
            Ok(())
        })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(EVENT_SUBSCRIBER);
        self.inner.lock().subscribers.push(tx);
        rx
    }

    fn scan(&self) -> BoxFuture<'_, ScanSession> {
        Box::pin(async move {
            let (events, rx) = mpsc::channel(SCAN_EVENTS);
            let wish = watch::Sender::new(true);
            let mut state = ScanState::new(
                Arc::clone(&self.inner),
                wish.subscribe(),
                initial_ready(&self.inner.script.adapter),
            );
            // Counted before the task runs, so `scanning()` is right as soon as `scan` returns.
            state.sync();
            tokio::spawn(run_scan(
                state,
                self.inner.script.adapter.clone(),
                self.inner.script.scan.clone(),
                events,
            ));
            ScanSession::new(rx, wish)
        })
    }

    fn pair(&self, addr: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>> {
        Box::pin(async move {
            self.inner.pair_calls.fetch_add(1, Ordering::SeqCst);
            if self.inner.pairing.swap(true, Ordering::SeqCst) {
                return Err(PairError::Busy);
            }
            let busy = BusyGuard(Arc::clone(&self.inner));
            let Some((_, script)) = self.inner.script.pairs.iter().find(|(a, _)| *a == addr) else {
                return Err(PairError::NotReached);
            };
            let (session, backend) = pair_session();
            let run = Run {
                inner: Arc::clone(&self.inner),
                addr,
                steps: script.steps.clone(),
                backend,
                facts: Facts::new(self.inner.scripted_name(addr)),
                bonded: false,
                open: false,
                trusted: false,
                _busy: busy,
            };
            tokio::spawn(run.run());
            Ok(session)
        })
    }
}

/// Clears the "a pairing is running" flag when the pairing task ends or never starts.
struct BusyGuard(Arc<Inner>);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.pairing.store(false, Ordering::SeqCst);
    }
}

/// Whether the adapter script leaves the adapter `Ready` at the first instant: the last step
/// with no delay, or `Ready` if there is none.
fn initial_ready(adapter: &[(u64, AdapterState)]) -> bool {
    let mut ready = true;
    for (delay, state) in adapter {
        if *delay != 0 {
            break;
        }
        ready = *state == AdapterState::Ready;
    }
    ready
}

/// What one scan session wants and has, as BlueZ would: discovery runs only while it is wanted,
/// the adapter is `Ready` and it has not stopped by itself.
struct ScanState {
    inner: Arc<Inner>,
    wish: watch::Receiver<bool>,
    wanted: bool,
    ready: bool,
    stopped: bool,
    /// Present while this session is counted in `inner.discovering`.
    counted: Option<Counted>,
}

impl ScanState {
    fn new(inner: Arc<Inner>, wish: watch::Receiver<bool>, ready: bool) -> Self {
        Self {
            inner,
            wish,
            wanted: true,
            ready,
            stopped: false,
            counted: None,
        }
    }

    fn active(&self) -> bool {
        self.wanted && self.ready && !self.stopped
    }

    /// Reads the wish and keeps the shared `scanning` count in step with `active()`. Wanting
    /// discovery again after it was off restarts it, as BlueZ does.
    fn sync(&mut self) {
        let wanted = *self.wish.borrow_and_update();
        if wanted && !self.wanted {
            self.stopped = false;
        }
        self.wanted = wanted;
        let active = self.active();
        if !active {
            self.counted = None;
        } else if self.counted.is_none() {
            self.inner.discovering.fetch_add(1, Ordering::SeqCst);
            self.counted = Some(Counted(Arc::clone(&self.inner)));
        }
    }
}

/// One session's count in `Inner::discovering`; dropping it takes the count back.
struct Counted(Arc<Inner>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.discovering.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The adapter and scan lists on one timeline of absolute milliseconds.
fn merged_timeline(
    adapter: Vec<(u64, AdapterState)>,
    scan: Vec<(u64, ScanEvent)>,
) -> Vec<(u64, ScanEvent)> {
    let mut timeline: Vec<(u64, ScanEvent)> = Vec::new();
    let mut at = 0u64;
    for (delay, adapter_state) in adapter {
        at = at.saturating_add(delay);
        timeline.push((at, ScanEvent::Adapter(adapter_state)));
    }
    let mut at = 0u64;
    for (delay, event) in scan {
        at = at.saturating_add(delay);
        timeline.push((at, event));
    }
    // Stable: at the same instant the adapter steps, pushed first, stay first.
    timeline.sort_by_key(|(at, _)| *at);
    timeline
}

/// Sends the adapter and scan lists, merged by time, until the session is dropped. No device event
/// is sent, as BlueZ sends none, while discovery is not running: paused, adapter not `Ready`, or
/// after `Stopped`; `Adapter` and `Stopped` always come through. When discovery runs again (the
/// wish, `Adapter(Ready)`) the [`Shadow`] replays what changed meanwhile.
async fn run_scan(
    mut state: ScanState,
    adapter: Vec<(u64, AdapterState)>,
    scan: Vec<(u64, ScanEvent)>,
    events: mpsc::Sender<ScanEvent>,
) {
    let timeline = merged_timeline(adapter, scan);
    let start = Instant::now();
    let mut shadow = Shadow::default();
    // Whether delivery was open at the last look; a closed-to-open change replays the difference.
    let mut open = state.active();
    let mut loss = RssiLoss::new(&state);
    for (at, event) in timeline {
        let timer = sleep(Duration::from_millis(at).saturating_sub(start.elapsed()));
        tokio::pin!(timer);
        loop {
            tokio::select! {
                () = &mut timer => break,
                () = events.closed() => return,
                changed = state.wish.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    state.sync();
                    loss.follow(&state, &shadow);
                    if !shadow.settle(&state, &mut open, &events).await {
                        return;
                    }
                }
                () = sweep_due(&mut loss.sweep) => {
                    if !loss.sweep(&state, &mut shadow, &events).await {
                        return;
                    }
                }
            }
        }
        state.sync();
        loss.follow(&state, &shadow);
        if !shadow.settle(&state, &mut open, &events).await {
            return;
        }
        if !deliver(event, &mut state, &mut shadow, &events).await {
            return;
        }
        loss.follow(&state, &shadow);
        if !shadow.settle(&state, &mut open, &events).await {
            return;
        }
    }
    // The script is over and the channel closes: discovery is no longer running, so `scanning()`
    // says so. Wait for the session to be dropped.
    drop(events);
    state.counted = None;
    while state.wish.changed().await.is_ok() {}
}

/// Delivers one scripted step, as discovery would while it runs. Returns false when the
/// consumer is gone.
async fn deliver(
    event: ScanEvent,
    state: &mut ScanState,
    shadow: &mut Shadow,
    events: &mpsc::Sender<ScanEvent>,
) -> bool {
    match event {
        ScanEvent::Adapter(adapter_state) => {
            state.ready = adapter_state == AdapterState::Ready;
            if state.ready {
                state.stopped = false;
            }
            state.sync();
            // The adapter's word first, then whatever discovery finds again.
            if events
                .send(ScanEvent::Adapter(adapter_state))
                .await
                .is_err()
            {
                return false;
            }
        }
        ScanEvent::Stopped => {
            state.stopped = true;
            state.sync();
            if events.send(ScanEvent::Stopped).await.is_err() {
                return false;
            }
        }
        ScanEvent::Found(n) => {
            shadow.present_set(n.clone());
            if state.active() && !shadow.deliver_present(n, true, events).await {
                return false;
            }
        }
        ScanEvent::Changed(n) => {
            shadow.present_set(n.clone());
            if state.active() && !shadow.deliver_present(n, false, events).await {
                return false;
            }
        }
        ScanEvent::Gone(addr) => {
            shadow.present_remove(addr);
            if state.active() && !shadow.deliver_gone(addr, events).await {
                return false;
            }
        }
    }
    true
}

/// BlueZ's RSSI loss on a pause, and the transport's sweep that looks at it.
///
/// derived-upstream: BlueZ src/adapter.c at 79162c1089110c896cb48118c3f7eb0db1fa0f2b, read
/// 2026-11-30: when the last discovery client goes, `discovery_cleanup` runs
/// `invalidate_rssi_and_tx_power` over every device found. So a pause leaves every told device
/// with no RSSI, and the BlueZ scan's sweep (every [`ADAPTER_POLL`]) reads that.
///
/// On a resume the fake's discovery finds every present device again at once (`Shadow::settle`),
/// so their RSSI is back before any sweep and the grace after a resume never comes into play here;
/// told devices that left get `Gone` from `settle`, as a removed device object does.
///
/// So under the ruled rule the sweep's unlisting branch never runs: it is where the red run put
/// the old rule (Gone at the first paused sweep). The transport's own rule (`RssiHold` in
/// `bluez_scan`, Linux only) is covered by the `bluez_scan` run-level tests, not by this fake. Making
/// the fake unlist after the grace would need a scripted "RSSI does not come back" per device (a
/// public `RadioScript` or `ScanEvent` change) and the rule in a module built on every OS (wf2
/// review m1, left as is).
struct RssiLoss {
    /// Told devices whose RSSI BlueZ invalidated at the pause.
    lost: Vec<BtAddr>,
    /// The next sweep while paused.
    sweep: Option<Pin<Box<Sleep>>>,
    /// The wish last seen.
    wanted: bool,
}

impl RssiLoss {
    fn new(state: &ScanState) -> Self {
        Self {
            lost: Vec::new(),
            sweep: None,
            wanted: state.wanted,
        }
    }

    /// Follows the wish: a pause invalidates every told device's RSSI and starts the sweep; a
    /// resume brings it back (discovery finds them again).
    fn follow(&mut self, state: &ScanState, shadow: &Shadow) {
        if self.wanted && !state.wanted {
            self.lost = shadow.told.iter().map(|t| t.addr).collect();
            self.sweep = Some(Box::pin(sleep(ADAPTER_POLL)));
        } else if !self.wanted && state.wanted {
            self.lost.clear();
            self.sweep = None;
        }
        self.wanted = state.wanted;
    }

    /// One sweep while paused: what the BlueZ scan's sweep does with rows that have no RSSI.
    async fn sweep(
        &mut self,
        state: &ScanState,
        shadow: &mut Shadow,
        events: &mpsc::Sender<ScanEvent>,
    ) -> bool {
        self.sweep = (!state.wanted).then(|| Box::pin(sleep(ADAPTER_POLL)));
        if !rssi_loss_unlists(state) {
            return true;
        }
        for addr in std::mem::take(&mut self.lost) {
            if !shadow.deliver_gone(addr, events).await {
                return false;
            }
        }
        true
    }
}

/// Whether a told device with no RSSI is unlisted now: never while paused (the BlueZ scan's
/// `RssiHold`, whole-branch review A, I2 ruling).
fn rssi_loss_unlists(state: &ScanState) -> bool {
    state.wanted
}

/// Waits for the sweep; forever while none is due.
async fn sweep_due(sweep: &mut Option<Pin<Box<Sleep>>>) {
    match sweep {
        Some(due) => {
            due.as_mut().await;
            *sweep = None;
        }
        None => std::future::pending().await,
    }
}

/// The devices the script says are present, and the ones the consumer has been told about. While
/// delivery is closed (paused, adapter not `Ready`, after `Stopped`) scripted device events only
/// change `present`; when it opens again the difference is replayed, so the consumer never gets a
/// `Changed` or `Gone` for a device it was not told of.
#[derive(Default)]
struct Shadow {
    present: Vec<Nearby>,
    told: Vec<Nearby>,
}

impl Shadow {
    fn present_set(&mut self, n: Nearby) {
        match self.present.iter_mut().find(|p| p.addr == n.addr) {
            Some(slot) => *slot = n,
            None => self.present.push(n),
        }
    }

    fn present_remove(&mut self, addr: BtAddr) {
        self.present.retain(|p| p.addr != addr);
    }

    fn told_set(&mut self, n: &Nearby) {
        match self.told.iter_mut().find(|t| t.addr == n.addr) {
            Some(slot) => slot.clone_from(n),
            None => self.told.push(n.clone()),
        }
    }

    /// Delivers a scripted `Found` (`found`) or `Changed` while open, as scripted, except that a
    /// `Changed` for a device the consumer was never told of goes out as `Found`.
    async fn deliver_present(
        &mut self,
        n: Nearby,
        found: bool,
        events: &mpsc::Sender<ScanEvent>,
    ) -> bool {
        let was_told = self.told.iter().any(|t| t.addr == n.addr);
        let out = if found || !was_told {
            ScanEvent::Found(n.clone())
        } else {
            ScanEvent::Changed(n.clone())
        };
        self.told_set(&n);
        events.send(out).await.is_ok()
    }

    /// Delivers a scripted `Gone` while open; one for an untold device is dropped.
    async fn deliver_gone(&mut self, addr: BtAddr, events: &mpsc::Sender<ScanEvent>) -> bool {
        let was_told = self.told.iter().any(|t| t.addr == addr);
        self.told.retain(|t| t.addr != addr);
        !was_told || events.send(ScanEvent::Gone(addr)).await.is_ok()
    }

    /// When delivery has just opened, replays the difference: `Gone` for told devices no longer
    /// present, `Found` for present ones not told, `Changed` for told ones whose values changed.
    /// Returns false when the consumer is gone.
    async fn settle(
        &mut self,
        state: &ScanState,
        open: &mut bool,
        events: &mpsc::Sender<ScanEvent>,
    ) -> bool {
        let now = state.active();
        let opened = now && !*open;
        *open = now;
        if !opened {
            return true;
        }
        let gone: Vec<BtAddr> = self
            .told
            .iter()
            .filter(|t| !self.present.iter().any(|p| p.addr == t.addr))
            .map(|t| t.addr)
            .collect();
        for addr in gone {
            if !self.deliver_gone(addr, events).await {
                return false;
            }
        }
        let present = self.present.clone();
        for n in present {
            let told = self.told.iter().find(|t| t.addr == n.addr);
            let out = match told {
                None => ScanEvent::Found(n.clone()),
                Some(t) if *t != n => ScanEvent::Changed(n.clone()),
                Some(_) => continue,
            };
            self.told_set(&n);
            if events.send(out).await.is_err() {
                return false;
            }
        }
        true
    }
}

/// What a pairing knows about its device while it runs.
struct Facts {
    name: Option<String>,
    uuids: Vec<Uuid128>,
    modalias: Option<String>,
}

impl Facts {
    fn new(name: Option<String>) -> Self {
        Self {
            name,
            uuids: Vec::new(),
            modalias: None,
        }
    }

    fn learn(&mut self, step: &PairStep) {
        match step {
            PairStep::Uuids(u) => self.uuids.clone_from(u),
            PairStep::Modalias(m) => self.modalias = Some(m.clone()),
            PairStep::Prompt { .. }
            | PairStep::PromptEnded
            | PairStep::Bond
            | PairStep::BondOnCancel
            | PairStep::Trust(_)
            | PairStep::Connect(_)
            | PairStep::Fail(_)
            | PairStep::ServicesResolved
            | PairStep::PairedElsewhere => {}
        }
    }

    fn device(&self, addr: BtAddr) -> PairedDevice {
        PairedDevice {
            addr,
            name: self.name.clone(),
            modalias: self.modalias.clone(),
            uuids: self.uuids.clone(),
            connected: false,
            identity_known: true,
        }
    }
}

/// Why a pairing run stops early.
enum Stop {
    /// Cancelled, or the session was dropped.
    Cancel,
    /// The script ended the pairing itself.
    Finished,
}

struct Run {
    inner: Arc<Inner>,
    addr: BtAddr,
    steps: Vec<(u64, PairStep)>,
    backend: PairBackend,
    facts: Facts,
    bonded: bool,
    /// A prompt was emitted and not yet answered or ended.
    open: bool,
    trusted: bool,
    _busy: BusyGuard,
}

impl Run {
    async fn run(mut self) {
        if self.inner.lock().paired.iter().any(|d| d.addr == self.addr) {
            self.backend
                .events
                .send(PairEvent::Done(Err(PairError::AlreadyPaired)))
                .await
                .ok();
            return;
        }
        if let Err(Stop::Cancel) = self.steps().await {
            self.cancelled().await;
        }
    }

    async fn steps(&mut self) -> Result<(), Stop> {
        let steps = self.steps.clone();
        for (delay, step) in steps {
            if matches!(step, PairStep::BondOnCancel | PairStep::PairedElsewhere) {
                continue;
            }
            self.wait(delay).await?;
            self.step(step).await?;
        }
        Ok(())
    }

    async fn step(&mut self, step: PairStep) -> Result<(), Stop> {
        match step {
            PairStep::Prompt { prompt, expect } => {
                let ask = matches!(prompt, Prompt::ConfirmNumber { .. });
                self.send(PairEvent::Prompt(prompt)).await?;
                self.open = true;
                match expect {
                    Expect::Nothing => Ok(()),
                    Expect::Yes => self.expect(&Answer::Yes, ask).await,
                    Expect::Code(code) => self.expect(&Answer::Code(code), ask).await,
                }
            }
            PairStep::PromptEnded => {
                self.open = false;
                self.send(PairEvent::PromptEnded).await
            }
            PairStep::Bond => {
                self.bond();
                self.bonded = true;
                self.send(PairEvent::Bonded).await
            }
            PairStep::Trust(on) => {
                self.trusted = on;
                Ok(())
            }
            PairStep::Connect(Some(ms)) => {
                self.wait(ms).await?;
                self.send(PairEvent::Done(Ok(Paired {
                    trusted: self.trusted,
                    connected: true,
                })))
                .await
            }
            PairStep::Connect(None) => loop {
                self.wait(u64::MAX).await?;
            },
            PairStep::Fail(error) => {
                self.send(PairEvent::Done(Err(error))).await?;
                Err(Stop::Finished)
            }
            PairStep::ServicesResolved => self.send(PairEvent::ServicesResolved).await,
            step @ (PairStep::Uuids(_) | PairStep::Modalias(_)) => {
                self.facts.learn(&step);
                if self.bonded {
                    self.inner.list(self.facts.device(self.addr));
                    self.inner.emit(TransportEvent::Changed(self.addr));
                }
                Ok(())
            }
            PairStep::BondOnCancel | PairStep::PairedElsewhere => Ok(()),
        }
    }

    /// Lists the device and tells the subscribers.
    fn bond(&self) {
        self.inner.list(self.facts.device(self.addr));
        self.inner.emit(TransportEvent::Changed(self.addr));
    }

    /// Whether the attempt is cancelled: the handle was dropped (the cancel watch closed), or,
    /// before `Bonded`, `cancel()` was called. After `Bonded` an explicit cancel is ignored.
    fn cancel_now(&self) -> bool {
        self.backend.cancel.has_changed().is_err()
            || (!self.bonded && *self.backend.cancel.borrow())
    }

    /// Waits for the answer to the open prompt. A cancel is checked before each answer, so an
    /// answer queued before a cancel never wins over it. A wrong answer ends the script with the
    /// error it earns.
    async fn expect(&mut self, want: &Answer, is_number: bool) -> Result<(), Stop> {
        loop {
            if self.cancel_now() {
                return Err(Stop::Cancel);
            }
            tokio::select! {
                biased;
                changed = self.backend.cancel.changed() => {
                    // A closed watch is a dropped handle; a change is looked at by `cancel_now`.
                    if changed.is_err() {
                        return Err(Stop::Cancel);
                    }
                }
                got = self.backend.answers.recv() => {
                    let Some(got) = got else { return Err(Stop::Cancel) };
                    if self.cancel_now() {
                        return Err(Stop::Cancel);
                    }
                    self.open = false;
                    if got == *want {
                        return Ok(());
                    }
                    let error = match got {
                        Answer::No if is_number => PairError::Cancelled {
                            reason: CancelReason::CodesDidNotMatch,
                        },
                        Answer::Yes | Answer::No | Answer::Code(_) => PairError::Rejected,
                    };
                    self.send(PairEvent::Done(Err(error))).await?;
                    return Err(Stop::Finished);
                }
            }
        }
    }

    /// Waits `ms`, watching the handle: an answer nobody awaits is dropped, a cancel or a dropped
    /// handle ends the wait.
    async fn wait(&mut self, ms: u64) -> Result<(), Stop> {
        let timer = sleep(Duration::from_millis(ms));
        tokio::pin!(timer);
        loop {
            if self.cancel_now() {
                return Err(Stop::Cancel);
            }
            tokio::select! {
                biased;
                changed = self.backend.cancel.changed() => {
                    if changed.is_err() {
                        return Err(Stop::Cancel);
                    }
                }
                () = &mut timer => return Ok(()),
                answer = self.backend.answers.recv() => {
                    if answer.is_none() {
                        return Err(Stop::Cancel);
                    }
                }
            }
        }
    }

    async fn send(&self, event: PairEvent) -> Result<(), Stop> {
        self.backend
            .events
            .send(event)
            .await
            .map_err(|_| Stop::Cancel)
    }

    /// The end of a cancelled run: before `Bonded` the attempt is cancelled; after it, nothing.
    async fn cancelled(&mut self) {
        if self.bonded {
            return;
        }
        self.inner.cancels.fetch_add(1, Ordering::SeqCst);
        if self.open {
            self.backend.events.send(PairEvent::PromptEnded).await.ok();
        }
        let late = self
            .steps
            .iter()
            .find_map(|(d, s)| matches!(s, PairStep::BondOnCancel).then_some(*d));
        if let Some(delay) = late {
            // The bond lands even if nobody is watching; only a bond inside the watch is told.
            self.bond();
            sleep(Duration::from_millis(delay)).await;
            if Duration::from_millis(delay) < BOND_WATCH {
                self.backend
                    .events
                    .send(PairEvent::BondedAfterCancel)
                    .await
                    .ok();
            }
        }
    }
}
