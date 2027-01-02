//! What the keys and buttons of a device do: reading it, changing one, putting one or all back.
//!
//! Before the first change of a profile its whole map is kept on disk (`backups.rs`), and nothing is sent before
//! that. When there is only a copy under another name that is not what the keys do now, the person says first which
//! one counts ([`InputDevices::choose_key_copy`]). The rules that keep a mouse usable are in `dc_protocol::input::keys`.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use dc_core::by_depth::ByDepth;
use dc_core::layers::{self, NoWay};
use dc_core::{DeviceId, Freshness, ReadError, Reading, Timestamp};
use dc_protocol::input::keys::Layout;
use dc_protocol::input::keys::{self, KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged};
use dc_protocol::input::macros::{self, MacroCopy, Use as MacroUse};
use dc_protocol::input::settings::{self, Dialog, Settings};
use dc_protocol::input::{Family, Model};
use dc_transport::input::HidError;

use super::backups::{self, Backups, Failure, Kept, older};
use super::check::{ChangeNote, changes_something};
use super::deep_words::no_depth;
use super::macro_copies::Kept as Ours;
use super::macros::StoredMacro;
use super::ready::ready_state;
use super::settings::{Desk, FRESH, Fault, NO_ANSWER, NOT_SENT, read_by_another};
use super::{
    Counts, DeeperChange, DeeperKeys, DepthChange, DepthLimits, InputDevices, InputField,
    InputSetting, InputSnapshot, JobChange, KeyAction, KeyBinding, KeyChange, KeyDepth, KeyEnds,
    KeyJob, KeyJobs, KeyMap, KeyOffer, KeyPosition, KeySet, KeyStroke, Known, MoreKeys,
    MouseFunction, Order, OtherAction, PressDepth, ProfileKey, RapidDistances, RapidMove,
    RapidMoves, ReadySet, ReadyState, SecondPress, Shared, Worker, exchange, hear,
};
use crate::session::reading::update;
use crate::{ApiError, Ticket, WriteOutcome};

mod wooting;

/// The three USB modes of the same wired Wooting 60HE+ (`dc-protocol`, `input/wooting/deep.rs`).
pub(super) fn wired_60he_plus(ids: (u16, u16)) -> bool {
    matches!(ids, (0x31E3, 0x1320..=0x1322))
}

const NO_KEYS: &str = "Device Center does not know the keys of this model, or not by this way of \
                       connecting it";
const NO_FOLDER: &str =
    "there is no place to keep a copy of what the keys do, so nothing is changed";
const NOT_KEPT: &str = "the copy of what the keys do could not be written, so nothing was changed";
const UNREADABLE: &str = "the copy of what the keys did cannot be read, so nothing was changed. It is \
                          left as it is, in the folder key-backups of Device Center's data";
const NO_COPY: &str =
    "nothing was changed from here in this profile, so there is nothing to put back";
const REACHED_ANOTHER: &str = "the last change reached another key than the one that was asked for, so Device Center \
                               changes no more keys of this device. Put that key right with another program";
const OTHER_PROFILE: &str = "the device changed to another profile meanwhile; try again";

const OTHER_KEYS: &str = "some keys do neither what they do in the copy nor what they were changed to here. The keyboard \
                          has several profiles and does not say which one it uses, so nothing is changed in this one. \
                          Choose the profile you changed first, or undo what another program changed";

const OLDER: &str = "there is an older copy of what the keys of such a device did, and it is not what they do \
                     now. Choose first: use that copy, or make a new one of what they do now";
const HAS_COPY: &str = "there is a copy of this profile already, and it is never replaced";
const NO_FUNCTION: &str = "a button of this device cannot do this";
const DEPTH_READ_ONLY: &str = "how far the keys of this device are pressed cannot be changed here";
const NO_WAY_BACK: &str = "the distances this key has for rapid trigger now are none Device Center knows, and it could not put them \
                           back, so they stay";
/// For what is not broken off when the app closes.
static NEVER: AtomicBool = AtomicBool::new(false);
const BY_PRESS: &str = "this key does different things depending on how it is pressed";
const NO_JOBS: &str = "it is not known that this keyboard can do this, so it is not changed";
/// Why a key belongs to no pair that counts by letter.
const NO_LETTER: &str = "only a key that types one plain key can belong to a pair";
const SAME_LETTER: &str = "a pair needs two different letters";
const NO_ROOM: &str = "the keyboard has no room for another pair; take one off first";
const HAS_JOB: &str = "this key has a second job already; take that off first";
const NO_POINTS: &str = "on this keyboard such a key needs two points, one below the other";
const ITS_OWN_POINTS: &str = "on this keyboard the points are not chosen: the first is the depth of the key, and the second is all the way down";
const TOO_MANY_KEYS: &str =
    "on this keyboard a key types three others at most besides its own; remove one";
const SAME_KEY: &str = "a key cannot be a pair with itself";
const NO_DEEPER: &str = "it is not known that this key has a second press and a guard against slips, so nothing of that is changed";
const NOT_BELOW: &str = "a second press starts further down than the first one";
const SECOND_IN_THE_WAY: &str =
    "a second press of this key starts there or above; let that start further down first";
const CANNOT_KEEP: &str = "this device does not take that: it stores a change by itself, or never";
const IS_KEPT: &str = "the keys react as the keyboard has stored it, so there is nothing to keep";
const NO_RAPID: &str = "this keyboard has no rapid trigger of its own. The maker's app does that on the computer, while it runs";
const NO_DEPTH: &str = "how far this key is pressed is not known, so it is not changed";

/// A copy of the same profile of such a device that was made under another id: this device at another USB port or by
/// its other way, cable or receiver, or another device of the same model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OlderCopy {
    /// Names the copy.
    pub id: DeviceId,
    /// When it was made; `None` when that is not known.
    pub made: Option<Timestamp>,
    /// Keys whose action, travel or use of the profile default differs.
    pub differing: Vec<KeyPosition>,
}

/// Which copy is the one a device goes back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCopyChoice {
    /// This [`OlderCopy`]. It stays where it is, too.
    Older(DeviceId),
    /// A new one, of what the keys do now.
    New,
}

/// Whether a device still has a change of its keys after it was off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMemory {
    /// It keeps it.
    Stored,
    /// It can forget it when it is switched off or unplugged.
    Working,
}

/// The keys and buttons of a device.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one device"
)]
pub struct InputKeys {
    /// Its keys, in the order they are shown.
    pub offers: Vec<KeyOffer>,
    /// What each does, in the profile that was in use when it was read.
    pub map: Reading<KeyMap>,
    /// How far magnetic keys are pressed; empty when it has none.
    pub depths: Vec<KeyDepth>,
    /// The depths it takes; `None` when they are only read.
    pub limits: Option<DepthLimits>,
    /// The stored profile default and the range it accepts.
    pub profile_depth: Option<(PressDepth, DepthLimits)>,
    /// The profile default in the backup, when known.
    pub original_profile_depth: Option<PressDepth>,
    /// Per-key overrides on keyboards that also have a distinct profile default.
    pub profile_keys: Vec<ProfileKey>,
    /// Where a change of its keys goes.
    pub memory: KeyMemory,
    /// Nobody was seen to change a key of this model: two separate sources say how
    /// ([`InputSnapshot::keys_not_tried`]).
    pub not_tried: bool,
    /// The same for the second layer of a mouse, when a change in the first was seen
    /// ([`InputSnapshot::layer_not_tried`]).
    pub layer_not_tried: bool,
    /// Whether the second layer of a mouse is left alone ([`InputSnapshot::layer_unsure`]).
    pub layer_unsure: bool,
    /// Why no key is changed in what it does, on a keyboard where only how its keys react is.
    pub fixed: Option<&'static str>,
    /// Whether rapid trigger is changed only while some key has it ([`InputKeys::rapid_refused`]).
    pub rapid_needs_one: bool,
    /// The farthest a key can be set to move for rapid trigger, where that is less than usual ([`InputKeys::move_limits`]); 0 on a keyboard without
    /// rapid trigger ([`InputKeys::has_rapid`]).
    pub farthest_move: Option<PressDepth>,
    /// Whether there is one distance for rapid trigger, the same down and up.
    pub one_move: bool,
    /// What a key can do besides typing one key and media ([`InputSnapshot::more_not_tried`]).
    pub more: MoreKeys,
    /// What a button can do to the mouse itself, in the order it is shown; empty for a keyboard. Where one of them is
    /// [`MouseFunction::DpiHeld`], another DPI may be asked for, too.
    pub functions: Vec<MouseFunction>,
    /// The same for turning a key off and for media keys, when only another key was seen to be put on one
    /// ([`InputSnapshot::media_not_tried`]).
    pub media_not_tried: bool,
    /// Its keys are not those that were changed here, and can be of another profile: then nothing is changed, and this is
    /// why.
    pub other_keys: Option<&'static str>,
    /// The same for how far a key is pressed ([`InputSnapshot::depths_not_tried`]).
    pub depths_not_tried: bool,
    /// The same for rapid trigger ([`InputSnapshot::rapid_not_tried`]).
    pub rapid_not_tried: bool,
    /// Copies that may be of this device. Not empty: nothing can be changed or put back before
    /// [`InputDevices::choose_key_copy`].
    pub older: Vec<OlderCopy>,
    /// The buttons whose copy was made while they played a macro of ours: what they did before is not known, so
    /// [`KeyChange::Original`] is refused for them, and every other change is possible.
    pub no_original: Vec<KeyPosition>,
    /// What a button of a mouse cannot be given here, of what a page offers: the change would be refused. Empty for a keyboard.
    pub not_possible: Vec<(KeyPosition, KeyChange)>,
    /// The buttons that play a macro of ours: each was read back from this device whole after the buttons were read.
    pub own: Vec<(KeyPosition, StoredMacro)>,
    /// Whether there is a copy of this profile to go back to: one is kept before the first change.
    pub has_backup: bool,
    /// The keys that react otherwise now than what its stored profile has, on a keyboard that forgets a change without power and can keep it
    /// ([`InputDevices::keep_keys`]); `None` on every other.
    pub to_keep: Option<Vec<KeyPosition>>,
    /// Whether the stored profile is not as in that copy.
    pub kept_here: bool,
    /// The keys that do something else than in that copy, each with what it did then. Empty without a copy.
    pub changed: Vec<KeyBinding>,
    /// The keys that are pressed to another depth than in that copy, each with its depth then; `None` when that
    /// cannot be told exactly.
    pub changed_depths: Vec<(KeyPosition, Option<PressDepth>)>,
    /// The keys whose rapid trigger is not as in that copy, each with whether it was on then.
    pub changed_rapid: Vec<(KeyPosition, bool)>,
    /// The keys whose distances for rapid trigger are not as in that copy, each with those of then.
    pub changed_moves: Vec<(KeyPosition, RapidMoves)>,
    /// The keys whose dead zone at the bottom is not as in that copy, each with the one of then.
    pub changed_bottoms: Vec<(KeyPosition, RapidMove)>,
    /// Whether the number for letting go can be changed, for one key at a time: the person opened that with "Try it".
    pub let_go: bool,
    /// The keys whose number for letting go was set from here, each with the one in that copy.
    pub changed_let_go: Vec<(KeyPosition, RapidMove)>,
    /// The same two for the dead zone at the top.
    pub top: bool,
    /// See [`Self::changed_let_go`].
    pub changed_tops: Vec<(KeyPosition, RapidMove)>,
    /// The second jobs that a key of this keyboard can get.
    pub jobs: KeyJobs,
    /// The keys that have one, on a keyboard where it counts by letter; on others [`Self::depths`] says it. [`Self::job`] knows both.
    pub letter_jobs: Vec<(KeyPosition, KeyJob)>,
    /// The keys whose second job is not as in that copy, each with the one of then.
    pub changed_jobs: Vec<(KeyPosition, KeyJob)>,
    /// The second press and the guard against slips of each key; `None` when it has none, or did not answer about them.
    pub deeper: Option<DeeperKeys>,
    /// The same in that copy.
    pub deeper_before: Option<DeeperKeys>,
    /// The settings that the copy has, too, and that are not as in it: the DPI steps and the polling rate of a mouse
    /// that stores them with its buttons. [`InputDevices::restore_keys`] puts them back as well.
    pub changed_settings: Vec<InputField>,
    /// A change of several keys was begun and its end was not seen, also by an earlier run of this program: what the keyboard
    /// says of its depths may not be in effect ([`InputSnapshot::cut_off`]). The next change of depths settles it.
    pub cut_off: bool,
    /// The last conversation ended at once, because another program reads how deep the keys are ([`InputSnapshot::read_by_another`]).
    pub read_by_another: Option<&'static str>,
    /// The ready set that is in use, or was begun; `None` also when every key is as before it.
    pub ready: Option<ReadyState>,
    /// The last change, unless the device confirmed it.
    pub change: Option<KeyWrite>,
}

impl InputDevices {
    /// Keeps copies of key maps, and of the macros it stores in mice, in the app's data folder `dir`, where the id key is too. Without it no key can be
    /// changed.
    pub fn keep_backups_in(&self, dir: &Path) {
        let mut backups = self
            .shared
            .backups
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *backups = Some(Backups::in_data_dir(dir));
        drop(backups);
        self.shared.keep_trials_in(dir);
        self.shared.keep_extras_in(dir);
        self.shared.keep_key_colours_in(dir);
        self.keep_macros_in(dir);
    }

    /// Reads what the keys and buttons of a device do. It is then in its snapshot.
    ///
    /// Answered as [`Self::read_settings`]. A mouse can take some seconds. A change of the device that is asked for
    /// meanwhile goes first: this is then answered with [`ApiError::WritePending`], and is to be asked again.
    #[must_use]
    pub fn read_keys(&self, id: DeviceId) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::ReadKeys { id, done });
        ticket
    }

    /// Changes what one key or button does, in the profile in use; [`KeyChange::Original`] puts it back. Before the
    /// first change of a profile, a copy of all its keys is kept on disk; when that fails, nothing is sent.
    ///
    /// Answered as [`Self::set`], and one at a time with it.
    #[must_use]
    pub fn set_key(
        &self,
        id: DeviceId,
        position: KeyPosition,
        change: KeyChange,
    ) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::One(position, change))
    }

    /// Puts every key of the profile in use back as it was before the first change.
    ///
    /// Not confirmed when some key could not be put back; [`KeyWrite::NotConfirmed`] says which.
    #[must_use]
    pub fn restore_keys(&self, id: DeviceId) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::PutAllBack)
    }

    /// Writes how the keys react now into the stored profile in use, on a keyboard that otherwise forgets it without power
    /// ([`InputKeys::to_keep`]). What the profile had goes back with [`Self::restore_keys`].
    ///
    /// Only when a person asks for it. Not confirmed when it stopped half way; [`KeyWrite::NotConfirmed`] says which keys are not kept.
    #[must_use]
    pub fn keep_keys(&self, id: DeviceId) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::Keep)
    }

    /// Changes how far one magnetic key is pressed when it counts as pressed, or whether it has rapid trigger;
    /// [`DepthChange::Original`] puts both back.
    ///
    /// As [`Self::set_key`], with the same copy.
    #[must_use]
    pub fn set_depth(
        &self,
        id: DeviceId,
        position: KeyPosition,
        change: DepthChange,
    ) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::Depth(position, change))
    }

    /// The same change for several magnetic keys at once. Before anything is sent, each of them must be one that can take it
    /// ([`InputKeys::can_react`]). It counts once against the changes of a day, and the keyboard stores its memory for all of
    /// them together. When [`InputKeys::profile_depth_keys`] returns a set, that exact
    /// set (including the encoder) changes the profile default. Any other selection
    /// addresses only the selected magnetic keys.
    ///
    /// As [`Self::set_depth`]. Not confirmed when some key did not take it; [`KeyWrite::NotConfirmed`] says which.
    #[must_use]
    pub fn set_depths(
        &self,
        id: DeviceId,
        keys: KeySet,
        change: DepthChange,
    ) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::Depths(keys, change))
    }

    /// Gives one magnetic key a second job, or takes it off ([`InputKeys::can_get`]). For [`KeyJob::LastWins`] and [`KeyJob::OneOf`]
    /// both keys get it, and both lose it.
    ///
    /// As [`Self::set_depth`]. What belongs to a job is read back before the key has it.
    #[must_use]
    pub fn set_job(
        &self,
        id: DeviceId,
        position: KeyPosition,
        change: JobChange,
    ) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::Job(position, change))
    }

    /// Puts another profile of the keyboard in use, on a keyboard that says which ones it has ([`MoreKeys::profiles`]); `at` counts from 0 in its
    /// order. No key is changed: its keys are then those of that profile.
    ///
    /// Answered as [`Self::set`].
    #[must_use]
    pub fn use_key_profile(&self, id: DeviceId, at: u8) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::Profile(at))
    }

    /// Changes where the second press of a magnetic key starts, or its guard against slips ([`InputKeys::can_go_deeper`]).
    ///
    /// As [`Self::set_depth`].
    #[must_use]
    pub fn set_deeper(
        &self,
        id: DeviceId,
        position: KeyPosition,
        change: DeeperChange,
    ) -> Ticket<WriteOutcome> {
        self.change_keys(id, KeyRequest::Deeper(position, change))
    }

    /// Says which copy a device goes back to, when [`InputKeys::older`] has some. Nothing is sent that changes the
    /// device, and no copy is replaced or deleted.
    #[must_use]
    pub fn choose_key_copy(&self, id: DeviceId, choice: KeyCopyChoice) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::ChooseKeyCopy { id, choice, done });
        ticket
    }

    pub(super) fn change_keys(&self, id: DeviceId, requested: KeyRequest) -> Ticket<WriteOutcome> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::ChangeKeys {
            id,
            requested,
            done,
        });
        ticket
    }
}

impl Shared {
    pub(super) fn backups(&self) -> Option<Backups> {
        let backups = self.backups.lock();
        backups.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// What was asked of the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRequest {
    /// One key.
    One(KeyPosition, KeyChange),
    /// How far one key is pressed, or whether it has rapid trigger.
    Depth(KeyPosition, DepthChange),
    /// The same for several keys at once: all of them, or none when one cannot.
    Depths(KeySet, DepthChange),
    /// One key gets a second job, or loses it.
    Job(KeyPosition, JobChange),
    /// The profile at this place of the keyboard's list is put in use.
    Profile(u8),
    /// The second press of one key, or its guard against slips.
    Deeper(KeyPosition, DeeperChange),
    /// One button gets a macro of ours ([`InputDevices::store_macro`]).
    Macro(KeyPosition),
    /// A few keys get what a ready set has for them ([`InputDevices::use_ready_set`]).
    Ready(ReadySet),
    /// Every key that a ready set changed gets what it had before.
    Unready,
    /// Every key as in the copy, and how far it is pressed.
    PutAllBack,
    /// How the keys react now is also stored in the keyboard.
    Keep,
}

impl KeyRequest {
    fn makes_copy(self) -> bool {
        match self {
            Self::One(_, KeyChange::Original)
            | Self::Depth(_, DepthChange::Original)
            | Self::Depths(_, DepthChange::Original)
            | Self::PutAllBack
            | Self::Profile(_) => false,
            Self::One(..)
            | Self::Depth(..)
            | Self::Depths(..)
            | Self::Job(..)
            | Self::Deeper(..)
            | Self::Macro(_)
            | Self::Keep
            | Self::Ready(_)
            | Self::Unready => true,
        }
    }

    fn dialog(
        self,
        model: &'static Model,
        slot: u8,
        backup: &mut KeyBackup,
        selected: bool,
        now: Timestamp,
    ) -> Result<Box<dyn KeyDialog>, NotChanged> {
        match self {
            KeyRequest::One(position, change) => {
                keys::change(model, slot, backup, position, change, now)
            }
            KeyRequest::Depth(position, change) => {
                keys::change_depth(model, backup, position, change, now)
            }
            KeyRequest::Depths(all, change) => {
                let all: Vec<KeyPosition> = all.iter().collect();
                if selected {
                    keys::change_selected_depths(model, backup, &all, change, now)
                } else {
                    keys::change_depths(model, backup, &all, change, now)
                }
            }
            KeyRequest::Job(position, change) => {
                keys::change_job(model, backup, position, change, now)
            }
            KeyRequest::Deeper(position, change) => {
                keys::change_deeper(model, backup, position, change, now)
            }
            KeyRequest::PutAllBack => keys::restore(model, slot, backup, now),
            KeyRequest::Keep => keys::keep(model, backup, now),
            // Only what was read back goes on a button (`macros.rs`).
            // A ready set is several changes (`ready.rs`). Another profile needs no copy (`change_keys`).
            KeyRequest::Macro(_)
            | KeyRequest::Ready(_)
            | KeyRequest::Unready
            | KeyRequest::Profile(_) => Err(NotChanged::NotPossible),
        }
    }
}

/// More profiles than any device with a note has.
const MOST_PROFILES: u8 = 8;

/// What is said of [`KeyWrite::NotStored`]: the words of the mock, scene `in-buttons-unstored`.
pub const NOT_STORED: &str = "It works now. The mouse did not say that it stored it, so it may be gone after you unplug the mouse or switch it off.";

/// A change of the keys that the device has not confirmed. [`InputKeys::map`] is still what it last said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyWrite {
    /// It is on its way.
    Pending {
        /// What was asked.
        requested: KeyRequest,
        /// Since when.
        since: Timestamp,
    },
    /// The device does what was asked and did not say that it stored it: it may forget it when it loses power.
    NotStored {
        /// What was asked.
        requested: KeyRequest,
    },
    /// The device did not say that it did all of it.
    NotConfirmed {
        /// What was asked.
        requested: KeyRequest,
        /// The keys that do something else than was asked, as the device said afterwards. Empty when it did not
        /// say.
        differing: Vec<KeyPosition>,
    },
    /// Another key was changed than the one that was asked for. Nothing more was sent, and no key of this device is
    /// changed any more until its keys do something else.
    OtherChanged {
        /// What was asked.
        requested: KeyRequest,
        /// The keys that were changed and should not have been.
        changed: Vec<KeyPosition>,
    },
}

/// The profile whose keys were read, and when.
pub(super) struct KeysRead {
    profile: u8,
    /// Whose places were read.
    whose: Option<Layout>,
    at: Instant,
    /// A complete profile to compare before replacing a Wooting job list.
    wooting: Option<Arc<KeyReading>>,
}

impl InputKeys {
    /// The device cannot be asked as of `now`.
    pub(super) fn are_old(&mut self, now: Timestamp) {
        update(&mut self.map, |r| r.make_stale(now));
    }
}

pub(super) fn refused(reason: &'static str) -> ApiError {
    ApiError::Refused { reason }
}

/// Nothing was sent that changes the device, for this reason.
pub(super) fn not_changed(why: NotChanged) -> ApiError {
    match why {
        NotChanged::Model => refused("the keys of this device cannot be changed here"),
        NotChanged::NoSuchKey => ApiError::InvalidValue { what: "key" },
        NotChanged::ReadOnly(why) => refused(why),
        NotChanged::OtherDevice => refused("the copy of what the keys did is of another device"),
        NotChanged::OtherProfile => refused(OTHER_PROFILE),
        NotChanged::OtherKeys => refused(OTHER_KEYS),
        NotChanged::BadBackup => refused(UNREADABLE),
        NotChanged::LeftClick => refused("no button would be left for the left click"),
        NotChanged::RightClick => refused("no button would be left for the right click"),
        NotChanged::NoWayBack => refused("what this key does could not be put back later"),
        NotChanged::OtherPlaces => {
            refused("the keys of this keyboard are not where they are expected")
        }
        NotChanged::Depth => ApiError::InvalidValue { what: "depth" },
        NotChanged::Steps => refused(
            "how far this key must move for rapid trigger is not a distance Device Center knows, so rapid trigger is left as it is. Set both distances first",
        ),
        NotChanged::NotPossible => refused("this key or button cannot do this"),
        NotChanged::MacroGone => {
            refused("the macro is not in this mouse any more, so the button was not changed")
        }
        NotChanged::MacroUnread => refused(
            "the macro could not be read back now, so the button was not changed; try again",
        ),
        NotChanged::NoOriginal => refused(NO_ORIGINAL),
        NotChanged::TooOften => refused(
            "the memory of the device was written to a moment ago, or too often today; try again \
             later",
        ),
    }
}

pub(super) fn not_kept(failure: Failure) -> ApiError {
    // Without the path, which has the name of the user.
    tracing::warn!(?failure, "a copy of the keys was not read or written");
    refused(match failure {
        Failure::Unreadable => UNREADABLE,
        Failure::Io(_) => NOT_KEPT,
    })
}

/// How the magnetic keys react, and what of that is not as in the copy.
struct Reacts {
    depths: Vec<KeyDepth>,
    changed_depths: Vec<(KeyPosition, Option<PressDepth>)>,
    changed_rapid: Vec<(KeyPosition, bool)>,
    changed_moves: Vec<(KeyPosition, RapidMoves)>,
    changed_bottoms: Vec<(KeyPosition, RapidMove)>,
    changed_let_go: Vec<(KeyPosition, RapidMove)>,
    changed_tops: Vec<(KeyPosition, RapidMove)>,
    jobs: KeyJobs,
    letter_jobs: Vec<(KeyPosition, KeyJob)>,
    changed_jobs: Vec<(KeyPosition, KeyJob)>,
}

impl Reacts {
    fn of(reading: &KeyReading, backup: Option<&KeyBackup>, old: Option<&InputKeys>) -> Self {
        // The depths are not read again when only a key was changed.
        let same_profile = |old: &&InputKeys| {
            let profile = old.map.value().map(|m| m.profile);
            profile == Some(reading.map.profile)
        };
        if let Some(old) = old.filter(same_profile)
            && reading.depths.is_empty()
            // A failed MKF read may still return the VIA map. No earlier slot is current then.
            && !old.uses_profile_defaults()
            && reading.profile_depth().is_none()
            // What counts by letter is read again with the keys: another key can type that letter now.
            && old.jobs.by_letter.is_none()
            && reading.jobs.by_letter.is_none()
        {
            return Self {
                depths: old.depths.clone(),
                changed_depths: old.changed_depths.clone(),
                changed_rapid: old.changed_rapid.clone(),
                changed_moves: old.changed_moves.clone(),
                changed_bottoms: old.changed_bottoms.clone(),
                changed_let_go: old.changed_let_go.clone(),
                changed_tops: old.changed_tops.clone(),
                jobs: old.jobs,
                letter_jobs: Vec::new(),
                changed_jobs: old.changed_jobs.clone(),
            };
        }
        let changed = backup.and_then(|b| keys::changed_depths(b, reading).ok());
        let rapid = backup.and_then(|b| keys::changed_rapid(b, reading).ok());
        let moves = backup.and_then(|b| keys::changed_moves(b, reading).ok());
        let bottoms = backup.and_then(|b| keys::changed_bottoms(b, reading).ok());
        let let_go = backup.and_then(|b| keys::changed_let_go(b, reading).ok());
        let tops = backup.and_then(|b| keys::changed_tops(b, reading).ok());
        let jobs = backup.and_then(|b| keys::changed_jobs(b, reading).ok());
        Self {
            depths: reading.depths.clone(),
            changed_depths: changed.unwrap_or_default(),
            changed_rapid: rapid.unwrap_or_default(),
            changed_moves: moves.unwrap_or_default(),
            changed_bottoms: bottoms.unwrap_or_default(),
            changed_let_go: let_go.unwrap_or_default(),
            changed_tops: tops.unwrap_or_default(),
            jobs: reading.jobs,
            letter_jobs: reading.letter_jobs.clone(),
            changed_jobs: jobs.unwrap_or_default(),
        }
    }
}

fn memory(reading: &KeyReading) -> KeyMemory {
    if reading.kept {
        KeyMemory::Stored
    } else {
        KeyMemory::Working
    }
}

/// Why nothing is changed when the keys are of another profile than those that were changed here.
fn other_keys(reading: &KeyReading, backup: Option<&KeyBackup>) -> Option<&'static str> {
    let other = |b: &KeyBackup| keys::changed(b, reading) == Err(NotChanged::OtherKeys);
    backup.is_some_and(other).then_some(OTHER_KEYS)
}

impl InputSnapshot {
    fn take_keys(
        &mut self,
        reading: &KeyReading,
        backup: Option<&KeyBackup>,
        older: Vec<OlderCopy>,
        now: Timestamp,
    ) {
        let old = self.keys.take();
        let reactions = Reacts::of(reading, backup, old.as_ref());
        let changed = backup.and_then(|b| keys::changed(b, reading).ok());
        let profile_keys = reading.profile_keys(backup);
        let deeper = keys::deeper(reading);
        let changed_settings = backup.and_then(|b| keys::changed_settings(b, reading).ok());
        // A change that failed is told until the device says something new.
        let change = old
            .filter(|old| {
                old.map.value() == Some(&reading.map)
                    && old.depths == reactions.depths
                    && old.profile_depth == reading.profile_depth()
                    && old.profile_keys == profile_keys
                    && old.letter_jobs == reactions.letter_jobs
                    && old.deeper == deeper
            })
            .and_then(|old| old.change);
        self.keys = Some(InputKeys {
            offers: keys::offers(reading, backup),
            map: Reading::Value {
                value: reading.map.clone(),
                freshness: Freshness::Snapshot { read_at: now },
            },
            depths: reactions.depths,
            limits: reading.limits,
            profile_depth: reading.profile_depth(),
            original_profile_depth: backup
                .filter(|_| changed.is_some())
                .and_then(KeyBackup::original_profile_depth),
            profile_keys,
            memory: memory(reading),
            not_tried: reading.not_tried,
            layer_not_tried: reading.layer_not_tried,
            layer_unsure: reading.layer_unsure,
            fixed: reading.fixed,
            rapid_needs_one: reading.rapid_needs_one,
            farthest_move: reading.farthest_move,
            one_move: reading.one_move,
            more: MoreKeys {
                // What the copy on disk says.
                no_keys_in_copy: backup.is_some_and(|b| b.has_no_keys_of(reading)),
                unfinished: backup
                    .and_then(|b| KeySet::of(b.unfinished().iter().copied()))
                    .unwrap_or_default(),
                ..reading.more
            },
            media_not_tried: reading.media_not_tried,
            other_keys: other_keys(reading, backup),
            functions: reading.functions.clone(),
            depths_not_tried: reading.depths_not_tried,
            rapid_not_tried: reading.rapid_not_tried,
            older,
            no_original: backup.map_or_default(|b| b.unknown().to_vec()),
            not_possible: Vec::new(),
            own: Vec::new(),
            has_backup: backup.is_some(),
            to_keep: keys::not_kept(reading),
            kept_here: backup.is_some_and(|b| keys::stored_changed(b, reading)),
            changed: changed.unwrap_or_default(),
            changed_depths: reactions.changed_depths,
            changed_rapid: reactions.changed_rapid,
            changed_moves: reactions.changed_moves,
            changed_bottoms: reactions.changed_bottoms,
            let_go: reading.let_go,
            changed_let_go: reactions.changed_let_go,
            top: reading.top,
            changed_tops: reactions.changed_tops,
            jobs: reactions.jobs,
            letter_jobs: reactions.letter_jobs,
            changed_jobs: reactions.changed_jobs,
            deeper,
            deeper_before: backup.and_then(keys::deeper_before),
            changed_settings: changed_settings.unwrap_or_default(),
            cut_off: backup.is_some_and(KeyBackup::is_cut_off),
            ready: None,
            read_by_another: None,
            change,
        });
    }
}

impl Worker {
    pub(super) fn read_keys(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let backups = self.shared.backups();
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        // A change that is asked for meanwhile does not wait for the rest of the questions.
        let read = desk.read_keys(known, slot, backups.as_ref(), Some(id));
        read.map(|_| ())
    }

    /// What the keys of the device say about rapid trigger, for a report; `None` for one without magnetic keys.
    pub(super) fn rapid_report(&mut self, id: DeviceId) -> Option<Result<Vec<String>, ApiError>> {
        let backups = self.shared.backups();
        let (desk, known) = self.at(id).ok()?;
        if known.interface.model.family != Family::RongYuan {
            return None;
        }
        let slot = desk.awake(known, id).ok()?;
        match desk.read_keys(known, slot, backups.as_ref(), Some(id)) {
            Ok(reading) => reading.rapid_report().map(Ok),
            Err(ApiError::NotSupported { .. }) => None,
            Err(error) => Some(Err(error)),
        }
    }

    pub(super) fn choose_key_copy(
        &mut self,
        id: DeviceId,
        choice: KeyCopyChoice,
    ) -> Result<(), ApiError> {
        let backups = self.shared.backups().ok_or(refused(NO_FOLDER))?;
        let shared = Arc::clone(&self.shared);
        let (desk, known) = self.at(id)?;
        let slot = desk.awake(known, id)?;
        // A new copy must know whether a button plays a macro of ours.
        let stores_macros = known.find(id).is_some_and(|(_, s)| s.stores_macros);
        let _turn = stores_macros
            .then(|| shared.turn_if_there_is_one())
            .transpose()?;
        desk.choose_key_copy(known, slot, id, choice, &backups)
    }

    pub(super) fn change_keys(
        &mut self,
        id: DeviceId,
        requested: KeyRequest,
    ) -> Result<WriteOutcome, ApiError> {
        let mut note = ChangeNote::of_keys();
        let outcome = self.change_keys_noted(id, requested, &mut note);
        note.ended(&outcome);
        self.changes.insert(id, note);
        if matches!(
            outcome,
            Ok(WriteOutcome::Confirmed | WriteOutcome::NotStored)
        ) {
            self.shared.was_changed(id);
        }
        outcome
    }

    fn change_keys_noted(
        &mut self,
        id: DeviceId,
        requested: KeyRequest,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let backups = self.shared.backups().ok_or(refused(NO_FOLDER))?;
        let shared = Arc::clone(&self.shared);
        shared.no_other_trial_on(id)?;
        let (desk, known) = self.at(id)?;
        let keys = known.find(id).and_then(|(_, s)| s.keys.as_ref());
        if let Some(KeyWrite::OtherChanged { .. }) = keys.and_then(|k| k.change.as_ref()) {
            return Err(refused(REACHED_ANOTHER));
        }
        // What is known not to be possible is not worth waking it for.
        if let Some(keys) = known.find(id).and_then(|(_, s)| s.keys.as_ref()) {
            keys.possible(requested)?;
        }
        let slot = desk.awake(known, id)?;
        let stores_macros = known.find(id).is_some_and(|(_, s)| s.stores_macros);
        // Where no file can be locked, only what has to do with a macro is refused (`off_macro`).
        let _turn = stores_macros
            .then(|| shared.turn_if_there_is_one())
            .transpose()?;
        desk.change_keys(known, (slot, id), requested, &backups, note)
    }
}

impl InputKeys {
    /// The keys as they are on the device, each once: of a keyboard whose layers are all offered those of the first.
    pub fn physical(&self) -> impl Iterator<Item = &KeyOffer> {
        let first = |o: &KeyOffer| o.name.starts_with("Layer 1, ");
        let layers = self.offers.iter().any(first);
        // Of a keyboard that names only its second one, those without a layer.
        let second = |o: &KeyOffer| o.name.starts_with("Layer ");
        (self.offers.iter()).filter(move |o| if layers { first(o) } else { !second(o) })
    }

    /// The full set required for a change of the profile default, when offered.
    #[must_use]
    pub fn profile_depth_keys(&self) -> Option<KeySet> {
        self.profile_depth?;
        KeySet::of(self.physical().map(|key| key.position)).filter(|keys| !keys.is_empty())
    }

    /// Whether the profile default and individual magnetic keys are separate.
    /// A default too precise to show can still have editable overrides.
    #[must_use]
    pub fn uses_profile_defaults(&self) -> bool {
        self.profile_depth.is_some() || !self.profile_keys.is_empty()
    }

    fn profile_key(&self, position: KeyPosition) -> Option<&ProfileKey> {
        self.profile_keys.iter().find(|k| k.position == position)
    }

    /// Which of actuation, mode, down and up follow this profile's defaults.
    #[must_use]
    pub fn inherited(&self, position: KeyPosition) -> Option<[bool; 4]> {
        Some(self.profile_key(position)?.inherited)
    }

    /// The fields that followed the default in the saved copy, in [`Self::inherited`] order.
    #[must_use]
    pub fn original_inherited(&self, position: KeyPosition) -> Option<[bool; 4]> {
        self.profile_key(position)?.original_inherited
    }

    /// Whether a key has a different override, including a change to or from inheritance.
    #[must_use]
    pub fn slot_changed(&self, position: KeyPosition) -> bool {
        self.profile_key(position).is_some_and(|key| key.changed)
    }

    /// Whether the key at `position` can be changed so and every layer still has a way back, by what the keyboard said when it was read. It is checked
    /// again on what it says right before the change.
    ///
    /// # Errors
    /// Why not.
    pub fn way_back(&self, position: KeyPosition, change: KeyChange) -> Result<(), NoWay> {
        let Some(layers) = self.more.layers else {
            return Ok(());
        };
        let now = |at| self.map.value().and_then(|map| map.action(at));
        let was = |at| {
            let mut changed = self.changed.iter();
            let before = changed.find(|b| b.position == at).map(|b| b.action);
            before.or_else(|| now(at))
        };
        match layers::asked(change) {
            Some(to) => layers.way_back(now, position, to),
            None => {
                was(position).map_or(Ok(()), |original| layers.back(now, was, position, original))
            }
        }
    }

    /// Whether a button of this device can do this.
    fn has(&self, function: MouseFunction) -> Result<(), ApiError> {
        let takes_dpi = |f: &MouseFunction| matches!(f, MouseFunction::DpiHeld(_));
        if let MouseFunction::DpiHeld(dpi) = function
            && self.functions.iter().any(takes_dpi)
        {
            return if keys::HELD_DPI.contains(&dpi) {
                Ok(())
            } else {
                Err(ApiError::InvalidValue { what: "DPI" })
            };
        }
        // Whether it can be so on this key is asked besides ([`Self::way_back`]).
        let layered = matches!(function, MouseFunction::Layers(_)) && self.more.layers.is_some();
        if layered || self.functions.contains(&function) {
            Ok(())
        } else {
            Err(refused(NO_FUNCTION))
        }
    }

    fn can_change_profile_depth(
        &self,
        change: DepthChange,
        limits: DepthLimits,
    ) -> Result<(), ApiError> {
        match change {
            DepthChange::To(depth) if limits.contains(depth) => Ok(()),
            DepthChange::To(_) => Err(ApiError::InvalidValue { what: "depth" }),
            DepthChange::Original if self.original_profile_depth.is_some() => Ok(()),
            DepthChange::Original => Err(refused("There is no saved original profile depth.")),
            DepthChange::Rapid(_)
            | DepthChange::Distances(_)
            | DepthChange::Bottom(_)
            | DepthChange::LetGo(_)
            | DepthChange::Top(_) => Err(refused(
                "Only actuation depth can be changed for this profile.",
            )),
        }
    }

    /// The keys whose entries a change of what keys do writes to.
    fn touched(&self, requested: KeyRequest) -> Vec<KeyPosition> {
        let partner = |at: KeyPosition| {
            let mut depths = self.depths.iter();
            let depth = depths.find(|d| d.position == at);
            depth.and_then(|d| d.job).and_then(KeyJob::partner)
        };
        let half = || self.more.half.iter().flatten().copied();
        let mut keys = match requested {
            KeyRequest::One(at, _) | KeyRequest::Job(at, _) => {
                let mut keys = vec![at];
                keys.extend(partner(at));
                if let KeyRequest::Job(_, JobChange::Use(job)) = requested {
                    keys.extend(job.partner());
                }
                // Undoing half of a pair reaches the other half.
                if half().any(|h| h == at) {
                    keys.extend(half());
                }
                keys
            }
            KeyRequest::PutAllBack => {
                let mut keys: Vec<KeyPosition> = self.changed.iter().map(|b| b.position).collect();
                keys.extend(self.changed_jobs.iter().map(|(at, _)| *at));
                keys.extend(half());
                keys
            }
            KeyRequest::Depth(..)
            | KeyRequest::Depths(..)
            | KeyRequest::Profile(_)
            | KeyRequest::Deeper(..)
            | KeyRequest::Macro(_)
            | KeyRequest::Ready(_)
            | KeyRequest::Unready
            | KeyRequest::Keep => Vec::new(),
        };
        keys.sort_unstable_by_key(|key| key.0);
        keys.dedup();
        keys
    }

    /// Whether a key that was noted is whole after a confirmed change of `touched`: it was one of them, or it is as at first.
    fn is_whole_again(&self, key: KeyPosition, touched: &[KeyPosition]) -> bool {
        let half = self.more.half.contains(&Some(key));
        let changed = self.changed.iter().any(|b| b.position == key)
            || self.changed_jobs.iter().any(|(at, _)| *at == key);
        !half && (touched.contains(&key) || !changed)
    }

    /// Whether `requested` can be asked for, by what is known.
    pub(super) fn possible(&self, requested: KeyRequest) -> Result<(), ApiError> {
        if let KeyRequest::Profile(at) = requested {
            return match self.more.profiles {
                Some(profiles) if at < profiles.count => Ok(()),
                Some(_) => Err(refused("the keyboard has no such profile")),
                None => Err(refused(
                    "the profile of this keyboard is not changed from here",
                )),
            };
        }
        if let KeyRequest::One(..) | KeyRequest::Macro(_) = requested
            && let Some(why) = self.fixed
        {
            return Err(refused(why));
        }
        if let KeyRequest::Depths(keys, change) = requested
            && let Some((_, limits)) = self.profile_depth
            && self.profile_depth_keys() == Some(keys)
        {
            return self.can_change_profile_depth(change, limits);
        }
        if let KeyRequest::Depth(_, DepthChange::Rapid(on))
        | KeyRequest::Depths(_, DepthChange::Rapid(on)) = requested
        {
            let asked = |key| match requested {
                KeyRequest::Depth(one, _) => one == key,
                KeyRequest::Depths(keys, _) => keys.contains(key),
                KeyRequest::One(..)
                | KeyRequest::Macro(_)
                | KeyRequest::Job(..)
                | KeyRequest::Deeper(..)
                | KeyRequest::Ready(_)
                | KeyRequest::Unready
                | KeyRequest::PutAllBack
                | KeyRequest::Keep
                | KeyRequest::Profile(_) => false,
            };
            if let Some(why) = self.rapid_refused(asked, on) {
                return Err(refused(why));
            }
        }
        if let KeyRequest::Depths(_, DepthChange::LetGo(_) | DepthChange::Top(_)) = requested {
            return Err(refused(LET_GO_ONE));
        }
        match requested {
            KeyRequest::Ready(set) => self.ready_plan(set).map(|_| ()),
            // What is saved is on the disk.
            // Another profile is said no to above.
            KeyRequest::PutAllBack | KeyRequest::Unready | KeyRequest::Profile(_) => Ok(()),
            KeyRequest::Keep => match &self.to_keep {
                None => Err(refused(CANNOT_KEEP)),
                Some(keys) if keys.is_empty() => Err(refused(IS_KEPT)),
                Some(_) => Ok(()),
            },
            KeyRequest::Macro(position) => {
                let offer = self.offers.iter().find(|o| o.position == position);
                let offer = offer.ok_or(ApiError::InvalidValue { what: "key" })?;
                match &offer.read_only {
                    Some(why) => Err(refused(super::settings::reason(why))),
                    None => Ok(()),
                }
            }
            KeyRequest::One(position, change) => self.can_do(position, change),
            KeyRequest::Depth(position, change) => self.can_react(position, change),
            KeyRequest::Job(position, change) => self.can_get(position, change),
            KeyRequest::Deeper(position, change) => self.can_go_deeper(position, change),
            KeyRequest::Depths(keys, _) if keys.is_empty() => {
                Err(ApiError::InvalidValue { what: "key" })
            }
            KeyRequest::Depths(keys, change) => keys.iter().try_for_each(|position| {
                self.can_react(position, change)
                    .map_err(|error| self.naming(position, error))
            }),
        }
    }

    /// Whether this key can get this job, by what is known.
    fn can_do(&self, position: KeyPosition, change: KeyChange) -> Result<(), ApiError> {
        let offer = self.offers.iter().find(|o| o.position == position);
        let offer = offer.ok_or(ApiError::InvalidValue { what: "key" })?;
        match (&offer.read_only, change) {
            (Some(why), _) => Err(refused(super::settings::reason(why))),
            (None, KeyChange::Original) if self.no_original.contains(&position) => {
                Err(refused(NO_ORIGINAL))
            }
            (None, KeyChange::Function(function)) => self.has(function),
            (
                None,
                KeyChange::Key(_)
                | KeyChange::Mouse(_)
                | KeyChange::Media(_)
                | KeyChange::Off
                | KeyChange::Original,
            ) => Ok(()),
        }?;
        let way = self.way_back(position, change);
        way.map_err(|why| refused(why.reason()))
    }

    /// Whether the keyboard has rapid trigger: not one of whose keys none can move for it.
    #[must_use]
    pub fn has_rapid(&self) -> bool {
        self.farthest_move != Some(PressDepth(0))
    }

    /// How far a key of this keyboard can be set to move for rapid trigger.
    #[must_use]
    pub fn move_limits(&self) -> DepthLimits {
        let all = RapidDistances::LIMITS;
        DepthLimits {
            max: self.farthest_move.unwrap_or(all.max),
            ..all
        }
    }

    /// Why rapid trigger of the keys that `asked` names cannot be turned `on` or off, on a keyboard that has a switch for all keys and does
    /// not tell it.
    pub fn rapid_refused(
        &self,
        asked: impl Fn(KeyPosition) -> bool,
        on: bool,
    ) -> Option<&'static str> {
        if !self.rapid_needs_one {
            return None;
        }
        let have = || self.depths.iter().filter(|d| d.rapid);
        if have().next().is_none() {
            on.then_some(NONE_HAS_IT)
        } else {
            let last = !on && have().all(|d| asked(d.position));
            last.then_some(LAST_KEEPS_IT)
        }
    }

    /// The most that the dead zone at the bottom can be on every one of `keys` that has one that can be changed; `None` when none has.
    #[must_use]
    pub fn most_at_the_bottom(&self, keys: KeySet) -> Option<PressDepth> {
        let all = self.depths.iter().filter(|d| keys.contains(d.position));
        all.filter_map(|d| d.ends.and_then(KeyEnds::most)).min()
    }

    /// The key at `position`, when its depth and its second job are known and it can be changed.
    fn magnetic(&self, position: KeyPosition) -> Result<&KeyDepth, ApiError> {
        let offer = self.offers.iter().find(|o| o.position == position);
        let offer = offer.ok_or(ApiError::InvalidValue { what: "key" })?;
        if let Some(why) = &offer.read_only {
            return Err(refused(super::settings::reason(why)));
        }
        let depth = self.depths.iter().find(|d| d.position == position);
        depth.ok_or(refused(NO_DEPTH))
    }

    /// The second job of the key at `position`; `None` when that is not known.
    #[must_use]
    pub fn job(&self, position: KeyPosition) -> Option<KeyJob> {
        if self.jobs.by_letter.is_some() {
            let mut all = self.letter_jobs.iter();
            let job = all.find(|(p, _)| *p == position);
            return Some(job.map_or(KeyJob::None, |j| j.1));
        }
        self.depths.iter().find(|d| d.position == position)?.job
    }

    /// The same for a key that can be changed: a magnetic one, or one that types a plain key where it counts by letter.
    fn job_of_free(&self, position: KeyPosition) -> Result<Option<KeyJob>, ApiError> {
        if self.jobs.by_letter.is_none() {
            return Ok(self.magnetic(position)?.job);
        }
        let offer = self.offers.iter().find(|o| o.position == position);
        let offer = offer.ok_or(ApiError::InvalidValue { what: "key" })?;
        if let Some(why) = &offer.read_only {
            return Err(refused(super::settings::reason(why)));
        }
        self.letter(position).ok_or(refused(NO_LETTER))?;
        Ok(self.job(position))
    }

    /// The plain key that the one at `position` types: nothing else is held with it.
    fn letter(&self, position: KeyPosition) -> Option<KeyStroke> {
        let KeyAction::Key(stroke) = self.map.value()?.action(position)? else {
            return None;
        };
        let plain = if stroke.usage() == 0 {
            stroke.modifiers().is_power_of_two()
        } else {
            stroke.modifiers() == 0
        };
        plain.then_some(stroke)
    }

    /// Whether a pair of these two can be on a keyboard that counts by letter.
    fn letters_fit(&self, job: KeyJob, position: KeyPosition, same: bool) -> Result<(), ApiError> {
        let Some(room) = self.jobs.by_letter else {
            return Ok(());
        };
        if let KeyJob::OneOf {
            counts: Counts::Deeper,
            ..
        } = job
        {
            return Err(refused(NO_JOBS));
        }
        let with = job.partner().and_then(|with| self.letter(with));
        if with == self.letter(position) {
            return Err(refused(SAME_LETTER));
        }
        if room.free == 0 && !same {
            return Err(refused(NO_ROOM));
        }
        Ok(())
    }

    /// Whether `change` of the second job can be asked for on the key at `position`, by what the keyboard said when it was read.
    ///
    /// # Errors
    /// Why not.
    pub fn can_get(&self, position: KeyPosition, change: JobChange) -> Result<(), ApiError> {
        let has = self.job_of_free(position)?;
        let JobChange::Use(job) = change else {
            return match has {
                // Half of a job of ours, which a change that was cut off left, is taken off.
                Some(KeyJob::Other) if self.more.half.contains(&Some(position)) => Ok(()),
                Some(KeyJob::Other) => Err(refused(BY_PRESS)),
                Some(KeyJob::None) => Err(refused("this key has no second job")),
                Some(_) => Ok(()),
                None => Err(refused(NO_JOBS)),
            };
        };
        let known = match job {
            KeyJob::LastWins { .. } => self.jobs.last_wins,
            KeyJob::OneOf { .. } => self.jobs.one_of.is_some(),
            KeyJob::TapHold { .. } => self.jobs.tap_hold,
            KeyJob::Stays { repeats: false } => self.jobs.stays,
            KeyJob::Stays { repeats: true } => self.jobs.repeats,
            KeyJob::ByDepth(_) => self.jobs.by_depth.is_some(),
            KeyJob::None | KeyJob::Other => false,
        };
        if !known {
            return Err(refused(NO_JOBS));
        }
        // The same two keys in another way.
        let partner = |at| self.job(at).and_then(KeyJob::partner);
        let same = job.partner().is_some_and(|with| {
            // Of several keys that type the same letter only one is named as the partner.
            let back = self.jobs.by_letter.is_some() || partner(with) == Some(position);
            self.jobs.one_of.is_some() && partner(position) == Some(with) && back
        });
        if let KeyJob::ByDepth(job) = job {
            return self.can_act_by_depth(position, has, &job);
        }
        if !same && has != Some(KeyJob::None) {
            return Err(refused(HAS_JOB));
        }
        if let Some(with) = job.partner() {
            if with == position {
                return Err(refused(SAME_KEY));
            }
            let other = self.job_of_free(with);
            let other = other.map_err(|error| self.naming(with, error))?;
            if !same && other != Some(KeyJob::None) {
                return Err(self.naming(with, refused(HAS_JOB)));
            }
            self.letters_fit(job, position, same)?;
        }
        if let KeyJob::TapHold { within, .. } = job
            && !(if self.jobs.own_tap_time {
                within == 0
            } else {
                KeyJob::TAP_MS.contains(&within) && within.is_multiple_of(10)
            })
        {
            return Err(ApiError::InvalidValue { what: "time" });
        }
        Ok(())
    }

    /// The same for a job by depth: on some keyboards it can come in place of another one by depth.
    fn can_act_by_depth(
        &self,
        position: KeyPosition,
        has: Option<KeyJob>,
        job: &ByDepth,
    ) -> Result<(), ApiError> {
        let can = self.jobs.by_depth.ok_or(refused(NO_JOBS))?;
        let in_place = can.at_once && matches!(has, Some(KeyJob::ByDepth(_)));
        if !in_place && has != Some(KeyJob::None) {
            return Err(refused(HAS_JOB));
        }
        job.can_be().map_err(|why| refused(no_depth(why)))?;
        can.as_kept(*job).map_err(|why| refused(no_depth(why)))?;
        let own = self.map.value().and_then(|map| map.action(position));
        let others = job.typed().filter(|t| own != Some(KeyAction::Key(t.key)));
        if others.count() > usize::from(can.besides) {
            return Err(refused(TOO_MANY_KEYS));
        }
        match (can.points, job.points) {
            (Some(_), None) => return Err(refused(NO_POINTS)),
            (None, Some(_)) => return Err(refused(ITS_OWN_POINTS)),
            (Some(_), Some(_)) | (None, None) => {}
        }
        can.fits(job.points)
            .then_some(())
            .ok_or(ApiError::InvalidValue { what: "depth" })
    }

    /// Whether `change` of its second press or its guard can be asked for on the key at `position`, by what the keyboard said when it was read.
    ///
    /// # Errors
    /// Why not.
    pub fn can_go_deeper(
        &self,
        position: KeyPosition,
        change: DeeperChange,
    ) -> Result<(), ApiError> {
        self.magnetic(position)?;
        let key = self.deeper.as_ref().and_then(|d| d.of(position));
        let key = key.ok_or(refused(NO_DEEPER))?;
        let limits = self.limits.ok_or(refused(DEPTH_READ_ONLY))?;
        match change {
            DeeperChange::Second(Some(depth)) if !limits.contains(depth) => {
                Err(ApiError::InvalidValue { what: "depth" })
            }
            DeeperChange::Second(Some(depth)) if key.least.is_none_or(|least| depth < least) => {
                Err(refused(NOT_BELOW))
            }
            DeeperChange::By(depth) if !DeeperKeys::BY.contains(depth) => {
                Err(ApiError::InvalidValue { what: "depth" })
            }
            DeeperChange::Lasts(time) if !DeeperKeys::LASTS.contains(&time) => {
                Err(ApiError::InvalidValue { what: "time" })
            }
            DeeperChange::Second(_)
            | DeeperChange::Guard(_)
            | DeeperChange::By(_)
            | DeeperChange::Lasts(_) => Ok(()),
        }
    }

    /// Where the second press of the key at `position` starts, when that is at a depth.
    fn second_at(&self, position: KeyPosition) -> Option<PressDepth> {
        match self.deeper.as_ref()?.of(position)?.second {
            SecondPress::At(depth) => Some(depth),
            SecondPress::Bottom | SecondPress::Other => None,
        }
    }

    /// The same error, with the name of the key it is about.
    fn naming(&self, position: KeyPosition, error: ApiError) -> ApiError {
        let mut offers = self.offers.iter();
        let name = offers.find(|o| o.position == position).map(|o| &o.name);
        match (name, error) {
            (Some(name), ApiError::Refused { reason }) => {
                refused(super::settings::reason(&format!("{name}: {reason}")))
            }
            (_, error) => error,
        }
    }

    /// The same for what counts at an end of the way of a key that says it as `depth`.
    fn end_can_be(&self, depth: &KeyDepth, change: DepthChange) -> Result<(), ApiError> {
        match change {
            DepthChange::Top(new) => {
                if !self.top {
                    return Err(refused(TOP_CLOSED));
                }
                let ends = depth.ends.filter(|e| e.top.is_some());
                let ends = ends.ok_or(refused(NO_ENDS))?;
                let what = "dead zone";
                (new <= ends.farthest)
                    .then_some(())
                    .ok_or(ApiError::InvalidValue { what })
            }
            DepthChange::LetGo(new) => {
                if !self.let_go {
                    return Err(refused(LET_GO_CLOSED));
                }
                if depth.rapid {
                    return Err(refused(LET_GO_UNUSED));
                }
                let ends = depth.ends.ok_or(refused(NO_ENDS))?;
                let limits = ends.let_go().ok_or(refused(UNKNOWN_ENDS))?;
                let fits = limits.contains(new);
                let what = "number for letting go";
                fits.then_some(()).ok_or(ApiError::InvalidValue { what })
            }
            DepthChange::Bottom(new) => {
                let ends = depth.ends.ok_or(refused(NO_ENDS))?;
                let most = ends.most().ok_or(refused(UNKNOWN_ENDS))?;
                let fits = new <= most;
                fits.then_some(())
                    .ok_or(ApiError::InvalidValue { what: "dead zone" })
            }
            DepthChange::To(_)
            | DepthChange::Rapid(_)
            | DepthChange::Distances(_)
            | DepthChange::Original => Ok(()),
        }
    }

    /// Whether `change` can be asked for on the key at `position`, by what the keyboard said when it was read.
    ///
    /// # Errors
    /// Why not.
    pub fn can_react(&self, position: KeyPosition, change: DepthChange) -> Result<(), ApiError> {
        let offer = self.offers.iter().find(|o| o.position == position);
        let offer = offer.ok_or(ApiError::InvalidValue { what: "key" })?;
        if let Some(why) = &offer.read_only {
            return Err(refused(super::settings::reason(why)));
        }
        let limits = self.limits.ok_or(refused(DEPTH_READ_ONLY))?;
        let depth = self.depths.iter().find(|d| d.position == position);
        let depth = depth.ok_or(refused(NO_DEPTH))?;
        if self.uses_profile_defaults() {
            let slot = self.profile_key(position).ok_or(refused(NO_DEPTH))?;
            if (self.has_backup || change == DepthChange::Original)
                && slot.original_inherited.is_none()
            {
                return Err(refused(
                    "There is no usable saved copy of this magnetic key.",
                ));
            }
        }
        let does = self.map.value().and_then(|m| m.action(position));
        match change {
            DepthChange::Rapid(_) | DepthChange::Distances(_) if !self.has_rapid() => {
                Err(refused(NO_RAPID))
            }
            DepthChange::To(_)
            | DepthChange::Rapid(_)
            | DepthChange::Distances(_)
            | DepthChange::Bottom(_)
            | DepthChange::LetGo(_)
            | DepthChange::Top(_)
                if does == Some(KeyAction::Other(OtherAction::ByPress)) =>
            {
                Err(refused(BY_PRESS))
            }
            DepthChange::To(depth) if !limits.contains(depth) => {
                Err(ApiError::InvalidValue { what: "depth" })
            }
            DepthChange::To(depth)
                if self
                    .second_at(position)
                    .is_some_and(|second| depth >= second) =>
            {
                Err(refused(SECOND_IN_THE_WAY))
            }
            DepthChange::Rapid(true)
                if let Some(moves) = depth.moves.filter(|m| !m.are_known()) =>
            {
                let why = super::words::unknown_distances(moves);
                Err(refused(super::settings::reason(&why)))
            }
            DepthChange::Distances(new)
                if !new.fit()
                    || [new.press, new.release]
                        .iter()
                        .flatten()
                        .any(|d| !self.move_limits().contains(*d)) =>
            {
                Err(ApiError::InvalidValue { what: "distance" })
            }
            DepthChange::Distances(_) if !depth.moves.is_some_and(RapidMoves::can_change) => {
                Err(refused(NO_WAY_BACK))
            }
            DepthChange::Top(_) | DepthChange::LetGo(_) | DepthChange::Bottom(_) => {
                self.end_can_be(depth, change)
            }
            DepthChange::To(_)
            | DepthChange::Rapid(_)
            | DepthChange::Distances(_)
            | DepthChange::Original => Ok(()),
        }
    }
}

/// Adds to a copy what those of older versions lack, unless another copy shows that it can have been changed since.
fn complete(copy: &mut KeyBackup, reading: &KeyReading, backups: &Backups, id: DeviceId) -> bool {
    if !copy.lacks(reading) {
        return false;
    }
    let others = backups.others(id, copy.profile());
    let others: Vec<&KeyBackup> = others.iter().map(|(_, k)| &k.backup).collect();
    copy.complete(reading, &others)
}

/// Notes in the copy, before anything goes out, every key that a change touches, so that it is known after a start, too. Returns those
/// that were noted already, and those of this change.
fn note_before(
    keys: Option<&mut InputKeys>,
    copy: &mut KeyBackup,
    requested: KeyRequest,
) -> (Vec<KeyPosition>, Vec<KeyPosition>) {
    let was_open = copy.unfinished().to_vec();
    let touched = keys.map_or_default(|keys| keys.touched(requested));
    let mut open = was_open.clone();
    open.extend(touched.iter().filter(|key| !was_open.contains(key)));
    copy.set_unfinished(open);
    (was_open, touched)
}

/// Notes in the copy that the last change of several keys is over. When that cannot be written the next one stores once more, which
/// does no harm.
fn round_ended(id: DeviceId, profile: u8, backups: &Backups, profile_done: bool) {
    let Ok(Some(mut kept)) = backups.load(id, profile) else {
        return;
    };
    // A VIA key remap can be confirmed while a previous MKF setter only
    // reached RAM. Its separate store still needs to be acknowledged.
    if kept.backup.is_cut_off() && (profile_done || !kept.backup.has_profile_default()) {
        kept.backup.round_ended();
        if let Err(failure) = backups.update(id, &kept) {
            let _ = not_kept(failure);
        }
    }
}

/// What `dialog` is about to write, as it is noted, and the profile it writes it in.
fn writing(requested: KeyRequest, dialog: &dyn KeyDialog) -> Option<(u8, backups::Unstored)> {
    let (profile, whose, writes) = dialog.writing()?;
    let at = if let KeyRequest::One(position, _) = requested {
        Some(position.0)
    } else {
        None
    };
    let what = backups::Unstored {
        whose: Some(whose),
        keys: writes.to_vec(),
        at,
    };
    Some((profile, what))
}

/// How a change ended whose keys do what was asked.
fn done(outcome: &KeyOutcome) -> WriteOutcome {
    if matches!(outcome, KeyOutcome::NotStored(_)) {
        WriteOutcome::NotStored
    } else {
        WriteOutcome::Confirmed
    }
}

/// What is kept of a change that was done, when the device did not say that it stored it.
fn unstored(outcome: &KeyOutcome, requested: KeyRequest) -> Option<KeyWrite> {
    let not = matches!(outcome, KeyOutcome::NotStored(_));
    not.then_some(KeyWrite::NotStored { requested })
}

/// How a conversation about keys went.
pub(super) struct Heard {
    pub(super) outcome: KeyOutcome,
    /// How many reports that change something were given to the system.
    changes: usize,
    error: Option<HidError>,
    stopped: bool,
    /// It was a reading, and ended for a change that is asked for.
    gave_way: bool,
}

impl Heard {
    /// Why the device could not be asked, or asked again.
    pub(super) fn fault(&self) -> Fault {
        match &self.error {
            _ if self.stopped => Fault::Stopping,
            Some(error) => Fault::Hid(error.clone()),
            None => match &self.outcome {
                KeyOutcome::NotRead(ReadError::ControlChannelBusy)
                | KeyOutcome::NotConfirmed(ReadError::ControlChannelBusy) => Fault::ReadByAnother,
                KeyOutcome::Read(_)
                | KeyOutcome::Confirmed(_)
                | KeyOutcome::NotStored(_)
                | KeyOutcome::Differs(..)
                | KeyOutcome::OtherChanged(..)
                | KeyOutcome::Refused(_)
                | KeyOutcome::NotRead(_)
                | KeyOutcome::NotConfirmed(_) => Fault::Silent,
            },
        }
    }
}

const LET_GO_CLOSED: &str = "the number for letting go can be changed only after a yes in \"Try it\" on this model with this firmware: the sources disagree on what it means";
const LET_GO_UNUSED: &str = "a key with rapid trigger does not use the number for letting go. Turn rapid trigger off for it first";
const TOP_CLOSED: &str = "the dead zone at the top can be changed only after a yes in \"Try it\" on this model with this firmware: nobody is known to have tried it";
const LET_GO_ONE: &str = "this can be changed for one key at a time only";
const NO_ENDS: &str =
    "this keyboard does not say how large the dead zone at the bottom of a key is";
const UNKNOWN_ENDS: &str = "the keyboard says numbers for the bottom of this key that Device Center does not know, so its dead zone stays as it is";
const NONE_HAS_IT: &str = "no key has rapid trigger now. Once it is on for one key, which the maker's app can do, it can be changed here for the others: this \
                           keyboard has another switch for all keys, and does not say whether that is on";
const LAST_KEEPS_IT: &str =
    "one key must keep rapid trigger, or it could not be turned on again from here";

/// Why the original of a button is not offered whose copy was made while it played a macro of this app.
const NO_ORIGINAL: &str = "the copy of this button was made while it played a macro, so what it did before cannot be put back. Choose what it should do now";

/// Whether a button of these plays this macro, or another one where it was.
fn plays(reading: &KeyReading, copy: &MacroCopy) -> bool {
    !macros::plays_ours(reading, std::slice::from_ref(copy)).is_empty()
}

/// Which button plays which of these.
fn on_buttons(reading: &KeyReading, own: &[Ours]) -> Vec<(KeyPosition, StoredMacro)> {
    let profile = reading.map.profile;
    let on = |ours: &Ours| {
        let positions = macros::plays_ours(reading, std::slice::from_ref(&ours.copy));
        let uses: Vec<MacroUse> = positions
            .iter()
            .map(|position| MacroUse {
                profile,
                position: *position,
            })
            .collect();
        let shown = StoredMacro::seen(ours, uses);
        let shown = positions.into_iter().map(move |p| (p, shown.clone()));
        shown.collect::<Vec<_>>()
    };
    own.iter().flat_map(on).collect()
}

/// Notes in a copy the buttons whose original there is a macro of this app, or any macro while the button plays one of ours:
/// neither could be put back, and the button must be free for something else. Whether that is news.
fn mark_unknown(copy: &mut KeyBackup, reading: &KeyReading, own: &[Ours]) -> bool {
    let own: Vec<MacroCopy> = own.iter().map(|k| k.copy.clone()).collect();
    let places = reading.offers.iter().map(|o| o.position);
    let ours: Vec<KeyPosition> = macros::plays_ours(reading, &own);
    let bad = places.filter(|p| {
        macros::original_is_ours(copy, *p, &own)
            || (ours.contains(p) && macros::original_is_a_macro(copy, *p))
    });
    let bad: Vec<KeyPosition> = bad.collect();
    copy.mark_unknown(&bad)
}

impl Desk<'_> {
    /// `gives_way` ends it between two questions once a change of that device is asked for: only for a reading.
    pub(super) fn talk_keys(
        &self,
        known: &Known,
        dialog: Box<dyn KeyDialog>,
        gives_way: Option<DeviceId>,
    ) -> Heard {
        self.talk_keys_noting(known, dialog, gives_way, &mut |_| {})
    }

    /// [`Self::talk_keys`] that shows the dialog to `first` before the first report that changes something is sent.
    fn talk_keys_noting(
        &self,
        known: &Known,
        mut dialog: Box<dyn KeyDialog>,
        gives_way: Option<DeviceId>,
        first: &mut dyn FnMut(&dyn KeyDialog),
    ) -> Heard {
        dialog.open(&self.shared.opened());
        let mut error = None;
        let mut gave_way = false;
        let mut changes = 0usize;
        match self.bus.open(&known.interface) {
            Err(e) => error = Some(e),
            Ok(mut link) => {
                dialog.hear_firmware(link.firmware());
                loop {
                    // Closing waits for the end of a round, and for its pauses: a part of one would not be in effect.
                    let in_a_round = dialog.is_in_a_round();
                    if self.pausing() && !in_a_round {
                        break;
                    }
                    let Some(next) = dialog.next() else { break };
                    if gives_way.is_some_and(|id| self.shared.changing().contains(&id)) {
                        gave_way = true;
                        break;
                    }
                    if changes == 0 && changes_something(&next) {
                        first(dialog.as_ref());
                    }
                    changes = changes.saturating_add(usize::from(changes_something(&next)));
                    // A Wooting round starts in next(): keep even the first store pause and
                    // its check for unsolicited live keystrokes if shutdown races the send.
                    let stop = if in_a_round
                        || known.interface.model.family == Family::Wooting && dialog.is_in_a_round()
                    {
                        &NEVER
                    } else {
                        self.stop()
                    };
                    match exchange(&mut *link, &next, stop) {
                        Ok(Some(report)) => hear(report, |r| dialog.answer(r)),
                        Ok(None) => {}
                        Err(e) => {
                            error = Some(e);
                            break;
                        }
                    }
                }
            }
        }
        Heard {
            outcome: dialog.outcome(),
            changes,
            error,
            stopped: self.pausing(),
            gave_way,
        }
    }

    /// Reads the whole map of the profile in use and publishes it.
    pub(super) fn read_keys(
        &self,
        known: &mut Known,
        slot: u8,
        backups: Option<&Backups>,
        gives_way: Option<DeviceId>,
    ) -> Result<KeyReading, ApiError> {
        let dialog = keys::read(known.interface.model, slot, known.interface.ids);
        let dialog = dialog.ok_or(ApiError::NotSupported { reason: NO_KEYS })?;
        let heard = self.talk_keys(known, dialog, gives_way);
        if heard.gave_way {
            // What was read before stands.
            return Err(ApiError::WritePending);
        }
        let result = match &heard.outcome {
            KeyOutcome::Read(reading)
            | KeyOutcome::Confirmed(reading)
            | KeyOutcome::NotStored(reading)
            | KeyOutcome::Differs(reading, _)
            | KeyOutcome::OtherChanged(reading, _) => {
                self.keys_are(known, slot, reading, backups, false);
                Ok(reading.clone())
            }
            KeyOutcome::Refused(why) => {
                known.keys_are_old(slot, self.clock.now());
                Err(not_changed(*why))
            }
            // It answered, and is not the model it looked like.
            KeyOutcome::NotRead(ReadError::ModelNotRecognised) if heard.error.is_none() => {
                known.keys_are_old(slot, self.clock.now());
                Err(ApiError::NotSupported { reason: NO_KEYS })
            }
            KeyOutcome::NotRead(_) | KeyOutcome::NotConfirmed(_) => {
                Err(self.keys_unknown(known, slot, heard.fault()))
            }
        };
        self.shared.publish(known);
        result
    }

    /// The device said this about its keys just now. `ours`: they are what was asked for.
    fn keys_are(
        &self,
        known: &mut Known,
        slot: u8,
        reading: &KeyReading,
        backups: Option<&Backups>,
        ours: bool,
    ) {
        let profile = reading.map.profile;
        let id = known.snapshots.get(&slot).map(|s| s.peripheral.id);
        let kept = id.and_then(|id| Some(backups?.load(id, profile)));
        // "Ours" is only what this device gives back whole now. Older versions made copies with such a macro for an original.
        let old = match &kept {
            Some(Ok(Some(kept))) => Some(&kept.backup),
            Some(Ok(None) | Err(_)) | None => None,
        };
        let (own, not_asked) = match self.own_macros(known, slot, |copy| {
            plays(reading, copy) || old.is_some_and(|b| macros::is_an_original(b, copy))
        }) {
            Ok(own) => (own, Vec::new()),
            Err(not_asked) => (Vec::new(), not_asked),
        };
        if let Some(snapshot) = known.snapshots.get_mut(&slot) {
            let id = snapshot.peripheral.id;
            let kept = match (kept, backups) {
                (Some(Ok(None)), Some(backups)) => {
                    Some(Ok(backups.first_of_another_profile(id, reading)))
                }
                (kept, _) => kept,
            };
            let backup = match &kept {
                Some(Ok(Some(on_disk))) => {
                    let mut kept = on_disk.clone();
                    if let Some(backups) = backups
                        && (complete(&mut kept.backup, reading, backups, id)
                            | mark_unknown(&mut kept.backup, reading, &own)
                            | (ours && kept.backup.confirm(reading)))
                        && let Err(failure) = backups.update(id, &kept)
                    {
                        // Rapid trigger is then not changed: there is no way back.
                        let _ = not_kept(failure);
                        kept.backup.clone_from(&on_disk.backup);
                    }
                    Some(kept.backup)
                }
                Some(Ok(None) | Err(_)) | None => None,
            };
            let older = match (kept, backups) {
                (Some(Ok(None)), Some(backups)) => older(reading, backups, id),
                (_, Some(_) | None) => Vec::new(),
            };
            snapshot.take_keys(reading, backup.as_ref(), older, self.clock.now());
            if let Some(keys) = &mut snapshot.keys {
                keys.not_possible = keys::not_possible(known.interface.model, slot, reading);
                keys.own = on_buttons(reading, &own);
                keys.ready = backups.and_then(|b| ready_state(keys, id, b));
                // Whose macro it is was not asked now.
                let unsure = on_buttons(reading, &not_asked);
                let mut offers = keys.offers.iter_mut();
                for offer in offers.by_ref().filter(|o| o.read_only.is_some()) {
                    if unsure
                        .iter()
                        .any(|(position, _)| *position == offer.position)
                    {
                        offer.read_only = Some(super::turns::OTHER.to_owned());
                    }
                }
            }
            snapshot.free_our_buttons();
        }
        let at = Instant::now();
        let wooting =
            (known.interface.model.family == Family::Wooting).then(|| Arc::new(reading.clone()));
        known.keys_read.insert(
            slot,
            KeysRead {
                profile,
                whose: reading.whose(),
                at,
                wooting,
            },
        );
        if let Some(backups) = backups {
            known.lost_unstored(slot, reading, backups);
        }
    }

    /// The device could not be asked for its keys: what it said before is not current any more.
    pub(super) fn keys_unknown(&self, known: &mut Known, slot: u8, fault: Fault) -> ApiError {
        known.keys_are_old(slot, self.clock.now());
        let family = known.interface.model.family;
        if let Some(keys) = known.keys(slot) {
            let another = fault == Fault::ReadByAnother;
            keys.read_by_another = another.then(|| read_by_another(family));
        }
        match fault {
            Fault::Silent => {
                // It may be only this conversation that failed; the battery is asked next.
                known.next = None;
                refused(NO_ANSWER)
            }
            Fault::Away | Fault::Hid(_) | Fault::Stopping | Fault::ReadByAnother => {
                self.give_up(known, slot, fault)
            }
        }
    }

    /// A change of a setting that is stored in the profile in use, with its buttons, once there is a copy of it.
    pub(super) fn stored_change(
        &self,
        known: &mut Known,
        slot: u8,
        settings: &Settings,
        setting: &InputSetting,
    ) -> Result<Box<dyn Dialog>, ApiError> {
        let backups = self.shared.backups().ok_or(refused(NO_FOLDER))?;
        let id = known.snapshots.get(&slot).map(|s| s.peripheral.id);
        let id = id.ok_or(ApiError::DeviceUnknown)?;
        // The keys that were read a moment ago can be of the profile before.
        let of = known.keys_read.get(&slot).map(|read| read.profile);
        if of != settings.stored {
            known.keys_read.remove(&slot);
        }
        let mut kept = self.backup(known, slot, id, &backups, true)?;
        // The profile button was pressed since the settings were read: they are of another profile than its copy.
        if settings.stored != Some(kept.backup.profile()) {
            return Err(not_changed(NotChanged::OtherProfile));
        }
        let (model, now) = (known.interface.model, self.clock.now());
        let copy = &mut kept.backup;
        let dialog = settings::change_stored(model, slot, settings, setting, copy, now);
        let dialog = dialog.map_err(not_changed)?;
        // It has the time of this change now, which must outlive this program.
        backups.update(id, &kept).map_err(not_kept)?;
        Ok(dialog)
    }

    /// After such a change: how the profile stands beside its copy now.
    pub(super) fn after_stored_change(&self, known: &mut Known, slot: u8) {
        known.keys_are_old(slot, self.clock.now());
        let backups = self.shared.backups();
        // A failure is told by the page of the buttons.
        let _ = self.read_keys(known, slot, backups.as_ref(), None);
    }

    /// The copy for the profile in use. For a change (`make`), the first one is made when there is none.
    pub(super) fn backup(
        &self,
        known: &mut Known,
        slot: u8,
        id: DeviceId,
        backups: &Backups,
        make: bool,
    ) -> Result<Kept, ApiError> {
        let fresh = |r: &&KeysRead| r.at.elapsed() < FRESH;
        if let Some(read) = known.keys_read.get(&slot).filter(fresh) {
            if let Some(kept) = backups.load(id, read.profile).map_err(not_kept)? {
                return Ok(kept);
            }
            if !make {
                return Err(known.no_copy(slot));
            }
        }
        let reading = self.read_keys(known, slot, Some(backups), None)?;
        let profile = reading.map.profile;
        if let Some(backup) = backups.load(id, profile).map_err(not_kept)? {
            return Ok(backup);
        }
        let choose = known.keys(slot).is_some_and(|k| !k.older.is_empty());
        if choose || !make {
            return Err(known.no_copy(slot));
        }
        self.first_copy(known, slot, id, backups, &reading)
    }

    /// Keeps what the keys do now as the copy to go back to.
    fn first_copy(
        &self,
        known: &mut Known,
        slot: u8,
        id: DeviceId,
        backups: &Backups,
        reading: &KeyReading,
    ) -> Result<Kept, ApiError> {
        let mut backup = keys::back_up(reading).ok_or(not_changed(NotChanged::Model))?;
        // A button that plays a macro of ours did something else before, which nobody knows any more.
        let own = known.keys(slot).map_or_default(|k| k.own.clone());
        let own: Vec<KeyPosition> = own.into_iter().map(|(position, _)| position).collect();
        backup.mark_unknown(&own);
        let new = Kept {
            backup,
            wooting_jobs: None,
            made: Some(self.clock.now()),
        };
        let first = backups.keep_first(id, new).map_err(not_kept)?;
        known.has_copy(slot);
        known.no_original(slot, &first.backup);
        Ok(first)
    }

    fn choose_key_copy(
        &self,
        known: &mut Known,
        slot: u8,
        id: DeviceId,
        choice: KeyCopyChoice,
        backups: &Backups,
    ) -> Result<(), ApiError> {
        let reading = self.read_keys(known, slot, Some(backups), None)?;
        let profile = reading.map.profile;
        let mut old = None;
        if let Some(kept) = backups.load(id, profile).map_err(not_kept)? {
            // One that no key can be changed against is the only one that makes way for a new one.
            if !matches!(choice, KeyCopyChoice::New) || !kept.backup.has_no_keys_of(&reading) {
                return Err(refused(HAS_COPY));
            }
            backups.set_aside(id, profile).map_err(not_kept)?;
            old = Some(kept.backup);
        }
        match choice {
            KeyCopyChoice::New => {
                self.first_copy(known, slot, id, backups, &reading)?;
            }
            KeyCopyChoice::Older(other) => {
                let kept = backups.load(other, profile).map_err(not_kept)?;
                let kept = kept.ok_or(ApiError::InvalidValue { what: "copy" })?;
                keys::plan(&kept.backup, &reading).map_err(not_changed)?;
                let kept = backups.keep_first(id, kept).map_err(not_kept)?;
                known.has_copy(slot);
                known.no_original(slot, &kept.backup);
            }
        }
        // How far the keys were pressed at first is only in the old copy: the new one takes that over.
        let renewed = old.is_some();
        if let Some(old) = old
            && let Some(mut new) = backups.load(id, profile).map_err(not_kept)?
            && new.backup.take_profile_of(&old)
        {
            backups.update(id, &new).map_err(not_kept)?;
        }
        // Recompute the original override state for the chosen copy immediately.
        if renewed
            || known
                .keys(slot)
                .is_some_and(|keys| keys.uses_profile_defaults())
        {
            self.keys_are(known, slot, &reading, Some(backups), false);
        }
        self.shared.publish(known);
        Ok(())
    }

    fn change_keys(
        &self,
        known: &mut Known,
        (slot, id): (u8, DeviceId),
        requested: KeyRequest,
        backups: &Backups,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        if let KeyRequest::Ready(_) | KeyRequest::Unready = requested {
            // Never without a copy: `change_ready_set`.
            return self.change_ready_set(known, (slot, id), requested, backups, note);
        }
        if known.keys(slot).is_none() {
            self.read_keys(known, slot, Some(backups), None)?;
        }
        // Making the first copy can read the device again. Keep the intended
        // profile and scope from before that read, even if the user switched it.
        let keys = known.keys(slot).ok_or(ApiError::DeviceUnknown)?;
        keys.possible(requested)?;
        if let KeyRequest::Profile(at) = requested {
            let dialog = keys::use_profile(known.interface.model, at).map_err(not_changed)?;
            return self.run_keys(known, slot, (requested, dialog), backups, note);
        }
        let profile = keys.map.value().map(|map| map.profile);
        let separate = keys.uses_profile_defaults();
        let selected = matches!(requested, KeyRequest::Depths(set, _)
            if separate && keys.profile_depth_keys() != Some(set));
        if let KeyRequest::One(position, change) = requested
            && let Some(end) = self.off_macro(known, (slot, id), (position, change), backups, note)
        {
            return end;
        }
        let shown = wooting::shown(known, slot, requested)?;
        let mut kept = self.backup(known, slot, id, backups, requested.makes_copy())?;
        let was_cut_off = kept.backup.is_cut_off();
        let (was_open, touched) = note_before(known.keys(slot), &mut kept.backup, requested);
        let (model, now) = (known.interface.model, self.clock.now());
        if model.family == Family::Via {
            let depth = matches!(requested, KeyRequest::Depth(..) | KeyRequest::Depths(..));
            if kept.backup.via_ids() != Some(known.interface.ids)
                || (depth && separate != kept.backup.has_profile_default())
            {
                return Err(not_changed(NotChanged::OtherDevice));
            }
            if profile.is_some_and(|p| p != kept.backup.profile()) {
                return Err(not_changed(NotChanged::OtherProfile));
            }
        }
        let mut dialog = requested
            .dialog(model, slot, &mut kept.backup, selected, now)
            .map_err(not_changed)?;
        let check = wooting::Check::prepare(
            self,
            known,
            (slot, id),
            requested,
            shown.as_deref(),
            &kept,
            dialog.as_mut(),
        )?;
        // It has the time of this change now, which must outlive this program.
        backups.update(id, &kept).map_err(not_kept)?;
        let end = self.run_keys(known, slot, (requested, dialog), backups, note);
        if let Some(check) = check
            && end == Ok(WriteOutcome::Confirmed)
            && note.sent.is_some_and(|count| count > 0)
        {
            check.confirmed(self, known, slot, backups)?;
        }
        if note.sent == Some(0) && !was_cut_off {
            round_ended(id, kept.backup.profile(), backups, true);
        }
        let sent = note.sent.unwrap_or(0) > 0;
        let confirmed = end == Ok(WriteOutcome::Confirmed);
        let profile = kept.backup.profile();
        self.note_unfinished(known, slot, (id, profile), backups, |keys, open| {
            if !sent {
                // Nothing of this change went out.
                open.retain(|key| was_open.contains(key));
            }
            if confirmed {
                // Read back whole: what this change was of, and what is as it was at first.
                open.retain(|key| !keys.is_whole_again(*key, &touched));
            }
        });
        if requested == KeyRequest::PutAllBack
            && let Some(snapshot) = known.snapshots.get_mut(&slot)
        {
            // Some of them may have played a macro of ours.
            snapshot.macros_are_old(self.clock.now());
        }
        end
    }

    /// Takes out of the noted keys of a profile those that `update` says are whole, and shows what is left at once.
    fn note_unfinished(
        &self,
        known: &mut Known,
        slot: u8,
        (id, profile): (DeviceId, u8),
        backups: &Backups,
        update: impl FnOnce(&InputKeys, &mut Vec<KeyPosition>),
    ) {
        let Ok(Some(mut kept)) = backups.load(id, profile) else {
            return;
        };
        let Some(keys) = known.keys(slot) else {
            return;
        };
        let mut open = kept.backup.unfinished().to_vec();
        let before = open.clone();
        update(keys, &mut open);
        keys.more.unfinished = KeySet::of(open.iter().copied()).unwrap_or_default();
        if open != before {
            kept.backup.set_unfinished(open);
            if let Err(failure) = backups.update(id, &kept) {
                let _ = not_kept(failure);
            }
        }
        self.shared.publish(known);
    }

    /// Has the conversation of a change, and takes in how it ended.
    pub(super) fn run_keys(
        &self,
        known: &mut Known,
        slot: u8,
        (requested, mut dialog): (KeyRequest, Box<dyn KeyDialog>),
        backups: &Backups,
        note: &mut ChangeNote,
    ) -> Result<WriteOutcome, ApiError> {
        let held = (0..MOST_PROFILES).filter_map(|p| {
            let note = known.unstored(slot, p, backups)?;
            Some((p, note.whose?, note.keys))
        });
        dialog.hear_unstored(held.collect());
        let now = self.clock.now();
        if let Some(keys) = known.keys(slot) {
            keys.change = Some(KeyWrite::Pending {
                requested,
                since: now,
            });
        }
        self.shared.publish(known);
        let (mut written, mut unkept) = (None, None);
        let heard = self.talk_keys_noting(known, dialog, None, &mut |dialog| {
            written = writing(requested, dialog);
            if let Some((profile, what)) = &written {
                unkept = known.note_written(slot, *profile, what, backups);
            }
        });
        if let Some((profile, what)) = unkept {
            known.unstored.insert((slot, profile), what);
        }
        note.sent = Some(note.sent.unwrap_or(0).saturating_add(heard.changes));
        let others = |known: &mut Known| {
            known
                .keys(slot)
                .is_some_and(|k| !k.changed_settings.is_empty())
        };
        let had = requested == KeyRequest::PutAllBack && others(known);
        // A Wooting mismatch is observed before reloading RAM. Preserve the interrupted
        // round until the keyboard also acknowledges the reload.
        if let KeyOutcome::Read(reading)
        | KeyOutcome::Confirmed(reading)
        | KeyOutcome::NotStored(reading)
        | KeyOutcome::Differs(reading, _) = &heard.outcome
            && !(known.interface.model.family == Family::Wooting
                && matches!(heard.outcome, KeyOutcome::Differs(..)))
            // Another profile put in use finishes nothing of a change of it that was cut off.
            && !matches!(requested, KeyRequest::Profile(_))
            && let Some(id) = known.snapshots.get(&slot).map(|s| s.peripheral.id)
        {
            let profile_done = matches!(
                requested,
                KeyRequest::Depth(..) | KeyRequest::Depths(..) | KeyRequest::PutAllBack
            ) && !matches!(heard.outcome, KeyOutcome::Differs(..));
            round_ended(id, reading.map.profile, backups, profile_done);
        }
        let mut result = self.changed(known, slot, requested, &heard, backups);
        known.stored_or_not(slot, &heard.outcome, written, backups);
        // Nothing was sent for a note that says only that nobody knows: that is not called done.
        let not_known = known
            .keys(slot)
            .is_some_and(|k| matches!(k.change, Some(KeyWrite::NotStored { .. })));
        if not_known && heard.changes == 0 && result == Ok(WriteOutcome::Confirmed) {
            result = Ok(WriteOutcome::NotStored);
        }
        if had && result.is_ok() {
            // The DPI and the polling rate went back with the buttons. A failure is told by the settings.
            let _ = self.read(known, slot);
        }
        self.shared.publish(known);
        result
    }

    /// Takes in how a change ended.
    fn changed(
        &self,
        known: &mut Known,
        slot: u8,
        requested: KeyRequest,
        heard: &Heard,
        backups: &Backups,
    ) -> Result<WriteOutcome, ApiError> {
        let ended = |known: &mut Known, change| {
            if let Some(keys) = known.keys(slot) {
                keys.change = change;
            }
        };
        let not_confirmed = |differing| {
            Some(KeyWrite::NotConfirmed {
                requested,
                differing,
            })
        };
        // Nothing can be confirmed that never went out.
        let unsent = heard.changes == 0;
        match &heard.outcome {
            // `Read`: it did already what was asked, and nothing had to be written.
            KeyOutcome::Read(reading)
            | KeyOutcome::Confirmed(reading)
            | KeyOutcome::NotStored(reading) => {
                // Of another profile nothing was changed here, so nothing in its copy is confirmed.
                let ours = !matches!(requested, KeyRequest::Profile(_));
                self.keys_are(known, slot, reading, Some(backups), ours);
                // It does what was asked now. The page says so when it may not stay.
                ended(known, unstored(&heard.outcome, requested));
                Ok(done(&heard.outcome))
            }
            // What cannot go back because nobody knows it is no failure: the page says so. Everything else must be back.
            KeyOutcome::Differs(reading, places)
                if requested == KeyRequest::PutAllBack
                    && known.interface.model.family != Family::Wooting
                    && known.is_all_back(slot, reading, places, backups) =>
            {
                self.keys_are(known, slot, reading, Some(backups), true);
                ended(known, None);
                Ok(WriteOutcome::Confirmed)
            }
            KeyOutcome::Differs(reading, places) => {
                self.keys_are(known, slot, reading, Some(backups), false);
                if unsent {
                    ended(known, None);
                    return Err(refused(NOT_SENT));
                }
                ended(known, not_confirmed(places.clone()));
                Ok(WriteOutcome::NotConfirmed)
            }
            KeyOutcome::OtherChanged(reading, places) => {
                tracing::warn!(keys = places.len(), "a change reached other keys");
                self.keys_are(known, slot, reading, Some(backups), false);
                let changed = places.clone();
                ended(known, Some(KeyWrite::OtherChanged { requested, changed }));
                Ok(WriteOutcome::NotConfirmed)
            }
            KeyOutcome::Refused(why) => {
                ended(known, None);
                if *why == NotChanged::OtherProfile
                    || known.interface.model.family == Family::Wooting
                {
                    // A different profile or job list may now be in use.
                    known.keys_are_old(slot, self.clock.now());
                }
                Err(not_changed(*why))
            }
            KeyOutcome::NotRead(_) => {
                ended(known, None);
                let error = self.keys_unknown(known, slot, heard.fault());
                Err(if error == refused(NO_ANSWER) {
                    refused(NOT_SENT)
                } else {
                    error
                })
            }
            KeyOutcome::NotConfirmed(_) => {
                ended(known, not_confirmed(Vec::new()).filter(|_| !unsent));
                let error = self.keys_unknown(known, slot, heard.fault());
                if error == ApiError::Shutdown {
                    return Err(error);
                }
                if unsent {
                    return Err(refused(NOT_SENT));
                }
                Ok(WriteOutcome::NotConfirmed)
            }
        }
    }
}

impl Known {
    /// Why there is nothing to go back to.
    fn no_copy(&mut self, slot: u8) -> ApiError {
        let choose = self.keys(slot).is_some_and(|k| !k.older.is_empty());
        refused(if choose { OLDER } else { NO_COPY })
    }

    /// There is a copy of its own now.
    fn has_copy(&mut self, slot: u8) {
        if let Some(keys) = self.keys(slot) {
            keys.has_backup = true;
            keys.older.clear();
        }
    }

    fn no_original(&mut self, slot: u8, backup: &KeyBackup) {
        if let Some(keys) = self.keys(slot) {
            keys.no_original = backup.unknown().to_vec();
        }
    }

    /// Whether nothing is left that could go back: these buttons, and all that differs from the copy, are buttons whose
    /// original is not known.
    fn is_all_back(
        &self,
        slot: u8,
        reading: &KeyReading,
        places: &[KeyPosition],
        backups: &Backups,
    ) -> bool {
        let id = self.snapshots.get(&slot).map(|s| s.peripheral.id);
        let kept = id.and_then(|id| backups.load(id, reading.map.profile).ok()?);
        kept.is_some_and(|kept| {
            let unknown = kept.backup.unknown();
            let known = places.iter().any(|p| !unknown.contains(p));
            !places.is_empty() && !known && keys::is_back(&kept.backup, reading)
        })
    }

    pub(super) fn keys(&mut self, slot: u8) -> Option<&mut InputKeys> {
        self.snapshots.get_mut(&slot)?.keys.as_mut()
    }

    /// What the profile of the device in `slot` did not store.
    fn unstored(&self, slot: u8, profile: u8, backups: &Backups) -> Option<backups::Unstored> {
        let id = self.snapshots.get(&slot)?.peripheral.id;
        let held = self.unstored.get(&(slot, profile)).cloned();
        held.or_else(|| backups.unstored(id, profile))
    }

    /// Keeps that note, or with `None` drops it; with `was`, only while it still says that. One that the disk does not
    /// take stays with this program, and is handed back.
    fn keep_note(
        &self,
        slot: u8,
        profile: u8,
        what: Option<backups::Unstored>,
        was: Option<&backups::Unstored>,
        backups: &Backups,
    ) -> Option<backups::Unstored> {
        let id = self.snapshots.get(&slot)?.peripheral.id;
        match backups.note_unstored(id, profile, what.as_ref(), was) {
            Ok(()) => None,
            Err(failure) => {
                let _ = not_kept(failure);
                what
            }
        }
    }

    /// Notes what is about to be written, or was: a device that keeps it only once it is told to can be gone before it
    /// is. What was noted of other values stays until a reading shows which of them it has. One that the disk does not
    /// take is handed back.
    fn note_written(
        &self,
        slot: u8,
        profile: u8,
        written: &backups::Unstored,
        backups: &Backups,
    ) -> Option<(u8, backups::Unstored)> {
        let old = self.unstored(slot, profile, backups);
        let mut what = written.clone();
        if let Some(old) = old.filter(|o| o.whose == written.whose) {
            let new = what.keys.into_iter().filter(|k| !old.keys.contains(k));
            what.keys = old.keys.iter().copied().chain(new).collect();
        }
        let left = self.keep_note(slot, profile, Some(what), None, backups);
        left.map(|what| (profile, what))
    }

    /// Takes in how storing ended. Only an answer to the command to store takes a note away. Otherwise what was written
    /// is noted again: another program that read the buttons part way through may have dropped what was not written yet.
    fn stored_or_not(
        &mut self,
        slot: u8,
        outcome: &KeyOutcome,
        written: Option<(u8, backups::Unstored)>,
        backups: &Backups,
    ) {
        if let KeyOutcome::Confirmed(reading) = outcome {
            let profile = reading.map.profile;
            self.unstored.remove(&(slot, profile));
            let _ = self.keep_note(slot, profile, None, None, backups);
        } else if let Some((profile, mut written)) = written {
            // Where it was read at the end, only what it has was really written.
            if let KeyOutcome::NotStored(reading) | KeyOutcome::Differs(reading, _) = outcome {
                written.keys.retain(|k| reading.raw_keys().contains(k));
            }
            if !written.keys.is_empty()
                && let Some((profile, what)) = self.note_written(slot, profile, &written, backups)
            {
                self.unstored.insert((slot, profile), what);
            }
        }
        self.warn_unstored(slot, backups);
    }

    /// Says that a change is not stored where the note of the profile that was read stands and nothing else is to be
    /// said, and takes that back where it does not.
    fn warn_unstored(&mut self, slot: u8, backups: &Backups) {
        let Some((profile, whose)) = self.keys_read.get(&slot).map(|r| (r.profile, r.whose)) else {
            return;
        };
        let note = self.unstored(slot, profile, backups);
        let note = note.filter(|n| n.is_of(whose));
        if let Some(keys) = self.keys(slot) {
            match note {
                Some(note) if keys.change.is_none() => {
                    let requested = note.at.map_or(KeyRequest::PutAllBack, |at| {
                        KeyRequest::One(KeyPosition(at), KeyChange::Original)
                    });
                    keys.change = Some(KeyWrite::NotStored { requested });
                }
                None if matches!(keys.change, Some(KeyWrite::NotStored { .. })) => {
                    keys.change = None;
                }
                Some(_) | None => {}
            }
        }
    }

    /// Drops what a note says of buttons that do something else now: our change of them is gone.
    fn lost_unstored(&mut self, slot: u8, reading: &KeyReading, backups: &Backups) {
        let profile = reading.map.profile;
        let note = self.unstored(slot, profile, backups);
        if let Some(note) = note.filter(|n| n.is_of(reading.whose())) {
            let still = note.still(reading.raw_keys());
            if still.as_ref() != Some(&note) {
                self.unstored.remove(&(slot, profile));
                if let Some(what) = self.keep_note(slot, profile, still, Some(&note), backups) {
                    self.unstored.insert((slot, profile), what);
                }
            }
        }
        self.warn_unstored(slot, backups);
    }

    /// What the device in `slot` said of its keys is not current any more.
    pub(super) fn keys_are_old(&mut self, slot: u8, now: Timestamp) {
        self.keys_read.remove(&slot);
        if let Some(keys) = self.keys(slot) {
            keys.are_old(now);
        }
    }
}
