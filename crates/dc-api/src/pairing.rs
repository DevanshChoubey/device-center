//! Pairing a nearby device: the [`Pairing`] handle, its views, the 60 s timer and the half-bond
//! rules (rules A4, A5, D1).
//!
//! One task per attempt runs on the manager's runtime and publishes a [`PairView`] through a
//! `watch` channel. It outlives the handle until the attempt is settled: after a cancel, a
//! timeout or a dropped handle it keeps reading the transport's events until the channel closes,
//! so a bond that lands after the cancel (`BondedAfterCancel`) is forgotten, and a `Bonded` that
//! races in after the cancel wins (rule: the bond exists, trust and connect still run).
//!
//! Nothing here calls `forget` except for `BondedAfterCancel` on an attempt that is ours (the
//! device was not paired when the attempt began): a stalled trust or connect never removes a bond.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{Brand, DeviceId};
use dc_transport::{BOND_WATCH, BtAddr, PairError, PairEvent, PairSession};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until, timeout_at};
use tracing::debug;

use crate::ApiError;
use crate::confirm::{PAIR_EFFECT, PairConfirmation};
use crate::manager::{Kind, Shared, cancelled, error_kind};
use crate::scan::{Support, Target, galaxy_support, sony_support};
use dc_protocol::model::Family;

pub use dc_transport::{Answer, CancelReason, CodeKind, Prompt};

/// How long a pairing may take until the device is bonded, prompts included.
pub const PAIR_TIMEOUT: Duration = Duration::from_secs(60);
/// How long after `Bonded` the manager may take to list the device before the view says it has not.
pub const LISTED_WITHIN: Duration = Duration::from_secs(10);
/// How long a cancelled attempt waits for the transport to close its events: a late bond is
/// reported within `BOND_WATCH` (5 s), so a little more.
const SETTLE: Duration = BOND_WATCH.saturating_add(Duration::from_secs(1));

/// What the model check of a paired device says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recognition {
    /// Not decided yet: the device has not finished resolving its services, or the OS has not
    /// reported what the model needs.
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
    let attempt = Attempt::new(shared, id, target, view_tx, answers, cancel, slot);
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
        if let Some(generation) = self.generation.take() {
            let mut scans = self.shared.scans();
            scans.release_pairing();
            // Discovery resumes only if the scan is still held.
            scans.pause(generation, false);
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
}

impl Cause {
    fn failure(self) -> PairFailure {
        match self {
            Self::User | Self::Dropped => PairFailure::Cancelled {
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
        // The listing is under the same deadline as the pairing, so a hung one times out too.
        let Ok(listing) = timeout_at(self.deadline, self.shared.transport().paired_devices()).await
        else {
            return self.fail(PairFailure::TimedOut);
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
        let session = match timeout_at(self.deadline, self.shared.transport().pair(self.addr)).await
        {
            Err(_) => return self.fail(PairFailure::TimedOut),
            Ok(Err(error)) => return self.fail(PairFailure::of(error)),
            Ok(Ok(session)) => session,
        };
        self.publish(PairView::Pairing);
        self.drive(session).await;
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
                    self.on_handle_dropped(&session)
                }
                answer = self.answers.recv(), if self.handle_open => match answer {
                    Some(a) => {
                        self.on_answer(a, &session);
                        false
                    }
                    None => self.on_handle_dropped(&session),
                },
                () = wait_until(timer) => self.on_timer(&session),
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
    fn on_timer(&mut self, session: &PairSession) -> bool {
        match self.phase {
            Phase::Running => {
                self.settle(Cause::Timeout, session);
                false
            }
            Phase::Settling { cause, .. } => {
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
            Phase::Bonded => false,
        }
    }

    /// A cancelled attempt is over: nobody bonded, or the bond was removed.
    fn end_settled(&mut self, cause: Cause) {
        match cause {
            Cause::User | Cause::Timeout => self.fail(cause.failure()),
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
            match self.shared.transport().forget(self.addr).await {
                Ok(()) => debug!(device = %self.id.short(), "removed the half-made bond"),
                Err(error) => {
                    debug!(device = %self.id.short(), error = error_kind(&error), "removing the half-made bond failed");
                }
            }
        }
        self.end_settled(cause);
        true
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
            if let Ok(list) = self.shared.transport().paired_devices().await
                && let Some(device) = list.iter().find(|d| d.addr == self.addr)
                && let Some(decided) = recognise(Kind::of(device))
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
fn recognise(kind: Kind) -> Option<Recognition> {
    match kind {
        Kind::NeedsModalias => None,
        Kind::NotRecognised => Some(Recognition::NoMatch),
        Kind::SonyV1 { model, .. } => Some(Recognition::Model {
            name: model.name,
            brand: Brand::Sony,
            support: sony_support(Family::SonyV1),
        }),
        Kind::SonyV2 { model, .. } => Some(Recognition::Model {
            name: model.name,
            brand: Brand::Sony,
            support: sony_support(Family::SonyV2),
        }),
        Kind::Galaxy(model, _) => Some(Recognition::Model {
            name: model.name,
            brand: Brand::Samsung,
            support: galaxy_support(model),
        }),
    }
}
