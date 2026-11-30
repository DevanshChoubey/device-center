//! Scanning and pairing types of the [`Transport`](crate::Transport) seam.
//!
//! These are definitions only: [`Transport::scan`](crate::Transport::scan) and
//! [`Transport::pair`](crate::Transport::pair) default to "not on this platform", the BlueZ
//! backend fills them in on Linux, and the `fake` feature's `FakeRadio` scripts them for tests.
//!
//! Privacy (rule D7): the `Debug` of [`Nearby`], [`Prompt`], [`Answer`] and [`PairEvent`] never
//! prints a device name, a full address or a code. An address is shown as its short hash
//! (`short_hash`, 8 hex characters), a name as `<n chars>`, and a passkey or code as `***`.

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
    /// The Class of Device, if known.
    pub class: Option<u32>,
    /// The service UUIDs it advertises.
    pub uuids: Vec<Uuid128>,
    /// The BlueZ-style modalias, if known.
    pub modalias: Option<String>,
    /// Whether the OS already has a bond with it.
    pub paired: bool,
}

impl fmt::Debug for Nearby {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Nearby")
            .field("addr", &format_args!("#{}", short_hash(self.addr)))
            .field("name", &self.name.as_deref().map(Redacted::Name))
            .field("class", &self.class)
            .field("uuids", &self.uuids.len())
            .field("modalias", &self.modalias)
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
    pub events: mpsc::Receiver<ScanEvent>,
    discovering: watch::Sender<bool>,
}

impl ScanSession {
    /// A session over `events`; `discovering` carries the wish "discovery on" (`true`) or off.
    /// A closed watch (this handle dropped) means stop discovery.
    #[allow(
        dead_code,
        reason = "built by Tasks 9 and 17, not by the type definitions"
    )]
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

/// What a [`PairSession`] is told to do.
#[allow(dead_code, reason = "sent by PairSession, read by Tasks 9 and 10")]
#[derive(Debug)]
pub(crate) enum PairCtl {
    /// The user's answer to the open prompt.
    Answer(Answer),
    /// Cancel the pairing.
    Cancel,
}

/// A pairing in progress. Dropping it, or [`cancel`](Self::cancel), before
/// [`PairEvent::Bonded`] cancels the attempt; after `Bonded` it only stops watching.
#[derive(Debug)]
pub struct PairSession {
    /// The pairing's events, in order. Closed when it ends.
    pub events: mpsc::Receiver<PairEvent>,
    ctl: mpsc::Sender<PairCtl>,
}

impl PairSession {
    /// A session over `events`, steered through `ctl`. A closed `ctl` (this handle dropped)
    /// means cancel before `Bonded`, otherwise stop watching.
    #[allow(
        dead_code,
        reason = "built by Tasks 9 and 10, not by the type definitions"
    )]
    pub(crate) fn new(events: mpsc::Receiver<PairEvent>, ctl: mpsc::Sender<PairCtl>) -> Self {
        Self { events, ctl }
    }

    /// Answers the open prompt. Never blocks: an answer that finds the control queue full or the
    /// pairing over is dropped, because there is nothing left to answer.
    pub fn answer(&self, a: Answer) {
        self.ctl.try_send(PairCtl::Answer(a)).ok();
    }

    /// Cancels the pairing (before `Bonded`; afterwards it only stops watching). Never blocks.
    pub fn cancel(&self) {
        self.ctl.try_send(PairCtl::Cancel).ok();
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

/// A short, stable tag of an address for `Debug` and logs: 8 lowercase hex characters of a
/// 32-bit FNV-1a hash. It tells two addresses apart without revealing either.
pub(crate) fn short_hash(addr: BtAddr) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in addr.0 {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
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
