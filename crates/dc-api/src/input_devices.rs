//! Mice and keyboards on USB, by their receiver or cable, and some on Bluetooth: their batteries.
//!
//! [`InputDevices`] runs one background thread that finds the listed ones and asks each for its battery from
//! time to time. Its settings are read only when somebody asks for them ([`InputDevices::read_settings`]), and
//! changed one at a time ([`InputDevices::set`]). A device is open only while it is asked or while a temporary
//! [`ScreenPreview`] needs its original connection for cleanup. What is typed or moved is never read. On Linux, Windows and
//! macOS: elsewhere [`InputDevices::start`] says that it is not supported.
//!
//! macOS wants the "Input Monitoring" permission before a program may open anything that is also a mouse or a
//! keyboard. Such a device is [`InputState::NoAccess`] until it is there. Only [`ask_for_access`] makes macOS ask.
//!
//! Which models: `docs/input-id-audit.md`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dc_core::{Clock, DeviceId, Reading, WriteState};
use dc_protocol::input::{Family, Model, Plug};
use dc_transport::input::{InputBus, InputLink, Interface, system_input};

use crate::check::Report;
use crate::corsair_wake::WakeGuard;
use crate::headsets::SystemEntryIds;
use crate::peripherals::Peripheral;
use crate::ticket::Completer;
use crate::{ApiError, Repaint, Ticket, WriteOutcome};

pub(crate) use access::why_no_access;
pub use access::{
    KEYS_NOT_KNOWN, MAY_CARRY_A_KEYBOARD, MAY_SEND_KEYS_TOO, NO_ACCESS, NO_ACCESS_SETTINGS,
    NO_ACCESS_SHORT, NOT_SHOWN_NO_ACCESS, SENDS_KEYS_TOO, SYSTEM_BATTERY, TELLS_NO_ACCESS,
    THROUGH_HELPER, THROUGH_HELPER_BESIDE_A_KEYBOARD, THROUGH_HELPER_IN_CASE, VIA_NO_ACCESS,
    ask_for_access, says_no_access,
};
pub(crate) use backups::Failure;
#[cfg(feature = "desktop")]
pub(crate) use backups::keys_in_copies;
pub use dc_core::by_depth::{
    ByDepth, DepthDoes, DepthJobs, DepthKey, DepthPoints, Moment, NoDepth, Stuck,
};
pub use dc_core::input::SleepTimer;
pub use dc_core::input::{
    Colour, Dpi, DpiStages, InputField, InputSetting, KeyLight, KeySystems, LampShows, LiftOff,
    Light, LightEffect, LightTraits, LightZone, Limits, LitWhile, LockKey, MOST_ROTATION,
    NEVER_FREED, Offer, SensitivityCurve, SensorMode, Unstored, WheelMode, rotation_number,
    rotation_of, rotations,
};
pub use dc_core::input_keys::{
    ComputerKey, Counts, DeeperChange, DeeperKeys, DepthChange, DepthLimits, JobChange, KeyAction,
    KeyBinding, KeyChange, KeyDeeper, KeyDepth, KeyEnds, KeyJob, KeyJobs, KeyMap, KeyOffer,
    KeyPosition, KeyProfiles, KeySet, KeyStroke, KeysFor, MediaKey, MoreKeys, MouseButton,
    MouseFunction, OtherAction, PairRoom, PairWays, PressDepth, RapidDistances, RapidMove,
    RapidMoves, SecondPress,
};
pub use dc_core::layers::{KeyLayers, LayerKey, NoWay, does as layer_action, of as layer_key};
pub use dc_core::macros::Macro;
pub use dc_core::more::{More, MoreForm};
pub use dc_protocol::input::keys::ProfileKey;
pub use deep_words::{
    by_depth_words, depth_does_word, depth_key_of, depth_key_word, is_single, second_point_note,
};
pub use extra_words::{extra_name, extra_sub, extra_title, extra_value};
pub use extras::{Extra, ExtraView, Extras, Takes as ExtraTakes, Tap, extra_action, extra_code};
pub use json::{
    counts_word, device as json_device, devices as json_devices,
    macro_outcome as json_macro_outcome, outcome as json_outcome,
};
pub use key_colours::{
    KEY_COLOURS_NOT_TRIED, KEY_LIGHTS_NOT_SEEN, KeyColours, Painted, ZONE_EFFECTS,
    ZONES_ARE_CHANGED, ZONES_NOT_TRIED, ZoneLook, Zones, has_key_colours, key_colour_in_565,
    key_colour_shown, key_lights_seen,
};
pub use key_words::{function_word, key_action_word, key_change, macro_step, macro_step_word};
pub use keys::{InputKeys, KeyCopyChoice, KeyMemory, KeyRequest, KeyWrite, NOT_STORED, OlderCopy};
pub(crate) use list::same_device;
pub use list::{beside, for_alerts, once_each, shows_the_same, with_system_batteries};
pub use macro_copies::MacroId;
pub use macros::{
    HOLD_MS, InputMacros, MACRO_NAME, MACRO_TOO_LONG, MOST_MS, MOST_STEPS, MOST_TIMES,
    MOST_WAIT_MS, MacroEnd, MacroPlay, MacroPress, MacroStage, MacroStep, MacroThere, MacroUse,
    NO_MACRO_MEMORY, NoMacro, StoredMacro, Takes, can_press,
};
pub use ready::{RapidGoal, ReadyPlan, ReadySet, ReadyState};
#[cfg(feature = "testing")]
pub use rule::testing_rule;
pub use rule::{Access, AccessRule, NoRule};
pub use screen::{
    SCREEN_SECONDS, SCREEN_TRANSFER_FAILED, ScreenPreview, has_screen, screen_may_need_release,
};
pub use told_lights::{Lights, ToldLights};
pub use trials::{
    ANSWER_WITHIN, Because, Opened, StuckBy, Trial, TrialStage, TrialValue, TrialView, TrialWords,
    Trials, trial_file_name, trial_goes_back, trial_old_value, trial_version, trial_ways,
    trial_words,
};
pub use unread::{
    KEEP_PROFILE_WARNING, LIGHT_COLOURS, Sending, SentNote, Unread, UnreadOffer,
    keeps_by_switching_profiles, not_tried_to_send, unread_line, unread_offers, unread_title,
    unread_value,
};
pub use words::{
    colour_word, curve_word, distance_words, effect_word, field_word, key_light_words, lamp_word,
    lift_word, lit_word, lock_name, lock_word, rotation_words, sensor_name, sensor_word,
    systems_words, timer_word, unknown_distances, wheel_word, zone_word,
};

mod access;
mod backups;
pub mod buttons;
mod check;
mod deep_words;
mod extra_words;
mod extras;
mod ironclaw;
mod json;
mod kept_block;
pub use kept_block::kept_file;
mod key_colours;
mod key_words;
mod keys;
mod known;
mod list;
mod live;
mod macro_copies;
mod macros;
#[cfg(any(test, feature = "testing"))]
mod made_up;
mod more;
mod not_tried;
pub(crate) use not_tried::NOT_TRIED_START;
pub mod picture;
mod ready;
mod rule;
mod screen;
mod settings;
pub(crate) use settings::{NO_ANSWER, NOT_SENT};
mod talk;
mod told_lights;
mod trials;
mod turns;
mod unread;
pub(crate) mod whole;
mod words;

use backups::Backups;
use check::ChangeNote;
use keys::KeysRead;
pub(crate) use known::{kind_of, plugged_id};
use live::Follow;
use macro_copies::MacroCopies;
use macros::MacroOrder;
use settings::{Dialogs, Read};
use talk::{exchange, hear};

/// How often the list of devices is read. That asks no device anything (rule D9).
const RESCAN: Duration = Duration::from_secs(5);
/// How often a device that is on is asked. A battery changes slowly, and each question wakes its radio.
const POLL: Duration = Duration::from_mins(5);
/// How often one that is asleep, or that gave no answer, is asked whether it is back.
const POLL_OFF: Duration = Duration::from_mins(1);
/// When one that does not speak what its descriptor promised is asked again. What it takes our question for is not
/// known, so it is asked once, and again only when it is plugged in again or the user asks for it.
const POLL_NOT_OURS: Duration = Duration::from_hours(24);
/// The longest wait before looking whether to stop.
const SLICE: Duration = Duration::from_millis(100);
/// Requests that may wait.
const REQUESTS: usize = 16;

/// Where a device stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputState {
    /// It has not been asked yet.
    NotReadYet,
    /// It answered.
    On,
    /// Its receiver is plugged in and says that it is asleep, off or out of reach.
    Off,
    /// It is plugged in and gave no usable answer.
    NoAnswer,
    /// The system does not let this user open it ([`NO_ACCESS`]).
    NoAccess,
    /// It, or its receiver, was unplugged.
    Unplugged,
    /// The system reported an error.
    Failed(String),
}

/// What is known about one mouse or keyboard.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, each asked for by itself"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSnapshot {
    /// Its id, name, link and battery, as every wireless device outside Bluetooth has them. A keyboard that speaks
    /// VIA has no battery to tell of, so its list of batteries is empty.
    pub peripheral: Peripheral,
    /// The id of what is plugged in: the same for all devices of one receiver.
    pub plugged: DeviceId,
    /// The maker's and the product's number of what is plugged in.
    pub ids: (u16, u16),
    /// Its slot at the receiver.
    pub slot: u8,
    /// Its entries in the system's list of batteries, where the system says which device is in which slot; `None`
    /// where it does not, and then only kind and name tell ([`beside`]).
    pub system_entries: Option<Vec<SystemEntryIds>>,
    /// Where it stands.
    pub state: InputState,
    /// What can be done so that Linux lets us open it, as long as it does not ([`Self::access`]).
    pub access: Option<Access>,
    /// Whether this is its cable; its receiver or [`Self::by_bluetooth`] otherwise.
    pub by_cable: bool,
    /// Whether it is connected by Bluetooth, without a receiver.
    pub by_bluetooth: bool,
    /// Whether no entry of the system's can be this one: it is asked only when the system's own driver does
    /// not see to it ([`beside`]).
    pub only_ours: bool,
    /// Whether the system reads this battery: it is not asked here, and [`beside`] puts the system's in.
    pub battery_from_system: bool,
    /// Whether it is known to have a light that can be set, before its settings were read.
    pub known_lit: bool,
    /// Whether its lights can only be told, and never say what they show.
    pub told_lights: ToldLights,
    /// Its settings; `None` until [`InputDevices::read_settings`] was answered, and for a model without any.
    pub settings: Option<InputSettings>,
    /// What its keys and buttons do; `None` until [`InputDevices::read_keys`] was answered, and for a model whose
    /// keys are not known.
    pub keys: Option<InputKeys>,
    /// Whether Device Center knows how to ask this model for the macros it stores. It can still say that it has no memory for them.
    pub stores_macros: bool,
    /// The macros it stores; `None` until [`InputDevices::read_macros`] was answered. Why it has none is said there, too.
    pub macros: Option<Reading<InputMacros>>,
    /// How far a change of its macros is; `None` when there is none.
    pub macro_stage: Option<MacroStage>,
}

/// The settings of a mouse or keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSettings {
    /// The settings it has, in the order they are shown. Empty for a device that has none we know.
    pub offers: Vec<Offer>,
    /// The value of each offer.
    pub values: BTreeMap<InputField, Reading<WriteState<InputSetting>>>,
    /// The colour of the light the device shows for a profile, such as "red", by the number of
    /// [`InputSetting::Profile`]. Only the profiles that can be chosen, and only where the colours are known.
    pub profile_lights: BTreeMap<u8, &'static str>,
    /// The offers nobody was seen to change on this model: two separate sources say how
    /// ([`InputSnapshot::settings_not_tried`]).
    pub not_tried: Vec<InputField>,
    /// The effects of its lights nobody was seen to choose on this model, though others were.
    pub new_effects: Vec<LightEffect>,
    /// The settings that can be changed without the device storing them ([`InputDevices::set_for_now`]), and how. What is in no
    /// such list may be stored.
    pub unstored: Vec<(InputField, Unstored)>,
    /// Those of them that somebody is known to have changed so on this model.
    pub unstored_tried: Vec<InputField>,
    /// What is particular about its lights.
    pub light_traits: LightTraits,
    /// What its sister has and is neither asked nor shown here, as a sentence.
    pub left_out: Option<&'static str>,
    /// Which stage the device uses now is not known: what is read is its first profile, and another may be in use. No stage is
    /// marked as the one in use then, and none is chosen.
    pub stage_unknown: bool,
    /// Its settings are changed by hand only: not by a scene or a game profile.
    pub by_hand_only: bool,
    /// Of a mouse that takes all its settings in one block: the block from before can be written back
    /// ([`InputDevices::put_settings_back`]). `None` when there is nothing to put back.
    pub kept_copy: Option<KeptCopy>,
}

/// What is to be said of the copy that is kept of the settings of a mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptCopy {
    /// A setting was changed here, and the block from before can be written back.
    PutBack,
    /// Writing was broken off. The mouse holds a part of it, and the block from before can be written back.
    CutOff,
    /// Writing was broken off, and the mouse holds something that was not written here.
    CutOffUnknown,
    /// The mouse changed other settings together with the one that was asked for.
    OthersChanged,
    /// The copy on disk cannot be read.
    Damaged,
}

impl KeptCopy {
    /// Whether [`InputDevices::put_settings_back`] can be asked for.
    #[must_use]
    pub const fn can_put_back(self) -> bool {
        match self {
            Self::PutBack | Self::CutOff => true,
            Self::CutOffUnknown | Self::OthersChanged | Self::Damaged => false,
        }
    }

    /// Whether nothing is changed until the person has answered it. A change is refused exactly then.
    #[must_use]
    pub const fn blocks(self) -> bool {
        match self {
            Self::CutOff | Self::CutOffUnknown | Self::Damaged => true,
            Self::PutBack | Self::OthersChanged => false,
        }
    }

    /// Whether [`InputDevices::keep_settings_as_they_are`] can be asked for: to keep what the mouse holds, or to dismiss
    /// the note that other settings changed.
    #[must_use]
    pub const fn can_keep(self) -> bool {
        match self {
            Self::CutOff | Self::CutOffUnknown | Self::Damaged | Self::OthersChanged => true,
            Self::PutBack => false,
        }
    }

    /// The first words of what the page and `dcx` say of it: those of the mock, scenes `in-settings-kept`.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::PutBack => "Your old settings are saved.",
            Self::CutOff | Self::CutOffUnknown => "Writing was cut off.",
            Self::OthersChanged => "Other settings changed too.",
            Self::Damaged => "The saved copy cannot be read.",
        }
    }

    /// The rest of it. For [`Self::Damaged`] the file follows ([`kept_file`]).
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::PutBack => {
                "They are from before the first change here. Nobody is known to have changed a setting on this mouse."
            }
            Self::CutOff => {
                "The mouse may hold only a part of the settings. It may also be another mouse of the same model as before; keeping it as it is then drops the notice for the other one. You can change settings again once you put the old ones back or keep them as they are."
            }
            Self::CutOffUnknown => {
                "The mouse holds settings that were not written here, so they cannot be put back from here: it may be another mouse than before, or have other firmware now; keeping it as it is then drops the notice for the other one. The old ones stay saved on this computer. You can change settings again once you keep them as they are."
            }
            Self::OthersChanged => {
                "The mouse or another program changed them. Your old settings stay saved on this computer. You can set this one back yourself."
            }
            Self::Damaged => {
                "You can change settings on this mouse again once you set it aside. It is not deleted:"
            }
        }
    }
}

/// What the page and `dcx` say of a mouse that takes all its settings in one block, while no copy of one is kept: the
/// words of the mock, scene `in-settings-first`.
pub const WHOLE_BLOCK_TITLE: &str = "Not tried on a real one.";
/// See [`WHOLE_BLOCK_TITLE`].
pub const WHOLE_BLOCK: &str = "Nobody is known to have changed a setting on this mouse. Each change writes the whole block of its settings; the old block is saved first.";

/// Why a change was taken back that the device was not to store: from then on it may be made by hand only.
pub const STORED_ALL_THE_SAME: &str = dc_protocol::input::unstored::MOVED;

enum Order {
    Listed(Completer<()>),
    Refresh,
    Open(bool),
    /// Another device is followed, or none.
    Follow,
    /// Wake the worker after a preview was cancelled. Never counted as a pending request.
    WakeScreen,
    ReadSettings {
        id: DeviceId,
        done: Completer<()>,
    },
    Set {
        id: DeviceId,
        setting: InputSetting,
        lasts: settings::Lasts,
        done: Completer<WriteOutcome>,
    },
    PutSettingsBack {
        id: DeviceId,
        /// Keep what the mouse holds instead, and send nothing to it.
        keep: bool,
        done: Completer<WriteOutcome>,
    },
    Check {
        id: DeviceId,
        done: Completer<Report>,
    },
    ReadKeys {
        id: DeviceId,
        done: Completer<()>,
    },
    ChooseKeyCopy {
        id: DeviceId,
        choice: KeyCopyChoice,
        done: Completer<()>,
    },
    ChangeKeys {
        id: DeviceId,
        requested: KeyRequest,
        done: Completer<WriteOutcome>,
    },
    ReadMacros {
        id: DeviceId,
        done: Completer<()>,
    },
    Macro {
        id: DeviceId,
        asked: MacroOrder,
        done: Completer<MacroEnd>,
    },
    Trial {
        id: Option<DeviceId>,
        asked: trials::Asked,
        done: Completer<()>,
    },
    More(more::More),
}

/// How the service begins.
struct Begin<'a> {
    /// Whether devices may be opened.
    open: bool,
    dialogs: Dialogs,
    recorded: bool,
    /// The app's data folder, in which one Device Center takes turns with the other from the first question on.
    data_dir: Option<&'a std::path::Path>,
}

/// The identities of the devices that have several interfaces that look alike.
fn twins(here: &[Interface]) -> Vec<Vec<u8>> {
    let alike = |i: &&Interface| here.iter().filter(|o| o.identity == i.identity).count() > 1;
    here.iter()
        .filter(alike)
        .map(|i| i.identity.clone())
        .collect()
}

struct Shared {
    snapshots: Mutex<BTreeMap<DeviceId, InputSnapshot>>,
    /// The devices with a change that is not answered yet.
    changing: Mutex<BTreeSet<DeviceId>>,
    /// Where copies of key maps are kept; `None` until somebody says it.
    backups: Mutex<Option<Backups>>,
    /// The same of the macros that were stored.
    macro_copies: Mutex<Option<MacroCopies>>,
    /// Whether this program has the turn now (`turns.rs`).
    has_turn: Arc<AtomicBool>,
    /// The file that lets one Device Center at a time talk about macros and change keys.
    turns: Mutex<Option<std::path::PathBuf>>,
    trials: Mutex<trials::Table>,
    /// What the threads share about the buttons of mice.
    buttons: Arc<buttons::Board>,
    /// What was sent to devices that never say how they are set, and which can keep what was changed.
    unread: Mutex<BTreeMap<DeviceId, unread::Notes>>,
    key_colours: Mutex<key_colours::Table>,
    extras: Mutex<extras::Table>,
    /// What a device stored although it was not to ([`STORED_ALL_THE_SAME`]): that is changed by hand only while this program runs.
    stored: Mutex<BTreeSet<(DeviceId, InputField)>>,
    /// The device whose page is open.
    followed: Mutex<Option<DeviceId>>,
    /// How many orders wait for the thread.
    waiting: AtomicUsize,
    stop: AtomicBool,
    repaint: Repaint,
}

/// The mice and keyboards of this computer. Dropping it stops the thread and closes every device.
pub struct InputDevices {
    shared: Arc<Shared>,
    orders: Option<Arc<SyncSender<Order>>>,
    thread: Option<JoinHandle<()>>,
    /// The thread that listens to the buttons of mice; `None` until something is wanted of them.
    watch: Mutex<Option<buttons::Watch>>,
    /// Its own way to the devices, until it takes it.
    listener_bus: Mutex<Option<Box<dyn InputBus>>>,
    /// Who has a device on Bluetooth.
    gate: Arc<buttons::Gate>,
}

impl std::fmt::Debug for InputDevices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputDevices").finish_non_exhaustive()
    }
}

fn system() -> Result<Box<dyn InputBus>, ApiError> {
    system_input().map_err(|_| ApiError::NotSupported {
        reason: "the batteries of mice and keyboards on USB are not read on this system",
    })
}

impl InputDevices {
    /// Starts reading the devices of this computer. `key` is the one of [`crate::load_or_create_id_key`];
    /// `repaint` is called on every change. In `data_dir`, the app's data folder, this takes turns with another Device Center
    /// that runs now.
    ///
    /// # Errors
    /// [`ApiError::NotSupported`] on another system, [`ApiError::Startup`] when the thread cannot start.
    pub fn start(
        key: [u8; 32],
        data_dir: Option<&std::path::Path>,
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        Self::start_as(true, key, data_dir, clock, repaint)
    }

    /// As [`Self::start`], but no device is opened until [`Self::open_devices`] allows it. For a program
    /// beside the app (`dcx batteries --passive`).
    ///
    /// # Errors
    /// As [`Self::start`].
    pub fn start_passive(
        key: [u8; 32],
        data_dir: Option<&std::path::Path>,
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        Self::start_as(false, key, data_dir, clock, repaint)
    }

    fn start_as(
        open: bool,
        key: [u8; 32],
        data_dir: Option<&std::path::Path>,
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        let begin = Begin {
            open,
            dialogs: Dialogs::REAL,
            recorded: false,
            data_dir,
        };
        let devices = Self::begin(system()?, key, clock, repaint, &begin)?;
        devices.listen_on(system().ok());
        Ok(devices)
    }

    /// The way the buttons of mice are listened to: one of its own, so that talking with devices does not stop it.
    pub(crate) fn listen_on(&self, bus: Option<Box<dyn InputBus>>) {
        *self
            .listener_bus
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = bus;
    }

    /// As [`Self::start`], on a recording of `dc_transport::input::RecordedInput` (tests and `--replay`).
    /// When its first line is `made-up settings`, the settings are the ones the recording itself describes
    /// (`made_up.rs`), not what a real device was asked. With `no waits` before it or alone, nothing waits for the device.
    ///
    /// # Errors
    /// [`ApiError::InvalidValue`] when it is not a recording, and as [`Self::start`].
    #[cfg(any(test, feature = "testing"))]
    pub fn replay(
        recording: &str,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        let (dialogs, recording) = made_up::dialogs_for(made_up::without_waits(recording));
        let bus = recorded(recording)?;
        let devices = Self::with(Box::new(bus.clone()), key, clock, repaint, true, dialogs)?;
        devices.listen_on(Some(Box::new(bus)));
        Ok(devices)
    }

    /// As [`Self::start_passive`], on a recording.
    ///
    /// # Errors
    /// As [`Self::replay`].
    #[cfg(any(test, feature = "testing"))]
    pub fn replay_passive(
        recording: &str,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        let (dialogs, recording) = made_up::dialogs_for(made_up::without_waits(recording));
        Self::with(
            Box::new(recorded(recording)?),
            key,
            clock,
            repaint,
            false,
            dialogs,
        )
    }

    #[cfg(test)]
    fn on(
        bus: Box<dyn InputBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        open: bool,
    ) -> Result<Self, ApiError> {
        Self::with(bus, key, clock, repaint, open, Dialogs::REAL)
    }

    #[cfg(any(test, feature = "testing"))]
    fn with(
        bus: Box<dyn InputBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        open: bool,
        dialogs: Dialogs,
    ) -> Result<Self, ApiError> {
        let begin = Begin {
            open,
            dialogs,
            recorded: true,
            data_dir: None,
        };
        Self::begin(bus, key, clock, repaint, &begin)
    }

    fn begin(
        bus: Box<dyn InputBus>,
        key: [u8; 32],
        clock: Clock,
        repaint: Repaint,
        begin: &Begin<'_>,
    ) -> Result<Self, ApiError> {
        let shared = Arc::new(Shared {
            snapshots: Mutex::default(),
            changing: Mutex::default(),
            backups: Mutex::default(),
            macro_copies: Mutex::default(),
            has_turn: Arc::default(),
            turns: Mutex::default(),
            trials: Mutex::default(),
            buttons: Arc::default(),
            unread: Mutex::default(),
            key_colours: Mutex::default(),
            extras: Mutex::default(),
            stored: Mutex::default(),
            followed: Mutex::default(),
            waiting: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            repaint,
        });
        if let Some(dir) = begin.data_dir {
            shared.take_turns_in(dir);
        }
        let gate = Arc::new(buttons::Gate::default());
        let bus: Box<dyn InputBus> = Box::new(buttons::Gated {
            bus,
            gate: Arc::clone(&gate),
        });
        let (orders, inbox) = sync_channel(REQUESTS);
        let worker = Worker {
            bus,
            key,
            clock,
            shared: Arc::clone(&shared),
            known: Vec::new(),
            open: begin.open,
            dialogs: begin.dialogs,
            corsair_wake: RefCell::new(WakeGuard::for_service(begin.recorded)),
            changes: BTreeMap::new(),
            follow: None,
            trial: None,
            screens: BTreeMap::new(),
            turn: None,
        };
        #[cfg(any(test, feature = "testing"))]
        let (quick, patient) = (talk::QUICK.get(), talk::PATIENT.get());
        let run = move || {
            #[cfg(any(test, feature = "testing"))]
            {
                talk::QUICK.set(quick);
                talk::PATIENT.set(patient);
            }
            worker.run(&inbox);
        };
        let thread = std::thread::Builder::new()
            .name("input-devices".to_owned())
            .spawn(run)
            .map_err(|e| ApiError::Startup(e.to_string()))?;
        Ok(Self {
            shared,
            orders: Some(Arc::new(orders)),
            thread: Some(thread),
            watch: Mutex::default(),
            listener_bus: Mutex::default(),
            gate,
        })
    }

    /// What is known about every device, in a stable order. Never waits for a device.
    #[must_use]
    pub fn snapshots(&self) -> Vec<InputSnapshot> {
        let mut list: Vec<InputSnapshot> = self
            .shared
            .snapshots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            (&a.peripheral.name, a.peripheral.id).cmp(&(&b.peripheral.name, b.peripheral.id))
        });
        list
    }

    /// The devices as entries of the list of all batteries.
    #[must_use]
    pub fn peripherals(&self) -> Vec<Peripheral> {
        self.snapshots().into_iter().map(|s| s.peripheral).collect()
    }

    /// Answered once every device that was plugged in at the start has been asked.
    #[must_use]
    pub fn listed(&self) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Listed(done));
        ticket
    }

    /// Reads the settings of a device, as when its page is opened. They are then in its snapshot.
    ///
    /// The answer is an error when the device could not be asked; what was read before is then stale.
    /// [`ApiError::NotSupported`]: no settings of this model are known.
    #[must_use]
    pub fn read_settings(&self, id: DeviceId) -> Ticket<()> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::ReadSettings { id, done });
        ticket
    }

    /// Changes a setting. Answered once the device has confirmed it, or has not. Until then its reading is
    /// pending, with the last value the device confirmed. One change at a time: another one for the same device
    /// is answered with [`ApiError::WritePending`], and nothing is sent.
    #[must_use]
    pub fn set(&self, id: DeviceId, setting: InputSetting) -> Ticket<WriteOutcome> {
        self.set_that_lasts(id, setting, settings::Lasts::Usual)
    }

    /// The same in the form that the device does not store, so that it is gone when the device loses power: for a game, or for the
    /// program in front, which may ask for it many times a day. [`ApiError::Refused`] for what is not known to have such a form
    /// ([`InputSettings::unstored`]). A device that stored it all the same gets its old value again; then the answer is
    /// [`ApiError::Refused`] with [`STORED_ALL_THE_SAME`].
    #[must_use]
    pub fn set_for_now(&self, id: DeviceId, setting: InputSetting) -> Ticket<WriteOutcome> {
        self.set_that_lasts(id, setting, settings::Lasts::UntilNoPower)
    }

    fn set_that_lasts(
        &self,
        id: DeviceId,
        setting: InputSetting,
        lasts: settings::Lasts,
    ) -> Ticket<WriteOutcome> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Set {
            id,
            setting,
            lasts,
            done,
        });
        ticket
    }

    /// Writes the settings of a mouse that takes them in one block as they were before the first change
    /// ([`InputSettings::kept_copy`]). Only while the mouse holds what was written here.
    #[must_use]
    pub fn put_settings_back(&self, id: DeviceId) -> Ticket<WriteOutcome> {
        self.order_kept(id, false)
    }

    /// The person keeps what such a mouse holds now, after a write was cut off or its copy cannot be read
    /// ([`KeptCopy::can_keep`]). The copy is moved aside, not deleted, and nothing is sent to the mouse.
    #[must_use]
    pub fn keep_settings_as_they_are(&self, id: DeviceId) -> Ticket<WriteOutcome> {
        self.order_kept(id, true)
    }

    fn order_kept(&self, id: DeviceId, keep: bool) -> Ticket<WriteOutcome> {
        if !self.shared.changing().insert(id) {
            return Ticket::ready(Err(ApiError::WritePending));
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::PutSettingsBack { id, keep, done });
        ticket
    }

    /// Checks a device ("Check my device", see [`crate::check`]): whether it is plugged in, may be opened and
    /// answers, each setting, and what came of the last change that was asked for here. It changes nothing.
    /// A device this app cannot control gets a report too.
    #[must_use]
    pub fn check(&self, id: DeviceId) -> Ticket<Report> {
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::Check { id, done });
        ticket
    }

    /// Asks every device again now.
    pub fn refresh(&self) {
        self.order(Order::Refresh);
    }

    /// Allows opening devices, or takes it back.
    pub fn open_devices(&self, allowed: bool) {
        self.order(Order::Open(allowed));
    }

    fn order(&self, order: Order) {
        let Some(orders) = &self.orders else { return };
        self.shared.waiting.fetch_add(1, Ordering::Relaxed);
        let Err(failed) = orders.try_send(order) else {
            return;
        };
        self.shared.waiting.fetch_sub(1, Ordering::Relaxed);
        let TrySendError::Full(order) = failed else {
            return;
        };
        match order {
            // A full queue has a look at every device in it already.
            Order::Listed(_)
            | Order::Refresh
            | Order::Open(_)
            | Order::Follow
            | Order::WakeScreen => {}
            Order::ReadSettings { done, .. }
            | Order::ReadKeys { done, .. }
            | Order::ReadMacros { done, .. }
            | Order::ChooseKeyCopy { done, .. } => {
                done.complete(Err(ApiError::TooManyRequests));
            }
            Order::Check { done, .. } => done.complete(Err(ApiError::TooManyRequests)),
            Order::Set { id, done, .. }
            | Order::PutSettingsBack { id, done, .. }
            | Order::ChangeKeys { id, done, .. } => {
                self.shared.changing().remove(&id);
                done.complete(Err(ApiError::TooManyRequests));
            }
            Order::Macro { id, done, .. } => {
                self.shared.changing().remove(&id);
                done.complete(Err(ApiError::TooManyRequests));
            }
            Order::More(more) => more.refuse(&self.shared),
            Order::Trial { id, done, .. } => {
                if let Some(id) = id {
                    self.shared.changing().remove(&id);
                }
                done.complete(Err(ApiError::TooManyRequests));
            }
        }
    }
}

impl Drop for InputDevices {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            // Not longer than `SLICE` and one report; with a trial, until its old value is back; with a change of several keys, until
            // the report that stores it, a second or two. A screen release may wait up to ten seconds for another client.
            let _ = thread.join();
        }
        // After the other thread, so that a device on Bluetooth is free: it gives every button back.
        let watch = self.watch.get_mut().unwrap_or_else(PoisonError::into_inner);
        drop(watch.take());
    }
}

#[cfg(any(test, feature = "testing"))]
fn recorded(recording: &str) -> Result<dc_transport::input::RecordedInput, ApiError> {
    let bus = dc_transport::input::RecordedInput::parse(recording).map_err(|e| {
        tracing::warn!(error = %e, "not a recording of a mouse or keyboard");
        ApiError::InvalidValue {
            what: "mouse or keyboard recording",
        }
    })?;
    Ok(bus)
}

/// An interface and what the worker keeps about it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of what is plugged in"
)]
struct Known {
    interface: Interface,
    plugged: bool,
    next: Option<Instant>,
    snapshots: BTreeMap<u8, InputSnapshot>,
    /// The slot of the entry that stands for an interface that was never heard from.
    stand_in: Option<u8>,
    /// Entries that are not listed any more.
    withdrawn: Vec<DeviceId>,
    /// Its cable or receiver came or went a moment ago, so what it says may change once more.
    settling: bool,
    /// What its devices last said of their settings, by slot.
    read: BTreeMap<u8, Read>,
    /// The same of their keys.
    /// The device has another interface that looks the same.
    twins: bool,
    keys_read: BTreeMap<u8, KeysRead>,
    /// Notes of what was not stored that could not be written to disk, by slot and profile ([`backups::Unstored`]).
    unstored: BTreeMap<(u8, u8), backups::Unstored>,
    /// The profile each used when everything was last read, or when it was last looked at (`live.rs`).
    in_use: BTreeMap<u8, u8>,
    /// The macros that were begun since it was plugged in, and while its mouse was on: nothing else tells the mouse from
    /// another of its model.
    cut_off: BTreeSet<MacroId>,
    /// The handle that was open when the first of those was cut off. It dies when the mouse is unplugged, also when it is
    /// back before anybody looked: only what still answers by it is the same mouse.
    held: Option<Box<dyn InputLink>>,
    /// A driver of the system reads the batteries here.
    system_battery: bool,
    /// Which devices the system has here, where it says for certain.
    behind: Option<Vec<Behind>>,
}

/// A device that the system has behind an interface, with ids in place of what they are made from.
#[derive(PartialEq, Eq)]
struct Behind {
    slot: Option<u8>,
    identity: DeviceId,
    entries: Vec<SystemEntryIds>,
}

impl Known {
    fn unplug(&mut self, shared: &Shared, clock: &Clock) {
        self.plugged = false;
        shared.forget_sent(self);
        shared.forget_extras(self);
        shared.forget_key_colours(self);
        self.leave(&InputState::Unplugged, clock);
        shared.publish(self);
    }
}

struct Worker {
    bus: Box<dyn InputBus>,
    key: [u8; 32],
    clock: Clock,
    shared: Arc<Shared>,
    known: Vec<Known>,
    open: bool,
    dialogs: Dialogs,
    corsair_wake: RefCell<WakeGuard>,
    /// The last change asked of each device, for [`InputDevices::check`].
    changes: BTreeMap<DeviceId, ChangeNote>,
    follow: Option<Follow>,
    /// The trial that waits for the person.
    trial: Option<trials::Going>,
    screens: BTreeMap<DeviceId, screen::Running>,
    /// The turn that the order that is done now holds, for a device that needs one (`turns.rs`).
    turn: Option<turns::Turn>,
}

impl Worker {
    fn run(mut self, inbox: &Receiver<Order>) {
        loop {
            self.corsair_wake.get_mut().observe();
            self.end_screens(false);
            self.end_late_trial();
            self.rescan();
            self.ask_due(false);
            let rest = if self.open { RESCAN } else { POLL_OFF };
            // A test that needs no waits says itself when to look.
            #[cfg(any(test, feature = "testing"))]
            let rest = if talk::QUICK.get() {
                Duration::from_mins(60)
            } else {
                rest
            };
            let until = Instant::now().checked_add(rest);
            loop {
                if self.shared.stop.load(Ordering::Relaxed) {
                    return self.finish();
                }
                self.end_screens(false);
                self.end_late_trial();
                let left = until.map_or(rest, |u| u.saturating_duration_since(Instant::now()));
                let left = self.trial_left().map_or(left, |trial| trial.min(left));
                let wait = self.look_in().map_or(left, |look| look.min(left));
                let screen = self.screen_left().filter(|t| *t < wait);
                let wait = screen.unwrap_or(wait);
                match inbox.recv_timeout(wait) {
                    Ok(Order::WakeScreen) => {}
                    Ok(order) => {
                        self.shared.waiting.fetch_sub(1, Ordering::Relaxed);
                        let look_again = self.serve(order);
                        self.turn = None;
                        if look_again {
                            break;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) if screen.is_some() => {}
                    // The batteries come before a look at the open page.
                    Err(RecvTimeoutError::Timeout) if wait == left => break,
                    Err(RecvTimeoutError::Timeout) => {
                        let ask_batteries = self.look();
                        self.turn = None;
                        if ask_batteries {
                            break;
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return self.finish(),
                }
            }
        }
    }

    fn finish(&mut self) {
        self.end_screens(true);
        self.end_trial();
    }

    /// Does one order. Whether to look at what is plugged in and at the batteries now.
    fn serve(&mut self, order: Order) -> bool {
        match order {
            Order::Listed(done) => done.complete(Ok(())),
            Order::Refresh => {
                self.rescan();
                self.ask_due(true);
            }
            Order::Open(open) => {
                if self.open != open {
                    if !open {
                        self.end_screens(true);
                    }
                    self.open = open;
                    self.rescan();
                    self.ask_due(true);
                }
                return true;
            }
            Order::Follow => self.follow_page(),
            Order::WakeScreen => {}
            Order::ReadSettings { id, done } => {
                let read = self.read_settings(id);
                if read.is_ok() {
                    self.was_read(id, false);
                }
                done.complete(read);
            }
            Order::PutSettingsBack { id, keep, done } => {
                let outcome = self.put_back_block(id, keep);
                // Before the answer, which may bring the next change at once.
                self.shared.changing().remove(&id);
                done.complete(outcome);
            }
            Order::Set {
                id,
                setting,
                lasts,
                done,
            } => {
                let outcome = self.set(id, &setting, lasts);
                // Refused can mean that another profile is in use.
                let refused = matches!(outcome, Err(ApiError::Refused { .. }));
                if setting.field() == InputField::Profile || refused {
                    self.profile_was_set(id);
                }
                // Before the answer, which may bring the next change at once.
                self.shared.changing().remove(&id);
                done.complete(outcome);
            }
            Order::Check { id, done } => {
                let report = self.check(id);
                done.complete(Ok(report));
            }
            Order::ReadKeys { id, done } => {
                let read = self.read_keys(id);
                if read.is_ok() {
                    self.was_read(id, true);
                }
                done.complete(read);
            }
            Order::ChooseKeyCopy { id, choice, done } => {
                done.complete(self.choose_key_copy(id, choice));
            }
            Order::ChangeKeys {
                id,
                requested,
                done,
            } => {
                let outcome = self.change_keys(id, requested);
                self.shared.changing().remove(&id);
                done.complete(outcome);
                self.macros_again(id);
            }
            Order::ReadMacros { id, done } => done.complete(self.read_macros(id)),
            Order::Macro { id, asked, done } => {
                let end = self.change_macros(id, asked);
                self.shared.changing().remove(&id);
                done.complete(end);
                self.macros_again(id);
            }
            Order::Trial { id, asked, done } => done.complete(self.serve_trial(id, asked)),
            Order::More(more) => self.serve_more(more),
        }
        false
    }

    /// Reads which devices are plugged in.
    fn rescan(&mut self) {
        let here = match self.bus.interfaces() {
            Ok(here) => here,
            Err(error) => {
                tracing::warn!(%error, "the mice and keyboards could not be listed");
                return;
            }
        };
        let twins = twins(&here);
        let mut changed = Vec::new();
        for known in &mut self.known {
            if known.plugged && !here.iter().any(|i| i.identity == known.interface.identity) {
                known.unplug(&self.shared, &self.clock);
                changed.push(known.interface.model);
            }
        }
        for interface in here {
            let same = |k: &&mut Known| k.interface.identity == interface.identity;
            if let Some(known) = self.known.iter_mut().find(same) {
                if !known.plugged || known.interface != interface {
                    changed.push(interface.model);
                    known.settings_are_old(self.clock.now());
                    known.lose_touch();
                    known.interface = interface;
                    known.plugged = true;
                    known.next = None;
                }
            } else {
                changed.push(interface.model);
                self.forget_moved(interface.ids);
                self.known.push(Known {
                    interface,
                    plugged: true,
                    next: None,
                    snapshots: BTreeMap::new(),
                    stand_in: None,
                    withdrawn: Vec::new(),
                    settling: false,
                    read: BTreeMap::new(),
                    keys_read: BTreeMap::new(),
                    unstored: BTreeMap::new(),
                    in_use: BTreeMap::new(),
                    cut_off: BTreeSet::new(),
                    held: None,
                    system_battery: false,
                    behind: None,
                    twins: false,
                });
            }
        }
        for known in &mut self.known {
            known.twins = twins.contains(&known.interface.identity);
        }
        // A cable that comes or goes changes what the receiver of the same mouse says, and the reverse.
        let other_way = |k: &Known, model: &Model| {
            let ours = k.interface.model;
            // It leaves its receiver when it connects by Bluetooth, and the receiver does not say its model.
            let left = ours.family == Family::Logitech
                && ours.plug == Plug::Receiver
                && model.family == Family::Logitech
                && model.plug == Plug::Bluetooth;
            left || ((ours.maker, ours.name) == (model.maker, model.name)
                && ours.plug != model.plug)
        };
        for known in &mut self.known {
            if changed.iter().any(|model| other_way(known, model)) {
                known.next = None;
                known.settling = true;
            }
        }
        for known in self.known.iter_mut().filter(|k| k.plugged) {
            known.see_behind(&*self.bus, &self.key);
        }
    }

    /// One with these ids is new at a USB port: if another was unplugged before, this is that one, moved.
    fn forget_moved(&mut self, ids: (u16, u16)) {
        let moved = |k: &Known| !k.plugged && k.interface.ids == ids;
        if let Some(at) = self.known.iter().position(moved) {
            let mut old = self.known.remove(at);
            let entries = std::mem::take(&mut old.snapshots);
            old.withdrawn
                .extend(entries.into_values().map(|s| s.peripheral.id));
            self.shared.publish(&mut old);
        }
    }

    /// Asks the devices whose time has come, or every one.
    fn ask_due(&mut self, all: bool) {
        // Another Device Center is waited for once, not by each keyboard.
        let mut busy: Option<ApiError> = None;
        for known in self.known.iter_mut().filter(|k| k.plugged) {
            if self.shared.stop.load(Ordering::Relaxed) {
                return;
            }
            let now = Instant::now();
            if !self.open {
                known.system_battery = self.bus.system_has_battery(&known.interface);
                known.not_opened(&self.key, &self.clock);
                known.next = None;
            } else if all || known.next.is_none_or(|next| next <= now) {
                let model = known.interface.model;
                let turn = match busy.take() {
                    Some(error) if turns::needs_a_turn(model) => Err(error),
                    still => {
                        busy = still;
                        self.shared.turn_to_ask(model)
                    }
                };
                let _turn = match turn {
                    Ok(turn) => turn,
                    Err(error) => {
                        known.not_asked(&error, &self.key, &self.clock);
                        self.shared.publish(known);
                        busy = Some(error);
                        continue;
                    }
                };
                known.ask_battery(&*self.bus, &self.key, &self.clock, &self.shared.stop);
            }
            self.shared.publish(known);
        }
    }
}

impl Shared {
    /// Which mice are on, for the thread that listens to their buttons.
    fn note_places(&self, known: &Known) {
        let model = known.interface.model;
        if model.family != dc_protocol::input::Family::Logitech {
            return;
        }
        let mut places = self
            .buttons
            .places
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // A mouse that gave no answer once is still there, and so is what it was told: only one whose interface is
        // gone, or that is not behind it any more, is forgotten.
        places.retain(|id, p| {
            p.interface != known.interface
                || known.plugged && known.snapshots.values().any(|s| s.peripheral.id == *id)
        });
        for (slot, snapshot) in &known.snapshots {
            // Never a keyboard.
            let mouse = snapshot.peripheral.kind == crate::peripherals::Kind::Mouse;
            if known.plugged && mouse && snapshot.state == InputState::On {
                let place = buttons::Place {
                    interface: known.interface.clone(),
                    slot: *slot,
                };
                places.insert(snapshot.peripheral.id, place);
            }
        }
    }

    fn changing(&self) -> MutexGuard<'_, BTreeSet<DeviceId>> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Publishes what is known about an interface, and wakes the front end if that is news.
    fn publish(&self, known: &mut Known) {
        let mut all = self
            .snapshots
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut news = false;
        for id in known.withdrawn.drain(..) {
            news |= all.remove(&id).is_some();
        }
        let model = known.interface.model;
        self.note_places(known);
        for snapshot in known.snapshots.values_mut() {
            let name = snapshot.peripheral.name.as_deref().unwrap_or_default();
            snapshot.known_lit = dc_protocol::input::settings::is_lit(model, name);
            let old = all.insert(snapshot.peripheral.id, snapshot.clone());
            news |= old.as_ref() != Some(&*snapshot);
        }
        drop(all);
        if news {
            (self.repaint)();
        }
    }
}

#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_analog;
#[cfg(test)]
mod tests_apex;
#[cfg(test)]
mod tests_asus;
#[cfg(test)]
mod tests_atk;
#[cfg(test)]
mod tests_aula;
#[cfg(test)]
mod tests_corsair;
#[cfg(test)]
mod tests_depth;
#[cfg(test)]
mod tests_extras;
#[cfg(test)]
mod tests_hall;
#[cfg(test)]
mod tests_huntsman;
#[cfg(test)]
mod tests_jobs;
#[cfg(test)]
mod tests_kept;
#[cfg(test)]
mod tests_key_colours;
#[cfg(test)]
mod tests_keys;
#[cfg(test)]
mod tests_lamzu;
#[cfg(test)]
mod tests_leaving;
#[cfg(test)]
mod tests_let_go;
#[cfg(test)]
mod tests_live;
#[cfg(test)]
mod tests_logitech;
#[cfg(test)]
mod tests_macros;
#[cfg(test)]
mod tests_mchose;
#[cfg(test)]
mod tests_mchose_he;
#[cfg(test)]
mod tests_one_colour;
#[cfg(all(test, feature = "desktop"))]
mod tests_one_entry;
#[cfg(test)]
mod tests_rapoo;
#[cfg(test)]
mod tests_razer;
#[cfg(test)]
mod tests_ready;
#[cfg(test)]
mod tests_scenes;
#[cfg(test)]
mod tests_screen;
#[cfg(test)]
mod tests_settings;
#[cfg(test)]
mod tests_trials;
#[cfg(test)]
mod tests_unread;
#[cfg(test)]
mod tests_via;
#[cfg(test)]
mod tests_walk;
#[cfg(test)]
mod tests_wooting;
