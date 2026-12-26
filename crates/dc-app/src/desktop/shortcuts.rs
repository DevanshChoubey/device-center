//! Global shortcuts (feature 8): the app's side. The desktop thread registers them and reads the
//! default output; this keeps what the system reports for Settings (design/mock/index.html
//! `fSettings`, scenes `keys`…`keys-forget`, gap G122) and carries each press through to its
//! notification ([`super::press`]).
//!
//! - Settings shows what the system reports, never what was asked (rule A5): on Linux the
//!   desktop's own words for the keys, on Windows and macOS the keys it accepted.
//! - One change at a time. One press at a time: a press while another is carried through is
//!   dropped, as a second click on a control that waits is.
//! - With no desktop (a replay) Settings says this desktop offers no shortcuts (`keys-os`).

use std::time::{Duration, Instant};

use dc_api::desktop::DesktopError;
use dc_api::desktop::notify::Notice;
use dc_api::desktop::output::Output;
use dc_api::desktop::service::{Command, Desktop};
use dc_api::desktop::shortcuts::{
    Action, ActionKey, Bound, Keys, ShortcutError, ShortcutEvent, ShortcutRequest, Style, Trigger,
};
use dc_api::{ApiError, WriteOutcome};
use dc_core::DeviceId;

use super::menu::{Facts, listening};
use super::press::{self, Decision};
use crate::link_requests::LinkRequest;

/// How long a press waits for the default output, or for the microphone to be read.
const ANSWER_WAIT: Duration = Duration::from_secs(5);
/// A change sent for a press that has no answer in this time is let go (each has its own,
/// shorter limit: the device's write, the OS's 30 s connect).
const RESULT_WAIT: Duration = Duration::from_secs(40);

/// Each action's keys, in [`Action::ALL`]'s order: what the settings file keeps (Windows, macOS).
pub type SavedKeys = [Option<Keys>; ACTIONS];
/// How many shortcuts there are.
pub const ACTIONS: usize = Action::ALL.len();

/// One row of the Shortcuts group on Windows and macOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnRow {
    /// Not set: "Set…".
    NotSet,
    /// Set to these keys, which the system accepted.
    Set(Keys),
    /// "Press the keys…" and "Cancel" (`keys-record`).
    Recording,
    /// The keys were sent; the system has not answered.
    Waiting,
    /// The system refused `keys` (`keys-used`, `keys-taken`, `keys-twice`); the row keeps what
    /// it had.
    Refused {
        /// The keys asked for.
        keys: Keys,
        /// Why.
        why: Refusal,
        /// What the row still has.
        had: Option<Keys>,
    },
}

/// Why keys were refused, as Settings words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Windows: another app holds them.
    Used,
    /// macOS: the system did not accept them.
    NotAccepted,
    /// Another of this app's shortcuts has them.
    Twice,
    /// The system failed.
    Failed,
}

/// What the Shortcuts group shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeysView {
    /// This desktop offers no shortcuts to apps (`keys-os`).
    NotOffered,
    /// Linux: the desktop chooses.
    Desktop {
        /// Each action's keys in the desktop's words, `None` when not set.
        triggers: [(Action, Option<String>); ACTIONS],
        /// The desktop's window is open (`keys-wait`).
        waiting: bool,
        /// The last choice set nothing (`keys-refused`).
        refused: bool,
        /// The desktop may forget the keys when the app quits (`keys-forget`).
        may_forget: bool,
        /// The portal has answered; before, the button waits.
        ready: bool,
    },
    /// Windows and macOS: the app records the keys.
    Own {
        /// Each action's row.
        rows: [(Action, OwnRow); ACTIONS],
        /// The system has answered; before, the buttons wait.
        ready: bool,
    },
}

/// The shortcuts whose keys the person chose in the desktop's window (Linux), in [`Action::ALL`]'s order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chosen([bool; ACTIONS]);

impl Chosen {
    /// All that the desktop was asked for. One that the person left without a key is among them: they can give it one later, on
    /// the desktop's own page.
    #[must_use]
    pub fn all() -> Self {
        Self([true; ACTIONS])
    }

    /// Which.
    #[must_use]
    pub fn actions(self) -> Vec<Action> {
        let all = Action::ALL.into_iter().zip(self.0);
        all.filter(|(_, chosen)| *chosen).map(|(a, _)| a).collect()
    }

    /// Reads [`Self::to_text`]; a shortcut this version does not know is left out.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let has = |action: Action| text.split(',').any(|id| id.trim() == action.id());
        Self(Action::ALL.map(has))
    }

    /// The text the settings file keeps.
    #[must_use]
    pub fn to_text(self) -> String {
        let ids: Vec<&str> = self.actions().into_iter().map(Action::id).collect();
        ids.join(",")
    }
}

/// Why a button cannot have an action on this desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoActionKeys {
    /// It gives apps no keys of their own.
    NotOffered,
    /// It gives them only to apps that are installed.
    NotInstalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Choose,
    /// A user's change of one action's keys.
    Set(Action, Option<Keys>),
    /// Putting back a saved key at start: never saved again from its answer.
    Restore(Action, Keys),
    /// Putting back at start what the desktop had, and the keys of actions.
    Before,
    /// The keys of actions.
    Actions,
}

/// The settings side.
#[derive(Debug, Default)]
pub struct Shortcuts {
    ready: Option<Result<(), ShortcutError>>,
    bound: Option<Bound>,
    next: u64,
    waiting: Vec<(u64, Asked)>,
    refused: Option<(Asked, ShortcutError)>,
    /// Saved keys the system refused at start, by action: shown on their rows, and kept in the
    /// settings file until that shortcut is changed.
    not_restored: [Option<(Keys, ShortcutError)>; ACTIONS],
    recording: Option<Action>,
    /// What the settings file should keep now, after a user's change took.
    to_save: Option<SavedKeys>,
    /// What the person chose in the desktop's window (Linux), to be kept, once.
    chose: Option<Chosen>,
    /// The desktop changed what is bound by itself: a key can be gone.
    lost: bool,
    /// The keys of actions that were pressed.
    action_presses: Vec<ActionKey>,
    /// How the last change of the keys of actions ended, until it is looked at.
    actions_ended: Option<Result<(), ShortcutError>>,
    presses: Vec<Action>,
    /// The scene shortcuts pressed, by their numbers.
    scenes: Vec<u8>,
    runner: Runner,
}

impl Shortcuts {
    /// Takes an event of the shortcuts. Returns whether Settings changed.
    pub fn take(&mut self, event: ShortcutEvent) -> bool {
        match event {
            ShortcutEvent::Ready(result) => {
                self.ready = Some(result.as_ref().map(drop).map_err(Clone::clone));
                self.bound = result.ok();
            }
            ShortcutEvent::Answer { request, result } => {
                let Some(index) = self.waiting.iter().position(|(r, _)| *r == request) else {
                    return false;
                };
                let (_, asked) = self.waiting.remove(index);
                match result {
                    Ok(bound) => {
                        if asked == Asked::Choose {
                            self.chose = Some(Chosen::all());
                        }
                        if asked == Asked::Actions {
                            self.actions_ended = Some(Ok(()));
                        }
                        if let Asked::Set(action, _) = asked {
                            if let Some(slot) = self.not_restored.get_mut(index_of(action)) {
                                *slot = None;
                            }
                            if bound.style == Style::Own {
                                self.to_save = Some(self.saved_with(&bound));
                            }
                        }
                        self.bound = Some(bound);
                        // A key that was gone can be back.
                        self.lost = true;
                        self.refused = None;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "a shortcut change did not take");
                        match asked {
                            Asked::Restore(action, keys) => {
                                if let Some(slot) = self.not_restored.get_mut(index_of(action)) {
                                    *slot = Some((keys, error));
                                }
                            }
                            Asked::Choose | Asked::Set(..) => self.refused = Some((asked, error)),
                            Asked::Actions => self.actions_ended = Some(Err(error)),
                            Asked::Before => {}
                        }
                    }
                }
            }
            ShortcutEvent::Changed(bound) => {
                self.lost = true;
                self.bound = Some(bound);
            }
            ShortcutEvent::ActionPressed(key) => {
                self.action_presses.push(key);
                return false;
            }
            ShortcutEvent::Pressed(action) => {
                // Windows and macOS take a registered combination before the window sees it: a
                // shortcut pressed while a row records is that row's keys, not a press.
                let Some(recording) = self.recording.take() else {
                    match action.scene() {
                        Some(number) => self.scenes.push(number),
                        None => self.presses.push(action),
                    }
                    return false;
                };
                if recording != action
                    && let Some(keys) = self.keys_of(action)
                {
                    self.refused = Some((Asked::Set(recording, Some(keys)), ShortcutError::Twice));
                }
            }
        }
        true
    }

    /// Whether the system said what is bound; on Windows and macOS the saved keys are put back
    /// then ([`Shortcuts::restore`]).
    pub fn ready_own(&self) -> bool {
        matches!(self.ready, Some(Ok(())))
            && self.bound.as_ref().is_some_and(|b| b.style == Style::Own)
    }

    /// Whether the system has said what it has, so that what was there before can be put back.
    pub fn is_ready(&self) -> bool {
        matches!(self.ready, Some(Ok(())))
    }

    /// Whether the system has said what it has, and nothing is being asked of it.
    pub fn is_settled(&self) -> bool {
        self.is_ready() && self.waiting.is_empty()
    }

    /// Puts back the keys of actions, and on Linux the shortcuts the person chose before: GNOME gives them only to an app
    /// that asks for them at every start.
    pub fn restore_actions(
        &mut self,
        desktop: &Desktop,
        chosen: Chosen,
        keys: Vec<(ActionKey, String)>,
    ) {
        let actions = chosen.actions();
        if actions.is_empty() && keys.is_empty() {
            return;
        }
        let request = ShortcutRequest::Restore {
            request: 0,
            actions,
            keys,
        };
        self.send(desktop, Asked::Before, request);
    }

    /// Asks the system for these keys of actions, and gives back the others. Whether it was asked: one change at a time.
    pub fn ask_actions(&mut self, desktop: &Desktop, keys: Vec<(ActionKey, String)>) -> bool {
        if !self.waiting.is_empty() {
            return false;
        }
        self.actions_ended = None;
        let request = ShortcutRequest::Actions { request: 0, keys };
        self.send(desktop, Asked::Actions, request);
        !self.waiting.is_empty()
    }

    /// How the last [`Self::ask_actions`] ended, once.
    pub fn take_actions_ended(&mut self) -> Option<Result<(), ShortcutError>> {
        self.actions_ended.take()
    }

    /// Whether `key` is this app's now.
    pub fn has_action_key(&self, key: ActionKey) -> bool {
        let bound = self.bound.as_ref();
        bound.is_some_and(|b| b.action_keys.contains(&key))
    }

    /// Whether the desktop changed what is bound by itself since the last call.
    pub fn take_lost(&mut self) -> bool {
        std::mem::take(&mut self.lost)
    }

    /// The keys of actions that were pressed since the last call.
    pub fn take_action_presses(&mut self) -> Vec<ActionKey> {
        std::mem::take(&mut self.action_presses)
    }

    /// What the person chose in the desktop's window since the last call, to be kept.
    pub fn take_chosen(&mut self) -> Option<Chosen> {
        self.chose.take()
    }

    /// Why a button cannot have an action here; `None` when it can, or while the system has not said it.
    pub fn no_action_keys(&self, present: bool) -> Option<NoActionKeys> {
        match &self.ready {
            _ if !present => Some(NoActionKeys::NotOffered),
            Some(Err(ShortcutError::NotInstalled)) => Some(NoActionKeys::NotInstalled),
            Some(Err(_)) => Some(NoActionKeys::NotOffered),
            Some(Ok(())) | None => None,
        }
    }

    /// Puts back the keys the settings file kept (Windows, macOS), once the system is ready.
    pub fn restore(&mut self, desktop: &Desktop, saved: SavedKeys) {
        for (action, keys) in Action::ALL.into_iter().zip(saved) {
            if let Some(keys) = keys {
                self.send(
                    desktop,
                    Asked::Restore(action, keys),
                    ShortcutRequest::Set {
                        request: 0,
                        action,
                        keys: Some(keys),
                    },
                );
            }
        }
    }

    /// Asks the desktop to choose the keys (Linux). One change at a time.
    pub fn choose(&mut self, desktop: &Desktop) {
        if self.waiting.is_empty() {
            self.send(
                desktop,
                Asked::Choose,
                ShortcutRequest::Choose { request: 0 },
            );
        }
    }

    /// Starts recording keys for `action` (Windows, macOS): the window reads the next keys.
    pub fn record(&mut self, action: Action) {
        if self.waiting.is_empty() {
            self.recording = Some(action);
            self.refused = None;
        }
    }

    /// The action whose keys are being recorded.
    pub fn recording(&self) -> Option<Action> {
        self.recording
    }

    /// Stops recording, setting nothing.
    pub fn cancel_record(&mut self) {
        self.recording = None;
    }

    /// Asks the system to bind `action` to `keys` (Windows, macOS). One change at a time.
    pub fn set(&mut self, desktop: &Desktop, action: Action, keys: Option<Keys>) {
        self.recording = None;
        if self.waiting.is_empty() {
            self.send(
                desktop,
                Asked::Set(action, keys),
                ShortcutRequest::Set {
                    request: 0,
                    action,
                    keys,
                },
            );
        }
    }

    fn send(&mut self, desktop: &Desktop, asked: Asked, request: ShortcutRequest) {
        self.next = self.next.wrapping_add(1);
        let request = match request {
            ShortcutRequest::Choose { .. } => ShortcutRequest::Choose { request: self.next },
            ShortcutRequest::Set { action, keys, .. } => ShortcutRequest::Set {
                request: self.next,
                action,
                keys,
            },
            ShortcutRequest::Actions { keys, .. } => ShortcutRequest::Actions {
                request: self.next,
                keys,
            },
            ShortcutRequest::Restore { actions, keys, .. } => ShortcutRequest::Restore {
                request: self.next,
                actions,
                keys,
            },
        };
        if desktop.send(Command::Shortcuts(request)) {
            self.waiting.push((self.next, asked));
            if matches!(asked, Asked::Choose | Asked::Set(..)) {
                self.refused = None;
            }
        } else {
            tracing::warn!("a shortcut change was dropped: the desktop thread is behind");
        }
    }

    /// What the settings file should keep, once, after a change took.
    pub fn take_to_save(&mut self) -> Option<SavedKeys> {
        self.to_save.take()
    }

    /// What the Shortcuts group shows; `present`: there is a desktop at all.
    pub fn view(&self, present: bool) -> KeysView {
        if !present
            || matches!(
                self.ready,
                Some(Err(ShortcutError::NotOffered | ShortcutError::NotInstalled))
            )
        {
            return KeysView::NotOffered;
        }
        let ready = self.ready.is_some();
        let style = self.bound.as_ref().map_or(DEFAULT_STYLE, |b| b.style);
        let trigger = |action: Action| {
            self.bound
                .as_ref()
                .and_then(|b| b.triggers.get(&action))
                .cloned()
        };
        match style {
            Style::Desktop => KeysView::Desktop {
                triggers: Action::ALL.map(|a| {
                    let words = trigger(a).map(|t| match t {
                        Trigger::Desktop(words) => words,
                        Trigger::Keys(keys) => keys.labels().join(" "),
                    });
                    (a, words)
                }),
                waiting: self.waiting.iter().any(|(_, a)| *a == Asked::Choose),
                refused: matches!(self.refused, Some((Asked::Choose, _))),
                may_forget: self.bound.as_ref().is_some_and(|b| b.may_forget),
                ready,
            },
            Style::Own => KeysView::Own {
                rows: Action::ALL.map(|a| (a, self.own_row(a, trigger(a).as_ref()))),
                ready,
            },
        }
    }

    fn own_row(&self, action: Action, trigger: Option<&Trigger>) -> OwnRow {
        let had = match trigger {
            Some(Trigger::Keys(keys)) => Some(*keys),
            Some(Trigger::Desktop(_)) | None => None,
        };
        if self.recording == Some(action) {
            return OwnRow::Recording;
        }
        let mine = |asked: &Asked| match asked {
            Asked::Set(a, _) | Asked::Restore(a, _) => *a == action,
            Asked::Choose | Asked::Before | Asked::Actions => false,
        };
        if self.waiting.iter().any(|(_, a)| mine(a)) {
            return OwnRow::Waiting;
        }
        if let Some((Asked::Set(a, Some(keys)), error)) = &self.refused
            && *a == action
        {
            return OwnRow::Refused {
                keys: *keys,
                why: refusal(error),
                had,
            };
        }
        if had.is_none()
            && let Some(Some((keys, error))) = self.not_restored.get(index_of(action))
        {
            return OwnRow::Refused {
                keys: *keys,
                why: refusal(error),
                had,
            };
        }
        had.map_or(OwnRow::NotSet, OwnRow::Set)
    }

    /// The keys `action` has now, as the system reported them.
    fn keys_of(&self, action: Action) -> Option<Keys> {
        match self.bound.as_ref()?.triggers.get(&action)? {
            Trigger::Keys(keys) => Some(*keys),
            Trigger::Desktop(_) => None,
        }
    }

    /// What the settings file keeps after a change took: the keys `bound` has, and the saved keys
    /// the system refused at start for the shortcuts not changed since.
    fn saved_with(&self, bound: &Bound) -> SavedKeys {
        let mut saved = saved_of(bound);
        for (slot, kept) in saved.iter_mut().zip(&self.not_restored) {
            if slot.is_none()
                && let Some((keys, _)) = kept
            {
                *slot = Some(*keys);
            }
        }
        saved
    }

    /// The scene shortcuts pressed since the last call.
    pub fn take_scenes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.scenes)
    }

    /// The presses since the last call.
    fn take_presses(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.presses)
    }

    /// Takes the default output's answer for the press that waits for it.
    pub fn output(&mut self, request: u64, result: Result<Output, DesktopError>) {
        self.runner.output(request, result);
    }
}

#[cfg(any(windows, target_os = "macos"))]
const DEFAULT_STYLE: Style = Style::Own;
#[cfg(not(any(windows, target_os = "macos")))]
const DEFAULT_STYLE: Style = Style::Desktop;

fn refusal(error: &ShortcutError) -> Refusal {
    match error {
        ShortcutError::Used => Refusal::Used,
        ShortcutError::NotAccepted => Refusal::NotAccepted,
        ShortcutError::Twice => Refusal::Twice,
        ShortcutError::NotOffered
        | ShortcutError::NotInstalled
        | ShortcutError::Dismissed
        | ShortcutError::Desktop(_) => Refusal::Failed,
    }
}

/// Where `action` is in [`Action::ALL`] (and in [`SavedKeys`]).
fn index_of(action: Action) -> usize {
    match action {
        Action::NextMode => 0,
        Action::Mute => 1,
        Action::Connect => 2,
        Action::Scene1 => 3,
        Action::Scene2 => 4,
        Action::Scene3 => 5,
    }
}

/// Each action's keys of `bound`, as the settings file keeps them.
pub fn saved_of(bound: &Bound) -> SavedKeys {
    Action::ALL.map(|a| match bound.triggers.get(&a) {
        Some(Trigger::Keys(keys)) => Some(*keys),
        Some(Trigger::Desktop(_)) | None => None,
    })
}

/// What a press waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    /// The default output.
    Output { request: u64 },
    /// The microphone of `device`, read again; `output` is what the system plays to.
    Mic {
        device: DeviceId,
        output: Result<Output, DesktopError>,
    },
    /// The answer to the change sent.
    Sent { device: DeviceId, doing: Doing },
}

/// The change a press sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Doing {
    Mode,
    Mute(bool),
    Link(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Job {
    action: Action,
    since: Instant,
    stage: Stage,
}

/// The press being carried through.
#[derive(Debug, Default)]
struct Runner {
    job: Option<Job>,
    next: u64,
    /// The default output's answer, until the job looks at it.
    answer: Option<(u64, Result<Output, DesktopError>)>,
}

impl Runner {
    fn output(&mut self, request: u64, result: Result<Output, DesktopError>) {
        if matches!(&self.job, Some(Job { stage: Stage::Output { request: r }, .. }) if *r == request)
        {
            self.answer = Some((request, result));
        }
    }
}

/// What the core sees of the devices this tick, for a press.
pub struct World<'a> {
    /// The devices and their pending changes, as the tray menu sees them.
    pub facts: &'a Facts<'a>,
    /// The headphones last connected through the app, as kept.
    pub last: Option<DeviceId>,
    /// The writes answered this tick.
    pub writes: &'a [(DeviceId, Result<WriteOutcome, ApiError>)],
    /// The devices whose connect or disconnect was answered this tick.
    pub links: &'a [DeviceId],
}

/// A change the core makes for a press (it holds the writes and the link requests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Ask the device for this change.
    Write(DeviceId, dc_api::Setting),
    /// Ask the OS to connect (`true`) or disconnect the device.
    Link(DeviceId, bool),
}

/// What a step of the press asks of the hub: notifications to show, the microphone to read or
/// change, and the changes for the core.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// A notification to show.
    pub notice: Option<Notice>,
    /// Read the microphone now.
    pub read_mic: bool,
    /// Mute (`true`) or unmute the device's microphone.
    pub mute: Option<(DeviceId, bool)>,
    /// The change for the core.
    pub act: Option<Act>,
}

impl Shortcuts {
    /// Carries the presses on by one step. `mic_answer`: for a mute sent, the sound system's
    /// answer once it came (`Some(confirmed)`), `None` while it waits.
    pub fn step(
        &mut self,
        desktop: &Desktop,
        world: &World<'_>,
        mic_answer: &dyn Fn(DeviceId, bool) -> Option<bool>,
        now: Instant,
    ) -> Step {
        let presses = self.take_presses();
        let r = &mut self.runner;
        for action in presses {
            if r.job.is_some() {
                tracing::debug!("a shortcut press was dropped: another is being carried through");
                continue;
            }
            r.next = r.next.wrapping_add(1);
            if desktop.send(Command::Output { request: r.next }) {
                r.job = Some(Job {
                    action,
                    since: now,
                    stage: Stage::Output { request: r.next },
                });
                r.answer = None;
            } else {
                tracing::warn!("a shortcut press was dropped: the desktop thread is behind");
            }
        }
        let Some(job) = r.job.take() else {
            return Step::default();
        };
        let (job, step) = advance(job, r.answer.take(), world, mic_answer, now);
        r.job = job;
        step
    }
}

/// One step of a job: the job that goes on, if any, and what it asks for.
fn advance(
    job: Job,
    answer: Option<(u64, Result<Output, DesktopError>)>,
    world: &World<'_>,
    mic_answer: &dyn Fn(DeviceId, bool) -> Option<bool>,
    now: Instant,
) -> (Option<Job>, Step) {
    let waited = now.saturating_duration_since(job.since);
    match job.stage.clone() {
        Stage::Output { .. } => match answer {
            Some((_, output)) => decided(&job, output, world, now),
            None if waited >= ANSWER_WAIT => (None, notice(press::unclear())),
            None => (Some(job), Step::default()),
        },
        Stage::Mic { device, output } => {
            let (next, step) = decided(&job, output, world, now);
            if step.read_mic {
                // Still not read.
                if waited >= ANSWER_WAIT {
                    let notice = world
                        .facts
                        .devices
                        .iter()
                        .find(|d| d.id == device)
                        .map(press::mic_not_changed);
                    return (
                        None,
                        Step {
                            notice,
                            ..Step::default()
                        },
                    );
                }
                return (
                    Some(Job {
                        since: job.since,
                        ..next.unwrap_or(job)
                    }),
                    Step::default(),
                );
            }
            (next, step)
        }
        Stage::Sent { device, doing } => match ended(device, doing, world, mic_answer) {
            Sent::Ended(notice) => (
                None,
                Step {
                    notice,
                    ..Step::default()
                },
            ),
            Sent::Waiting if waited >= RESULT_WAIT => (None, Step::default()),
            Sent::Waiting => (Some(job), Step::default()),
        },
    }
}

/// How a change sent for a press stands.
enum Sent {
    /// Not answered yet.
    Waiting,
    /// Answered: the notification that says how, if the device is still listed.
    Ended(Option<Notice>),
}

/// How a change sent for a press stands now.
fn ended(
    device: DeviceId,
    doing: Doing,
    world: &World<'_>,
    mic_answer: &dyn Fn(DeviceId, bool) -> Option<bool>,
) -> Sent {
    let d = world.facts.devices.iter().find(|d| d.id == device);
    let ended = match doing {
        Doing::Mode => world
            .writes
            .iter()
            .find(|(id, _)| *id == device)
            .map(|(_, result)| {
                let still = d.and_then(listening).map(|s| s.shown().mode);
                match (result, d, still) {
                    (Ok(WriteOutcome::Confirmed), Some(d), Some(mode)) => {
                        Some(press::mode_done(d, mode))
                    }
                    (_, Some(d), still) => Some(press::mode_failed(d, still)),
                    (_, None, _) => None,
                }
            }),
        Doing::Mute(muted) => mic_answer(device, muted).map(|confirmed| {
            d.map(|d| {
                if confirmed {
                    press::mute_done(d, muted)
                } else {
                    press::mute_failed(d, muted)
                }
            })
        }),
        Doing::Link(connect) => world.links.contains(&device).then(|| {
            let request = (world.facts.link_request)(device);
            // What the answer left (`link_requests::outcome`): nothing after a connect that
            // worked; "disconnected" after a disconnect, or nothing when the system found it not
            // connected already.
            let worked = if connect {
                request.is_none()
            } else {
                matches!(request, None | Some(LinkRequest::Disconnected))
            };
            d.map(|d| {
                if worked {
                    press::link_done(d, connect)
                } else {
                    press::link_failed(d, connect)
                }
            })
        }),
    };
    ended.map_or(Sent::Waiting, Sent::Ended)
}

fn notice(notice: Notice) -> Step {
    Step {
        notice: Some(notice),
        ..Step::default()
    }
}

/// Decides the press now that the output is known, and starts what it asks for.
fn decided(
    job: &Job,
    output: Result<Output, DesktopError>,
    world: &World<'_>,
    now: Instant,
) -> (Option<Job>, Step) {
    let sent = |device, doing| Job {
        action: job.action,
        since: now,
        stage: Stage::Sent { device, doing },
    };
    match press::decide(job.action, &output, world.last, world.facts) {
        Decision::Write(device, setting) => (
            Some(sent(device, Doing::Mode)),
            Step {
                act: Some(Act::Write(device, setting)),
                ..Step::default()
            },
        ),
        Decision::Link(device, connect) => (
            Some(sent(device, Doing::Link(connect))),
            Step {
                act: Some(Act::Link(device, connect)),
                ..Step::default()
            },
        ),
        Decision::Mute(device, mute) => (
            Some(sent(device, Doing::Mute(mute))),
            Step {
                mute: Some((device, mute)),
                ..Step::default()
            },
        ),
        Decision::ReadMic(device) => (
            Some(Job {
                action: job.action,
                since: job.since,
                stage: Stage::Mic { device, output },
            }),
            Step {
                read_mic: true,
                ..Step::default()
            },
        ),
        Decision::Busy => (None, Step::default()),
        Decision::Nothing(n) => (None, notice(n)),
    }
}

#[cfg(test)]
mod tests;
