//! Scanning and pairing types of the [`Transport`](crate::Transport) seam.
//!
//! These are definitions only: [`Transport::scan`](crate::Transport::scan) and
//! [`Transport::pair`](crate::Transport::pair) default to "not on this platform", the BlueZ
//! backend fills them in on Linux, and the `fake` feature's `FakeRadio` scripts them for tests.
//!
//! Privacy (rule D7): the `Debug` of [`Nearby`], [`Prompt`], [`Answer`] and [`PairEvent`] never
//! prints a device name, a full address or a code. An address is masked (`BtAddr`'s `Debug`), a
//! name is `<n chars>`, and a passkey or code is `***`. The keyed short id of a device is dc-api's
//! (`DeviceId::short`); this crate has no key, so it never shows an address as a hash.

use std::fmt;
use std::time::Duration;

use dc_protocol::model::Uuid128;
use tokio::sync::{mpsc, watch};

use crate::BtAddr;

/// The capacity of a [`ScanSession`]'s event channel.
pub const SCAN_EVENTS: usize = 64;
/// How often the scan polls for the adapter while it is not [`AdapterState::Ready`].
pub const ADAPTER_POLL: Duration = Duration::from_secs(2);
/// The capacity of a [`PairSession`]'s event channel.
pub const PAIR_EVENTS: usize = 16;
/// The capacity of a [`PairSession`]'s answer queue. A backend has at most one prompt open, so a
/// correct caller never has more than one answer in flight. 4 leaves room for a stale answer to a
/// prompt that was already closed.
pub const PAIR_ANSWERS: usize = 4;
/// How long after a cancel a late bond is still reported as [`PairEvent::BondedAfterCancel`].
pub const BOND_WATCH: Duration = Duration::from_secs(5);

/// The state of the Bluetooth adapter, as scanning sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterState {
    /// An adapter is present and switched on.
    Ready,
    /// An adapter is present and switched off (software or rfkill).
    PoweredOff,
    /// There is no Bluetooth adapter.
    NoAdapter,
    /// The Bluetooth service did not answer.
    ServiceUnavailable {
        /// What went wrong, as text that holds no address or name.
        error: String,
    },
    /// This build has no scanning backend for this platform.
    NotOnThisPlatform,
}

/// A device seen while scanning.
#[derive(Clone, PartialEq, Eq)]
pub struct Nearby {
    /// Its address.
    pub addr: BtAddr,
    /// The name it advertises, if any.
    pub name: Option<String>,
    /// The Class of Device, if known. A classic (BR/EDR) inquiry answer carries one; a device
    /// heard over Bluetooth LE only has none.
    pub class: Option<u32>,
    /// The service UUIDs it advertises.
    pub uuids: Vec<Uuid128>,
    /// The BlueZ-style modalias, if known.
    pub modalias: Option<String>,
    /// The GAP Appearance it announces over Bluetooth LE, if any.
    pub appearance: Option<u16>,
    /// Whether the OS already has a bond with it.
    pub paired: bool,
}

impl fmt::Debug for Nearby {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Nearby")
            // `BtAddr`'s own `Debug` is fully masked. dc-transport has no key for a short id (an
            // unkeyed hash of a 48-bit address can be brute-forced back), so none of it is shown.
            .field("addr", &self.addr)
            .field("name", &self.name.as_deref().map(Redacted::Name))
            .field("class", &self.class)
            .field("uuids", &self.uuids.len())
            .field("modalias", &self.modalias)
            .field("appearance", &self.appearance)
            .field("paired", &self.paired)
            .finish()
    }
}

/// What scanning reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanEvent {
    /// The adapter's state, on each change.
    Adapter(AdapterState),
    /// A device appeared.
    Found(Nearby),
    /// A device already listed changed.
    Changed(Nearby),
    /// A device went out of range or was removed.
    Gone(BtAddr),
    /// Discovery ended by itself (BlueZ `Discovering` went false). Not "no devices".
    Stopped,
}

/// A running scan. Dropping it stops discovery.
#[derive(Debug)]
pub struct ScanSession {
    /// The scan's events, in order. Closed when the scan ends.
    ///
    /// When this channel closes the scan is over and every row listed so far is stale: the
    /// consumer clears the list and drops the last adapter report, which came from a source that
    /// is gone (only `NotOnThisPlatform`, a fact about the build, stays). A closed channel never
    /// reopens; a new scan is a new session. Until one is open, no device is shown as found.
    pub events: mpsc::Receiver<ScanEvent>,
    discovering: watch::Sender<bool>,
}

impl ScanSession {
    /// A session over `events`; `discovering` carries the wish "discovery on" (`true`) or off.
    /// A closed watch (this handle dropped) means stop discovery.
    pub(crate) fn new(events: mpsc::Receiver<ScanEvent>, discovering: watch::Sender<bool>) -> Self {
        Self {
            events,
            discovering,
        }
    }

    /// Pauses (`false`) or resumes (`true`) discovery without ending the session. The pairing
    /// flow pauses it while a device is being paired.
    pub fn set_discovering(&self, on: bool) {
        self.discovering.send_replace(on);
    }
}

/// What kind of code a device asks the user to type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeKind {
    /// A PIN code.
    Pin,
    /// A six-digit passkey.
    Passkey,
}

/// What the device or the OS asks of the user while pairing.
#[derive(Clone, PartialEq, Eq)]
pub enum Prompt {
    /// Compare this number with the one on the device and say whether they match.
    ConfirmNumber {
        /// The number to compare.
        passkey: u32,
    },
    /// Type the code the device shows.
    EnterCode {
        /// PIN or passkey.
        kind: CodeKind,
    },
    /// Type this code on the device.
    ShowCode {
        /// The code to type.
        code: String,
        /// How many digits the device has received so far (`DisplayPasskey` only).
        entered: Option<u16>,
    },
}

impl fmt::Debug for Prompt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConfirmNumber { .. } => f
                .debug_struct("ConfirmNumber")
                .field("passkey", &Redacted::Secret)
                .finish(),
            Self::EnterCode { kind } => f.debug_struct("EnterCode").field("kind", kind).finish(),
            Self::ShowCode { entered, .. } => f
                .debug_struct("ShowCode")
                .field("code", &Redacted::Secret)
                .field("entered", entered)
                .finish(),
        }
    }
}

/// The user's answer to a [`Prompt`].
#[derive(Clone, PartialEq, Eq)]
pub enum Answer {
    /// The numbers match.
    Yes,
    /// The numbers do not match.
    No,
    /// The code the user typed.
    Code(String),
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Yes => f.write_str("Yes"),
            Self::No => f.write_str("No"),
            Self::Code(_) => f.debug_tuple("Code").field(&Redacted::Secret).finish(),
        }
    }
}

/// Why a pairing was cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    /// The user cancelled.
    ByUser,
    /// The user said the numbers did not match.
    CodesDidNotMatch,
}

/// Why pairing did not complete.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PairError {
    /// The device or the user did not answer in time.
    #[error("pairing timed out")]
    TimedOut,
    /// The device or the OS rejected the pairing.
    #[error("the pairing was rejected")]
    Rejected,
    /// The device could not be reached.
    #[error("the device could not be reached")]
    NotReached,
    /// The device is already paired.
    #[error("the device is already paired")]
    AlreadyPaired,
    /// The pairing was cancelled.
    #[error("the pairing was cancelled")]
    Cancelled {
        /// Who or what cancelled it.
        reason: CancelReason,
    },
    /// Another pairing is in progress.
    #[error("another pairing is in progress")]
    Busy,
    /// This build has no pairing backend for this platform.
    #[error("pairing is not available on this platform")]
    NotOnThisPlatform,
    /// The OS Bluetooth stack failed; this holds the kind of error only, never an address.
    #[error("Bluetooth stack error: {0}")]
    Transport(String),
}

/// What happened to a device after it was bonded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paired {
    /// Whether the device was marked trusted.
    pub trusted: bool,
    /// Whether the device connected.
    pub connected: bool,
}

/// What a pairing reports, in order.
#[derive(Clone, PartialEq, Eq)]
pub enum PairEvent {
    /// The user is asked something.
    Prompt(Prompt),
    /// The question was settled or withdrawn.
    PromptEnded,
    /// `Device::pair()` returned `Ok`: the bond exists.
    Bonded,
    /// `Paired` turned true within [`BOND_WATCH`] after a cancel.
    BondedAfterCancel,
    /// The end: after `Bonded`, the trust and connect results. `Err` after `Bonded` is a trust
    /// or connect failure and never means "not paired".
    Done(Result<Paired, PairError>),
    /// After `Bonded`: BlueZ `ServicesResolved` became true.
    ServicesResolved,
}

impl fmt::Debug for PairEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // `Prompt`'s own `Debug` redacts the code.
            Self::Prompt(p) => f.debug_tuple("Prompt").field(p).finish(),
            Self::PromptEnded => f.write_str("PromptEnded"),
            Self::Bonded => f.write_str("Bonded"),
            Self::BondedAfterCancel => f.write_str("BondedAfterCancel"),
            Self::Done(r) => f.debug_tuple("Done").field(r).finish(),
            Self::ServicesResolved => f.write_str("ServicesResolved"),
        }
    }
}

/// A pairing in progress. Dropping it, or [`cancel`](Self::cancel), before
/// [`PairEvent::Bonded`] cancels the attempt. After `Bonded` an explicit cancel is ignored (trust
/// and connect still run and `Done` is sent), and dropping the handle only stops watching.
///
/// Built only by `pair_session`, which pins the capacities, so no backend picks them.
#[derive(Debug)]
pub struct PairSession {
    /// The pairing's events, in order. Closed when it ends.
    pub events: mpsc::Receiver<PairEvent>,
    answers: mpsc::Sender<Answer>,
    cancel: watch::Sender<bool>,
}

/// The backend's ends of a [`PairSession`]. Built only by [`pair_session`].
///
/// Rules for a backend:
/// - Treat `cancel` becoming `true` as Cancel before `Bonded`. After `Bonded` an explicit cancel is
///   ignored: trust and connect still run and `Done` is sent. It is a latch: it cannot be lost or fill up.
/// - When the `cancel` watch closes because the handle was dropped: before `Bonded`, cancel;
///   after `Bonded`, stop watching. So never keep a clone of the cancel sender (there is none).
/// - Check `cancel` before acting on each answer. An answer waiting in the queue never wins over
///   a Cancel that came after it.
#[cfg(any(target_os = "linux", feature = "fake"))]
#[derive(Debug)]
pub(crate) struct PairBackend {
    /// Where the backend reports; capacity [`PAIR_EVENTS`].
    pub(crate) events: mpsc::Sender<PairEvent>,
    /// The user's answers to the open prompt; capacity [`PAIR_ANSWERS`].
    pub(crate) answers: mpsc::Receiver<Answer>,
    /// `false`, then `true` for good once the user cancels.
    pub(crate) cancel: watch::Receiver<bool>,
}

/// Builds both ends of a pairing with the pinned capacities. The only way to make a
/// [`PairSession`].
#[cfg(any(target_os = "linux", feature = "fake"))]
pub(crate) fn pair_session() -> (PairSession, PairBackend) {
    let (events_tx, events) = mpsc::channel(PAIR_EVENTS);
    let (answers, answers_rx) = mpsc::channel(PAIR_ANSWERS);
    let (cancel, cancel_rx) = watch::channel(false);
    (
        PairSession {
            events,
            answers,
            cancel,
        },
        PairBackend {
            events: events_tx,
            answers: answers_rx,
            cancel: cancel_rx,
        },
    )
}

impl PairSession {
    /// Answers the open prompt. Never blocks.
    ///
    /// A backend has one prompt open at a time, so a correct caller has at most one answer in
    /// flight. If the queue is full the answer is dropped (it can only be an answer to no open
    /// prompt) and a `debug!` line says so, without naming a code. If the backend has ended
    /// there is nothing left to answer, and nothing happens.
    pub fn answer(&self, a: Answer) {
        match self.answers.try_send(a) {
            Ok(()) | Err(mpsc::error::TrySendError::Closed(_)) => {}
            Err(mpsc::error::TrySendError::Full(_)) => {
                tracing::debug!("pairing answer dropped: the answer queue is full");
            }
        }
    }

    /// Cancels the pairing before `Bonded`; after `Bonded` the call is ignored and the pairing
    /// finishes. Never blocks and is never lost: it sets a latch, so it works however many
    /// answers are queued.
    pub fn cancel(&self) {
        self.cancel.send_replace(true);
    }
}

/// The scan of a platform with no scanning backend: one `Adapter(NotOnThisPlatform)`, then the
/// channel closes. Nothing claims a scan it cannot do.
pub(crate) fn not_on_this_platform_scan() -> ScanSession {
    let (events, rx) = mpsc::channel(SCAN_EVENTS);
    events
        .try_send(ScanEvent::Adapter(AdapterState::NotOnThisPlatform))
        .ok();
    ScanSession::new(rx, watch::Sender::new(false))
}

/// What `Debug` prints in place of a name or a secret.
enum Redacted<'a> {
    /// A name: how long it is.
    Name(&'a str),
    /// A passkey or code.
    Secret,
}

impl fmt::Debug for Redacted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(name) => write!(f, "<{} chars>", name.chars().count()),
            Self::Secret => f.write_str("***"),
        }
    }
}

// `pair_session` exists on Linux (BlueZ pairing) and with the `fake` feature, so its tests run there.
#[cfg(all(test, any(target_os = "linux", feature = "fake")))]
mod tests {
    use super::*;

    mod pair_session_tests {
        use super::*;

        #[test]
        fn cancel_is_never_lost_with_a_full_answer_queue() {
            let (session, backend) = pair_session();
            for _ in 0..PAIR_ANSWERS + 3 {
                session.answer(Answer::Yes);
            }
            session.cancel();
            assert!(*backend.cancel.borrow(), "the latch was not set");
            // The queue kept exactly its capacity; the extra answers were dropped, not queued.
            let mut backend = backend;
            let mut queued = 0;
            while backend.answers.try_recv().is_ok() {
                queued += 1;
            }
            assert_eq!(queued, PAIR_ANSWERS);
        }

        #[test]
        fn dropping_the_handle_closes_cancel() {
            let (session, mut backend) = pair_session();
            drop(session);
            assert!(!*backend.cancel.borrow());
            assert!(
                backend.cancel.has_changed().is_err(),
                "the cancel watch stayed open"
            );
            assert!(backend.answers.try_recv().is_err());
        }

        #[test]
        fn an_answer_after_the_backend_ended_is_ignored() {
            let (mut session, backend) = pair_session();
            drop(backend);
            // No panic, and no event appears out of an answer to nothing.
            session.answer(Answer::No);
            assert!(matches!(
                session.events.try_recv(),
                Err(mpsc::error::TryRecvError::Disconnected)
            ));
            // A cancel still latches, so a caller that cancels after the end is not surprised.
            session.cancel();
            assert!(*session.cancel.borrow());
        }
    }
}
