//! Pairing a nearby device: the [`Pairing`] handle, its views, the 60 s timer and the half-bond
//! rules (rules A4, A5, D1).
//!
//! One task per attempt runs on the manager's runtime and publishes a [`PairView`] through a
//! `watch` channel. It outlives the handle until the attempt is settled: after a cancel, a
//! timeout or a dropped handle it keeps reading the transport's events until the channel closes,
//! so a bond that lands after the cancel (`BondedAfterCancel`) is forgotten, and a `Bonded` that
//! races in after the cancel wins (rule: the bond exists, trust and connect still run).
//!
//! Nothing here calls `forget` except on an attempt that is ours (the device was not paired when
//! the attempt began): for a `BondedAfterCancel`, and when the settle bound passes and the OS
//! lists the device after all. A stalled trust or connect never removes a bond.

use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{Brand, DeviceId, ReadError, Reading};
use dc_transport::{BOND_WATCH, BtAddr, PairError, PairEvent, PairSession};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until, timeout, timeout_at};
use tracing::debug;

use crate::bose_offer::has_settings;
use crate::confirm::{PAIR_EFFECT, PairConfirmation};
use crate::manager::{Kind, Shared, cancelled, error_kind};
use crate::scan::{Support, Target, galaxy_support, jabra_support, sony_support};
use crate::{ApiError, DeviceSnapshot};
use dc_protocol::galaxy::buds_on;
use dc_protocol::model::Family;
use dc_protocol::soundcore::guard::read_only;

pub use dc_transport::{Answer, CancelReason, CodeKind, Prompt};

/// How long a pairing may take until the device is bonded, prompts included.
pub const PAIR_TIMEOUT: Duration = Duration::from_secs(60);
/// How long after `Bonded` the manager may take to list the device before the view says it has not.
pub const LISTED_WITHIN: Duration = Duration::from_secs(10);
/// How long a cancelled attempt waits for the transport to close its events: a late bond is
/// reported within `BOND_WATCH` (5 s), so a little more.
const SETTLE: Duration = BOND_WATCH.saturating_add(Duration::from_secs(1));

/// How long one OS call made while settling or refreshing (a listing, a forget) may take. A hung
/// call must not stall the cancel, the timer or the handle's drop.
const CALL_BOUND: Duration = Duration::from_secs(5);

/// What the model check of a paired device says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recognition {
    /// Not decided yet: the device has not finished resolving its services, or the OS has not
    /// reported what the model needs.
    ///
    /// This can be final: when the services never resolve (the connect failed after the bond,
    /// the model watch ended, or the events channel closed) a shown `Done` keeps `Checking`
    /// forever and no later view follows. A front end must bound the wait itself and then say the
    /// device did not report its model; it must never show "checking" indefinitely.
    Checking,
    /// The device is a model in the table.
    Model {
        /// The model's name in its table.
        name: &'static str,
        /// The maker.
        brand: Brand,
        /// What the app can do with it.
        support: Support,
    },
    /// The device matches no model.
    NoMatch,
}

/// A device that is paired.
#[derive(Clone, PartialEq, Eq)]
pub struct PairDone {
    /// The device.
    pub device: DeviceId,
    /// `false`: paired, but the manager has not listed it within [`LISTED_WITHIN`] (it may be
    /// listed later, and this value then follows).
    pub listed: bool,
    /// Whether it connected. `false` also when trusting or connecting failed after the bond: the
    /// device is still paired.
    pub connected: bool,
    /// The model check; it follows the device's services while the handle is held.
    pub recognised: Recognition,
}

impl fmt::Debug for PairDone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairDone")
            .field("device", &self.device.short())
            .field("listed", &self.listed)
            .field("connected", &self.connected)
            .field("recognised", &self.recognised)
            .finish()
    }
}

/// Why a pairing did not complete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairFailure {
    /// The device or the user did not answer in time.
    TimedOut,
    /// The device or the OS rejected the pairing.
    Rejected,
    /// The device could not be reached.
    NotReached,
    /// The device is already paired.
    AlreadyPaired,
    /// The pairing was cancelled.
    Cancelled {
        /// Who or what cancelled it.
        reason: CancelReason,
    },
    /// Another pairing is in progress.
    Busy,
    /// This build cannot pair on this platform.
    NotOnThisPlatform,
    /// The OS Bluetooth stack failed; the kind of error only, never OS text.
    Bluetooth {
        /// The kind of error.
        error: String,
    },
}

impl PairFailure {
    fn of(error: PairError) -> Self {
        match error {
            PairError::TimedOut => Self::TimedOut,
            PairError::Rejected => Self::Rejected,
            PairError::NotReached => Self::NotReached,
            PairError::AlreadyPaired => Self::AlreadyPaired,
            PairError::Cancelled { reason } => Self::Cancelled { reason },
            PairError::Busy => Self::Busy,
            PairError::NotOnThisPlatform => Self::NotOnThisPlatform,
            PairError::Transport(error) => Self::Bluetooth { error },
        }
    }
}

/// What a pairing shows right now.
#[derive(Clone, PartialEq, Eq)]
pub enum PairView {
    /// Checking that the device is still unpaired and starting.
    Starting,
    /// Pairing; no question is open.
    Pairing,
    /// The user is asked something.
    Prompt(Prompt),
    /// The device is bonded; trust and connect are running.
    Bonded,
    /// The end.
    Done(Result<PairDone, PairFailure>),
}

impl fmt::Debug for PairView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Starting => f.write_str("Starting"),
            Self::Pairing => f.write_str("Pairing"),
            // `Prompt`'s own `Debug` hides the code.
            Self::Prompt(p) => f.debug_tuple("Prompt").field(p).finish(),
            Self::Bonded => f.write_str("Bonded"),
            Self::Done(r) => f.debug_tuple("Done").field(r).finish(),
        }
    }
}

/// A pairing in progress. [`cancel`](Self::cancel) or dropping it before `Bonded` cancels the
/// attempt; after `Bonded` it only stops the model watch (the bond stays; only Forget removes it).
pub struct Pairing {
    view: watch::Receiver<PairView>,
    answers: mpsc::Sender<Answer>,
    cancel: watch::Sender<bool>,
}

impl fmt::Debug for Pairing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pairing")
            .field("view", &*self.view.borrow())
            .finish_non_exhaustive()
    }
}

impl Pairing {
    /// What the pairing shows now. Never blocks.
    #[must_use]
    pub fn view(&self) -> PairView {
        self.view.borrow().clone()
    }

    /// Waits until the view changed since it was last read, then returns it. Once the attempt has
    /// ended and nothing more can change, this never resolves.
    pub async fn changed(&mut self) -> PairView {
        if self.view.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
        self.view.borrow_and_update().clone()
    }

    /// Answers the open question. An answer to no open question is dropped.
    pub fn answer(&self, a: Answer) {
        if self.answers.try_send(a).is_err() {
            debug!("an answer was dropped: the queue is full or the pairing ended");
        }
    }

    /// Cancels the attempt. After `Bonded` the device stays paired and the attempt goes on to
    /// `Done`; once `Done` was shown it stops the model watch.
    pub fn cancel(&self) {
        self.cancel.send_replace(true);
    }

    /// A pairing that is over at once with `failure`, having touched nothing.
    fn ended(failure: PairFailure) -> Self {
        let (_, view) = watch::channel(PairView::Done(Err(failure)));
        let (answers, _) = mpsc::channel(1);
        let (cancel, _) = watch::channel(false);
        Self {
            view,
            answers,
            cancel,
        }
    }
}

/// Starts a pairing for the confirmed row (see `DeviceManager::pair`).
pub(crate) fn start(
    shared: &Arc<Shared>,
    confirmation: PairConfirmation,
) -> Result<Pairing, ApiError> {
    // One confirmation covers one call: it is used up here.
    let effect = confirmation.effect();
    let id = confirmation.consume();
    if effect != PAIR_EFFECT {
        return Err(ApiError::InvalidValue {
            what: "confirmation",
        });
    }
    let target = shared.scans().target(id)?;
    if target.paired {
        return Ok(Pairing::ended(PairFailure::AlreadyPaired));
    }
    if !shared.scans().claim_pairing() {
        return Ok(Pairing::ended(PairFailure::Busy));
    }
    let (view_tx, view) = watch::channel(PairView::Starting);
    let (answers_tx, answers) = mpsc::channel(dc_transport::PAIR_ANSWERS);
    let (cancel_tx, cancel) = watch::channel(false);
    shared.scans().pause(target.generation, true);
    let slot = Slot {
        shared: Arc::clone(shared),
        generation: Some(target.generation),
    };
    // The caller is a front end's thread, outside the runtime. `Instant::now` there reads the
    // wall clock, not the runtime's: the deadline would start from a different clock than the one
    // that runs it (on a paused test clock, seconds late on a loaded machine). Enter the runtime so
    // the deadline is on the same clock as the task.
    let attempt = {
        let _runtime = shared.runtime().enter();
        Attempt::new(shared, id, target, view_tx, answers, cancel, slot)
    };
    shared.runtime().spawn(attempt.run());
    Ok(Pairing {
        view,
        answers: answers_tx,
        cancel: cancel_tx,
    })
}

/// The single pairing slot and the scan's pause, given back once when the attempt ends (or the
/// task is dropped).
struct Slot {
    shared: Arc<Shared>,
    generation: Option<u64>,
}

impl Slot {
    fn release(&mut self) {
        if self.generation.take().is_some() {
            // Discovery resumes for whichever scan is live now.
            self.shared.scans().release_pairing();
        }
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.release();
    }
}

/// Where the attempt is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Before `Bonded`, not cancelled.
    Running,
    /// Cancelled (or timed out, or dropped) before `Bonded`; waiting for the transport to settle.
    Settling { cause: Cause, until: Instant },
    /// `Bonded` was seen: an explicit cancel changes nothing from here.
    Bonded,
}

/// Why the attempt is settling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cause {
    User,
    Timeout,
    Dropped,
    /// The manager shut down while the handle was still held.
    Shutdown,
}

impl Cause {
    fn failure(self) -> PairFailure {
        match self {
            Self::User | Self::Dropped | Self::Shutdown => PairFailure::Cancelled {
                reason: CancelReason::ByUser,
            },
            Self::Timeout => PairFailure::TimedOut,
        }
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one attempt: handle open, ours, services resolved, Done shown"
)]
struct Attempt {
    shared: Arc<Shared>,
    id: DeviceId,
    addr: BtAddr,
    view: watch::Sender<PairView>,
    answers: mpsc::Receiver<Answer>,
    cancel: watch::Receiver<bool>,
    shutdown: watch::Receiver<bool>,
    slot: Slot,
    phase: Phase,
    /// Whether the handle can still send (`false` once it was dropped).
    handle_open: bool,
    /// Whether the transport reported the bond to us as ours to undo (the device was not paired
    /// when the attempt began).
    ours: bool,
    deadline: Instant,
    /// `ServicesResolved` was seen.
    resolved: bool,
    /// The transport's `Done` after `Bonded`: whether it connected.
    finished: Option<bool>,
    /// `Done(Ok)` is shown; later events only update it.
    shown: bool,
    listed_by: Option<Instant>,
    recognised: Recognition,
    /// A cancel or drop that arrived while the transport's `pair` call was still running.
    early: Option<Cause>,
}

impl Attempt {
    fn new(
        shared: &Arc<Shared>,
        id: DeviceId,
        target: Target,
        view: watch::Sender<PairView>,
        answers: mpsc::Receiver<Answer>,
        cancel: watch::Receiver<bool>,
        slot: Slot,
    ) -> Self {
        Self {
            shared: Arc::clone(shared),
            id,
            addr: target.addr,
            view,
            answers,
            cancel,
            shutdown: shared.shutdown_signal(),
            slot,
            phase: Phase::Running,
            handle_open: true,
            ours: true,
            deadline: after(PAIR_TIMEOUT),
            resolved: false,
            finished: None,
            shown: false,
            listed_by: None,
            recognised: Recognition::Checking,
            early: None,
        }
    }

    fn publish(&self, view: PairView) {
        let changed = self.view.send_if_modified(|v| {
            if *v == view {
                return false;
            }
            *v = view;
            true
        });
        if changed {
            (self.shared.repaint())();
        }
    }

    /// Ends the attempt with a failure.
    fn fail(&mut self, failure: PairFailure) {
        self.publish(PairView::Done(Err(failure)));
        self.slot.release();
    }

    async fn run(mut self) {
        // Right before the transport call: a device bonded elsewhere since the scan is not ours.
        // The listing is under the same deadline as the pairing, and a cancel, a drop or a
        // shutdown ends it at once.
        let shared = Arc::clone(&self.shared);
        let listing = match self
            .while_starting(shared.transport().paired_devices(), true)
            .await
        {
            Start::Ready(listing) => listing,
            Start::TimedOut => return self.fail(PairFailure::TimedOut),
            Start::Stop(cause) => return self.stop_starting(cause),
        };
        match listing {
            Ok(list) if list.iter().any(|d| d.addr == self.addr) => {
                self.ours = false;
                return self.fail(PairFailure::AlreadyPaired);
            }
            Ok(_) => {}
            Err(error) => {
                debug!(device = %self.id.short(), error = error_kind(&error), "listing before pairing failed");
                return self.fail(PairFailure::Bluetooth {
                    error: error_kind(&error).to_owned(),
                });
            }
        }
        // A cancel during `pair` waits for the call to finish: dropping it half way would leave
        // the transport in an unknown state.
        let session = match self
            .while_starting(shared.transport().pair(self.addr), false)
            .await
        {
            Start::TimedOut => return self.fail(PairFailure::TimedOut),
            Start::Stop(cause) => return self.stop_starting(cause),
            Start::Ready(Err(error)) => return self.fail(PairFailure::of(error)),
            Start::Ready(Ok(session)) => session,
        };
        self.publish(PairView::Pairing);
        if let Some(cause) = self.early.take() {
            self.settle(cause, &session);
        }
        self.drive(session).await;
    }

    /// Waits for `call` while the attempt has not reached the transport's events: it ends at the
    /// deadline, and a cancel, a drop or a shutdown ends it at once (`abandon`) or is remembered
    /// in `early` while the call goes on.
    async fn while_starting<T>(
        &mut self,
        call: impl Future<Output = T>,
        abandon: bool,
    ) -> Start<T> {
        tokio::pin!(call);
        let mut watching = true;
        loop {
            let cause = tokio::select! {
                biased;
                changed = self.cancel.changed(), if watching => {
                    watching = false;
                    if changed.is_err() {
                        self.handle_open = false;
                        Cause::Dropped
                    } else {
                        Cause::User
                    }
                }
                () = cancelled(&mut self.shutdown), if watching => {
                    watching = false;
                    // A held handle is told; a dropped one has nobody to tell.
                    if self.handle_open { Cause::Shutdown } else { Cause::Dropped }
                }
                done = timeout_at(self.deadline, &mut call) => {
                    return match done {
                        Ok(value) => Start::Ready(value),
                        Err(_) => Start::TimedOut,
                    };
                }
            };
            if abandon {
                return Start::Stop(cause);
            }
            self.early = Some(cause);
        }
    }

    /// The attempt was cancelled before it reached the transport.
    fn stop_starting(&mut self, cause: Cause) {
        match cause {
            Cause::Dropped => self.slot.release(),
            Cause::User | Cause::Timeout | Cause::Shutdown => self.fail(PairFailure::Cancelled {
                reason: CancelReason::ByUser,
            }),
        }
    }

    /// The deadline of the current phase, if it has one.
    fn next_deadline(&self) -> Option<Instant> {
        match self.phase {
            Phase::Running => Some(self.deadline),
            Phase::Settling { until, .. } => Some(until),
            Phase::Bonded if !self.shown && self.finished.is_some() => self.listed_by,
            Phase::Bonded => None,
        }
    }

    /// Reads the handle, the transport and the manager until the attempt is settled, or (after
    /// `Done`) until the handle is dropped or cancelled.
    async fn drive(&mut self, mut session: PairSession) {
        let mut transport_events = self.shared.transport().events();
        let mut hub = self.shared.subscribe_hub();
        let mut open = Open::default();
        loop {
            let timer = self.next_deadline();
            let end = tokio::select! {
                biased;
                changed = self.cancel.changed(), if open.cancel => {
                    if changed.is_err() {
                        open.cancel = false;
                        self.on_handle_dropped(&session)
                    } else {
                        self.on_cancel(&session)
                    }
                }
                () = cancelled(&mut self.shutdown), if open.shutdown => {
                    open.shutdown = false;
                    self.on_shutdown(&session)
                }
                answer = self.answers.recv(), if self.handle_open => match answer {
                    Some(a) => {
                        self.on_answer(a, &session);
                        false
                    }
                    None => self.on_handle_dropped(&session),
                },
                () = wait_until(timer) => self.on_timer(&session).await,
                event = session.events.recv(), if open.events => {
                    if let Some(event) = event {
                        self.on_event(event).await
                    } else {
                        open.events = false;
                        self.on_closed()
                    }
                }
                event = transport_events.recv(), if open.transport => {
                    open.transport = event.is_some();
                    false
                }
                event = hub.recv(), if open.hub => {
                    open.hub = event.is_some();
                    false
                }
            };
            if end {
                return;
            }
            if self.phase == Phase::Bonded {
                self.refresh().await;
            }
        }
    }

    /// The user answered. The backend sends no `PromptEnded` for an answered prompt (as the BlueZ
    /// agent does not), so the question leaves the screen here; a wrong answer ends in `Done`.
    fn on_answer(&mut self, answer: Answer, session: &PairSession) {
        if self.phase != Phase::Running {
            return;
        }
        session.answer(answer);
        if prompt_open(&self.view.borrow()) {
            self.publish(PairView::Pairing);
        }
    }

    /// Cancels the transport's attempt and waits for it to settle.
    fn settle(&mut self, cause: Cause, session: &PairSession) {
        session.cancel();
        // A question nobody can answer any more is not left on screen.
        if prompt_open(&self.view.borrow()) {
            self.publish(PairView::Pairing);
        }
        self.phase = Phase::Settling {
            cause,
            until: after(SETTLE),
        };
    }

    /// The user called `cancel()`. Returns whether the task ends.
    fn on_cancel(&mut self, session: &PairSession) -> bool {
        match self.phase {
            Phase::Running => {
                self.settle(Cause::User, session);
                false
            }
            Phase::Settling { .. } => false,
            // After Bonded an explicit cancel changes nothing, until Done was shown: then it only
            // stops the model watch.
            Phase::Bonded => self.shown,
        }
    }

    /// The handle was dropped (or the manager is shutting down). Returns whether the task ends.
    fn on_handle_dropped(&mut self, session: &PairSession) -> bool {
        self.handle_open = false;
        match self.phase {
            Phase::Running => {
                self.settle(Cause::Dropped, session);
                false
            }
            Phase::Settling { .. } => false,
            Phase::Bonded => true,
        }
    }

    /// The deadline passed. Returns whether the task ends.
    async fn on_timer(&mut self, session: &PairSession) -> bool {
        match self.phase {
            Phase::Running => {
                self.settle(Cause::Timeout, session);
                false
            }
            Phase::Settling { cause, .. } => {
                // The backend's own watch starts later than ours and its OS read is not bounded,
                // so the timer alone proves nothing: look at what the OS has.
                self.undo_late_bond().await;
                self.end_settled(cause);
                true
            }
            Phase::Bonded => false,
        }
    }

    /// The transport closed its events. Returns whether the task ends.
    fn on_closed(&mut self) -> bool {
        match self.phase {
            Phase::Settling { cause, .. } => {
                self.end_settled(cause);
                true
            }
            Phase::Running => {
                self.fail(PairFailure::Bluetooth {
                    error: "the pairing ended without a result".to_owned(),
                });
                true
            }
            Phase::Bonded => {
                // No `Done` will come: the device is bonded, but trust and connect are not known
                // to have finished.
                if self.finished.is_none() {
                    self.finished = Some(false);
                }
                false
            }
        }
    }

    /// The manager is shutting down. Whatever the view shows is ended, so it never stays live
    /// on a manager that is gone. Returns that the task ends.
    fn on_shutdown(&mut self, session: &PairSession) -> bool {
        self.handle_open = false;
        match self.phase {
            Phase::Running => {
                session.cancel();
                self.fail(PairFailure::Cancelled {
                    reason: CancelReason::ByUser,
                });
            }
            Phase::Settling { cause, .. } => match cause {
                Cause::User | Cause::Timeout | Cause::Shutdown => self.fail(cause.failure()),
                Cause::Dropped => self.slot.release(),
            },
            Phase::Bonded => {
                if !self.shown {
                    self.shown = true;
                    self.publish(PairView::Done(Ok(PairDone {
                        device: self.id,
                        listed: self.shared.is_listed(self.id),
                        connected: self.finished.unwrap_or(false),
                        recognised: self.recognised,
                    })));
                }
                self.slot.release();
            }
        }
        true
    }

    /// A cancelled attempt is over: nobody bonded, or the bond was removed.
    fn end_settled(&mut self, cause: Cause) {
        match cause {
            Cause::User | Cause::Timeout | Cause::Shutdown => self.fail(cause.failure()),
            // Nobody is looking.
            Cause::Dropped => self.slot.release(),
        }
    }

    /// One event of the transport's pairing. Returns whether the task ends.
    async fn on_event(&mut self, event: PairEvent) -> bool {
        match event {
            PairEvent::Prompt(p) => {
                if self.phase == Phase::Running {
                    self.publish(PairView::Prompt(p));
                }
                false
            }
            PairEvent::PromptEnded => {
                let open = prompt_open(&self.view.borrow());
                if open && self.phase == Phase::Running {
                    self.publish(PairView::Pairing);
                }
                false
            }
            PairEvent::Bonded => self.on_bonded(),
            PairEvent::BondedAfterCancel => self.on_late_bond().await,
            PairEvent::Done(result) => self.on_done(result),
            PairEvent::ServicesResolved => {
                self.resolved = true;
                false
            }
        }
    }

    /// The bond exists. It wins over a cancel that raced it: trust and connect still run.
    fn on_bonded(&mut self) -> bool {
        let nobody_looks = match self.phase {
            Phase::Settling { cause, .. } => cause == Cause::Dropped,
            Phase::Running | Phase::Bonded => false,
        };
        if nobody_looks || !self.handle_open {
            return true;
        }
        self.phase = Phase::Bonded;
        self.listed_by = Some(after(LISTED_WITHIN));
        self.publish(PairView::Bonded);
        false
    }

    /// A bond landed after the cancel. Removed if the attempt is ours. Returns whether the task ends.
    async fn on_late_bond(&mut self) -> bool {
        let Phase::Settling { cause, .. } = self.phase else {
            return false;
        };
        if self.ours {
            self.forget_half_bond().await;
        }
        self.end_settled(cause);
        true
    }

    /// Removes the bond a cancelled attempt made, with a bound on the OS call, and asks the
    /// manager to list again (the transport's events may not report a forget).
    async fn forget_half_bond(&self) {
        match timeout(CALL_BOUND, self.shared.transport().forget(self.addr)).await {
            Ok(Ok(())) => debug!(device = %self.id.short(), "removed the half-made bond"),
            Ok(Err(error)) => {
                debug!(device = %self.id.short(), error = error_kind(&error), "removing the half-made bond failed");
            }
            Err(_) => debug!(device = %self.id.short(), "removing the half-made bond timed out"),
        }
        self.shared.request_relist();
    }

    /// The settle bound passed on an attempt that is ours: if the OS has a bond with the device
    /// now, the backend's late report never came, and the bond is removed all the same.
    async fn undo_late_bond(&self) {
        if !self.ours {
            return;
        }
        let Ok(Ok(list)) = timeout(CALL_BOUND, self.shared.transport().paired_devices()).await
        else {
            debug!(device = %self.id.short(), "could not check for a late bond");
            return;
        };
        if list.iter().any(|d| d.addr == self.addr) {
            self.forget_half_bond().await;
        }
    }

    /// The transport's end of the attempt. Returns whether the task ends.
    fn on_done(&mut self, result: Result<dc_transport::Paired, PairError>) -> bool {
        match (self.phase, result) {
            (Phase::Running, Err(error)) => {
                if error == PairError::AlreadyPaired {
                    self.ours = false;
                }
                self.fail(PairFailure::of(error));
                true
            }
            (Phase::Settling { cause, .. }, Err(_)) => {
                self.end_settled(cause);
                true
            }
            (Phase::Running | Phase::Settling { .. }, Ok(paired)) => {
                // `Done(Ok)` without `Bonded` first: the bond exists all the same.
                if self.on_bonded() {
                    return true;
                }
                self.finished = Some(paired.connected);
                false
            }
            (Phase::Bonded, Ok(paired)) => {
                self.finished = Some(paired.connected);
                false
            }
            (Phase::Bonded, Err(_)) => {
                // Trust or connect failed after the bond: the device is paired all the same.
                debug!(device = %self.id.short(), "trust or connect failed after the bond");
                self.finished = Some(false);
                false
            }
        }
    }

    /// Re-reads the manager and the OS after any event once bonded: whether the device is listed,
    /// whether the model is known, and whether `Done` can be shown.
    async fn refresh(&mut self) {
        let listed = self.shared.is_listed(self.id);
        if self.recognised == Recognition::Checking && self.resolved {
            // Decided once; the services must be resolved first, or `NoMatch` would be a guess.
            if let Ok(Ok(list)) =
                timeout(CALL_BOUND, self.shared.transport().paired_devices()).await
                && let Some(device) = list.iter().find(|d| d.addr == self.addr)
                && let Some(decided) =
                    recognise_listed(Kind::of(device), self.shared.snapshot_of(self.id).as_ref())
            {
                self.recognised = decided;
            }
        }
        let due = self.listed_by.is_some_and(|t| Instant::now() >= t);
        if !self.shown && self.finished.is_some() && (listed || due) {
            self.shown = true;
            self.slot.release();
        }
        if let (true, Some(connected)) = (self.shown, self.finished) {
            self.publish(PairView::Done(Ok(PairDone {
                device: self.id,
                listed,
                connected,
                recognised: self.recognised,
            })));
        }
    }
}

/// How a call made before the transport's events exist ended.
enum Start<T> {
    Ready(T),
    TimedOut,
    Stop(Cause),
}

/// Which of the attempt's inputs are still open.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per input the attempt still listens to"
)]
struct Open {
    cancel: bool,
    shutdown: bool,
    events: bool,
    transport: bool,
    hub: bool,
}

impl Default for Open {
    fn default() -> Self {
        Self {
            cancel: true,
            shutdown: true,
            events: true,
            transport: true,
            hub: true,
        }
    }
}

/// Whether a question is on screen.
fn prompt_open(view: &PairView) -> bool {
    match view {
        PairView::Prompt(_) => true,
        PairView::Starting | PairView::Pairing | PairView::Bonded | PairView::Done(_) => false,
    }
}

/// The instant `d` from now.
fn after(d: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(d).unwrap_or(now)
}

async fn wait_until(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// What a device's kind says about its model: `None` while the OS has not reported what the
/// check needs.
///
/// An OPPO-family device is decided by its listed snapshot: its session sets model and brand from
/// the product id (`Model`), or marks every reading `ModelNotRecognised` when the id is not in the
/// table or never came (`NoMatch`); until then the check is still open.
fn recognise_listed(kind: Kind, listed: Option<&DeviceSnapshot>) -> Option<Recognition> {
    match kind {
        Kind::Oppo { .. } => recognise_oppo(listed?),
        Kind::Xiaomi => recognise_xiaomi(listed?),
        Kind::Sennheiser | Kind::SennheiserOlder(_) => recognise_sennheiser(listed?),
        Kind::MaybeSoundcore(model, ..) => match listed? {
            s if s.soundcore.is_some() => {
                let model = crate::manager::row_in_use(model, s);
                recognise(Kind::Soundcore(model, model.vendor_uuid()))
            }
            s => s.identified.then_some(Recognition::NoMatch),
        },
        Kind::NotRecognised
        | Kind::NotIdentifiedYet
        | Kind::NeedsModalias
        | Kind::SonyV1 { .. }
        | Kind::SonyV2 { .. }
        | Kind::Galaxy(..)
        | Kind::GalaxyBudsOn
        | Kind::Pixel(_)
        | Kind::Nothing { .. }
        | Kind::Soundcore(..)
        | Kind::Bose(_)
        | Kind::Airpods(_)
        | Kind::Edifier
        | Kind::EdifierModel(_)
        | Kind::CambridgeOther(_)
        | Kind::Vivo(..)
        | Kind::Earbuds(..)
        | Kind::VivoListed(_)
        | Kind::Jbl { .. }
        | Kind::Huawei(_)
        | Kind::Jabra(..)
        | Kind::Gfps(_)
        | Kind::CambridgeConnect(_)
        | Kind::Cambridge => recognise(kind),
    }
}

/// A device of a model or brand we know.
const fn known(name: &'static str, brand: Brand, support: Support) -> Recognition {
    Recognition::Model {
        name,
        brand,
        support,
    }
}

/// [`recognise_listed`] for what the OS alone decides. An OPPO-family device and Xiaomi earbuds
/// are not among it.
fn recognise(kind: Kind) -> Option<Recognition> {
    match kind {
        Kind::Oppo { .. }
        | Kind::Xiaomi
        | Kind::Sennheiser
        | Kind::SennheiserOlder(_)
        | Kind::MaybeSoundcore(..)
        | Kind::NeedsModalias
        | Kind::NotIdentifiedYet => None,
        // A Fast Pair device has no model of ours (its maker is unknown, plan call 9) and the
        // approved Add device mock has no state for it, so the flow says "no match" and the
        // device is listed with its Fast Pair readings afterwards.
        Kind::NotRecognised | Kind::Gfps(_) | Kind::VivoListed(None) => Some(Recognition::NoMatch),
        // As for Bose: a model that is sent nothing pairs as a plain audio device. That goes for a
        // tried one too when its control service is missing.
        Kind::VivoListed(Some(model)) => Some(known(
            model.name,
            crate::vivo::brand_of(Some(model)),
            Support::NotPorted,
        )),
        Kind::Vivo(model) => Some(known(
            model.name,
            crate::vivo::brand_of(Some(model)),
            crate::vivo::support(model),
        )),
        Kind::Earbuds(model, _) => Some(known(
            model.name,
            crate::earbuds::brand(model),
            Support::CliOnly,
        )),
        Kind::SonyV1 { model, .. } => {
            Some(known(model.name, Brand::Sony, sony_support(Family::SonyV1)))
        }
        Kind::SonyV2 { model, .. } => {
            Some(known(model.name, Brand::Sony, sony_support(Family::SonyV2)))
        }
        Kind::Bose(model) => {
            let support = support_of(has_settings(model));
            Some(known(model.name, Brand::Bose, support))
        }
        // As for Bose: a model with no setting to show pairs as a plain audio device.
        Kind::Airpods(model) => {
            let support = support_of(model.noise_control.is_some());
            Some(known(model.name, Brand::Apple, support))
        }
        // The model is not known (the classic device lists Edifier's serial service only), so the
        // flow names the brand, as for a Nothing device whose name points at no model.
        Kind::Edifier => Some(known(EDIFIER_DEVICE, Brand::Edifier, Support::CliOnly)),
        // As for Bose: a model with no setting to show pairs as a plain audio device.
        Kind::EdifierModel(model) => Some(known(
            model.name,
            Brand::Edifier,
            support_of(model.protocol.has_settings()),
        )),
        Kind::CambridgeConnect(model) => {
            Some(known(model.name, Brand::CambridgeAudio, Support::CliOnly))
        }
        Kind::CambridgeOther(model) => {
            Some(known(model.name, Brand::CambridgeAudio, Support::NotPorted))
        }
        // As for Bose: a model that is only read pairs as a plain audio device.
        Kind::Jbl { model, .. } => Some(known(
            model.name,
            Brand::Jbl,
            support_of(model.has_settings()),
        )),
        // As for Bose: a model with no setting to show pairs as a plain audio device.
        Kind::Huawei(model) => Some(known(
            model.name,
            crate::huawei::brand(model),
            crate::huawei::support(model),
        )),
        // As for Bose: a model that is only read, or not at all, pairs as a plain audio device.
        Kind::Jabra(model, _) => Some(known(model.name, Brand::Jabra, jabra_support(model))),
        Kind::Galaxy(model, _) => Some(known(model.name, Brand::Samsung, galaxy_support())),
        // No session: it pairs as a plain audio device.
        Kind::GalaxyBudsOn => Some(known(buds_on::NAME, Brand::Samsung, Support::NotPorted)),
        Kind::Cambridge => Some(known(
            crate::cambridge::MODEL,
            Brand::CambridgeAudio,
            Support::CliOnly,
        )),
        Kind::Pixel(model) => Some(known(model.name, Brand::Google, Support::CliOnly)),
        // As for Bose: a model that is only read, or not at all, pairs as a plain audio device.
        Kind::Soundcore(model, _) => Some(Recognition::Model {
            name: model.name,
            brand: Brand::Soundcore,
            support: support_of(read_only(model).is_none()),
        }),
        Kind::Nothing { by_name, .. } => Some(known(
            by_name.map_or(NOTHING_DEVICE, |model| model.name),
            Brand::Nothing,
            Support::CliOnly,
        )),
    }
}

/// What the flow promises of a model of which something, or nothing, can be changed.
fn support_of(has_settings: bool) -> Support {
    if has_settings {
        Support::CliOnly
    } else {
        Support::NotPorted
    }
}

/// What a Nothing or CMF device is called when its name points at no model.
const NOTHING_DEVICE: &str = "device";

/// What an Edifier device is called: its model is not known.
const EDIFIER_DEVICE: &str = "headphones or earbuds";

/// The model check of an OPPO-family device, from what its session has reported so far.
fn recognise_oppo(listed: &DeviceSnapshot) -> Option<Recognition> {
    if let Some(model) = crate::oppo::model_of(listed) {
        return Some(Recognition::Model {
            name: model.name,
            brand: model.brand,
            support: Support::CliOnly,
        });
    }
    // A speaker is named and not supported: as for Bose, it pairs as a plain audio device.
    if let Some(speaker) = crate::oppo::speaker_of(listed) {
        return Some(Recognition::Model {
            name: speaker.name,
            brand: speaker.brand,
            support: Support::NotPorted,
        });
    }
    // With no model, the model reading says why the session could not name it: the product id is
    // not in the table (`Unsupported`), never answered (`NoReply`) or answered with something
    // invalid. `NotReadYet`, `NotConnected` and the like leave the check open.
    let unrecognised = listed
        .oppo
        .as_ref()
        .is_some_and(|o| match &o.noise_control {
            Reading::Unsupported { .. }
            | Reading::Error(ReadError::NoReply | ReadError::InvalidValue { .. }) => true,
            Reading::Value { .. } | Reading::Error(_) => false,
        });
    unrecognised.then_some(Recognition::NoMatch)
}

/// Xiaomi or Redmi earbuds, as their listed snapshot says: the model the session named from the
/// ids, or no match when the ids are in no table or the earbuds never said or failed the
/// handshake. Until then the check is still open.
fn recognise_xiaomi(listed: &DeviceSnapshot) -> Option<Recognition> {
    if let Some(model) = crate::xiaomi::model_of(listed) {
        // As for Bose: a model with no setting to show pairs as a plain audio device.
        let support = if crate::xiaomi::has_settings(model) {
            Support::CliOnly
        } else {
            Support::NotPorted
        };
        return Some(Recognition::Model {
            name: model.name,
            brand: Brand::Xiaomi,
            support,
        });
    }
    let unrecognised = listed.xiaomi.as_ref().is_some_and(|x| match &x.eq_preset {
        Reading::Unsupported { .. }
        | Reading::Error(ReadError::NoReply | ReadError::InvalidValue { .. }) => true,
        Reading::Value { .. } | Reading::Error(_) => false,
    });
    unrecognised.then_some(Recognition::NoMatch)
}

/// A Sennheiser device, as its listed snapshot says: the model the session named from the model id,
/// or no match when the id names no model we know or never came. Until then the check is still
/// open.
fn recognise_sennheiser(listed: &DeviceSnapshot) -> Option<Recognition> {
    if let Some(model) = crate::sennheiser::model_of(listed) {
        // As for Bose: a model with no setting to show pairs as a plain audio device.
        let support = if crate::sennheiser::has_settings(model) {
            Support::CliOnly
        } else {
            Support::NotPorted
        };
        return Some(Recognition::Model {
            name: model.name,
            brand: Brand::Sennheiser,
            support,
        });
    }
    let unrecognised = listed
        .sennheiser
        .as_ref()
        .is_some_and(|h| match &h.noise_cancelling {
            Reading::Unsupported { .. }
            | Reading::Error(ReadError::NoReply | ReadError::InvalidValue { .. }) => true,
            Reading::Value { .. } | Reading::Error(_) => false,
        });
    unrecognised.then_some(Recognition::NoMatch)
}

#[cfg(test)]
mod nothing_tests {
    use super::*;
    use dc_protocol::nothing::models::{NOTHING_UUID, model_by_name};

    #[test]
    fn pairing_recognises_nothing() {
        let named = Kind::Nothing {
            by_name: model_by_name("Nothing Ear (a)"),
            profile: NOTHING_UUID,
        };
        assert_eq!(
            recognise(named),
            Some(Recognition::Model {
                name: "Nothing Ear (a)",
                brand: Brand::Nothing,
                support: Support::CliOnly,
            })
        );
        // a name that points at no model still pairs, called "device"
        let unnamed = Kind::Nothing {
            by_name: None,
            profile: NOTHING_UUID,
        };
        assert_eq!(
            recognise(unnamed),
            Some(Recognition::Model {
                name: "device",
                brand: Brand::Nothing,
                support: Support::CliOnly,
            })
        );
    }
}

#[cfg(test)]
mod recognise_tests {
    use super::*;

    // our rule A1 (plan Task 6): a Bose model is recognised and offered to the CLI only.
    #[test]
    fn pairing_recognises_bose_as_cli_only() {
        let model = dc_protocol::bose::models::model_by_id(
            dc_protocol::bose::models::BoseModelId::QcUltraEarbuds,
        );
        let Some(Recognition::Model {
            name,
            brand,
            support,
        }) = recognise(Kind::Bose(model))
        else {
            panic!("not a model");
        };
        assert_eq!(name, "QuietComfort Ultra Earbuds");
        assert_eq!(brand, Brand::Bose);
        assert_eq!(support, Support::CliOnly);
    }

    // our rule A1: pairing promises a Soundcore model settings only if its snapshot says that it has some: one that
    // is only read, or that is sent nothing, has none.
    #[test]
    fn pairing_and_the_snapshot_agree_on_soundcore_settings() {
        let mut with_settings = Vec::new();
        for model in &dc_protocol::soundcore::models::SOUNDCORE_MODELS {
            let kind = Kind::Soundcore(model, model.vendor_uuid());
            let Some(Recognition::Model { support, .. }) = recognise(kind) else {
                panic!("{}: not a model", model.name);
            };
            let id = DeviceId::from_bytes([1; 16]);
            let shown = kind.snapshot(id, None, None).settings;
            assert_eq!(
                support == Support::CliOnly,
                shown == crate::snapshot::SettingsSupport::CliOnly,
                "{}",
                model.name
            );
            if support == Support::CliOnly {
                with_settings.push(model.name);
            } else {
                assert_eq!(support, Support::NotPorted, "{}", model.name);
            }
        }
        with_settings.sort_unstable();
        assert_eq!(
            with_settings,
            [
                "A20i",
                "A30i",
                "Liberty 3 Pro",
                "Liberty 4",
                "Liberty 4 NC",
                "Liberty 4 Pro",
                "Liberty 5",
                "Liberty Air 2 Pro",
                "Life A2 NC",
                "Life Dot 2 NC",
                "Life P3",
                "Life Q20+",
                "Life Q30 / Q30",
                "Life Q35",
                "Life Tune",
                "Life Tune Pro",
                "P20i / P25i / R50i",
                "P30i / R50i NC",
                "P31i",
                "P40i",
                "Q20i",
                "R50i VI",
                "R60i NC",
                "Space 2",
                "Space A40",
                "Space One",
                "Space One Pro",
                "Space Q45",
                "Sport X20",
                "V20i"
            ]
        );
    }

    // our rule A1: these earbuds have no setting in the CLI (only read), so pairing does not promise one.
    #[test]
    fn pairing_promises_no_settings_for_a_bose_model_without_any() {
        let model = dc_protocol::bose::models::model_by_id(
            dc_protocol::bose::models::BoseModelId::SportOpen,
        );
        assert!(matches!(
            recognise(Kind::Bose(model)),
            Some(Recognition::Model {
                support: Support::NotPorted,
                ..
            })
        ));
    }
}

#[cfg(test)]
mod oppo_tests {
    use dc_core::DeviceClass;

    use super::*;
    use crate::oppo::{FAMILY_LABEL, oppo_unreadable};

    fn family() -> DeviceSnapshot {
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            None,
            Some(FAMILY_LABEL),
            Some(DeviceClass::Earbuds),
        );
        oppo_unreadable(&mut s, &ReadError::NotReadYet);
        s
    }

    const OPPO: Kind = Kind::Oppo {
        profile: dc_protocol::model::OPPO_UUID,
    };

    #[test]
    fn oppo_without_brand_is_checking() {
        assert_eq!(recognise_listed(OPPO, Some(&family())), None);
        assert_eq!(recognise_listed(OPPO, None), None);
    }

    // derived-upstream: opoBudsConfig.js model list :10-17 (Realme Buds Air 7 is product id
    // 064812), c7d169b
    #[test]
    fn oppo_with_brand_is_cli_only_model() {
        let mut s = family();
        s.brand = Some(Brand::Realme);
        s.model = Some("Buds Air 7");
        assert_eq!(
            recognise_listed(OPPO, Some(&s)),
            Some(Recognition::Model {
                name: "Buds Air 7",
                brand: Brand::Realme,
                support: Support::CliOnly,
            })
        );
    }

    // our rule A1: a speaker is named, and pairing promises no settings for it (derived-private:
    // PN-OPPO-153, the name).
    #[test]
    fn a_speaker_is_a_model_with_nothing_ported() {
        let mut s = family();
        s.brand = Some(Brand::Realme);
        s.model = Some("Cobble Speaker");
        assert_eq!(
            recognise_listed(OPPO, Some(&s)),
            Some(Recognition::Model {
                name: "Cobble Speaker",
                brand: Brand::Realme,
                support: Support::NotPorted,
            })
        );
    }

    #[test]
    fn oppo_unknown_product_id_is_no_match() {
        // The session marks every reading `Unsupported`, naming the id.
        let mut s = family();
        s.oppo.as_mut().unwrap().noise_control = Reading::Unsupported {
            reason: "this OPPO-family model (product id 0x123456) is not in the model table"
                .to_owned(),
        };
        assert_eq!(recognise_listed(OPPO, Some(&s)), Some(Recognition::NoMatch));
    }

    #[test]
    fn oppo_model_no_reply_is_no_match() {
        // The session gave up on a product id that never answered: `NoReply` on every reading.
        let mut s = family();
        oppo_unreadable(&mut s, &ReadError::NoReply);
        assert_eq!(recognise_listed(OPPO, Some(&s)), Some(Recognition::NoMatch));
        // A device that is only not connected, or not read yet, is still being checked.
        oppo_unreadable(&mut s, &ReadError::NotConnected);
        assert_eq!(recognise_listed(OPPO, Some(&s)), None);
    }
}

#[cfg(test)]
mod sennheiser_tests {
    use super::*;
    use crate::sennheiser::{FAMILY_LABEL, SENNHEISER_MODELS, SennheiserReadings};

    fn listed(model: Option<&'static str>, readings: SennheiserReadings) -> DeviceSnapshot {
        let id = dc_core::DeviceId::from_bytes([7; 16]);
        let mut s = DeviceSnapshot::not_connected(id, None, model, None);
        s.sennheiser = Some(Box::new(readings));
        s
    }

    #[test]
    fn the_model_id_decides() {
        let waiting = SennheiserReadings::for_model(None, &ReadError::NotReadYet);
        assert_eq!(
            recognise_listed(Kind::Sennheiser, Some(&listed(Some(FAMILY_LABEL), waiting))),
            None
        );
        let unknown = SennheiserReadings::unsupported("no such model");
        assert_eq!(
            recognise_listed(Kind::Sennheiser, Some(&listed(Some(FAMILY_LABEL), unknown))),
            Some(Recognition::NoMatch)
        );
        for (model, support) in [
            (&SENNHEISER_MODELS[0], Support::CliOnly),
            // Every model has settings since 2026-12-26.
            (&SENNHEISER_MODELS[5], Support::CliOnly),
        ] {
            let readings = SennheiserReadings::for_model(Some(model), &ReadError::NotReadYet);
            assert_eq!(
                recognise_listed(Kind::Sennheiser, Some(&listed(Some(model.name), readings))),
                Some(Recognition::Model {
                    name: model.name,
                    brand: Brand::Sennheiser,
                    support,
                })
            );
        }
        assert_eq!(recognise(Kind::Sennheiser), None);
    }
}

#[cfg(test)]
mod vivo_tests {
    use super::*;
    use crate::vivo::model_by_name;

    #[test]
    fn a_model_without_the_control_service_is_only_named() {
        let tried = model_by_name("vivo TWS 4").unwrap();
        let named = model_by_name("iQOO TWS 2").unwrap();
        // By name, a model of the table has settings; without its control service it is only named.
        for (kind, name, brand, support) in [
            (
                Kind::Vivo(tried),
                "vivo TWS 4",
                Brand::Vivo,
                Support::CliOnly,
            ),
            (
                Kind::VivoListed(Some(named)),
                "iQOO TWS 2",
                Brand::Iqoo,
                Support::NotPorted,
            ),
        ] {
            assert_eq!(
                recognise_listed(kind, None),
                Some(Recognition::Model {
                    name,
                    brand,
                    support
                })
            );
            let hint = crate::likely_model_by_name(name).unwrap();
            assert_eq!(
                (hint.model, hint.brand, hint.support),
                (name, brand, Support::CliOnly)
            );
        }
        assert_eq!(
            recognise_listed(Kind::VivoListed(None), None),
            Some(Recognition::NoMatch)
        );
        assert_eq!(crate::likely_model_by_name("vivo X200 Pro"), None);
    }
}

#[cfg(test)]
mod airpods_tests {
    use super::*;
    use crate::airpods::AIRPODS_MODELS;

    #[test]
    fn a_model_with_noise_control_has_it_in_dcx_and_the_rest_pair_as_audio() {
        let model = |name: &str| AIRPODS_MODELS.iter().find(|m| m.name == name).unwrap();
        for (name, support) in [
            ("AirPods Pro 2nd Gen", Support::CliOnly),
            ("Beats Studio Pro", Support::CliOnly),
            ("AirPods 2nd Gen", Support::NotPorted),
        ] {
            assert_eq!(
                recognise_listed(Kind::Airpods(model(name)), None),
                Some(Recognition::Model {
                    name: model(name).name,
                    brand: Brand::Apple,
                    support
                })
            );
        }
    }
}

#[cfg(test)]
mod huawei_tests {
    use super::*;
    use dc_protocol::huawei::models::model_by_name;

    #[test]
    fn huawei_and_honor_earbuds_say_what_the_app_can_do_with_them() {
        for (name, brand, support) in [
            ("HUAWEI FreeBuds 5", Brand::Huawei, Support::CliOnly),
            (
                "HONOR CHOICE Earbuds X5s Pro",
                Brand::Honor,
                Support::CliOnly,
            ),
            ("HUAWEI FreeClip", Brand::Huawei, Support::CliOnly),
            ("HUAWEI FreeBuds 3i", Brand::Huawei, Support::NotPorted),
            ("HUAWEI FreeBuds 3", Brand::Huawei, Support::CliOnly),
            ("HONOR Earbuds X9", Brand::Honor, Support::CliOnly),
            ("HONOR CHOICE Earbuds X5", Brand::Honor, Support::NotPorted),
        ] {
            let kind = Kind::Huawei(model_by_name(name).unwrap());
            assert_eq!(
                recognise_listed(kind, None),
                Some(Recognition::Model {
                    name,
                    brand,
                    support
                })
            );
        }
    }
}

#[cfg(test)]
mod edifier_tests {
    use super::*;

    // The OS decides alone: the serial service names the maker, not the model, and the control
    // link is opened only after pairing.
    #[test]
    fn edifier_earbuds_are_named_by_their_maker_before_any_link() {
        assert_eq!(
            recognise_listed(Kind::Edifier, None),
            Some(Recognition::Model {
                name: EDIFIER_DEVICE,
                brand: Brand::Edifier,
                support: Support::CliOnly,
            })
        );
    }
}
