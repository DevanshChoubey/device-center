//! The Add a device flow's state: scan, pick, confirm, pair.
//!
//! [`AddFlow`] never keeps a [`DeviceManager`] (it is not `Clone`): each call that needs one is
//! given `Option<&DeviceManager>`, and with `None` (boot not finished) the flow waits and calls
//! nothing.

use std::fmt;
use std::time::Duration;

use dc_api::{
    Answer, ApiError, CancelReason, CodeKind, DeviceManager, NearbyRow, PAIR_EFFECT,
    PairConfirmation, PairFailure, PairView, Pairing, Prompt, Recognition, Scan, ScanView,
};
use dc_core::{DeviceId, Timestamp};

use crate::route::Route;

/// What the Add a device page asks of the flow. App-local, so Task 3 needs no pairing type; Task
/// 12 maps [`AddAnswer`] to `dc_api::Answer`.
#[derive(Clone, PartialEq, Eq)]
pub enum AddIntent {
    /// The user picked this scanned device.
    Pick(DeviceId),
    /// The user confirmed pairing the picked device.
    ConfirmPair,
    /// The user backed out of the confirmation.
    CancelConfirm,
    /// The user cancelled a pairing in progress.
    CancelPairing,
    /// Back to the list of scanned devices.
    BackToList,
    /// Try the failed pairing again.
    TryAgain,
    /// Pair another device after a success.
    AddAnother,
    /// Show every scanned device, not only audio ones.
    ShowAll,
    /// Show only audio devices again.
    AudioOnly,
    /// Open the page of this paired device.
    Open(DeviceId),
    /// Start a new scan after the last one ended.
    ScanAgain,
    /// The user's answer to a numeric comparison.
    Answer(AddAnswer),
    /// The user typed this code.
    Code(String),
}

impl fmt::Debug for AddIntent {
    /// A typed code is never printed (rule D7).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pick(id) => f.debug_tuple("Pick").field(id).finish(),
            Self::ConfirmPair => f.write_str("ConfirmPair"),
            Self::CancelConfirm => f.write_str("CancelConfirm"),
            Self::CancelPairing => f.write_str("CancelPairing"),
            Self::BackToList => f.write_str("BackToList"),
            Self::TryAgain => f.write_str("TryAgain"),
            Self::AddAnother => f.write_str("AddAnother"),
            Self::ShowAll => f.write_str("ShowAll"),
            Self::AudioOnly => f.write_str("AudioOnly"),
            Self::Open(id) => f.debug_tuple("Open").field(id).finish(),
            Self::ScanAgain => f.write_str("ScanAgain"),
            Self::Answer(a) => f.debug_tuple("Answer").field(a).finish(),
            Self::Code(_) => f.write_str("Code(***)"),
        }
    }
}

/// The user's answer to a numeric comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddAnswer {
    /// The numbers match.
    Yes,
    /// The numbers do not match.
    No,
}

/// How long after the pairing ended a device that has not reported its model is called "not
/// reported" (ruling 12). Runs on the app clock.
pub const MODEL_NOT_REPORTED_AFTER: Duration = Duration::from_secs(15);

/// A line shown over the list after something ended there.
#[derive(Clone, PartialEq, Eq)]
pub enum Notice {
    /// A pairing was cancelled before the bond; the device's name.
    Cancelled(String),
    /// The manager refused to start a pairing: the bold sentence and the rest.
    Refused(&'static str, &'static str),
    /// "Try again" found the device no longer in the scan (gap G90); the device's name.
    NotSeen(String),
}

impl fmt::Debug for Notice {
    /// Rule D7: names are never printed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled(_) => f.write_str("Cancelled(***)"),
            Self::Refused(..) => f.write_str("Refused(***)"),
            Self::NotSeen(_) => f.write_str("NotSeen(***)"),
        }
    }
}

/// Where the flow is, as the page reads it.
#[derive(Debug, Clone)]
pub enum FlowStep {
    /// The list of scanned devices.
    List,
    /// The confirmation dialog for this row.
    Confirm(NearbyRow),
    /// Pairing this row.
    Pairing {
        /// The row.
        row: NearbyRow,
        /// What the pairing shows.
        view: PairView,
        /// A cancel was asked for and has not settled.
        cancelling: bool,
        /// The model watch timed out ([`MODEL_NOT_REPORTED_AFTER`]).
        not_reported: bool,
    },
}

/// What the flow is doing.
#[derive(Default)]
enum Phase {
    #[default]
    List,
    Confirm {
        row: NearbyRow,
        confirmation: PairConfirmation,
    },
    Pairing {
        row: NearbyRow,
        pairing: Pairing,
        cancelling: bool,
        /// When the pairing ended with the model still being checked.
        checking_since: Option<Timestamp>,
        not_reported: bool,
    },
}

impl fmt::Debug for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::List => "List",
            Self::Confirm { .. } => "Confirm",
            Self::Pairing { .. } => "Pairing",
        })
    }
}

/// The Add a device flow.
#[derive(Debug, Default)]
pub struct AddFlow {
    /// Whether the page is open (between `enter` and `leave`).
    active: bool,
    /// When a timed state of the flow next needs a frame (a timeout, a delay), on the app clock.
    wake_at: Option<Timestamp>,
    /// The running scan; dropping it stops discovery.
    scan: Option<Scan>,
    /// Whether every scanned device is shown, not only audio ones.
    all: bool,
    /// What the flow is doing.
    phase: Phase,
    /// A line over the list.
    notice: Option<Notice>,
    /// The ids the device manager lists, as of the last refresh. A scanned row's bond flag is the
    /// OS's; only this list says a device is in the sidebar.
    listed: Vec<DeviceId>,
    /// Whether the running scan has reported an adapter state. A scan that has reported and then
    /// shows none has ended; one that has not reported yet is only starting.
    reported: bool,
}

impl AddFlow {
    /// The page was opened: start scanning if a manager is there. With `None` the flow waits for
    /// the manager (the app calls this again when boot finishes).
    pub fn enter(&mut self, m: Option<&DeviceManager>) {
        self.active = true;
        if self.scan.is_none() {
            self.scan = m.map(DeviceManager::scan);
        }
    }

    /// The page was left: stop scanning and cancel anything unconfirmed.
    pub fn leave(&mut self) {
        self.active = false;
        self.wake_at = None;
        // Dropping the scan stops discovery; dropping a pairing before the bond cancels it.
        self.scan = None;
        self.reported = false;
        self.phase = Phase::List;
        self.notice = None;
        self.all = false;
    }

    /// Takes in the ids the device manager lists now (the app calls this on every refresh).
    pub fn set_listed(&mut self, ids: Vec<DeviceId>) {
        self.listed = ids;
    }

    /// Whether the device manager lists this device (it is in the sidebar).
    #[must_use]
    pub fn is_listed(&self, id: DeviceId) -> bool {
        self.listed.contains(&id)
    }

    /// Whether the scan has ended: it reported an adapter state once and now reports none. The
    /// transport closed it, it was replaced or the manager shut down; nothing is scanning.
    #[must_use]
    pub fn scan_ended(&self) -> bool {
        self.reported
            && self
                .scan_view()
                .is_some_and(|v| v.adapter == dc_api::AdapterView::Unknown)
    }

    /// Whether the page is open: `enter` was called and `leave` was not, since.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Whether every scanned device is shown, not only audio ones.
    #[must_use]
    pub fn all(&self) -> bool {
        self.all
    }

    /// The line over the list, if one is due.
    #[must_use]
    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    /// What the scan shows now; `None` before a manager is there.
    #[must_use]
    pub fn scan_view(&self) -> Option<ScanView> {
        self.scan.as_ref().map(Scan::view)
    }

    /// Where the flow is.
    #[must_use]
    pub fn step(&self) -> FlowStep {
        match &self.phase {
            Phase::List => FlowStep::List,
            Phase::Confirm { row, .. } => FlowStep::Confirm(row.clone()),
            Phase::Pairing {
                row,
                pairing,
                cancelling,
                not_reported,
                ..
            } => FlowStep::Pairing {
                row: row.clone(),
                view: pairing.view(),
                cancelling: *cancelling,
                not_reported: *not_reported,
            },
        }
    }

    /// Takes in what happened since the last frame, on the app clock (`now`). Never blocks.
    /// Answers when the flow next needs a frame with no event to wake it (a timed state is live),
    /// or `None` if nothing is timed. The app folds it into its repaint schedule.
    pub fn poll(&mut self, now: Timestamp) -> Option<Duration> {
        self.settle_cancel();
        if let Some(view) = self.scan_view() {
            self.reported |= view.adapter != dc_api::AdapterView::Unknown;
        }
        self.watch_model(now);
        let at = self.wake_at?;
        let ms = at.as_millis().saturating_sub(now.as_millis()).max(0);
        Some(Duration::from_millis(u64::try_from(ms).unwrap_or(0)))
    }

    /// A cancel before the bond ends as `Cancelled { ByUser }`: back to the list, with the banner.
    /// A bond that landed first stays a success (the device is paired and says so).
    fn settle_cancel(&mut self) {
        let Phase::Pairing {
            row,
            pairing,
            cancelling: true,
            ..
        } = &self.phase
        else {
            return;
        };
        if matches!(
            pairing.view(),
            PairView::Done(Err(PairFailure::Cancelled {
                reason: CancelReason::ByUser
            }))
        ) {
            let name = crate::view::add::Target::of(row).name;
            self.phase = Phase::List;
            self.notice = Some(Notice::Cancelled(name));
        }
    }

    /// Starts and ends the clock of a finished pairing whose model is still being checked.
    fn watch_model(&mut self, now: Timestamp) {
        let Phase::Pairing {
            pairing,
            checking_since,
            not_reported,
            ..
        } = &mut self.phase
        else {
            return;
        };
        let checking = matches!(
            pairing.view(),
            PairView::Done(Ok(done)) if done.connected && done.recognised == Recognition::Checking
        );
        if !checking {
            *checking_since = None;
            *not_reported = false;
            self.wake_at = None;
            return;
        }
        let since = *checking_since.get_or_insert(now);
        let due = Timestamp::from_millis(
            since
                .as_millis()
                .saturating_add(i64::try_from(MODEL_NOT_REPORTED_AFTER.as_millis()).unwrap_or(0)),
        );
        if now.as_millis() >= due.as_millis() {
            *not_reported = true;
            self.wake_at = None;
        } else {
            self.wake_at = Some(due);
        }
    }

    /// Arms a timed state that needs a frame at `at`. For tests.
    #[cfg(test)]
    pub(crate) fn arm_for_test(&mut self, at: Timestamp) {
        self.wake_at = Some(at);
    }

    /// Applies an intent of the page. A page to go to, if the intent asks for one.
    pub fn apply(&mut self, i: AddIntent, m: Option<&DeviceManager>) -> Option<Route> {
        match i {
            AddIntent::Pick(id) => self.pick(id),
            AddIntent::ConfirmPair => self.confirm_pair(m),
            AddIntent::CancelConfirm | AddIntent::BackToList | AddIntent::AddAnother => {
                self.back_to_list(m);
            }
            AddIntent::CancelPairing => self.cancel_pairing(),
            AddIntent::TryAgain => self.try_again(m),
            AddIntent::ShowAll => self.all = true,
            AddIntent::AudioOnly => self.all = false,
            AddIntent::Open(id) => return Some(Route::Device(id)),
            AddIntent::ScanAgain => self.scan_again(m),
            AddIntent::Answer(a) => self.answer(match a {
                AddAnswer::Yes => Answer::Yes,
                AddAnswer::No => Answer::No,
            }),
            AddIntent::Code(code) => self.answer_code(code),
        }
        None
    }

    fn pick(&mut self, id: DeviceId) {
        if !matches!(self.phase, Phase::List) {
            return;
        }
        let Some(row) = self
            .scan_view()
            .and_then(|v| v.rows.into_iter().find(|r| r.id == id))
        else {
            return;
        };
        if row.paired || !row.pairable() {
            return;
        }
        self.notice = None;
        self.open_confirm(row);
    }

    fn open_confirm(&mut self, row: NearbyRow) {
        // Made when the dialog opens: it records that the user was shown the effect (rule A4).
        let confirmation = PairConfirmation::shown(&row, PAIR_EFFECT);
        self.phase = Phase::Confirm { row, confirmation };
    }

    fn confirm_pair(&mut self, m: Option<&DeviceManager>) {
        let Some(m) = m else { return };
        let Phase::Confirm { row, confirmation } = std::mem::take(&mut self.phase) else {
            return;
        };
        self.notice = None;
        match m.pair(confirmation) {
            Ok(pairing) => {
                self.phase = Phase::Pairing {
                    row,
                    pairing,
                    cancelling: false,
                    checking_since: None,
                    not_reported: false,
                };
            }
            Err(e) => {
                let (bold, rest) = refusal(&e);
                self.notice = Some(Notice::Refused(bold, rest));
            }
        }
    }

    fn back_to_list(&mut self, m: Option<&DeviceManager>) {
        // A pairing before the bond is cancelled by dropping it; one after it is only unwatched.
        self.phase = Phase::List;
        self.notice = None;
        self.wake_at = None;
        self.enter_scan(m);
    }

    /// A new scan in place of the one that ended (the old one is dropped first, so discovery stops
    /// before it starts again).
    fn scan_again(&mut self, m: Option<&DeviceManager>) {
        if !self.scan_ended() {
            return;
        }
        self.scan = None;
        self.reported = false;
        self.enter_scan(m);
    }

    fn enter_scan(&mut self, m: Option<&DeviceManager>) {
        if self.active && self.scan.is_none() {
            self.scan = m.map(DeviceManager::scan);
        }
    }

    fn cancel_pairing(&mut self) {
        let Phase::Pairing {
            pairing,
            cancelling,
            ..
        } = &mut self.phase
        else {
            return;
        };
        // Only before the bond; later it changes nothing and says nothing.
        let before_bond = matches!(
            pairing.view(),
            PairView::Starting | PairView::Pairing | PairView::Prompt(_)
        );
        if before_bond && !*cancelling {
            pairing.cancel();
            *cancelling = true;
        }
    }

    /// Pairs again only a device the running scan lists now (D12 I1): the row kept from the first
    /// attempt may be gone, because a device that left pairing mode stops advertising. Otherwise
    /// back to the list, with a line saying so.
    fn try_again(&mut self, m: Option<&DeviceManager>) {
        let Phase::Pairing { row, pairing, .. } = &self.phase else {
            return;
        };
        if !matches!(pairing.view(), PairView::Done(Err(_))) {
            return;
        }
        let id = row.id;
        let name = crate::view::add::Target::of(row).name;
        // The row of the scan as it is now, never the clone from pick time.
        let fresh = if self.scan_ended() {
            None
        } else {
            self.scan_view()
                .and_then(|v| v.rows.into_iter().find(|r| r.id == id))
                .filter(|r| !r.paired && r.pairable())
        };
        self.wake_at = None;
        if let Some(row) = fresh {
            self.notice = None;
            self.open_confirm(row);
        } else {
            self.phase = Phase::List;
            self.enter_scan(m);
            self.notice = Some(Notice::NotSeen(name));
        }
    }

    /// A typed code. A passkey is shown as "482 915", so the user may type it that way: ASCII
    /// spaces are dropped before it is sent (M1). What is still not digits is sent as typed and
    /// the transport rejects it. A PIN is sent as typed.
    fn answer_code(&mut self, code: String) {
        let passkey = matches!(
            &self.phase,
            Phase::Pairing { pairing, .. }
                if matches!(
                    pairing.view(),
                    PairView::Prompt(Prompt::EnterCode { kind: CodeKind::Passkey })
                )
        );
        let code = if passkey {
            code.chars().filter(|c| *c != ' ').collect()
        } else {
            code
        };
        self.answer(Answer::Code(code));
    }

    fn answer(&mut self, a: Answer) {
        if let Phase::Pairing { pairing, .. } = &self.phase
            && matches!(pairing.view(), PairView::Prompt(_))
        {
            pairing.answer(a);
        }
    }
}

/// The sentence of a refused `pair` call (interim copy, gap G75).
const REFUSED_PAIR: &str = "This device can't be paired from here.";

/// What a refused pairing says first.
const NOT_ALLOWED: &str = "Device Center is not allowed to use Bluetooth.";
/// What follows [`NOT_ALLOWED`] (G119's words).
const ALLOW_IT: &str = "Allow it in the system's privacy settings, then try again.";

/// The banner of a refused `pair` call: its bold sentence and the rest.
///
/// App copy (gap G75): dc-api's own text hints at the command-line tool, which the app must not.
/// The system's privacy settings, which the user can change, say where (gap G120).
fn refusal(e: &ApiError) -> (&'static str, &'static str) {
    match e {
        ApiError::PermissionDenied => (NOT_ALLOWED, ALLOW_IT),
        ApiError::DeviceUnknown
        | ApiError::NotConnected
        | ApiError::FeatureNotOnModel { .. }
        | ApiError::WritePending
        | ApiError::InvalidValue { .. }
        | ApiError::TimerNotOurs { .. }
        | ApiError::ChangedMore { .. }
        | ApiError::SentInPart
        | ApiError::ControlChannelBusy
        | ApiError::HeldBySystem
        | ApiError::ConnectionRefused
        | ApiError::Transport(_)
        | ApiError::StateUnknown { .. }
        | ApiError::TooManyRequests
        | ApiError::NotSupported { .. }
        | ApiError::ConnectFailed
        | ApiError::LinkNotConfirmed { .. }
        | ApiError::BluetoothOff
        | ApiError::NoBluetoothAdapter
        | ApiError::BluetoothServiceGone
        | ApiError::Refused { .. }
        | ApiError::IdKey(_)
        | ApiError::Startup(_)
        | ApiError::CorsairCoolingDown { .. }
        | ApiError::CorsairWakeUnavailable
        | ApiError::Shutdown => (REFUSED_PAIR, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Gap G120 (design/mock/NOTES.md, scene `refused-denied`): the one refusal the user can
    // change says where, in G119's words (the Connect banner `connect-denied`).
    #[test]
    fn a_pairing_the_privacy_settings_refused_says_where_to_allow_it() {
        assert_eq!(
            refusal(&ApiError::PermissionDenied),
            (
                "Device Center is not allowed to use Bluetooth.",
                "Allow it in the system's privacy settings, then try again."
            )
        );
        assert_eq!(refusal(&ApiError::ConnectFailed), (REFUSED_PAIR, ""));
    }

    #[test]
    fn poll_answers_the_time_to_the_next_timed_state() {
        let mut flow = AddFlow::default();
        let now = Timestamp::from_millis(1_000_000);
        assert_eq!(flow.poll(now), None, "nothing is timed yet");
        flow.arm_for_test(Timestamp::from_millis(1_015_000));
        assert_eq!(flow.poll(now), Some(Duration::from_secs(15)));
        let later = Timestamp::from_millis(1_010_000);
        assert_eq!(flow.poll(later), Some(Duration::from_secs(5)));
        // Due or overdue: ask for a frame at once.
        let due = Timestamp::from_millis(1_020_000);
        assert_eq!(flow.poll(due), Some(Duration::ZERO));
    }

    #[test]
    fn leaving_ends_the_timed_state() {
        let mut flow = AddFlow::default();
        flow.enter(None);
        flow.arm_for_test(Timestamp::from_millis(5_000));
        flow.leave();
        assert!(!flow.is_active());
        assert_eq!(flow.poll(Timestamp::from_millis(0)), None);
    }
}
