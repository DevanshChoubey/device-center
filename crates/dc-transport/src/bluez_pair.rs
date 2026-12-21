//! BlueZ pairing: the agent and the pair flow (Galaxy Task 10).
//!
//! The logic is a pure [`PairMachine`] (inputs: agent requests, answers, the `Device::pair()`
//! result, cancel, property changes, elapsed time; outputs: [`PairEvent`]s and decisions), tested
//! without an adapter. [`pair`] is the thin shell that feeds it from `bluer`.
//!
//! Pairing is a sensitive action (CLAUDE.md): an agent request is answered only when it names the
//! device being paired, and nothing is accepted on the user's behalf. Passkeys, PINs, typed codes
//! and full addresses never reach a log or a `Debug` output.
//!
//! derived-doc: BlueZ `doc/org.bluez.Device.rst` and `doc/org.bluez.Agent.rst`
//! (<https://github.com/bluez/bluez/tree/master/doc>), read 2026-11-30.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bluer::agent::{Agent, ReqError, ReqResult};
use bluer::{Address, DeviceEvent, DeviceProperty, ErrorKind, Session};
use futures_util::{Stream, StreamExt};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep_until, timeout};

use crate::radio::{
    Answer, BOND_WATCH, CancelReason, CodeKind, PairBackend, PairError, PairEvent, PairSession,
    Paired, Prompt, pair_session,
};
use crate::{BoxFuture, BtAddr};

/// How long one setup D-Bus call (adapter, device events, agent registration) may take. bluer's
/// own limit is 120 s, past dc-api's 60 s pairing deadline.
const CALL_TIMEOUT: Duration = Duration::from_secs(5);

/// How long the attempt watches for `ServicesResolved` after `Done`. A device that connected
/// resolves its services within seconds; one that did not (earbuds back in the case) may never,
/// and the watch must not run for as long as the handle lives.
const RESOLVE_WATCH: Duration = Duration::from_secs(30);

/// Serialises pairings: BlueZ's agent is one per client, so one pairing runs at a time.
#[derive(Default)]
pub(crate) struct PairSlot(Arc<tokio::sync::Mutex<()>>);

impl PairSlot {
    /// Takes the slot, or [`PairError::Busy`] when a pairing already holds it.
    fn acquire(&self) -> Result<tokio::sync::OwnedMutexGuard<()>, PairError> {
        self.0.clone().try_lock_owned().map_err(|_| PairError::Busy)
    }
}

/// What BlueZ asked of the agent, as far as the user is concerned.
pub(crate) enum AgentRequest {
    /// `RequestConfirmation`: compare this number.
    Confirmation { passkey: u32 },
    /// `RequestPasskey`: type the passkey the device shows.
    Passkey,
    /// `RequestPinCode`: type the PIN the device shows.
    PinCode,
    /// `DisplayPasskey`: type this passkey on the device; `entered` digits arrived so far.
    DisplayPasskey { passkey: u32, entered: u16 },
    /// `DisplayPinCode`: type this PIN on the device.
    DisplayPinCode { code: String },
    /// `RequestAuthorization`: never shown, always rejected.
    Authorization,
    /// `AuthorizeService`: never shown, always rejected.
    AuthorizeService,
}

/// What the machine decides about an agent request.
pub(crate) enum RequestOutcome {
    /// Answer `Rejected`; nothing is shown.
    Reject,
    /// Show the events and wait for the user's answer to prompt `id`.
    Ask {
        id: u64,
        events: Vec<PairEvent>,
        expects: Expects,
    },
    /// Show the events, answer the agent call at once, and end the display when its cancel
    /// resolves (`generation` identifies this call).
    Display {
        generation: u64,
        events: Vec<PairEvent>,
    },
}

/// What kind of answer an open prompt takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Expects {
    /// Yes or no.
    Confirm,
    /// Six digits.
    Passkey,
    /// One to sixteen characters.
    Pin,
}

/// What an answer from the user resolves to.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Resolution {
    /// Reply to a confirmation request: accept (`true`) or reject.
    Confirm(bool),
    /// Reply to a passkey request.
    Passkey(u32),
    /// Reply to a PIN request.
    Pin(String),
    /// The answer does not fit the open prompt: the prompt closes and the agent call is answered
    /// `Rejected`, so BlueZ ends the pairing at once (as `FakeRadio` does) instead of waiting.
    Malformed,
    /// There is no open prompt (a stale answer); nothing is sent.
    Ignored,
}

impl fmt::Debug for Resolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Confirm(yes) => f.debug_tuple("Confirm").field(yes).finish(),
            Self::Passkey(_) => f.write_str("Passkey(***)"),
            Self::Pin(_) => f.write_str("Pin(***)"),
            Self::Malformed => f.write_str("Malformed"),
            Self::Ignored => f.write_str("Ignored"),
        }
    }
}

/// What a cancel does.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CancelOutcome {
    /// Drop the `pair()` future (this is what cancels it) and start the bond watch.
    DropPair(Vec<PairEvent>),
    /// The handle was dropped after the bond: stop watching. (An explicit cancel after the bond
    /// is ignored: trust, connect and `Done` still run, then the attempt ends.)
    StopWatching,
    /// Already cancelled or over.
    Nothing,
}

/// The result of `Device::pair()` for the machine.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Step {
    /// What to emit, in order.
    pub(crate) events: Vec<PairEvent>,
    /// Whether the bond exists, so trust and connect follow.
    pub(crate) bonded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// `pair()` is running.
    Pairing,
    /// Cancelled; a late bond is still reported.
    Cancelled,
    /// Bonded; watching for `ServicesResolved`.
    Bonded,
    /// Nothing more to report.
    Over,
}

/// The pure state of one pairing attempt.
pub(crate) struct PairMachine {
    target: BtAddr,
    phase: Phase,
    next_id: u64,
    open: Option<(u64, Expects)>,
    display: Option<u64>,
    shown: Option<(String, Option<u16>)>,
    we_cancelled: bool,
    we_said_no: bool,
    resolved_sent: bool,
}

/// The name of an error kind and nothing else: no message, address or other payload.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "bluer::ErrorKind is a foreign #[non_exhaustive] enum; the rest is named \"Other\""
)]
fn kind_name(kind: &ErrorKind) -> &'static str {
    match kind {
        ErrorKind::AlreadyConnected => "AlreadyConnected",
        ErrorKind::AlreadyExists => "AlreadyExists",
        ErrorKind::AuthenticationCanceled => "AuthenticationCanceled",
        ErrorKind::AuthenticationFailed => "AuthenticationFailed",
        ErrorKind::AuthenticationRejected => "AuthenticationRejected",
        ErrorKind::AuthenticationTimeout => "AuthenticationTimeout",
        ErrorKind::ConnectionAttemptFailed => "ConnectionAttemptFailed",
        ErrorKind::DoesNotExist => "DoesNotExist",
        ErrorKind::Failed => "Failed",
        ErrorKind::InProgress => "InProgress",
        ErrorKind::InvalidArguments => "InvalidArguments",
        ErrorKind::NotAvailable => "NotAvailable",
        ErrorKind::NotAuthorized => "NotAuthorized",
        ErrorKind::NotReady => "NotReady",
        ErrorKind::NotSupported => "NotSupported",
        ErrorKind::NotPermitted => "NotPermitted",
        ErrorKind::NotFound => "NotFound",
        _ => "Other",
    }
}

/// Maps the error of `Device::pair()` (spec 5.1). `we_cancelled`: we dropped the pair future;
/// `we_said_no`: the user said the numbers did not match, so BlueZ's rejection of the pairing,
/// whether it names it `AuthenticationRejected` or `AuthenticationFailed`, is that mismatch. Kinds
/// not listed give [`PairError::Transport`] with the kind's name, never success.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "bluer::ErrorKind is a foreign #[non_exhaustive] enum"
)]
pub(crate) fn map_pair_error(kind: &ErrorKind, we_cancelled: bool, we_said_no: bool) -> PairError {
    match kind {
        ErrorKind::AuthenticationTimeout => PairError::TimedOut,
        ErrorKind::AuthenticationRejected | ErrorKind::AuthenticationFailed if we_said_no => {
            PairError::Cancelled {
                reason: CancelReason::CodesDidNotMatch,
            }
        }
        ErrorKind::AuthenticationCanceled if we_cancelled => PairError::Cancelled {
            reason: CancelReason::ByUser,
        },
        ErrorKind::AuthenticationRejected
        | ErrorKind::AuthenticationFailed
        | ErrorKind::AuthenticationCanceled => PairError::Rejected,
        ErrorKind::ConnectionAttemptFailed => PairError::NotReached,
        ErrorKind::AlreadyExists => PairError::AlreadyPaired,
        ErrorKind::InProgress => PairError::Busy,
        other => PairError::Transport(kind_name(other).to_owned()),
    }
}

/// What the user sees for an agent request, if anything. Authorization requests are never shown.
pub(crate) fn prompt_of(req: AgentRequest) -> Option<Prompt> {
    match req {
        AgentRequest::Confirmation { passkey } => Some(Prompt::ConfirmNumber { passkey }),
        AgentRequest::Passkey => Some(Prompt::EnterCode {
            kind: CodeKind::Passkey,
        }),
        AgentRequest::PinCode => Some(Prompt::EnterCode {
            kind: CodeKind::Pin,
        }),
        AgentRequest::DisplayPasskey { passkey, entered } => Some(Prompt::ShowCode {
            code: format!("{passkey:06}"),
            entered: Some(entered),
        }),
        AgentRequest::DisplayPinCode { code } => Some(Prompt::ShowCode {
            code,
            entered: None,
        }),
        AgentRequest::Authorization | AgentRequest::AuthorizeService => None,
    }
}

/// What the next answer from the queue does.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Routed {
    /// The cancel latch was set: the answer is dropped unread.
    Cancelled(CancelOutcome),
    /// The answer, resolved against the open prompt.
    Resolved(Resolution),
}

/// Acts on one queued answer, checking the cancel latch first: an answer waiting in the queue
/// never wins over a Cancel that came after it.
pub(crate) fn route_answer(m: &mut PairMachine, cancelled: bool, a: Answer) -> Routed {
    if cancelled {
        Routed::Cancelled(m.on_cancel())
    } else {
        Routed::Resolved(m.on_answer(a))
    }
}

impl PairMachine {
    /// A machine for pairing with `target`.
    pub(crate) fn new(target: BtAddr) -> Self {
        Self {
            target,
            phase: Phase::Pairing,
            next_id: 0,
            open: None,
            display: None,
            shown: None,
            we_cancelled: false,
            we_said_no: false,
            resolved_sent: false,
        }
    }

    /// Decides an agent request from `from`. Only the device being paired, while pairing runs,
    /// is ever shown; everything else is rejected, never accepted.
    pub(crate) fn on_request(&mut self, from: BtAddr, req: AgentRequest) -> RequestOutcome {
        if from != self.target || self.phase != Phase::Pairing {
            tracing::debug!("agent request rejected: not the device being paired");
            return RequestOutcome::Reject;
        }
        let expects = match &req {
            AgentRequest::Confirmation { .. } => Some(Expects::Confirm),
            AgentRequest::Passkey => Some(Expects::Passkey),
            AgentRequest::PinCode => Some(Expects::Pin),
            AgentRequest::DisplayPasskey { .. } | AgentRequest::DisplayPinCode { .. } => None,
            AgentRequest::Authorization | AgentRequest::AuthorizeService => {
                tracing::debug!("authorization request rejected");
                return RequestOutcome::Reject;
            }
        };
        let Some(prompt) = prompt_of(req) else {
            return RequestOutcome::Reject;
        };
        tracing::trace!(?prompt, "agent request");
        if let Some(expects) = expects {
            self.next_id = self.next_id.saturating_add(1);
            let id = self.next_id;
            self.open = Some((id, expects));
            self.shown = None;
            return RequestOutcome::Ask {
                id,
                events: vec![PairEvent::Prompt(prompt)],
                expects,
            };
        }
        let key = match &prompt {
            Prompt::ShowCode { code, entered } => Some((code.clone(), *entered)),
            Prompt::ConfirmNumber { .. } | Prompt::EnterCode { .. } => None,
        };
        self.next_id = self.next_id.saturating_add(1);
        let generation = self.next_id;
        self.display = Some(generation);
        let events = if self.shown == key {
            Vec::new()
        } else {
            self.shown = key;
            vec![PairEvent::Prompt(prompt)]
        };
        RequestOutcome::Display { generation, events }
    }

    /// Resolves the user's answer against the open prompt. An answer that does not fit closes the
    /// prompt as [`Resolution::Malformed`]; an answer with no open prompt is
    /// [`Resolution::Ignored`].
    pub(crate) fn on_answer(&mut self, a: Answer) -> Resolution {
        tracing::trace!(answer = ?a, "answer");
        let Some((_, expects)) = self.open else {
            return Resolution::Ignored;
        };
        let resolution = match expects {
            Expects::Confirm => match a {
                Answer::Yes => Resolution::Confirm(true),
                Answer::No => {
                    self.we_said_no = true;
                    Resolution::Confirm(false)
                }
                Answer::Code(_) => Resolution::Malformed,
            },
            Expects::Passkey => match a {
                Answer::Code(text) => parse_passkey(&text),
                Answer::Yes | Answer::No => Resolution::Malformed,
            },
            Expects::Pin => match a {
                Answer::Code(text) if (1..=16).contains(&text.chars().count()) => {
                    Resolution::Pin(text)
                }
                Answer::Code(_) | Answer::Yes | Answer::No => Resolution::Malformed,
            },
        };
        if resolution == Resolution::Malformed {
            tracing::debug!(?expects, "an answer that does not fit the prompt: rejected");
        }
        self.open = None;
        resolution
    }

    /// The agent call for prompt `id` was dropped (BlueZ `Cancel`). Ends the prompt if it was
    /// still unanswered.
    pub(crate) fn on_dropped(&mut self, id: u64) -> Vec<PairEvent> {
        match self.open {
            Some((open, _)) if open == id => {
                self.open = None;
                vec![PairEvent::PromptEnded]
            }
            Some(_) | None => Vec::new(),
        }
    }

    /// The `cancel` of display call `generation` resolved. Ends the display if it is the latest.
    pub(crate) fn on_display_ended(&mut self, generation: u64) -> Vec<PairEvent> {
        if self.display == Some(generation) {
            self.display = None;
            self.shown = None;
            vec![PairEvent::PromptEnded]
        } else {
            Vec::new()
        }
    }

    /// The user (or the dropped handle) cancelled.
    pub(crate) fn on_cancel(&mut self) -> CancelOutcome {
        match self.phase {
            Phase::Pairing => {
                self.phase = Phase::Cancelled;
                self.we_cancelled = true;
                CancelOutcome::DropPair(self.end_prompts())
            }
            // An explicit cancel after the bond is ignored: trust, connect and `Done` still run.
            Phase::Bonded | Phase::Cancelled | Phase::Over => CancelOutcome::Nothing,
        }
    }

    /// The handle was dropped: a cancel before the bond, and a stop after it.
    pub(crate) fn on_handle_closed(&mut self) -> CancelOutcome {
        if self.phase == Phase::Bonded {
            CancelOutcome::StopWatching
        } else {
            self.on_cancel()
        }
    }

    /// The result of `Device::pair()`.
    pub(crate) fn on_pair_result(&mut self, r: Result<(), ErrorKind>) -> Step {
        let mut events = self.end_prompts();
        match r {
            Ok(()) => {
                self.phase = Phase::Bonded;
                events.push(PairEvent::Bonded);
                Step {
                    events,
                    bonded: true,
                }
            }
            Err(kind) => {
                self.phase = Phase::Over;
                events.push(PairEvent::Done(Err(map_pair_error(
                    &kind,
                    self.we_cancelled,
                    self.we_said_no,
                ))));
                Step {
                    events,
                    bonded: false,
                }
            }
        }
    }

    /// Trust and connect finished after the bond. A failure of either is in [`Paired`], never a
    /// pairing failure.
    pub(crate) fn on_trust_connect(trusted: bool, connected: bool) -> Vec<PairEvent> {
        vec![PairEvent::Done(Ok(Paired { trusted, connected }))]
    }

    /// `Paired(true)` arrived `since_cancel` after the cancel.
    pub(crate) fn on_paired_property(&mut self, since_cancel: Duration) -> Vec<PairEvent> {
        if self.phase == Phase::Cancelled && since_cancel <= BOND_WATCH {
            self.phase = Phase::Over;
            vec![PairEvent::BondedAfterCancel]
        } else {
            Vec::new()
        }
    }

    /// The bond watch ran out; `is_paired` is the one read made then.
    pub(crate) fn on_watch_expired(&mut self, is_paired: bool) -> Vec<PairEvent> {
        if self.phase != Phase::Cancelled {
            return Vec::new();
        }
        self.phase = Phase::Over;
        if is_paired {
            vec![PairEvent::BondedAfterCancel]
        } else {
            Vec::new()
        }
    }

    /// `ServicesResolved` is true: reported once, and only after the bond.
    pub(crate) fn on_services_resolved(&mut self) -> Vec<PairEvent> {
        if self.phase == Phase::Bonded && !self.resolved_sent {
            self.resolved_sent = true;
            vec![PairEvent::ServicesResolved]
        } else {
            Vec::new()
        }
    }

    /// Whether the bond exists.
    pub(crate) fn is_bonded(&self) -> bool {
        self.phase == Phase::Bonded
    }

    /// Closes whatever prompt or display is open.
    fn end_prompts(&mut self) -> Vec<PairEvent> {
        let open = self.open.take().is_some();
        let displayed = self.display.take().is_some();
        self.shown = None;
        if open || displayed {
            vec![PairEvent::PromptEnded]
        } else {
            Vec::new()
        }
    }
}

/// A typed passkey: digits only, one to six of them; anything else is malformed.
fn parse_passkey(text: &str) -> Resolution {
    if text.is_empty() || text.len() > 6 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Resolution::Malformed;
    }
    text.parse()
        .map_or(Resolution::Malformed, Resolution::Passkey)
}

// ---- The thin bluer shell -------------------------------------------------------------------

/// What the agent handlers and the attempt's task share.
struct Shared {
    machine: Mutex<PairMachine>,
    /// Where the user's answer to the open prompt goes.
    pending: Mutex<Option<oneshot::Sender<Resolution>>>,
    /// `None` once the attempt has ended: then `events` is closed for the handle's holder.
    events: Mutex<Option<mpsc::Sender<PairEvent>>>,
    runtime: Handle,
}

/// Ends an unanswered prompt when the agent call that asked it is dropped (BlueZ `Cancel`).
struct PromptGuard {
    shared: Arc<Shared>,
    id: u64,
}

impl Drop for PromptGuard {
    fn drop(&mut self) {
        let events = self.shared.machine(|m| m.on_dropped(self.id));
        if !events.is_empty() {
            let shared = self.shared.clone();
            self.shared.runtime.spawn(async move {
                shared.emit(events).await;
            });
        }
    }
}

impl Shared {
    fn machine<R>(&self, f: impl FnOnce(&mut PairMachine) -> R) -> R {
        f(&mut self.machine.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Sends `events` in order. Returns `false` when nobody listens any more.
    async fn emit(&self, events: Vec<PairEvent>) -> bool {
        let tx = self
            .events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(tx) = tx else {
            return false;
        };
        for event in events {
            if tx.send(event).await.is_err() {
                return false;
            }
        }
        true
    }

    /// Closes `events`: the attempt is over, whoever still holds the handle sees the end.
    fn close(&self) {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }

    /// Hands the user's resolved answer to the agent call waiting for it.
    fn deliver(&self, r: Resolution) {
        let tx = self
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(tx) = tx {
            tx.send(r).ok();
        }
    }

    /// A request that waits for the user.
    async fn ask(self: Arc<Self>, from: Address, req: AgentRequest) -> ReqResult<Resolution> {
        match self.machine(|m| m.on_request(BtAddr(from.0), req)) {
            RequestOutcome::Ask {
                id,
                events,
                expects,
            } => {
                tracing::trace!(?expects, "waiting for the user");
                let (tx, rx) = oneshot::channel();
                *self.pending.lock().unwrap_or_else(PoisonError::into_inner) = Some(tx);
                let _guard = PromptGuard {
                    shared: self.clone(),
                    id,
                };
                self.emit(events).await;
                rx.await.map_err(|_| ReqError::Canceled)
            }
            RequestOutcome::Reject | RequestOutcome::Display { .. } => Err(ReqError::Rejected),
        }
    }

    /// A request that only shows a code. Answered at once; the display ends with `cancel`.
    async fn display(
        self: Arc<Self>,
        from: Address,
        req: AgentRequest,
        cancel: oneshot::Receiver<()>,
    ) -> ReqResult<()> {
        match self.machine(|m| m.on_request(BtAddr(from.0), req)) {
            RequestOutcome::Display { generation, events } => {
                self.emit(events).await;
                let shared = self.clone();
                self.runtime.spawn(async move {
                    // Resolves on the cancel and when the call is dropped alike.
                    cancel.await.ok();
                    let ended = shared.machine(|m| m.on_display_ended(generation));
                    shared.emit(ended).await;
                });
                Ok(())
            }
            RequestOutcome::Reject | RequestOutcome::Ask { .. } => Err(ReqError::Rejected),
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one closure per BlueZ agent method, each a few lines"
)]
/// The agent: every handler is filtered by device inside [`PairMachine::on_request`].
fn build_agent(shared: &Arc<Shared>) -> Agent {
    let s = shared.clone();
    let request_confirmation: bluer::agent::RequestConfirmationFn = Box::new(move |r| {
        let s = s.clone();
        Box::pin(async move {
            let req = AgentRequest::Confirmation { passkey: r.passkey };
            match s.ask(r.device, req).await? {
                Resolution::Confirm(true) => Ok(()),
                Resolution::Confirm(false)
                | Resolution::Passkey(_)
                | Resolution::Pin(_)
                | Resolution::Malformed
                | Resolution::Ignored => Err(ReqError::Rejected),
            }
        })
    });
    let s = shared.clone();
    let request_passkey: bluer::agent::RequestPasskeyFn = Box::new(move |r| {
        let s = s.clone();
        Box::pin(async move {
            match s.ask(r.device, AgentRequest::Passkey).await? {
                Resolution::Passkey(n) => Ok(n),
                Resolution::Confirm(_)
                | Resolution::Pin(_)
                | Resolution::Malformed
                | Resolution::Ignored => Err(ReqError::Rejected),
            }
        })
    });
    let s = shared.clone();
    let request_pin_code: bluer::agent::RequestPinCodeFn = Box::new(move |r| {
        let s = s.clone();
        Box::pin(async move {
            match s.ask(r.device, AgentRequest::PinCode).await? {
                Resolution::Pin(code) => Ok(code),
                Resolution::Confirm(_)
                | Resolution::Passkey(_)
                | Resolution::Malformed
                | Resolution::Ignored => Err(ReqError::Rejected),
            }
        })
    });
    let s = shared.clone();
    let display_passkey: bluer::agent::DisplayPasskeyFn = Box::new(move |r| {
        let s = s.clone();
        Box::pin(async move {
            let req = AgentRequest::DisplayPasskey {
                passkey: r.passkey,
                entered: r.entered,
            };
            s.display(r.device, req, r.cancel).await
        })
    });
    let s = shared.clone();
    let display_pin_code: bluer::agent::DisplayPinCodeFn = Box::new(move |r| {
        let s = s.clone();
        Box::pin(async move {
            let req = AgentRequest::DisplayPinCode { code: r.pincode };
            s.display(r.device, req, r.cancel).await
        })
    });
    let s = shared.clone();
    let request_authorization: bluer::agent::RequestAuthorizationFn = Box::new(move |r| {
        let s = s.clone();
        Box::pin(async move {
            s.machine(|m| m.on_request(BtAddr(r.device.0), AgentRequest::Authorization));
            Err(ReqError::Rejected)
        })
    });
    let s = shared.clone();
    let authorize_service: bluer::agent::AuthorizeServiceFn = Box::new(move |r| {
        let s = s.clone();
        Box::pin(async move {
            s.machine(|m| m.on_request(BtAddr(r.device.0), AgentRequest::AuthorizeService));
            Err(ReqError::Rejected)
        })
    });
    Agent {
        request_default: false,
        request_confirmation: Some(request_confirmation),
        request_passkey: Some(request_passkey),
        request_pin_code: Some(request_pin_code),
        display_passkey: Some(display_passkey),
        display_pin_code: Some(display_pin_code),
        request_authorization: Some(request_authorization),
        authorize_service: Some(authorize_service),
        ..Default::default()
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "bluer::ErrorKind is a foreign #[non_exhaustive] enum"
)]
/// The name of an error kind for a setup failure (nothing else of the error is kept).
fn setup_error(e: &bluer::Error) -> PairError {
    match &e.kind {
        ErrorKind::AlreadyExists | ErrorKind::InProgress => PairError::Busy,
        other => PairError::Transport(kind_name(other).to_owned()),
    }
}

/// The device calls an attempt makes; [`bluer::Device`] in production, a script in tests.
trait Dev: Clone + Send + Sync + 'static {
    /// `Device::pair()`. Dropping the future cancels the pairing.
    fn pair(&self) -> PairFuture;
    fn set_trusted(&self) -> BoxFuture<'_, bluer::Result<()>>;
    fn connect(&self) -> BoxFuture<'_, bluer::Result<()>>;
    fn is_paired(&self) -> BoxFuture<'_, bluer::Result<bool>>;
    fn is_services_resolved(&self) -> BoxFuture<'_, bluer::Result<bool>>;
}

impl Dev for bluer::Device {
    fn pair(&self) -> PairFuture {
        let device = self.clone();
        Box::pin(async move { device.pair().await })
    }
    fn set_trusted(&self) -> BoxFuture<'_, bluer::Result<()>> {
        Box::pin(bluer::Device::set_trusted(self, true))
    }
    fn connect(&self) -> BoxFuture<'_, bluer::Result<()>> {
        Box::pin(bluer::Device::connect(self))
    }
    fn is_paired(&self) -> BoxFuture<'_, bluer::Result<bool>> {
        Box::pin(bluer::Device::is_paired(self))
    }
    fn is_services_resolved(&self) -> BoxFuture<'_, bluer::Result<bool>> {
        Box::pin(bluer::Device::is_services_resolved(self))
    }
}

type DeviceEvents = std::pin::Pin<Box<dyn Stream<Item = DeviceEvent> + Send>>;
type PairFuture = std::pin::Pin<Box<dyn std::future::Future<Output = bluer::Result<()>> + Send>>;

/// Waits until `deadline`, or forever when there is none.
async fn until(deadline: Option<Instant>) {
    match deadline {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// Pairs with `addr` on `session`, its tasks running on `runtime`, holding `slot` meanwhile.
///
/// One attempt at a time: a second call while one holds the slot returns [`PairError::Busy`].
/// Each setup call is bounded by [`CALL_TIMEOUT`], and dropping this future at any point leaves
/// no agent registered. The attempt holds the slot and the agent until it sends `Done` (or ends
/// without one); the bounded `ServicesResolved` watch after `Done` holds neither.
pub(crate) fn pair<'a>(
    session: &'a Session,
    runtime: &'a Handle,
    slot: &'a PairSlot,
    addr: BtAddr,
) -> BoxFuture<'a, Result<PairSession, PairError>> {
    Box::pin(async move {
        let slot_guard = slot.acquire()?;
        let adapter = bounded(crate::bluez::adapters::preferred(session)).await?;
        let device = adapter
            .device(Address(addr.0))
            .map_err(|e| setup_error(&e))?;
        let dev_events: DeviceEvents = Box::pin(bounded(device.events()).await?);
        let (handle, backend) = pair_session();
        let PairBackend {
            events,
            answers,
            cancel,
        } = backend;
        let shared = Arc::new(Shared {
            machine: Mutex::new(PairMachine::new(addr)),
            pending: Mutex::new(None),
            events: Mutex::new(Some(events)),
            runtime: runtime.clone(),
        });
        // The last fallible step, and the only one that leaves something behind: from here on
        // nothing awaits, so the attempt starts holding the agent.
        let agent = {
            let session = session.clone();
            let agent = build_agent(&shared);
            register_detached(runtime, async move { session.register_agent(agent).await }).await?
        };
        let attempt = Attempt::new(device, shared, answers, cancel, dev_events);
        attempt.start(runtime, (slot_guard, agent));
        Ok(handle)
    })
}

/// A setup call that did not answer within [`CALL_TIMEOUT`].
fn setup_timed_out() -> PairError {
    PairError::Transport("Timeout".to_owned())
}

/// Runs one setup call bounded by [`CALL_TIMEOUT`]. Only for calls that leave nothing behind
/// when dropped half way (not `RegisterAgent`: see [`register_detached`]).
async fn bounded<T>(
    call: impl std::future::Future<Output = bluer::Result<T>>,
) -> Result<T, PairError> {
    timeout(CALL_TIMEOUT, call)
        .await
        .map_err(|_| setup_timed_out())?
        .map_err(|e| setup_error(&e))
}

/// Registers the agent with `register`, run to its end on `runtime` whatever happens to the
/// caller, and waits at most [`CALL_TIMEOUT`] for it.
///
/// bluer 0.17.4 (`agent.rs`, `RegisteredAgent::register`) arranges the `UnregisterAgent` call
/// only once `RegisterAgent` has returned, and the handle it returns is the only way to make it.
/// A registration future dropped mid-call (dc-api's pairing deadline dropping [`pair`], or a
/// bound around the call) would leave an agent registered that nothing unregisters, and every
/// later pairing would be refused. So the call is never dropped: when nobody waits for its
/// handle any more, the handle is dropped where it lands, which unregisters the agent.
async fn register_detached<H: Send + 'static>(
    runtime: &Handle,
    register: impl std::future::Future<Output = bluer::Result<H>> + Send + 'static,
) -> Result<H, PairError> {
    let (tx, rx) = oneshot::channel();
    runtime.spawn(async move {
        // A send to a receiver that is gone hands the handle back, and dropping it unregisters.
        tx.send(register.await).ok();
    });
    match timeout(CALL_TIMEOUT, rx).await {
        Ok(Ok(registered)) => registered.map_err(|e| setup_error(&e)),
        // The task was dropped unfinished: the runtime is shutting down.
        Ok(Err(_)) => Err(PairError::Transport("Other".to_owned())),
        Err(_) => Err(setup_timed_out()),
    }
}

/// One pairing attempt's task state.
struct Attempt<D: Dev> {
    device: D,
    shared: Arc<Shared>,
    answers: mpsc::Receiver<Answer>,
    cancel: tokio::sync::watch::Receiver<bool>,
    dev_events: DeviceEvents,
    pair_fut: Option<PairFuture>,
    cancelled_at: Option<Instant>,
    /// Whether `dev_events` is still polled; bluer ends it when any device interface goes away.
    events_open: bool,
    /// The slot guard and the agent registration, released just before `Done` is sent.
    held: Option<Box<dyn Send>>,
    /// When the `ServicesResolved` watch after `Done` gives up.
    resolve_by: Option<Instant>,
}

/// Whether the attempt goes on.
#[derive(PartialEq, Eq)]
enum Flow {
    Continue,
    End,
}

impl<D: Dev> Attempt<D> {
    fn new(
        device: D,
        shared: Arc<Shared>,
        answers: mpsc::Receiver<Answer>,
        cancel: tokio::sync::watch::Receiver<bool>,
        dev_events: DeviceEvents,
    ) -> Self {
        let pair_fut = Some(device.pair());
        Self {
            device,
            shared,
            answers,
            cancel,
            dev_events,
            pair_fut,
            cancelled_at: None,
            events_open: true,
            held: None,
            resolve_by: None,
        }
    }

    /// Runs the attempt on `runtime`. `held` (the slot guard and the agent) is released just
    /// before `Done` is sent, or when the attempt ends without one; then `events` is closed when
    /// the attempt ends, whether or not the caller still holds the handle.
    fn start(mut self, runtime: &Handle, held: impl Send + 'static) {
        self.held = Some(Box::new(held));
        runtime.spawn(async move {
            let shared = self.shared.clone();
            self.run().await;
            shared.close();
        });
    }

    async fn run(mut self) {
        let mut cancel_open = true;
        let mut answers_open = true;
        loop {
            let deadline = self.cancelled_at.and_then(|at| at.checked_add(BOND_WATCH));
            let flow = tokio::select! {
                biased;
                changed = self.cancel.changed(), if cancel_open => {
                    // An explicit cancel is acted on before Bonded and ignored after it. A closed
                    // watch (the handle was dropped) cancels before Bonded and stops watching
                    // after it.
                    if changed.is_err() {
                        cancel_open = false;
                        let outcome = self.shared.machine(PairMachine::on_handle_closed);
                        self.apply_cancel(outcome).await;
                        Flow::End
                    } else {
                        self.cancel_now().await
                    }
                }
                answer = self.answers.recv(), if answers_open => {
                    if let Some(a) = answer {
                        self.answer(a).await
                    } else {
                        answers_open = false;
                        Flow::Continue
                    }
                }
                result = poll_pair(&mut self.pair_fut), if self.pair_fut.is_some() => {
                    self.paired(result).await
                }
                event = self.dev_events.next(), if self.events_open => {
                    if let Some(e) = event {
                        self.device_event(e).await
                    } else {
                        // bluer ends this stream when any interface of the device goes away. That
                        // is not the end of the pairing: stop reading it, never drop `pair_fut`.
                        self.events_open = false;
                        self.stream_ended()
                    }
                }
                () = until(deadline), if deadline.is_some() => self.watch_expired().await,
                // The post-`Done` watch ran out: nothing more will be reported.
                () = until(self.resolve_by), if self.resolve_by.is_some() => Flow::End,
            };
            if flow == Flow::End {
                return;
            }
        }
    }

    /// The device's event stream ended. Once the bond is reported nothing more can say the
    /// services resolved, so the attempt ends; before that it carries on.
    fn stream_ended(&self) -> Flow {
        if self.shared.machine(|m| m.is_bonded()) {
            Flow::End
        } else {
            Flow::Continue
        }
    }

    /// Sends `events`; holds no borrow of `self` across the await (the stream and the pair
    /// future inside it are `Send` but not `Sync`).
    fn send(
        &self,
        events: Vec<PairEvent>,
    ) -> impl std::future::Future<Output = Flow> + Send + use<D> {
        let shared = self.shared.clone();
        async move {
            if shared.emit(events).await {
                Flow::Continue
            } else {
                Flow::End
            }
        }
    }

    /// Checks the latch before acting on an answer.
    async fn answer(&mut self, a: Answer) -> Flow {
        let latched = *self.cancel.borrow();
        let routed = self.shared.machine(|m| route_answer(m, latched, a));
        match routed {
            Routed::Cancelled(outcome) => self.apply_cancel(outcome).await,
            Routed::Resolved(Resolution::Ignored) => Flow::Continue,
            Routed::Resolved(r) => {
                self.shared.deliver(r);
                Flow::Continue
            }
        }
    }

    async fn cancel_now(&mut self) -> Flow {
        let outcome = self.shared.machine(PairMachine::on_cancel);
        self.apply_cancel(outcome).await
    }

    async fn apply_cancel(&mut self, outcome: CancelOutcome) -> Flow {
        match outcome {
            CancelOutcome::DropPair(events) => {
                // Dropping the future is what makes bluer call `CancelPairing`.
                self.pair_fut = None;
                self.cancelled_at = Some(Instant::now());
                self.send(events).await
            }
            CancelOutcome::StopWatching => Flow::End,
            CancelOutcome::Nothing => Flow::Continue,
        }
    }

    async fn paired(&mut self, result: bluer::Result<()>) -> Flow {
        self.pair_fut = None;
        let step = self
            .shared
            .machine(|m| m.on_pair_result(result.map_err(|e| e.kind)));
        // Trust starts before anything can end the attempt: the user confirmed that the app
        // marks the device trusted, and a dropped handle must not undo that.
        let trust = step.bonded.then(|| self.start_trust());
        if !step.bonded {
            // `Done(Err)` is in these events: free the slot and the agent before it can be seen,
            // so a Retry at once is not a false Busy.
            self.held = None;
        }
        if self.send(step.events).await == Flow::End {
            return Flow::End;
        }
        let Some(trust) = trust else {
            return Flow::End;
        };
        // Trust and connect after the bond; a failure is reported in `Paired`, never as unpaired.
        let Some((trusted, connected)) = self.trust_and_connect(trust).await else {
            return Flow::End;
        };
        self.finish(trusted, connected).await
    }

    /// Marks the device trusted in a task of its own, bounded by [`CALL_TIMEOUT`], which neither a
    /// dropped handle nor the end of the attempt aborts. Resolves to whether BlueZ confirmed it.
    fn start_trust(&self) -> tokio::task::JoinHandle<bool> {
        let device = self.device.clone();
        self.shared.runtime.spawn(async move {
            match timeout(CALL_TIMEOUT, device.set_trusted()).await {
                Ok(Ok(())) => true,
                Ok(Err(e)) => {
                    tracing::debug!(kind = kind_name(&e.kind), "trust after bonding");
                    false
                }
                Err(_) => {
                    tracing::debug!("trust after bonding: no answer in time");
                    false
                }
            }
        })
    }

    /// Waits for `trust`, then connects. `None` when the handle was dropped meanwhile (an explicit
    /// cancel does not stop this); the trust task still runs to its end.
    async fn trust_and_connect(
        &mut self,
        trust: tokio::task::JoinHandle<bool>,
    ) -> Option<(bool, bool)> {
        let device = &self.device;
        let cancel = &mut self.cancel;
        tokio::select! {
            biased;
            () = async { while cancel.changed().await.is_ok() {} } => None,
            r = async {
                let trusted = trust.await.unwrap_or(false);
                let connected = device.connect().await;
                if let Err(e) = &connected {
                    tracing::debug!(kind = kind_name(&e.kind), "connect after bonding");
                }
                (trusted, connected.is_ok())
            } => Some(r),
        }
    }

    /// Releases the slot and the agent, sends `Done`, and watches for `ServicesResolved` for at
    /// most [`RESOLVE_WATCH`].
    async fn finish(&mut self, trusted: bool, connected: bool) -> Flow {
        // Before `Done` can be seen: whoever sees it may start the next pairing at once.
        self.held = None;
        let done = PairMachine::on_trust_connect(trusted, connected);
        if self.send(done).await == Flow::End {
            return Flow::End;
        }
        let resolved = timeout(CALL_TIMEOUT, self.device.is_services_resolved())
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(false);
        if resolved {
            let resolved = self.shared.machine(PairMachine::on_services_resolved);
            self.send(resolved).await;
            // Done and ServicesResolved are both out: nothing is left to report.
            return Flow::End;
        }
        if self.events_open {
            self.resolve_by = Instant::now().checked_add(RESOLVE_WATCH);
            Flow::Continue
        } else {
            // Nothing can announce `ServicesResolved` any more.
            Flow::End
        }
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "bluer::DeviceProperty is a foreign #[non_exhaustive] enum"
    )]
    async fn device_event(&mut self, event: DeviceEvent) -> Flow {
        let DeviceEvent::PropertyChanged(property) = event;
        let events = match property {
            DeviceProperty::Paired(true) => {
                let since = self.cancelled_at.map_or(Duration::ZERO, |at| at.elapsed());
                self.shared.machine(|m| m.on_paired_property(since))
            }
            DeviceProperty::ServicesResolved(true) => {
                self.shared.machine(PairMachine::on_services_resolved)
            }
            _ => return Flow::Continue,
        };
        let last = events.contains(&PairEvent::BondedAfterCancel)
            || events.contains(&PairEvent::ServicesResolved);
        if self.send(events).await == Flow::End || last {
            Flow::End
        } else {
            Flow::Continue
        }
    }

    async fn watch_expired(&mut self) -> Flow {
        // A read that stalls or fails is "not confirmed", never "paired": dc-api settles after
        // its own bound, and an unbounded read here would outlive it and make a retry look Busy.
        let paired = timeout(CALL_TIMEOUT, self.device.is_paired())
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(false);
        let events = self.shared.machine(|m| m.on_watch_expired(paired));
        self.send(events).await;
        Flow::End
    }
}

async fn poll_pair(fut: &mut Option<PairFuture>) -> bluer::Result<()> {
    match fut {
        Some(f) => f.await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use tracing::field::{Field, Visit};
    use tracing::{Event, Metadata, Subscriber, span};

    use super::*;

    const A: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
    const B: BtAddr = BtAddr([2, 0, 0, 0, 0, 2]);

    fn machine() -> PairMachine {
        PairMachine::new(A)
    }

    fn ask(m: &mut PairMachine, req: AgentRequest) -> (u64, Vec<PairEvent>, Expects) {
        match m.on_request(A, req) {
            RequestOutcome::Ask {
                id,
                events,
                expects,
            } => (id, events, expects),
            RequestOutcome::Reject | RequestOutcome::Display { .. } => {
                panic!("expected an Ask")
            }
        }
    }

    fn display(m: &mut PairMachine, passkey: u32, entered: u16) -> (u64, Vec<PairEvent>) {
        match m.on_request(A, AgentRequest::DisplayPasskey { passkey, entered }) {
            RequestOutcome::Display { generation, events } => (generation, events),
            RequestOutcome::Reject | RequestOutcome::Ask { .. } => panic!("expected a Display"),
        }
    }

    fn code(code: &str, entered: Option<u16>) -> Prompt {
        Prompt::ShowCode {
            code: code.to_owned(),
            entered,
        }
    }

    fn show(c: &str, entered: Option<u16>) -> PairEvent {
        PairEvent::Prompt(code(c, entered))
    }

    /// A scripted device: the pair future waits for `pair_tx`, and says whether it was dropped
    /// (which is what makes bluer send `CancelPairing`).
    #[derive(Clone)]
    struct FakeDev {
        pair_rx: Arc<Mutex<Option<oneshot::Receiver<bluer::Result<()>>>>>,
        pair_dropped: Arc<std::sync::atomic::AtomicBool>,
        paired: bool,
        resolved: bool,
        gate: Option<Arc<tokio::sync::Notify>>,
        /// Whether `connect` succeeds.
        connects: bool,
        /// Whether `is_paired` answers.
        paired_read: PairedRead,
        /// Set once `set_trusted` has run to its end.
        trusted: Arc<std::sync::atomic::AtomicBool>,
    }

    /// Whether the scripted `is_paired` answers.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum PairedRead {
        Answers,
        Stalls,
    }

    struct DropFlag(Arc<std::sync::atomic::AtomicBool>);

    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    impl Dev for FakeDev {
        fn pair(&self) -> PairFuture {
            let rx = self.pair_rx.lock().unwrap().take();
            let flag = DropFlag(self.pair_dropped.clone());
            Box::pin(async move {
                let _flag = flag;
                match rx {
                    Some(rx) => match rx.await {
                        Ok(r) => r,
                        Err(_) => std::future::pending().await,
                    },
                    None => std::future::pending().await,
                }
            })
        }
        fn set_trusted(&self) -> BoxFuture<'_, bluer::Result<()>> {
            let gate = self.gate.clone();
            let trusted = self.trusted.clone();
            Box::pin(async move {
                if let Some(gate) = gate {
                    gate.notified().await;
                }
                trusted.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            })
        }
        fn connect(&self) -> BoxFuture<'_, bluer::Result<()>> {
            let connects = self.connects;
            Box::pin(async move {
                if connects {
                    Ok(())
                } else {
                    Err(bluer::Error {
                        kind: ErrorKind::ConnectionAttemptFailed,
                        message: String::new(),
                    })
                }
            })
        }
        fn is_paired(&self) -> BoxFuture<'_, bluer::Result<bool>> {
            let paired = self.paired;
            let stalls = self.paired_read == PairedRead::Stalls;
            Box::pin(async move {
                if stalls {
                    std::future::pending().await
                } else {
                    Ok(paired)
                }
            })
        }
        fn is_services_resolved(&self) -> BoxFuture<'_, bluer::Result<bool>> {
            let resolved = self.resolved;
            Box::pin(async move { Ok(resolved) })
        }
    }

    struct Rig {
        handle: PairSession,
        slot: PairSlot,
        shared: Arc<Shared>,
        dev_tx: Option<mpsc::Sender<DeviceEvent>>,
        pair_tx: oneshot::Sender<bluer::Result<()>>,
        pair_dropped: Arc<std::sync::atomic::AtomicBool>,
        /// Set when the attempt lets go of its agent registration.
        agent_dropped: Arc<std::sync::atomic::AtomicBool>,
        /// Set once `set_trusted` has run to its end.
        trusted: Arc<std::sync::atomic::AtomicBool>,
    }

    /// An `Attempt` over a scripted device, started as `pair()` starts it.
    fn rig(paired: bool, resolved: bool) -> Rig {
        rig_with(paired, resolved, None, true)
    }

    /// Like `rig`; with a `gate`, `set_trusted` waits for `gate.notify_one()`.
    fn rig_gated(paired: bool, resolved: bool, gate: Option<&Arc<tokio::sync::Notify>>) -> Rig {
        rig_with(paired, resolved, gate, true)
    }

    /// Like `rig_gated`; `connects` says whether `connect` succeeds.
    fn rig_with(
        paired: bool,
        resolved: bool,
        gate: Option<&Arc<tokio::sync::Notify>>,
        connects: bool,
    ) -> Rig {
        rig_full(paired, resolved, gate, connects, PairedRead::Answers)
    }

    /// Like `rig_with`; `paired_read` says whether `is_paired` answers.
    fn rig_full(
        paired: bool,
        resolved: bool,
        gate: Option<&Arc<tokio::sync::Notify>>,
        connects: bool,
        paired_read: PairedRead,
    ) -> Rig {
        let (handle, backend) = pair_session();
        let PairBackend {
            events,
            answers,
            cancel,
        } = backend;
        let shared = Arc::new(Shared {
            machine: Mutex::new(PairMachine::new(A)),
            pending: Mutex::new(None),
            events: Mutex::new(Some(events)),
            runtime: Handle::current(),
        });
        let slot = PairSlot::default();
        let guard = slot.acquire().unwrap();
        let (dev_tx, dev_rx) = mpsc::channel(8);
        let stream: DeviceEvents = Box::pin(futures_util::stream::unfold(dev_rx, |mut rx| async {
            rx.recv().await.map(|e| (e, rx))
        }));
        let (pair_tx, pair_rx) = oneshot::channel();
        let pair_dropped = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let agent_dropped = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let trusted = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let dev = FakeDev {
            pair_rx: Arc::new(Mutex::new(Some(pair_rx))),
            pair_dropped: pair_dropped.clone(),
            paired,
            resolved,
            gate: gate.cloned(),
            connects,
            paired_read,
            trusted: trusted.clone(),
        };
        // What `pair()` hands over: the slot guard and the agent registration.
        let agent = DropFlag(agent_dropped.clone());
        Attempt::new(dev, shared.clone(), answers, cancel, stream)
            .start(&Handle::current(), (guard, agent));
        Rig {
            handle,
            slot,
            shared,
            dev_tx: Some(dev_tx),
            pair_tx,
            pair_dropped,
            agent_dropped,
            trusted,
        }
    }

    fn flag(f: &std::sync::atomic::AtomicBool) -> bool {
        f.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn resolved_event() -> DeviceEvent {
        DeviceEvent::PropertyChanged(DeviceProperty::ServicesResolved(true))
    }

    fn dropped(rig: &Rig) -> bool {
        rig.pair_dropped.load(std::sync::atomic::Ordering::SeqCst)
    }

    #[tokio::test(start_paused = true)]
    async fn a_device_stream_ending_does_not_cancel_the_pairing() {
        let mut rig = rig(false, false);
        // bluer ends the stream when any interface of the device is removed.
        rig.dev_tx.take();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(
            !dropped(&rig),
            "pair() was dropped, which sends CancelPairing"
        );
        rig.pair_tx.send(Ok(())).unwrap();
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::Done(Ok(Paired {
                trusted: true,
                connected: true
            })))
        );
        // The stream is gone, so nothing can announce ServicesResolved: the attempt ends.
        assert_eq!(rig.handle.events.recv().await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_stream_ending_in_the_bond_watch_still_reads_is_paired() {
        let mut rig = rig(true, false);
        tokio::time::sleep(Duration::from_millis(10)).await;
        rig.handle.cancel();
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(dropped(&rig), "a cancel drops pair()");
        rig.dev_tx.take();
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::BondedAfterCancel)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_stalled_final_paired_read_is_bounded_and_never_reports_a_bond() {
        let mut rig = rig_full(true, false, None, true, PairedRead::Stalls);
        tokio::time::sleep(Duration::from_millis(10)).await;
        rig.handle.cancel();
        let start = Instant::now();
        // The watch runs out, then the read stalls: the attempt must still end, in bounds.
        let next = tokio::time::timeout(Duration::from_secs(600), rig.handle.events.recv())
            .await
            .expect("the final paired read is unbounded");
        assert_eq!(next, None, "a read that did not answer is not a bond");
        assert!(start.elapsed() <= BOND_WATCH + CALL_TIMEOUT + Duration::from_millis(50));
        assert!(rig.slot.acquire().is_ok(), "the slot is free");
    }

    #[tokio::test(start_paused = true)]
    async fn the_attempt_ends_after_success_while_the_handle_is_held() {
        let mut rig = rig(true, true);
        rig.pair_tx.send(Ok(())).unwrap();
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        assert!(matches!(
            rig.handle.events.recv().await,
            Some(PairEvent::Done(Ok(_)))
        ));
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::ServicesResolved)
        );
        assert_eq!(
            rig.handle.events.recv().await,
            None,
            "events closes by itself"
        );
        assert!(rig.slot.acquire().is_ok(), "the slot is free");
        drop(rig.handle);
    }

    #[tokio::test(start_paused = true)]
    async fn a_cancel_during_trust_and_connect_still_reports_done() {
        let gate = Arc::new(tokio::sync::Notify::new());
        let mut rig = rig_gated(true, true, Some(&gate));
        rig.pair_tx.send(Ok(())).unwrap();
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        rig.handle.cancel();
        tokio::time::sleep(Duration::from_millis(10)).await;
        gate.notify_one();
        assert!(matches!(
            rig.handle.events.recv().await,
            Some(PairEvent::Done(Ok(_)))
        ));
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::ServicesResolved)
        );
        assert_eq!(rig.handle.events.recv().await, None);
        drop(rig.handle);
    }

    #[tokio::test(start_paused = true)]
    async fn a_cancel_while_waiting_for_services_is_ignored() {
        let mut rig = rig(true, false);
        rig.pair_tx.send(Ok(())).unwrap();
        let _ = rig.handle.events.recv().await;
        let _ = rig.handle.events.recv().await;
        rig.handle.cancel();
        tokio::time::sleep(Duration::from_secs(1)).await;
        // I1 ruling (wb-radio-review.md): the slot is free once Done is out, so "still watching"
        // is read from the events channel, not from the slot.
        assert!(
            matches!(
                rig.handle.events.try_recv(),
                Err(mpsc::error::TryRecvError::Empty)
            ),
            "still watching"
        );
        rig.dev_tx
            .as_ref()
            .unwrap()
            .send(DeviceEvent::PropertyChanged(
                DeviceProperty::ServicesResolved(true),
            ))
            .await
            .unwrap();
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::ServicesResolved)
        );
        assert_eq!(rig.handle.events.recv().await, None);
        drop(rig.handle);
    }

    #[tokio::test(start_paused = true)]
    async fn dropping_the_handle_after_bond_stops_watching() {
        let mut rig = rig(true, false);
        rig.pair_tx.send(Ok(())).unwrap();
        let _ = rig.handle.events.recv().await;
        let _ = rig.handle.events.recv().await;
        // I1 ruling (wb-radio-review.md): the slot is already free after Done; the watch is what
        // a dropped handle stops, and the attempt closing its events shows it ended.
        assert!(rig.slot.acquire().is_ok(), "the slot is free after Done");
        assert!(
            rig.shared.events.lock().unwrap().is_some(),
            "still watching"
        );
        drop(rig.handle);
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(
            rig.shared.events.lock().unwrap().is_none(),
            "stopped watching"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_attempt_ends_when_services_resolve_later() {
        let mut rig = rig(true, false);
        rig.pair_tx.send(Ok(())).unwrap();
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        assert!(matches!(
            rig.handle.events.recv().await,
            Some(PairEvent::Done(Ok(_)))
        ));
        // Still watching until ServicesResolved; under the I1 ruling (wb-radio-review.md) the slot
        // is no longer held while it waits.
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(
            rig.slot.acquire().is_ok(),
            "the slot is free while it waits"
        );
        assert!(matches!(
            rig.handle.events.try_recv(),
            Err(mpsc::error::TryRecvError::Empty)
        ));
        rig.dev_tx
            .as_ref()
            .unwrap()
            .send(DeviceEvent::PropertyChanged(
                DeviceProperty::ServicesResolved(true),
            ))
            .await
            .unwrap();
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::ServicesResolved)
        );
        assert_eq!(rig.handle.events.recv().await, None);
        assert!(rig.slot.acquire().is_ok());
        drop(rig.handle);
    }

    #[test]
    fn pair_error_mapping() {
        // derived-doc: BlueZ org.bluez.Device.rst `Pair()` error list
        // (<https://github.com/bluez/bluez/blob/master/doc/org.bluez.Device.rst>, read 2026-11-30);
        // the rows are spec section 5.1.
        let map = |k: ErrorKind, cancelled, no| map_pair_error(&k, cancelled, no);
        assert_eq!(
            map(ErrorKind::AuthenticationTimeout, false, false),
            PairError::TimedOut
        );
        assert_eq!(
            map(ErrorKind::AuthenticationRejected, false, false),
            PairError::Rejected
        );
        assert_eq!(
            map(ErrorKind::AuthenticationFailed, false, false),
            PairError::Rejected
        );
        assert_eq!(
            map(ErrorKind::AuthenticationRejected, false, true),
            PairError::Cancelled {
                reason: CancelReason::CodesDidNotMatch
            }
        );
        // M3 ruling (wb-radio-review.md): after the user said No, a failed authentication is the
        // codes not matching as well. Which name BlueZ gives a negative confirmation is not yet
        // `observed`: owner check 4 records it.
        assert_eq!(
            map(ErrorKind::AuthenticationFailed, false, true),
            PairError::Cancelled {
                reason: CancelReason::CodesDidNotMatch
            }
        );
        assert_eq!(
            map(ErrorKind::AuthenticationCanceled, true, false),
            PairError::Cancelled {
                reason: CancelReason::ByUser
            }
        );
        assert_eq!(
            map(ErrorKind::AuthenticationCanceled, false, false),
            PairError::Rejected
        );
        assert_eq!(
            map(ErrorKind::ConnectionAttemptFailed, false, false),
            PairError::NotReached
        );
        assert_eq!(
            map(ErrorKind::AlreadyExists, false, false),
            PairError::AlreadyPaired
        );
        assert_eq!(map(ErrorKind::InProgress, false, false), PairError::Busy);
        assert_eq!(
            map(ErrorKind::Failed, false, false),
            PairError::Transport("Failed".to_owned())
        );
    }

    #[test]
    fn unlisted_error_kind_is_transport() {
        for (kind, name) in [
            (ErrorKind::NotReady, "NotReady"),
            (ErrorKind::DoesNotExist, "DoesNotExist"),
            (ErrorKind::NotSupported, "NotSupported"),
        ] {
            assert_eq!(
                map_pair_error(&kind, false, false),
                PairError::Transport(name.to_owned())
            );
        }
        // The text of an address-carrying kind never leaks into the name.
        let leaky = ErrorKind::InvalidAddress("02:00:00:00:00:01".to_owned());
        let PairError::Transport(name) = map_pair_error(&leaky, false, false) else {
            panic!("expected Transport");
        };
        assert!(!name.contains("02:00"), "{name}");
    }

    #[test]
    fn agent_requests_map_to_prompts() {
        // derived-doc: org.bluez.Agent.rst RequestConfirmation / RequestPasskey / RequestPinCode /
        // DisplayPasskey / DisplayPinCode / RequestAuthorization / AuthorizeService, read 2026-11-30.
        assert_eq!(
            prompt_of(AgentRequest::Confirmation { passkey: 482_915 }),
            Some(Prompt::ConfirmNumber { passkey: 482_915 })
        );
        assert_eq!(
            prompt_of(AgentRequest::Passkey),
            Some(Prompt::EnterCode {
                kind: CodeKind::Passkey
            })
        );
        assert_eq!(
            prompt_of(AgentRequest::PinCode),
            Some(Prompt::EnterCode {
                kind: CodeKind::Pin
            })
        );
        assert_eq!(
            prompt_of(AgentRequest::DisplayPasskey {
                passkey: 519_047,
                entered: 2
            }),
            Some(code("519047", Some(2)))
        );
        assert_eq!(
            prompt_of(AgentRequest::DisplayPasskey {
                passkey: 47,
                entered: 0
            }),
            Some(code("000047", Some(0)))
        );
        assert_eq!(
            prompt_of(AgentRequest::DisplayPinCode {
                code: "0000".to_owned()
            }),
            Some(code("0000", None))
        );
        assert_eq!(prompt_of(AgentRequest::Authorization), None);
        assert_eq!(prompt_of(AgentRequest::AuthorizeService), None);
    }

    #[test]
    fn authorization_requests_are_rejected_not_shown() {
        let mut m = machine();
        assert!(matches!(
            m.on_request(A, AgentRequest::Authorization),
            RequestOutcome::Reject
        ));
        assert!(matches!(
            m.on_request(A, AgentRequest::AuthorizeService),
            RequestOutcome::Reject
        ));
    }

    #[test]
    fn requests_for_another_device_are_rejected() {
        let mut m = machine();
        assert!(matches!(
            m.on_request(B, AgentRequest::Confirmation { passkey: 111_111 }),
            RequestOutcome::Reject
        ));
        // Nothing was opened, so a stray "Yes" accepts nothing.
        assert_eq!(m.on_answer(Answer::Yes), Resolution::Ignored);
        assert!(matches!(
            m.on_request(
                B,
                AgentRequest::DisplayPasskey {
                    passkey: 1,
                    entered: 0
                }
            ),
            RequestOutcome::Reject
        ));
    }

    #[test]
    fn requests_after_cancel_or_bond_are_rejected() {
        let mut m = machine();
        let _ = m.on_cancel();
        assert!(matches!(
            m.on_request(A, AgentRequest::Passkey),
            RequestOutcome::Reject
        ));
        let mut m = machine();
        let _ = m.on_pair_result(Ok(()));
        assert!(matches!(
            m.on_request(A, AgentRequest::Passkey),
            RequestOutcome::Reject
        ));
    }

    #[test]
    fn second_pair_is_busy() {
        let slot = PairSlot::default();
        let first = slot.acquire();
        assert!(first.is_ok());
        assert_eq!(slot.acquire().err(), Some(PairError::Busy));
        drop(first);
        assert!(slot.acquire().is_ok(), "the slot is free again");
    }

    #[tokio::test]
    async fn the_slot_frees_when_the_attempt_ends_or_is_cancelled() {
        let slot = PairSlot::default();
        // A live attempt: a task holding the guard until its cancel latch is set.
        let (cancel, mut latch) = tokio::sync::watch::channel(false);
        let guard = slot.acquire().unwrap();
        let attempt = tokio::spawn(async move {
            let _held = guard;
            latch.wait_for(|c| *c).await.ok();
        });
        tokio::task::yield_now().await;
        assert_eq!(
            slot.acquire().err(),
            Some(PairError::Busy),
            "refused while live"
        );
        cancel.send_replace(true);
        attempt.await.unwrap();
        assert!(slot.acquire().is_ok(), "free after the cancel");

        // An attempt that simply ends.
        let ended = tokio::spawn({
            let g = slot.acquire().unwrap();
            async move { drop(g) }
        });
        ended.await.unwrap();
        assert!(slot.acquire().is_ok(), "free after it ended");
    }

    #[test]
    fn a_cancel_beats_a_queued_answer() {
        // The ruling (pair-channel-ruling.md): the cancel latch is checked before each answer.
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Confirmation { passkey: 482_915 });
        let routed = route_answer(&mut m, true, Answer::Yes);
        assert_eq!(
            routed,
            Routed::Cancelled(CancelOutcome::DropPair(vec![PairEvent::PromptEnded]))
        );
        assert!(!m.is_bonded());
        // The attempt ends cancelled: BlueZ's answer to the dropped pair is a cancel, not a bond.
        let step = m.on_pair_result(Err(ErrorKind::AuthenticationCanceled));
        assert!(!step.bonded);
        assert_eq!(
            step.events,
            vec![PairEvent::Done(Err(PairError::Cancelled {
                reason: CancelReason::ByUser
            }))]
        );
        // Without the latch the same answer goes through.
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Confirmation { passkey: 482_915 });
        assert_eq!(
            route_answer(&mut m, false, Answer::Yes),
            Routed::Resolved(Resolution::Confirm(true))
        );
    }

    #[tokio::test]
    async fn a_cancel_after_a_queued_answer_wins_through_the_real_channels() {
        // Channels come from `pair_session()`, as the ruling requires.
        let (handle, mut backend) = pair_session();
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Confirmation { passkey: 482_915 });
        handle.answer(Answer::Yes);
        handle.cancel();
        let queued = backend.answers.recv().await.unwrap();
        let latched = *backend.cancel.borrow();
        assert!(
            latched,
            "the latch is set although the answer was queued first"
        );
        assert_eq!(
            route_answer(&mut m, latched, queued),
            Routed::Cancelled(CancelOutcome::DropPair(vec![PairEvent::PromptEnded]))
        );
        assert!(!m.is_bonded());
    }

    #[test]
    fn dropped_request_ends_the_prompt() {
        let mut m = machine();
        let (id, events, expects) = ask(&mut m, AgentRequest::Confirmation { passkey: 482_915 });
        assert_eq!(expects, Expects::Confirm);
        assert_eq!(
            events,
            vec![PairEvent::Prompt(Prompt::ConfirmNumber {
                passkey: 482_915
            })]
        );
        assert_eq!(m.on_dropped(id), vec![PairEvent::PromptEnded]);
        assert_eq!(m.on_dropped(id), Vec::new(), "once");
    }

    #[test]
    fn an_answered_request_is_not_reported_ended() {
        let mut m = machine();
        let (id, _, _) = ask(&mut m, AgentRequest::Confirmation { passkey: 1 });
        assert_eq!(m.on_answer(Answer::Yes), Resolution::Confirm(true));
        assert_eq!(m.on_dropped(id), Vec::new());
    }

    #[test]
    fn a_stale_request_does_not_end_a_newer_prompt() {
        let mut m = machine();
        let (old, _, _) = ask(&mut m, AgentRequest::Passkey);
        let (new, _, _) = ask(&mut m, AgentRequest::PinCode);
        assert_eq!(m.on_dropped(old), Vec::new());
        assert_eq!(m.on_dropped(new), vec![PairEvent::PromptEnded]);
    }

    #[test]
    fn display_passkey_repeats_are_deduplicated() {
        let mut m = machine();
        let (_, first) = display(&mut m, 519_047, 0);
        let (_, same) = display(&mut m, 519_047, 0);
        let (_, typed) = display(&mut m, 519_047, 1);
        assert_eq!(first, vec![show("519047", Some(0))]);
        assert_eq!(same, Vec::new());
        assert_eq!(typed, vec![show("519047", Some(1))]);
    }

    #[test]
    fn display_ends_only_for_the_latest_call() {
        let mut m = machine();
        let (g1, _) = display(&mut m, 519_047, 0);
        let (g2, _) = display(&mut m, 519_047, 1);
        assert_eq!(m.on_display_ended(g1), Vec::new(), "superseded");
        assert_eq!(m.on_display_ended(g2), vec![PairEvent::PromptEnded]);
        assert_eq!(m.on_display_ended(g2), Vec::new(), "once");
        // After it ended, the same code is shown again.
        let (_, again) = display(&mut m, 519_047, 1);
        assert_eq!(again, vec![show("519047", Some(1))]);
    }

    // M2 ruling (wb-radio-review.md) replaces the old contract, where a malformed answer was
    // `Ignored` and left the prompt open: it is now `Malformed`, which closes the prompt and is
    // answered `Rejected` to BlueZ (`a_malformed_answer_closes_the_prompt` covers each kind).
    #[test]
    fn answers_resolve_by_prompt_kind() {
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Confirmation { passkey: 1 });
        assert_eq!(
            m.on_answer(Answer::Code("1".to_owned())),
            Resolution::Malformed
        );
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Confirmation { passkey: 1 });
        assert_eq!(m.on_answer(Answer::No), Resolution::Confirm(false));

        for bad in ["12x456", "1234567", ""] {
            let mut m = machine();
            let _ = ask(&mut m, AgentRequest::Passkey);
            assert_eq!(
                m.on_answer(Answer::Code(bad.to_owned())),
                Resolution::Malformed
            );
        }
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Passkey);
        assert_eq!(
            m.on_answer(Answer::Code("004217".to_owned())),
            Resolution::Passkey(4217)
        );

        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::PinCode);
        assert_eq!(
            m.on_answer(Answer::Code(String::new())),
            Resolution::Malformed
        );
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::PinCode);
        assert_eq!(
            m.on_answer(Answer::Code("0000".to_owned())),
            Resolution::Pin("0000".to_owned())
        );
        // Answered: the prompt is closed, so a second answer is stale.
        assert_eq!(m.on_answer(Answer::Yes), Resolution::Ignored);
    }

    #[test]
    fn saying_no_makes_a_rejection_a_mismatch() {
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Confirmation { passkey: 1 });
        assert_eq!(m.on_answer(Answer::No), Resolution::Confirm(false));
        let step = m.on_pair_result(Err(ErrorKind::AuthenticationRejected));
        assert!(!step.bonded);
        assert_eq!(
            step.events,
            vec![PairEvent::Done(Err(PairError::Cancelled {
                reason: CancelReason::CodesDidNotMatch
            }))]
        );
    }

    #[test]
    fn a_user_cancel_makes_the_cancelled_error_by_user() {
        let mut m = machine();
        let _ = m.on_cancel();
        let step = m.on_pair_result(Err(ErrorKind::AuthenticationCanceled));
        assert_eq!(
            step.events,
            vec![PairEvent::Done(Err(PairError::Cancelled {
                reason: CancelReason::ByUser
            }))]
        );
    }

    #[test]
    fn bonded_is_emitted_before_trust_and_connect() {
        let mut m = machine();
        let step = m.on_pair_result(Ok(()));
        assert!(step.bonded);
        assert_eq!(step.events, vec![PairEvent::Bonded]);
        assert!(m.is_bonded());
        assert_eq!(
            PairMachine::on_trust_connect(true, false),
            vec![PairEvent::Done(Ok(Paired {
                trusted: true,
                connected: false
            }))]
        );
    }

    #[test]
    fn a_result_closes_an_open_prompt_once() {
        let mut m = machine();
        let (id, _, _) = ask(&mut m, AgentRequest::Passkey);
        let step = m.on_pair_result(Err(ErrorKind::AuthenticationTimeout));
        assert_eq!(
            step.events,
            vec![
                PairEvent::PromptEnded,
                PairEvent::Done(Err(PairError::TimedOut))
            ]
        );
        assert_eq!(m.on_dropped(id), Vec::new());
    }

    #[test]
    fn cancel_before_bond_drops_pair_and_ends_the_prompt() {
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Passkey);
        assert_eq!(
            m.on_cancel(),
            CancelOutcome::DropPair(vec![PairEvent::PromptEnded])
        );
        assert_eq!(m.on_cancel(), CancelOutcome::Nothing);
    }

    // Controller ruling (Task 10 fix round 1, replaces `cancel_after_bond_only_stops_watching`):
    // an explicit cancel after Bonded is ignored; only a dropped handle stops watching.
    #[test]
    fn an_explicit_cancel_after_bond_is_ignored() {
        let mut m = machine();
        let _ = m.on_pair_result(Ok(()));
        assert_eq!(m.on_cancel(), CancelOutcome::Nothing);
        assert!(m.is_bonded());
    }

    #[test]
    fn a_dropped_handle_after_bond_stops_watching_and_before_it_cancels() {
        let mut m = machine();
        let _ = m.on_pair_result(Ok(()));
        assert_eq!(m.on_handle_closed(), CancelOutcome::StopWatching);
        let mut m = machine();
        assert_eq!(m.on_handle_closed(), CancelOutcome::DropPair(Vec::new()));
    }

    #[test]
    fn paired_after_cancel_within_the_watch() {
        let mut m = machine();
        let _ = m.on_cancel();
        assert_eq!(
            m.on_paired_property(Duration::from_secs(4)),
            vec![PairEvent::BondedAfterCancel]
        );
        assert_eq!(
            m.on_paired_property(Duration::from_secs(4)),
            Vec::new(),
            "once"
        );

        let mut late = machine();
        let _ = late.on_cancel();
        assert_eq!(late.on_paired_property(Duration::from_secs(6)), Vec::new());
    }

    #[test]
    fn the_final_read_after_the_watch_reports_a_late_bond() {
        let mut m = machine();
        let _ = m.on_cancel();
        assert_eq!(m.on_watch_expired(true), vec![PairEvent::BondedAfterCancel]);
        let mut m = machine();
        let _ = m.on_cancel();
        assert_eq!(m.on_watch_expired(false), Vec::new());
        // Not cancelled: a stray property or read reports nothing.
        let mut m = machine();
        assert_eq!(m.on_paired_property(Duration::ZERO), Vec::new());
        assert_eq!(m.on_watch_expired(true), Vec::new());
    }

    #[test]
    fn services_resolved_is_reported_once_and_only_after_bond() {
        let mut m = machine();
        assert_eq!(m.on_services_resolved(), Vec::new());
        let _ = m.on_pair_result(Ok(()));
        assert_eq!(m.on_services_resolved(), vec![PairEvent::ServicesResolved]);
        assert_eq!(m.on_services_resolved(), Vec::new());
    }

    // ---- Fix wave (wb-radio-review.md, blocker group 1) ----

    // I1: after Done the attempt lets go of the slot and the agent, so the next pairing is not a
    // false Busy; only the (bounded) ServicesResolved watch goes on.
    #[tokio::test(start_paused = true)]
    async fn a_second_pairing_right_after_a_failed_connect_is_not_busy() {
        let mut rig = rig_with(true, false, None, false);
        rig.pair_tx.send(Ok(())).unwrap();
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::Done(Ok(Paired {
                trusted: true,
                connected: false
            })))
        );
        // The second pairing takes the slot first, then registers its own agent.
        assert!(rig.slot.acquire().is_ok(), "a false Busy");
        assert!(flag(&rig.agent_dropped), "the agent is still registered");
        // The ServicesResolved watch is still open while the handle is held.
        assert!(matches!(
            rig.handle.events.try_recv(),
            Err(mpsc::error::TryRecvError::Empty)
        ));
        rig.dev_tx
            .as_ref()
            .unwrap()
            .send(resolved_event())
            .await
            .unwrap();
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::ServicesResolved)
        );
        assert_eq!(rig.handle.events.recv().await, None);
    }

    /// Fills the attempt's event channel up to `room` free places, so its next send past them
    /// parks: what was released before that send is released before the event can be seen.
    fn fill_events(rig: &Rig, room: usize) {
        let tx = rig.shared.events.lock().unwrap().clone().unwrap();
        for _ in room..crate::radio::PAIR_EVENTS {
            tx.try_send(PairEvent::PromptEnded).unwrap();
        }
    }

    async fn drain_fill(events: &mut mpsc::Receiver<PairEvent>, room: usize) {
        for _ in room..crate::radio::PAIR_EVENTS {
            assert_eq!(events.recv().await, Some(PairEvent::PromptEnded));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_pairing_frees_the_slot_before_done_is_seen() {
        let mut rig = rig(false, false);
        fill_events(&rig, 0);
        rig.pair_tx
            .send(Err(bluer::Error {
                kind: ErrorKind::AuthenticationRejected,
                message: String::new(),
            }))
            .unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
        // The attempt is parked on sending Done(Err): nobody has seen it yet.
        assert!(rig.slot.acquire().is_ok(), "a Retry on Done would be Busy");
        assert!(flag(&rig.agent_dropped), "the agent outlives Done");
        drain_fill(&mut rig.handle.events, 0).await;
        assert_eq!(
            rig.handle.events.recv().await,
            Some(PairEvent::Done(Err(PairError::Rejected)))
        );
        drop(rig.dev_tx);
    }

    #[tokio::test(start_paused = true)]
    async fn a_bonded_pairing_frees_the_slot_before_done_is_seen() {
        let mut rig = rig_with(true, false, None, false);
        // Room for Bonded only: the attempt parks on sending Done(Ok).
        fill_events(&rig, 1);
        rig.pair_tx.send(Ok(())).unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(
            rig.slot.acquire().is_ok(),
            "a second pairing on Done would be Busy"
        );
        assert!(flag(&rig.agent_dropped), "the agent outlives Done");
        drain_fill(&mut rig.handle.events, 1).await;
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        assert!(matches!(
            rig.handle.events.recv().await,
            Some(PairEvent::Done(Ok(_)))
        ));
        drop(rig.dev_tx);
    }

    #[tokio::test(start_paused = true)]
    async fn the_services_watch_after_done_is_bounded() {
        let mut rig = rig_with(true, false, None, false);
        rig.pair_tx.send(Ok(())).unwrap();
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        assert!(matches!(
            rig.handle.events.recv().await,
            Some(PairEvent::Done(Ok(_)))
        ));
        let start = Instant::now();
        // The earbuds never come out of the case: nothing resolves, the handle stays held.
        let end = tokio::time::timeout(Duration::from_secs(600), rig.handle.events.recv()).await;
        assert_eq!(end, Ok(None), "the watch never ends");
        assert!(start.elapsed() >= RESOLVE_WATCH, "ended early");
        drop(rig.dev_tx);
    }

    // M7: a `pair()` dropped by the caller's deadline while `RegisterAgent` is in flight never
    // leaves an agent registered (bluer 0.17.4 `agent.rs` spawns its unregister task only after
    // `RegisterAgent` returns, so a registration future dropped mid-call leaks the agent).
    struct FakeAgent(Arc<std::sync::atomic::AtomicBool>);

    impl Drop for FakeAgent {
        fn drop(&mut self) {
            self.0.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// A registration as bluer does it: BlueZ holds the agent from the first poll, and the
    /// handle that unregisters it exists only once the call returns.
    fn fake_register(
        registered: &Arc<std::sync::atomic::AtomicBool>,
        gate: &Arc<tokio::sync::Notify>,
    ) -> impl std::future::Future<Output = bluer::Result<FakeAgent>> + Send + 'static {
        let registered = registered.clone();
        let gate = gate.clone();
        async move {
            registered.store(true, std::sync::atomic::Ordering::SeqCst);
            gate.notified().await;
            Ok(FakeAgent(registered))
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_pair_dropped_by_its_deadline_unregisters_the_agent() {
        let registered = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let gate = Arc::new(tokio::sync::Notify::new());
        let rt = Handle::current();
        let call = register_detached(&rt, fake_register(&registered, &gate));
        // dc-api's `timeout_at(deadline, transport.pair(..))` fires mid-registration.
        assert!(
            tokio::time::timeout(Duration::from_millis(100), call)
                .await
                .is_err()
        );
        assert!(flag(&registered), "BlueZ holds the agent meanwhile");
        // RegisterAgent returns after the caller gave up.
        gate.notify_one();
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(!flag(&registered), "the agent leaked");
    }

    #[tokio::test(start_paused = true)]
    async fn a_registration_that_never_answers_is_bounded() {
        let registered = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let gate = Arc::new(tokio::sync::Notify::new());
        let rt = Handle::current();
        let start = Instant::now();
        let r = tokio::time::timeout(
            Duration::from_secs(600),
            register_detached(&rt, fake_register(&registered, &gate)),
        )
        .await
        .expect("unbounded");
        assert!(matches!(r, Err(PairError::Transport(_))));
        assert!(start.elapsed() <= CALL_TIMEOUT + Duration::from_millis(10));
        gate.notify_one();
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(!flag(&registered), "the agent leaked after the bound");
    }

    #[tokio::test(start_paused = true)]
    async fn a_registration_that_answers_is_kept_until_dropped() {
        let registered = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let gate = Arc::new(tokio::sync::Notify::new());
        gate.notify_one();
        let rt = Handle::current();
        let agent = register_detached(&rt, fake_register(&registered, &gate))
            .await
            .unwrap();
        assert!(flag(&registered));
        drop(agent);
        assert!(!flag(&registered));
    }

    // M1: trust runs to its end although the handle is dropped right after Bonded, so the
    // confirmed effect "marks it trusted" holds.
    #[tokio::test(start_paused = true)]
    async fn trust_completes_after_the_handle_is_dropped() {
        let gate = Arc::new(tokio::sync::Notify::new());
        let mut rig = rig_gated(true, false, Some(&gate));
        rig.pair_tx.send(Ok(())).unwrap();
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        // dc-api's `on_bonded` drops the session at once when nobody looks.
        drop(rig.handle);
        tokio::time::sleep(Duration::from_millis(10)).await;
        gate.notify_one();
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(flag(&rig.trusted), "set_trusted was aborted");
        drop(rig.dev_tx);
    }

    #[tokio::test(start_paused = true)]
    async fn a_trust_call_that_never_answers_is_reported_untrusted() {
        // The gate never opens: `set_trusted` hangs.
        let gate = Arc::new(tokio::sync::Notify::new());
        let mut rig = rig_gated(true, true, Some(&gate));
        rig.pair_tx.send(Ok(())).unwrap();
        assert_eq!(rig.handle.events.recv().await, Some(PairEvent::Bonded));
        let done = tokio::time::timeout(Duration::from_secs(600), rig.handle.events.recv()).await;
        assert_eq!(
            done,
            Ok(Some(PairEvent::Done(Ok(Paired {
                trusted: false,
                connected: true
            })))),
        );
        assert!(!flag(&rig.trusted));
    }

    // M2: a malformed answer to an open prompt is a rejection BlueZ hears at once, never an
    // ignored answer that leaves `Pair()` waiting until the 60 s deadline. FakeRadio's contract
    // (fake_radio.rs module doc): "any other answer" to a prompt ends with `Done(Err(Rejected))`.
    #[test]
    fn a_malformed_answer_closes_the_prompt() {
        for (req, bad) in [
            (AgentRequest::PinCode, Answer::Code(String::new())),
            (
                AgentRequest::PinCode,
                Answer::Code("12345678901234567".to_owned()),
            ),
            (AgentRequest::PinCode, Answer::Yes),
            (AgentRequest::Passkey, Answer::Code(String::new())),
            (AgentRequest::Passkey, Answer::Code("1234567".to_owned())),
            (AgentRequest::Passkey, Answer::Code("12x456".to_owned())),
            (AgentRequest::Passkey, Answer::No),
            (
                AgentRequest::Confirmation { passkey: 1 },
                Answer::Code("1".to_owned()),
            ),
        ] {
            let mut m = machine();
            let (id, _, _) = ask(&mut m, req);
            let r = m.on_answer(bad);
            assert_ne!(r, Resolution::Ignored, "left BlueZ waiting");
            assert_eq!(m.on_dropped(id), Vec::new(), "the prompt stayed open");
            // A malformed answer is not the user saying the codes differ.
            let step = m.on_pair_result(Err(ErrorKind::AuthenticationFailed));
            assert_eq!(step.events, vec![PairEvent::Done(Err(PairError::Rejected))]);
        }
        // An answer to no open prompt is still dropped (pair-channel-ruling.md).
        let mut m = machine();
        assert_eq!(m.on_answer(Answer::Yes), Resolution::Ignored);
    }

    #[tokio::test(start_paused = true)]
    async fn a_malformed_answer_reaches_the_agent_call_at_once() {
        let rig = rig(false, false);
        let asking = tokio::spawn(rig.shared.clone().ask(Address(A.0), AgentRequest::PinCode));
        tokio::time::sleep(Duration::from_millis(10)).await;
        rig.handle.answer(Answer::Code(String::new()));
        let replied = tokio::time::timeout(Duration::from_secs(1), asking).await;
        let reply = replied.expect("the agent call still waits").unwrap();
        // The PIN handler answers `Malformed` with `Rejected` (`build_agent`).
        assert!(matches!(reply, Ok(Resolution::Malformed)), "{reply:?}");
        drop(rig.dev_tx);
    }

    // M3: after the user tapped No, BlueZ's AuthenticationFailed is the codes not matching too.
    #[test]
    fn saying_no_then_authentication_failed_is_a_mismatch() {
        let mut m = machine();
        let _ = ask(&mut m, AgentRequest::Confirmation { passkey: 1 });
        assert_eq!(m.on_answer(Answer::No), Resolution::Confirm(false));
        let step = m.on_pair_result(Err(ErrorKind::AuthenticationFailed));
        assert_eq!(
            step.events,
            vec![PairEvent::Done(Err(PairError::Cancelled {
                reason: CancelReason::CodesDidNotMatch
            }))]
        );
    }

    /// Collects every event a subscriber sees as text.
    struct Capture(Arc<Mutex<Vec<String>>>);

    struct Line(String);

    impl Visit for Line {
        fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
            write!(self.0, "{}={value:?} ", field.name()).ok();
        }
    }

    impl Subscriber for Capture {
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
            span::Id::from_u64(1)
        }
        fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
        fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
        fn event(&self, event: &Event<'_>) {
            let mut line = Line(String::new());
            event.record(&mut line);
            self.0.lock().unwrap().push(line.0);
        }
        fn enter(&self, _: &span::Id) {}
        fn exit(&self, _: &span::Id) {}
    }

    #[test]
    fn passkeys_are_never_logged() {
        let lines = Arc::new(Mutex::new(Vec::new()));
        tracing::subscriber::with_default(Capture(lines.clone()), || {
            let mut m = machine();
            let _ = ask(&mut m, AgentRequest::Confirmation { passkey: 482_915 });
            let _ = m.on_answer(Answer::Yes);
            let _ = display(&mut m, 519_047, 2);
            let _ = display(&mut m, 519_047, 3);
            let _ = ask(&mut m, AgentRequest::Passkey);
            let _ = m.on_answer(Answer::Code("246810".to_owned()));
            let _ = ask(&mut m, AgentRequest::PinCode);
            let _ = m.on_answer(Answer::Code("987654".to_owned()));
            let _ = m.on_request(B, AgentRequest::Confirmation { passkey: 482_915 });
            let _ = m.on_cancel();
        });
        let lines = lines.lock().unwrap();
        assert!(
            !lines.is_empty(),
            "the capture saw nothing, so it proves nothing"
        );
        for line in lines.iter() {
            for secret in ["482915", "519047", "246810", "987654", "02:00:00"] {
                assert!(!line.contains(secret), "leaked {secret}: {line}");
            }
        }
        assert!(lines.iter().any(|l| l.contains("***")), "{lines:?}");
    }
}
