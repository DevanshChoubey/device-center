//! The mice and keyboards on USB, as the app holds them.
//!
//! `dc_api::input_devices` finds, reads and changes them on a thread of its own; this type keeps the last
//! list it gave, one change in flight per device, and how the last one ended. The settings of the device
//! whose page is open are read when it opens, when the device is back, and once a minute; between those the
//! service follows what is changed on the device itself, while somebody looks at the page. Nothing here
//! waits: `InputHub::tick` looks at what is there. A change shows as made only when the device's reading
//! says so (rule A5).
//!
//! `dc_api::connected_inputs` lists every mouse and keyboard that is connected, also one that Device Center
//! cannot control yet. Those are kept beside the others, so that each device is shown once ([`InputHub::each`]).

mod extras;
mod key_colours;
mod macros;
mod screen;
mod told_lights;
mod trials;
mod unread;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use dc_api::check::Report;
use dc_api::connected_inputs::{ConnectedInput, ConnectedInputs, InputList};
use dc_api::input_devices::buttons::{ButtonPressed, ButtonsState, Wanted};
use dc_api::input_devices::picture::{self, Picture, PictureError};
use dc_api::input_devices::{
    self, Extras, InputDevices, InputSetting, InputSnapshot, InputState, KeyColours, KeyCopyChoice,
    KeyPosition, KeyRequest, KeyWrite, Lights, Macro, MacroEnd, MacroId, Opened, Painted, Sending,
    SentNote, Trial, TrialView, Trials,
};
use dc_api::peripherals::Peripheral;
use dc_api::{ApiError, Repaint, WriteOutcome};
use dc_core::{Clock, DeviceId, Reading, Timestamp, WriteState};

use crate::input_macros::{MacroDesk, MacroState};
use crate::view::input::extras::ExtraAsk;
use crate::view::input::key_colours::PaintAsk;
use crate::view::input::{Ask, KeyAsks, Shown, profile_is_unread, put_back};

pub(crate) use screen::ScreenState;
pub use screen::{ScreenIntent, ScreenTask};

/// How often the settings are read again while their page is open: the device's own buttons change them too.
const READ_AGAIN: Duration = Duration::from_mins(1);
/// How long the keys are read before the page says so.
const A_MOMENT: Duration = Duration::from_millis(200);

/// The answer to a request, once there is one. It is asked every frame and never waits.
pub type Answer<T> = Box<dyn Fn() -> Option<Result<T, ApiError>> + Send>;

/// What the app needs of the service: [`InputDevices`], or a fake one in a test.
pub trait InputService: Send {
    /// What is known about every device.
    fn snapshots(&self) -> Vec<InputSnapshot>;
    /// Every mouse and keyboard that is connected, also one that is only listed; none while that is not known.
    /// `system` is the system's list of batteries.
    fn connected(&self, system: &[Peripheral]) -> Vec<ConnectedInput>;
    /// Reads the settings of a device.
    fn read(&self, id: DeviceId) -> Answer<()>;
    /// Changes a setting of a device.
    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome>;
    /// Writes back the settings a mouse had before ([`InputDevices::put_settings_back`]).
    fn put_settings_back(&self, _id: DeviceId) -> Answer<WriteOutcome> {
        let reason = "there is nothing to put back";
        Box::new(move || Some(Err(ApiError::Refused { reason })))
    }
    /// Keeps what such a mouse holds now ([`InputDevices::keep_settings_as_they_are`]).
    fn keep_settings(&self, _id: DeviceId) -> Answer<WriteOutcome> {
        let reason = "there is nothing to decide";
        Box::new(move || Some(Err(ApiError::Refused { reason })))
    }
    /// The same in the form that the device does not store, for a game or for the program in front. Never [`Self::set`] in its place:
    /// that may store it.
    fn set_for_now(&self, _id: DeviceId, _setting: InputSetting) -> Answer<WriteOutcome> {
        let reason = "it is changed by hand only";
        Box::new(move || Some(Err(ApiError::Refused { reason })))
    }
    /// Reads what the keys of a device do.
    fn read_keys(&self, id: DeviceId) -> Answer<()>;
    /// Changes what a key does, or puts every key back.
    fn set_keys(&self, id: DeviceId, requested: KeyRequest) -> Answer<WriteOutcome>;
    /// Reads which macros a mouse stores.
    fn read_macros(&self, id: DeviceId) -> Answer<()>;
    /// Stores a macro in a mouse and gives it to a button.
    fn store_macro(
        &self,
        id: DeviceId,
        to: KeyPosition,
        name: &str,
        new: Macro,
    ) -> Answer<MacroEnd>;
    /// Gives a button a macro that is in the mouse.
    fn give_macro(&self, id: DeviceId, to: KeyPosition, given: MacroId) -> Answer<MacroEnd>;
    /// Deletes a macro of this app from the mouse, once the person has confirmed it.
    fn delete_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd>;
    /// Takes a macro from the list that is not in the mouse. Nothing is sent, and its copy stays.
    fn hide_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd>;
    /// Whose page somebody looks at now: what is changed on that device itself is to show by itself.
    fn follow(&self, _id: Option<DeviceId>) {}
    /// Which buttons of mice are to report to the app.
    fn watch_buttons(&self, _wanted: Wanted) {}
    /// Has a mouse name its buttons.
    fn list_buttons(&self, _id: DeviceId) {}
    /// What the mice said of their buttons.
    fn button_states(&self) -> BTreeMap<DeviceId, ButtonsState> {
        BTreeMap::new()
    }
    /// The buttons that were used.
    fn button_presses(&self) -> Vec<ButtonPressed> {
        Vec::new()
    }
    /// Says which copy of what its keys did is the original. Nothing is sent to the device.
    fn choose_copy(&self, id: DeviceId, choice: KeyCopyChoice) -> Answer<()>;
    /// Checks which step between this computer and a device fails.
    fn check(&self, id: DeviceId) -> Answer<Report>;
    /// What can be tried on a device, and what a trial opened there.
    fn trials(&self, _id: DeviceId) -> Trials {
        Trials::default()
    }
    /// The trial that runs, how the last one ended, or one that was cut off.
    fn trial(&self) -> Option<TrialView> {
        None
    }
    /// What a device has of the settings of a kind of their own.
    fn extras(&self, _id: DeviceId) -> Option<Extras> {
        None
    }
    /// Asks a device for them.
    fn read_extras(&self, _id: DeviceId) -> Answer<()> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
    /// Changes one of them, or puts its original back.
    fn ask_extra(&self, _id: DeviceId, _ask: ExtraAsk) -> Answer<WriteOutcome> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
    /// What a keyboard said of the colours of its keys.
    fn key_colours(&self, _id: DeviceId) -> Option<KeyColours> {
        None
    }
    /// Asks a keyboard for them.
    fn read_key_colours(&self, _id: DeviceId) -> Answer<()> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
    /// Changes them, or the effect that shows them.
    fn paint(&self, _id: DeviceId, _ask: PaintAsk) -> Answer<Painted> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
    /// Sends a device to the computer at this place.
    fn send_to_computer(&self, _id: DeviceId, _to: u8) -> Answer<()> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
    /// What was sent last to a device that never says how it is set.
    fn last_sent(&self, _id: DeviceId) -> Option<SentNote> {
        None
    }
    /// Whether a device can be told to keep what it has now.
    fn can_keep(&self, _id: DeviceId) -> bool {
        false
    }
    /// Sends something that nothing can confirm, once.
    fn send_unread(&self, _id: DeviceId, _what: Sending) -> Answer<SentNote> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
    /// Tells a keyboard what its lights show, which it never says itself. The answer is when that went out.
    fn tell_lights(&self, _id: DeviceId, _lights: Lights) -> Answer<Timestamp> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
    /// Reads a picture locally, without contacting the keyboard.
    fn load_picture(
        &self,
        loader: &picture::Loader,
        path: PathBuf,
        repaint: Repaint,
    ) -> Answer<Result<Picture, PictureError>> {
        let ticket = loader.load_file(path, repaint);
        Box::new(move || ticket.poll())
    }
    /// Sends just the picture the user previewed, until cancelled or the timer expires.
    fn send_picture(&self, _id: DeviceId, _picture: Picture) -> Option<ScreenTask> {
        None
    }
    /// Requests the keyboard's own screen, even when the app has just started.
    fn release_screen(&self, _id: DeviceId) -> Answer<()> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
    /// Asks for a step of a trial.
    fn ask_trial(&self, _asked: TrialAsk) -> Answer<()> {
        Box::new(|| Some(Err(ApiError::NotConnected)))
    }
}

/// A step of a trial, as the service takes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialAsk {
    /// Start it with this value.
    Start(DeviceId, Trial, u8),
    /// Whether it worked.
    Answer(bool),
    /// Put the old value back that is not back yet.
    PutBack,
    /// Forget it.
    Leave,
    /// Close again what a trial opened.
    Close(Opened),
}

/// The two services of dc-api together.
struct Services {
    devices: InputDevices,
    /// `None` where this system's list cannot be read.
    connected: Option<ConnectedInputs>,
}

/// Whether the keys do what was asked, stored or not: they were read.
fn does_it(answer: &Result<WriteOutcome, ApiError>) -> bool {
    matches!(
        answer,
        Ok(WriteOutcome::Confirmed | WriteOutcome::NotStored)
    )
}

impl Services {
    /// The copies of what keys did are kept in `data_dir`; without it no key is changed.
    fn start(
        key: [u8; 32],
        data_dir: Option<&Path>,
        clock: Clock,
        repaint: Repaint,
    ) -> Result<Self, ApiError> {
        let connected = match ConnectedInputs::start(key, repaint.clone()) {
            Ok(connected) => Some(connected),
            Err(ApiError::NotSupported { .. }) => None,
            Err(error) => {
                tracing::warn!(%error, "the connected mice and keyboards are not listed");
                None
            }
        };
        let devices = InputDevices::start(key, data_dir, clock, repaint)?;
        devices.guard_buttons_with(vec![crate::args::GIVE_BACK_BUTTONS.to_owned()]);
        if let Some(dir) = data_dir {
            devices.keep_backups_in(dir);
            // The app takes buttons and gives them back; `dcx` does not.
            devices.own_buttons(dir);
        }
        Ok(Self { devices, connected })
    }
}

impl InputService for Services {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.devices.snapshots()
    }

    fn watch_buttons(&self, wanted: Wanted) {
        self.devices.watch_buttons(wanted);
    }

    fn list_buttons(&self, id: DeviceId) {
        self.devices.list_buttons(id);
    }

    fn button_states(&self) -> BTreeMap<DeviceId, ButtonsState> {
        self.devices.button_states()
    }

    fn button_presses(&self) -> Vec<ButtonPressed> {
        self.devices.take_button_presses()
    }

    fn connected(&self, system: &[Peripheral]) -> Vec<ConnectedInput> {
        let list = self.connected.as_ref();
        match list.map(|c| c.list(&self.devices.snapshots(), system)) {
            Some(InputList::Listed(devices)) => devices,
            // Nothing is known of what is connected; the devices that are read are shown all the same.
            Some(InputList::NotReadYet | InputList::Failed(_)) | None => Vec::new(),
        }
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        InputService::read(&self.devices, id)
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        InputService::set(&self.devices, id, setting)
    }

    fn set_for_now(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        InputService::set_for_now(&self.devices, id, setting)
    }

    fn put_settings_back(&self, id: DeviceId) -> Answer<WriteOutcome> {
        InputService::put_settings_back(&self.devices, id)
    }

    fn keep_settings(&self, id: DeviceId) -> Answer<WriteOutcome> {
        InputService::keep_settings(&self.devices, id)
    }

    fn read_keys(&self, id: DeviceId) -> Answer<()> {
        InputService::read_keys(&self.devices, id)
    }

    fn set_keys(&self, id: DeviceId, requested: KeyRequest) -> Answer<WriteOutcome> {
        InputService::set_keys(&self.devices, id, requested)
    }

    fn read_macros(&self, id: DeviceId) -> Answer<()> {
        InputService::read_macros(&self.devices, id)
    }

    fn store_macro(
        &self,
        id: DeviceId,
        to: KeyPosition,
        name: &str,
        new: Macro,
    ) -> Answer<MacroEnd> {
        InputService::store_macro(&self.devices, id, to, name, new)
    }

    fn give_macro(&self, id: DeviceId, to: KeyPosition, given: MacroId) -> Answer<MacroEnd> {
        InputService::give_macro(&self.devices, id, to, given)
    }

    fn delete_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        InputService::delete_macro(&self.devices, id, which)
    }

    fn hide_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        InputService::hide_macro(&self.devices, id, which)
    }

    fn follow(&self, id: Option<DeviceId>) {
        self.devices.follow(id);
    }

    fn choose_copy(&self, id: DeviceId, choice: KeyCopyChoice) -> Answer<()> {
        InputService::choose_copy(&self.devices, id, choice)
    }

    fn check(&self, id: DeviceId) -> Answer<Report> {
        InputService::check(&self.devices, id)
    }

    fn trials(&self, id: DeviceId) -> Trials {
        self.devices.trials(id)
    }

    fn trial(&self) -> Option<TrialView> {
        self.devices.trial()
    }

    fn ask_trial(&self, asked: TrialAsk) -> Answer<()> {
        InputService::ask_trial(&self.devices, asked)
    }

    fn extras(&self, id: DeviceId) -> Option<Extras> {
        self.devices.extras(id)
    }

    fn read_extras(&self, id: DeviceId) -> Answer<()> {
        InputService::read_extras(&self.devices, id)
    }

    fn ask_extra(&self, id: DeviceId, ask: ExtraAsk) -> Answer<WriteOutcome> {
        InputService::ask_extra(&self.devices, id, ask)
    }

    fn key_colours(&self, id: DeviceId) -> Option<KeyColours> {
        self.devices.key_colours(id)
    }

    fn read_key_colours(&self, id: DeviceId) -> Answer<()> {
        InputService::read_key_colours(&self.devices, id)
    }

    fn paint(&self, id: DeviceId, ask: PaintAsk) -> Answer<Painted> {
        InputService::paint(&self.devices, id, ask)
    }

    fn send_to_computer(&self, id: DeviceId, to: u8) -> Answer<()> {
        InputService::send_to_computer(&self.devices, id, to)
    }

    fn last_sent(&self, id: DeviceId) -> Option<SentNote> {
        self.devices.last_sent(id)
    }

    fn can_keep(&self, id: DeviceId) -> bool {
        self.devices.can_keep(id)
    }

    fn send_unread(&self, id: DeviceId, what: Sending) -> Answer<SentNote> {
        InputService::send_unread(&self.devices, id, what)
    }

    fn tell_lights(&self, id: DeviceId, lights: Lights) -> Answer<Timestamp> {
        InputService::tell_lights(&self.devices, id, lights)
    }

    fn send_picture(&self, id: DeviceId, picture: Picture) -> Option<ScreenTask> {
        InputService::send_picture(&self.devices, id, picture)
    }

    fn release_screen(&self, id: DeviceId) -> Answer<()> {
        InputService::release_screen(&self.devices, id)
    }
}

impl InputService for InputDevices {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.snapshots()
    }

    fn connected(&self, _system: &[Peripheral]) -> Vec<ConnectedInput> {
        Vec::new()
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        let ticket = self.read_settings(id);
        Box::new(move || ticket.poll())
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        let ticket = InputDevices::set(self, id, setting);
        Box::new(move || ticket.poll())
    }

    fn set_for_now(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        let ticket = InputDevices::set_for_now(self, id, setting);
        Box::new(move || ticket.poll())
    }

    fn put_settings_back(&self, id: DeviceId) -> Answer<WriteOutcome> {
        let ticket = InputDevices::put_settings_back(self, id);
        Box::new(move || ticket.poll())
    }

    fn keep_settings(&self, id: DeviceId) -> Answer<WriteOutcome> {
        let ticket = InputDevices::keep_settings_as_they_are(self, id);
        Box::new(move || ticket.poll())
    }

    fn read_keys(&self, id: DeviceId) -> Answer<()> {
        let ticket = InputDevices::read_keys(self, id);
        Box::new(move || ticket.poll())
    }

    fn set_keys(&self, id: DeviceId, requested: KeyRequest) -> Answer<WriteOutcome> {
        let ticket = match requested {
            KeyRequest::One(position, change) => self.set_key(id, position, change),
            KeyRequest::Depth(position, change) => self.set_depth(id, position, change),
            KeyRequest::Depths(keys, change) => self.set_depths(id, keys, change),
            KeyRequest::Job(position, change) => self.set_job(id, position, change),
            KeyRequest::Deeper(position, change) => self.set_deeper(id, position, change),
            KeyRequest::PutAllBack => self.restore_keys(id),
            KeyRequest::Keep => self.keep_keys(id),
            KeyRequest::Profile(at) => self.use_key_profile(id, at),
            KeyRequest::Ready(set) => self.use_ready_set(id, set),
            KeyRequest::Unready => self.leave_ready_set(id),
            // A macro is given with `give_macro`, which reads it back first.
            KeyRequest::Macro(_) => {
                return Box::new(|| Some(Err(ApiError::InvalidValue { what: "key" })));
            }
        };
        Box::new(move || ticket.poll())
    }

    fn read_macros(&self, id: DeviceId) -> Answer<()> {
        let ticket = InputDevices::read_macros(self, id);
        Box::new(move || ticket.poll())
    }

    fn store_macro(
        &self,
        id: DeviceId,
        to: KeyPosition,
        name: &str,
        new: Macro,
    ) -> Answer<MacroEnd> {
        let ticket = InputDevices::store_macro(self, id, to, name, new);
        Box::new(move || ticket.poll())
    }

    fn give_macro(&self, id: DeviceId, to: KeyPosition, given: MacroId) -> Answer<MacroEnd> {
        let ticket = InputDevices::give_macro(self, id, to, given);
        Box::new(move || ticket.poll())
    }

    fn delete_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        let ticket = InputDevices::delete_macro(self, id, which);
        Box::new(move || ticket.poll())
    }

    fn hide_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        let ticket = InputDevices::hide_macro(self, id, which);
        Box::new(move || ticket.poll())
    }

    fn follow(&self, id: Option<DeviceId>) {
        InputDevices::follow(self, id);
    }

    fn choose_copy(&self, id: DeviceId, choice: KeyCopyChoice) -> Answer<()> {
        let ticket = self.choose_key_copy(id, choice);
        Box::new(move || ticket.poll())
    }

    fn check(&self, id: DeviceId) -> Answer<Report> {
        let ticket = InputDevices::check(self, id);
        Box::new(move || ticket.poll())
    }

    fn trials(&self, id: DeviceId) -> Trials {
        InputDevices::trials(self, id)
    }

    fn trial(&self) -> Option<TrialView> {
        InputDevices::trial(self)
    }

    fn ask_trial(&self, asked: TrialAsk) -> Answer<()> {
        let ticket = match asked {
            TrialAsk::Start(id, trial, way) => self.try_it(id, trial, way),
            TrialAsk::Answer(worked) => self.answer_trial(worked),
            TrialAsk::PutBack => self.put_trial_back(),
            TrialAsk::Leave => self.leave_trial(),
            TrialAsk::Close(opened) => self.close_opened(opened),
        };
        Box::new(move || ticket.poll())
    }

    fn extras(&self, id: DeviceId) -> Option<Extras> {
        InputDevices::extras(self, id)
    }

    fn read_extras(&self, id: DeviceId) -> Answer<()> {
        let ticket = InputDevices::read_extras(self, id);
        Box::new(move || ticket.poll())
    }

    fn ask_extra(&self, id: DeviceId, ask: ExtraAsk) -> Answer<WriteOutcome> {
        let ticket = match ask {
            ExtraAsk::Set(which, value) => self.set_extra(id, which, value),
            ExtraAsk::Back(which) => self.put_extra_back(id, which),
        };
        Box::new(move || ticket.poll())
    }

    fn key_colours(&self, id: DeviceId) -> Option<KeyColours> {
        InputDevices::key_colours(self, id)
    }

    fn read_key_colours(&self, id: DeviceId) -> Answer<()> {
        let ticket = InputDevices::read_key_colours(self, id);
        Box::new(move || ticket.poll())
    }

    fn paint(&self, id: DeviceId, ask: PaintAsk) -> Answer<Painted> {
        let ticket = match ask {
            PaintAsk::Keys(keys) => self.paint_keys(id, keys),
            PaintAsk::Show => self.show_key_colours(id),
            PaintAsk::OldEffect => self.put_effect_back(id),
            PaintAsk::Zone(keys, zone) => self.put_keys_in_zone(id, keys, zone),
            PaintAsk::Look(zone, look) => self.set_zone_look(id, zone, look),
            PaintAsk::ShowZones => self.show_zones(id),
            PaintAsk::ZonesBack => self.put_zones_back(id),
            PaintAsk::Brightness(level) => self.set_key_brightness(id, level),
        };
        Box::new(move || ticket.poll())
    }

    fn send_to_computer(&self, id: DeviceId, to: u8) -> Answer<()> {
        let ticket = InputDevices::send_to_computer(self, id, to);
        Box::new(move || ticket.poll())
    }

    fn last_sent(&self, id: DeviceId) -> Option<SentNote> {
        InputDevices::last_sent(self, id)
    }

    fn can_keep(&self, id: DeviceId) -> bool {
        InputDevices::can_keep(self, id)
    }

    fn send_unread(&self, id: DeviceId, what: Sending) -> Answer<SentNote> {
        let ticket = InputDevices::send_unread(self, id, what);
        Box::new(move || ticket.poll())
    }

    fn tell_lights(&self, id: DeviceId, lights: Lights) -> Answer<Timestamp> {
        let ticket = InputDevices::tell_lights(self, id, lights);
        Box::new(move || ticket.poll())
    }

    fn send_picture(&self, id: DeviceId, picture: Picture) -> Option<ScreenTask> {
        Some(InputDevices::send_picture(self, id, picture).into())
    }

    fn release_screen(&self, id: DeviceId) -> Answer<()> {
        let ticket = InputDevices::release_screen(self, id);
        Box::new(move || ticket.poll())
    }
}

/// What a page shows, and so what is read for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// The page of the device: its settings, and once what its keys do, for the rows that lead there.
    Settings,
    /// A page about its keys. On that of a mouse which stores macros they are read once, too: a button can have one.
    Keys,
    /// A page about its macros.
    Macros,
}

/// A reading for the open page.
#[derive(Default)]
struct Reads {
    waits: Option<Answer<()>>,
    /// When it was last asked for.
    asked: Option<Instant>,
}

impl Open {
    /// Whether the keys are read now: every minute on their own pages, and also on the page of the device while they could not be read. Once
    /// they were, it only leads there.
    fn keys_are_due(
        &self,
        on_keys: bool,
        ended: Option<&Result<(), ApiError>>,
        now: Instant,
    ) -> bool {
        // One whose keys are not known is not asked again.
        let failed = matches!(ended, Some(Err(e)) if !matches!(e, ApiError::NotSupported { .. }));
        self.keys.left(now).is_none() && (on_keys || self.keys.asked.is_none() || failed)
    }
}

impl Reads {
    /// How long until it is due; `None` when it is.
    fn left(&self, now: Instant) -> Option<Duration> {
        let gone = now.saturating_duration_since(self.asked?);
        READ_AGAIN.checked_sub(gone).filter(|left| !left.is_zero())
    }
}

/// What was asked of a device.
#[derive(Debug, Clone, PartialEq)]
enum Change {
    Setting(InputSetting),
    Keys(KeyRequest),
    /// Which copy is the original: kept here, not on the device.
    Copy(KeyCopyChoice),
    /// The settings from before are written back.
    PutSettingsBack,
    /// What the mouse holds is kept, and the copy set aside.
    KeepSettings,
}

/// Of which buttons a change replaces what they do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Buttons {
    None,
    One(KeyPosition),
    All,
}

fn buttons_of(change: &Change) -> Buttons {
    match change {
        Change::Keys(KeyRequest::One(position, _) | KeyRequest::Macro(position)) => {
            Buttons::One(*position)
        }
        // What every key does is then that of the other profile.
        Change::Keys(KeyRequest::PutAllBack | KeyRequest::Profile(_))
        | Change::Copy(_)
        | Change::Setting(InputSetting::Profile(_)) => Buttons::All,
        Change::Keys(
            KeyRequest::Depth(..)
            | KeyRequest::Depths(..)
            | KeyRequest::Job(..)
            | KeyRequest::Deeper(..)
            | KeyRequest::Ready(_)
            | KeyRequest::Unready
            | KeyRequest::Keep,
        )
        | Change::Setting(_)
        | Change::PutSettingsBack
        | Change::KeepSettings => Buttons::None,
    }
}

/// The device whose page is open, and the readings for it.
struct Open {
    id: DeviceId,
    /// It answered when it was last looked at.
    on: bool,
    settings: Reads,
    keys: Reads,
    macros: Reads,
}

/// The mice and keyboards of this computer and the changes asked for here.
#[derive(Default)]
pub struct InputHub {
    starting: Option<Receiver<Services>>,
    service: Option<Box<dyn InputService>>,
    list: Vec<InputSnapshot>,
    each: Vec<Shown>,
    open: Option<Open>,
    /// The device the service follows.
    followed: Option<DeviceId>,
    /// How the last reading of each device's settings ended.
    read: BTreeMap<DeviceId, Result<(), ApiError>>,
    /// The same for what its keys do.
    keys_read: BTreeMap<DeviceId, Result<(), ApiError>>,
    /// The same for its macros.
    macros_read: BTreeMap<DeviceId, Result<(), ApiError>>,
    macros: MacroDesk,
    trial: trials::TrialDesk,
    unread: unread::UnreadDesk,
    /// Lights that are only told.
    told: told_lights::ToldDesk,
    screens: BTreeMap<DeviceId, ScreenState>,
    loader: picture::Loader,
    extra: extras::ExtraDesk,
    colours: key_colours::ColourDesk,
    asked: BTreeMap<DeviceId, (Change, Answer<WriteOutcome>)>,
    ended: BTreeMap<DeviceId, (Change, Result<WriteOutcome, ApiError>)>,
    /// The device whose dialog "Put every original back?" is open.
    putting_back: Option<DeviceId>,
    /// How often a change of what these buttons do was asked for.
    changes: BTreeMap<(DeviceId, Buttons), usize>,
    /// Readings for a scene, whichever page is open: of settings, or (`true`) of keys.
    aside: BTreeMap<(DeviceId, bool), Aside>,
}

/// A reading for a scene.
enum Aside {
    Waits(Answer<()>),
    Ended(Result<(), ApiError>),
}

impl InputHub {
    /// Says which buttons of mice are to report to the app.
    pub(crate) fn watch_buttons(&self, wanted: Wanted) {
        if let Some(service) = &self.service {
            service.watch_buttons(wanted);
        }
    }

    pub(crate) fn list_buttons(&self, id: DeviceId) {
        if let Some(service) = &self.service {
            service.list_buttons(id);
        }
    }

    /// What the mice said of their buttons.
    #[must_use]
    pub fn button_states(&self) -> BTreeMap<DeviceId, ButtonsState> {
        self.service
            .as_ref()
            .map_or_else(BTreeMap::new, |s| s.button_states())
    }

    pub(crate) fn take_button_presses(&self) -> Vec<ButtonPressed> {
        self.service
            .as_ref()
            .map_or_else(Vec::new, |s| s.button_presses())
    }

    /// Starts looking for them on a thread of its own, which also reads the id key (`key`). Without a
    /// key, or on a system where they are not supported yet, there are none.
    #[must_use]
    pub fn start(
        key: impl FnOnce() -> Option<[u8; 32]> + Send + 'static,
        data_dir: Option<PathBuf>,
        clock: Clock,
        repaint: Repaint,
    ) -> Self {
        let (tx, starting) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("dc-input-devices".to_owned())
            .spawn(move || {
                let Some(key) = key() else { return };
                match Services::start(key, data_dir.as_deref(), clock, repaint.clone()) {
                    Ok(services) => {
                        // The app is gone when this fails; dropping them closes every device.
                        let _ = tx.send(services);
                        repaint();
                    }
                    Err(ApiError::NotSupported { .. }) => {}
                    Err(error) => tracing::warn!(%error, "the mice and keyboards are not read"),
                }
            });
        if let Err(error) = thread {
            tracing::warn!(%error, "the mice and keyboards are not read");
        }
        Self {
            starting: Some(starting),
            ..Self::default()
        }
    }

    /// The hub on a service that runs already (tests).
    #[cfg(any(test, feature = "test-seams"))]
    #[must_use]
    pub fn on(service: impl InputService + 'static) -> Self {
        Self {
            service: Some(Box::new(service)),
            ..Self::default()
        }
    }

    /// The devices as of the last tick, one by its cable and by its receiver twice.
    #[must_use]
    pub fn list(&self) -> &[InputSnapshot] {
        &self.list
    }

    /// The devices as of the last tick, each once: by the way that reaches it, then those that are only listed.
    #[must_use]
    pub fn each(&self) -> &[Shown] {
        &self.each
    }

    /// The device with this id, as it is shown.
    #[must_use]
    pub fn get(&self, id: DeviceId) -> Option<&Shown> {
        self.each.iter().find(|s| s.peripheral.id == id)
    }

    /// The device whose page belongs to the entry `id` of the list of batteries.
    #[must_use]
    pub fn page_of(&self, id: DeviceId) -> Option<DeviceId> {
        let of = |s: &&Shown| s.peripheral.id == id || s.stands_for.contains(&id);
        self.each.iter().find(of).map(|s| s.peripheral.id)
    }

    /// What is shown for `id` now: itself, or the same device by its other way.
    #[must_use]
    pub fn stand_in(&self, id: DeviceId) -> Option<DeviceId> {
        if self.get(id).is_some() {
            return Some(id);
        }
        let wanted = self.list.iter().find(|s| s.peripheral.id == id)?;
        let same =
            |s: &&Shown| s.peripheral.name == wanted.peripheral.name && !s.connected_like(wanted);
        self.each.iter().find(same).map(|s| s.peripheral.id)
    }

    /// Joins the devices that are read with those that are only listed.
    fn join(
        list: &[InputSnapshot],
        connected: Vec<ConnectedInput>,
        system: &[Peripheral],
    ) -> Vec<Shown> {
        // Where the system reads the battery, `beside` has it.
        let with_system = input_devices::beside(list, system.to_vec());
        let read = |s: &InputSnapshot| {
            let id = s.peripheral.id;
            let theirs = with_system
                .iter()
                .find(|p| p.id == id)
                .filter(|_| s.battery_from_system);
            let shown = Shown::read(s.clone());
            match theirs {
                Some(p) => shown.with_batteries(&p.batteries),
                None => shown,
            }
        };
        let mut each: Vec<Shown> = input_devices::once_each(list).iter().map(read).collect();
        let ours = |id: &DeviceId| list.iter().any(|s| s.peripheral.id == *id);
        let only_listed = connected
            .into_iter()
            .filter(|c| !c.shown_as.iter().any(ours))
            .filter_map(|c| Shown::listed(c, system));
        each.extend(only_listed);
        each
    }

    /// How the last reading of its settings ended; `None` before the first.
    #[must_use]
    pub fn read_ended(&self, id: DeviceId) -> Option<&Result<(), ApiError>> {
        self.read.get(&id)
    }

    /// How the last reading of what its keys do ended; `None` before the first.
    #[must_use]
    pub fn keys_read_ended(&self, id: DeviceId) -> Option<&Result<(), ApiError>> {
        self.keys_read.get(&id)
    }

    /// Whether what its keys do is being read for the first time, and has been for a moment. A device whose keys are
    /// not known says so at once: a row for it would come and go, and move what the person is about to click.
    #[must_use]
    pub fn reads_keys(&self, id: DeviceId) -> bool {
        let open = self.open.as_ref().filter(|o| o.id == id);
        let reads = open.map(|o| &o.keys).filter(|k| k.waits.is_some());
        let long = reads
            .and_then(|k| k.asked)
            .is_some_and(|at| at.elapsed() >= A_MOMENT);
        long && !self.keys_read.contains_key(&id)
    }

    /// Has the settings of a device read for a scene, or (`keys`) what its keys do. One that runs goes on.
    pub(crate) fn read_aside(&mut self, id: DeviceId, keys: bool) {
        if matches!(self.aside.get(&(id, keys)), Some(Aside::Waits(_))) {
            return;
        }
        let answer = match &self.service {
            Some(service) if keys => Aside::Waits(service.read_keys(id)),
            Some(service) => Aside::Waits(service.read(id)),
            None => Aside::Ended(Err(ApiError::NotConnected)),
        };
        self.aside.insert((id, keys), answer);
    }

    /// Whether such a reading runs.
    #[must_use]
    pub fn reads_aside(&self, id: DeviceId) -> bool {
        let runs = |keys| matches!(self.aside.get(&(id, keys)), Some(Aside::Waits(_)));
        runs(false) || runs(true)
    }

    /// How the last such reading ended, while nobody took it.
    #[must_use]
    pub(crate) fn aside_ended(&self, id: DeviceId) -> Option<&Result<(), ApiError>> {
        match self.aside.get(&(id, false))? {
            Aside::Ended(result) => Some(result),
            Aside::Waits(_) => None,
        }
    }

    /// How such a reading ended, once.
    pub(crate) fn take_aside(&mut self, id: DeviceId, keys: bool) -> Option<Result<(), ApiError>> {
        match self.aside.remove(&(id, keys))? {
            Aside::Ended(result) => Some(result),
            waits @ Aside::Waits(_) => {
                self.aside.insert((id, keys), waits);
                None
            }
        }
    }

    /// Whether the keys were read since [`Self::read_aside`]. A reading that made room for a change is asked for again.
    pub(crate) fn keys_are_read(&mut self, id: DeviceId) -> bool {
        match self.aside.get(&(id, true)) {
            Some(Aside::Waits(_)) => false,
            Some(Aside::Ended(Err(ApiError::WritePending))) => {
                self.read_aside(id, true);
                false
            }
            Some(Aside::Ended(_)) | None => true,
        }
    }

    /// Takes in the answers of those readings. Whether one came.
    fn poll_aside(&mut self) -> bool {
        let mut came = false;
        for reading in self.aside.values_mut() {
            if let Aside::Waits(answer) = reading
                && let Some(result) = answer()
            {
                *reading = Aside::Ended(result);
                came = true;
            }
        }
        came
    }

    /// Whether a change of the device waits for its answer.
    #[must_use]
    pub fn busy(&self, id: DeviceId) -> bool {
        self.asked.contains_key(&id) || self.macro_waits(id) || self.screen_pending(id)
    }

    /// Key reads and writes share the keyboard reservation with a temporary picture.
    pub(crate) fn screen_pending(&self, id: DeviceId) -> bool {
        matches!(
            self.screen(id),
            Some(ScreenState::Active { .. } | ScreenState::Clearing(_))
        )
    }

    /// Whether a change of its macros waits for its answer.
    fn macro_waits(&self, id: DeviceId) -> bool {
        matches!(self.macros.state(id), MacroState::Waiting(_))
    }

    /// Which setting was last asked for here.
    #[must_use]
    pub fn ask(&self, id: DeviceId) -> Ask<'_> {
        if self.macro_waits(id) {
            return Ask::Busy;
        }
        match (self.asked.get(&id), self.ended.get(&id)) {
            (Some((Change::Setting(setting), _)), _) => Ask::Waiting(setting),
            (
                Some((
                    Change::Keys(_)
                    | Change::Copy(_)
                    | Change::PutSettingsBack
                    | Change::KeepSettings,
                    _,
                )),
                _,
            ) => Ask::Busy,
            (None, Some((Change::Setting(setting), answer))) => Ask::Ended(setting, answer),
            (
                None,
                Some((
                    Change::Keys(_)
                    | Change::Copy(_)
                    | Change::PutSettingsBack
                    | Change::KeepSettings,
                    _,
                ))
                | None,
            ) => Ask::Nothing,
        }
    }

    /// What was last asked of its keys here.
    #[must_use]
    pub fn ask_keys(&self, id: DeviceId) -> KeyAsks<'_> {
        let (asked, ended) = (self.asked.get(&id), self.ended.get(&id));
        let macros = self.macros.state(id);
        if matches!(macros, MacroState::Waiting(_)) {
            let (change, copy) = (Ask::Busy, Ask::Busy);
            return KeyAsks {
                change,
                copy,
                macros,
            };
        }
        KeyAsks {
            macros,
            change: match (asked, ended) {
                (Some((Change::Keys(requested), _)), _) => Ask::Waiting(requested),
                (
                    Some((
                        Change::Setting(_)
                        | Change::Copy(_)
                        | Change::PutSettingsBack
                        | Change::KeepSettings,
                        _,
                    )),
                    _,
                ) => Ask::Busy,
                (None, Some((Change::Keys(requested), answer))) => Ask::Ended(requested, answer),
                (
                    None,
                    Some((
                        Change::Setting(_)
                        | Change::Copy(_)
                        | Change::PutSettingsBack
                        | Change::KeepSettings,
                        _,
                    ))
                    | None,
                ) => Ask::Nothing,
            },
            copy: match (asked, ended) {
                (Some((Change::Copy(choice), _)), _) => Ask::Waiting(choice),
                (
                    Some((
                        Change::Setting(_)
                        | Change::Keys(_)
                        | Change::PutSettingsBack
                        | Change::KeepSettings,
                        _,
                    )),
                    _,
                ) => Ask::Busy,
                (None, Some((Change::Copy(choice), answer))) => Ask::Ended(choice, answer),
                (
                    None,
                    Some((
                        Change::Setting(_)
                        | Change::Keys(_)
                        | Change::PutSettingsBack
                        | Change::KeepSettings,
                        _,
                    ))
                    | None,
                ) => Ask::Nothing,
            },
        }
    }

    /// Asks for a change of a setting. One at a time: nothing is sent while another waits.
    pub(crate) fn request(&mut self, id: DeviceId, setting: InputSetting) {
        self.send(id, Change::Setting(setting));
    }

    /// Writes back the settings the mouse had before.
    pub(crate) fn request_put_settings_back(&mut self, id: DeviceId) {
        self.send(id, Change::PutSettingsBack);
    }

    /// Keeps what the mouse holds now.
    pub(crate) fn request_keep_settings(&mut self, id: DeviceId) {
        self.send(id, Change::KeepSettings);
    }

    /// How the last thing done with the kept settings ended, when that was the last change asked of the device: whether
    /// it was keeping them, and the answer.
    pub(crate) fn kept_ended(
        &self,
        id: DeviceId,
    ) -> Option<(bool, &Result<WriteOutcome, ApiError>)> {
        match self.ended.get(&id) {
            Some((Change::PutSettingsBack, answer)) => Some((false, answer)),
            Some((Change::KeepSettings, answer)) => Some((true, answer)),
            Some((Change::Setting(_) | Change::Keys(_) | Change::Copy(_), _)) | None => None,
        }
    }

    /// The same for a game or for the program in front: the device must not store it.
    pub(crate) fn request_for_now(&mut self, id: DeviceId, setting: InputSetting) -> bool {
        if self.busy(id) || self.service.is_none() {
            return false;
        }
        self.send_with(id, Change::Setting(setting), |service, id, setting| {
            service.set_for_now(id, setting)
        });
        true
    }

    /// Asks for a change of one key, at once: its original can be put back at any time. For all of them the dialog
    /// asks first.
    pub(crate) fn request_keys(&mut self, id: DeviceId, requested: KeyRequest) {
        match requested {
            KeyRequest::One(..)
            | KeyRequest::Depth(..)
            | KeyRequest::Depths(..)
            | KeyRequest::Job(..)
            | KeyRequest::Deeper(..)
            | KeyRequest::Ready(_)
            | KeyRequest::Unready
            | KeyRequest::Keep
            | KeyRequest::Profile(_) => {
                self.send(id, Change::Keys(requested));
            }
            KeyRequest::PutAllBack => self.putting_back = Some(id),
            // Asked for with `MacroIntent::Give`.
            KeyRequest::Macro(_) => {}
        }
    }

    /// Says which copy is the original.
    pub(crate) fn choose_copy(&mut self, id: DeviceId, choice: KeyCopyChoice) {
        self.send(id, Change::Copy(choice));
    }

    /// How often something else was asked of this button so far, also by a change of all of them and when it was left out.
    pub(crate) fn changes_of(&self, id: DeviceId, position: KeyPosition) -> usize {
        let times = |key| self.changes.get(&(id, key)).copied().unwrap_or(0);
        times(Buttons::One(position)).saturating_add(times(Buttons::All))
    }

    fn count_change(&mut self, id: DeviceId, buttons: Buttons) {
        let times = self.changes.entry((id, buttons)).or_default();
        *times = times.saturating_add(1);
    }

    fn send(&mut self, id: DeviceId, change: Change) {
        self.send_with(id, change, |service, id, setting| service.set(id, setting));
    }

    /// `set`: which way a setting is changed.
    fn send_with(
        &mut self,
        id: DeviceId,
        change: Change,
        set: fn(&dyn InputService, DeviceId, InputSetting) -> Answer<WriteOutcome>,
    ) {
        self.count_change(id, buttons_of(&change));
        if self.busy(id) {
            // The pages offer none meanwhile, and what is done without one waits until the device is free.
            tracing::warn!("a change of a device was left out: another one waits");
            return;
        }
        self.macros.ended = None;
        match &self.service {
            Some(service) => {
                self.ended.remove(&id);
                let answer = match &change {
                    Change::Setting(setting) => set(service.as_ref(), id, setting.clone()),
                    Change::Keys(requested) => service.set_keys(id, *requested),
                    Change::PutSettingsBack => service.put_settings_back(id),
                    Change::KeepSettings => service.keep_settings(id),
                    Change::Copy(choice) => {
                        let kept = service.choose_copy(id, *choice);
                        Box::new(move || kept().map(|end| end.map(|()| WriteOutcome::Confirmed)))
                    }
                };
                self.asked.insert(id, (change, answer));
            }
            None => {
                self.ended.insert(id, (change, Err(ApiError::NotConnected)));
            }
        }
    }

    /// Checks a device of this list; `None` when it is not one.
    pub(crate) fn check(&self, id: DeviceId) -> Option<Answer<Report>> {
        self.get(id)?;
        Some(self.service.as_ref()?.check(id))
    }

    /// The device of the open dialog, as it is now. `None` when it is gone or off, or nothing is to be put back.
    #[must_use]
    pub fn put_back_dialog(&self) -> Option<&Shown> {
        let device = self.get(self.putting_back?)?;
        let can = device.state == InputState::On && put_back(device).is_some();
        (can && !self.busy(device.peripheral.id)).then_some(device)
    }

    /// Closes the dialog; nothing is sent.
    pub(crate) fn keep_changes(&mut self) {
        self.putting_back = None;
        self.macros.deleting = None;
        self.unread.keeping = None;
        self.extra.leaving = None;
    }

    /// The dialog was confirmed: every key is put back, once.
    pub(crate) fn put_back(&mut self) {
        if let Some(id) = self.put_back_dialog().map(|s| s.peripheral.id) {
            self.send(id, Change::Keys(KeyRequest::PutAllBack));
        }
        self.putting_back = None;
    }

    /// Says whose page is open, and which one, so that what it shows is read. When that is next due.
    pub(crate) fn show(
        &mut self,
        page: Option<(DeviceId, Part)>,
        now: Instant,
    ) -> Option<Duration> {
        let part = page.map(|(_, part)| part);
        // One that is only listed has nothing to read.
        let device = page
            .and_then(|(id, _)| self.get(id))
            .filter(|s| s.way.is_none());
        let device = device.map(|s| (s.peripheral.id, s.state == InputState::On));
        // Before it is read, so that a change while it is read is seen too.
        let shown = device.map(|(id, _)| id);
        if let Some(service) = &self.service
            && self.followed != shown
        {
            service.follow(shown);
            self.followed = shown;
        }
        let Some((id, on)) = device else {
            self.open = None;
            return None;
        };
        let busy = self.busy(id);
        let stores = self.get(id).is_some_and(|s| s.stores_macros);
        let service = self.service.as_ref()?;
        let open = match &mut self.open {
            Some(open) if open.id == id => open,
            other => other.insert(Open {
                id,
                on: false,
                settings: Reads::default(),
                keys: Reads::default(),
                macros: Reads::default(),
            }),
        };
        let back = on && !open.on;
        open.on = on;
        if back {
            (open.settings.asked, open.keys.asked) = (None, None);
            open.macros.asked = None;
        }
        if !on || busy {
            return None;
        }
        // One at a time: a conversation about keys can take some seconds.
        if open.settings.waits.is_some() || open.macros.waits.is_some() {
            return None;
        }
        if open.keys.waits.is_some() {
            // Draw again when the page is to say that they are being read.
            let gone = open.keys.asked.map(|at| now.saturating_duration_since(at));
            return gone.and_then(|gone| A_MOMENT.checked_sub(gone));
        }
        let on_keys = matches!(part, Some(Part::Keys | Part::Macros));
        let macros = match part {
            Some(Part::Macros) => open.macros.left(now).is_none(),
            Some(Part::Keys) => open.macros.asked.is_none(),
            Some(Part::Settings) | None => false,
        };
        let (settings, keys) = (open.settings.left(now), open.keys.left(now));
        let keys_due = open.keys_are_due(on_keys, self.keys_read.get(&id), now);
        if !on_keys && settings.is_none() {
            open.settings.asked = Some(now);
            open.settings.waits = Some(service.read(id));
            None
        } else if keys_due {
            open.keys.asked = Some(now);
            open.keys.waits = Some(service.read_keys(id));
            Some(A_MOMENT)
        } else if macros && stores {
            open.macros.asked = Some(now);
            open.macros.waits = Some(service.read_macros(id));
            None
        } else if on_keys {
            keys
        } else {
            settings
        }
    }

    /// Whether a change waits for a device: its page turns a spinner then.
    #[must_use]
    pub fn waiting(&self) -> bool {
        let pending =
            |r: &Reading<WriteState<_>>| matches!(r.value(), Some(WriteState::Pending { .. }));
        !self.asked.is_empty()
            || self.macros.asked.is_some()
            || self
                .list
                .iter()
                .filter_map(|s| s.settings.as_ref())
                .any(|s| s.values.values().any(pending))
            || self
                .list
                .iter()
                .filter_map(|s| s.keys.as_ref())
                .any(|k| matches!(k.change, Some(KeyWrite::Pending { .. })))
    }

    /// Takes in the answers of the readings for the open page. Whether one says something new.
    fn poll_reads(&mut self) -> bool {
        let mut changed = false;
        if let Some(open) = &mut self.open {
            for (reads, ends) in [
                (&mut open.settings, &mut self.read),
                (&mut open.keys, &mut self.keys_read),
                (&mut open.macros, &mut self.macros_read),
            ] {
                if let Some(answer) = reads.waits.as_ref().and_then(|answer| answer()) {
                    reads.waits = None;
                    if answer == Err(ApiError::WritePending) {
                        // A change went first. It is asked again after that.
                        reads.asked = None;
                        continue;
                    }
                    changed |= ends.insert(open.id, answer.clone()) != Some(answer);
                }
            }
        }
        changed
    }

    /// Takes in what happened since the last call; whether there is anything new to draw.
    /// `system` is the system's list of batteries.
    pub(crate) fn tick(&mut self, system: &[Peripheral]) -> bool {
        match self.starting.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Ok(service)) => {
                self.service = Some(Box::new(service));
                self.starting = None;
            }
            Some(Err(TryRecvError::Disconnected)) => self.starting = None,
        }
        let answered: Vec<_> = self
            .asked
            .iter()
            .filter_map(|(id, (_, answer))| Some((*id, answer()?)))
            .collect();
        let mut changed = !answered.is_empty();
        changed |= self.poll_aside();
        // The devices of which another profile was chosen.
        let mut chosen = Vec::new();
        for (id, answer) in answered {
            if let Some((change, _)) = self.asked.remove(&id) {
                // What the keys do now is not known then: they are read again.
                if matches!(change, Change::Keys(_) | Change::Copy(_))
                    && !does_it(&answer)
                    && let Some(open) = self.open.as_mut().filter(|o| o.id == id)
                {
                    open.keys.asked = None;
                }
                chosen.extend(
                    matches!(change, Change::Setting(InputSetting::Profile(_))).then_some(id),
                );
                self.ended.insert(id, (change, answer));
            }
        }
        if let Some(device) = self.macros.poll() {
            changed = true;
            self.note_missed(device);
            let done = matches!(
                self.macros.state(device),
                MacroState::Ended(_, Ok(MacroEnd::Done))
            );
            if let Some(open) = self.open.as_mut().filter(|o| o.id == device && !done) {
                open.keys.asked = None;
            }
        }
        changed |= self.poll_reads();
        changed |= self.poll_trial();
        changed |= self.poll_unread();
        changed |= self.poll_told();
        changed |= self.poll_extras() | self.poll_leaving();
        changed |= self.poll_colours();
        // After the answers: a reading an answer came with is in this list then.
        if let Some(service) = &self.service {
            let list = service.snapshots();
            let each = Self::join(&list, service.connected(system), system);
            if list != self.list || each != self.each {
                self.list = list;
                self.each = each;
                changed = true;
            }
        }
        changed |= self.poll_screens();
        // The settings of another profile that could not be read with it are asked for at once.
        if let Some(open) = self.open.as_mut().filter(|o| chosen.contains(&o.id))
            && let Some(device) = self.list.iter().find(|s| s.peripheral.id == open.id)
            && profile_is_unread(device)
        {
            open.settings.asked = None;
        }
        // How a change ended belongs to the time the device was on.
        let list = &self.list;
        let on = |id: &DeviceId| {
            list.iter()
                .any(|s| s.peripheral.id == *id && s.state == InputState::On)
        };
        self.ended.retain(|id, _| on(id));
        if self.putting_back.is_some() && self.put_back_dialog().is_none() {
            self.putting_back = None;
            changed = true;
        }
        if self.macros.deleting.is_some() && self.delete_dialog().is_none() {
            self.macros.deleting = None;
            changed = true;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Seen in the built app: another Device Center had the keyboard when its page was opened. "Not read" stayed there, and the row of the depths
    // never came, until the page of the keys was opened.
    #[test]
    fn keys_that_could_not_be_read_are_tried_again_from_the_page_of_the_device_too() {
        let then = Instant::now();
        let open = Open {
            id: DeviceId::from_bytes([1; 16]),
            on: true,
            settings: Reads::default(),
            keys: Reads {
                asked: Some(then),
                waits: None,
            },
            macros: Reads::default(),
        };
        let soon = then + Duration::from_secs(5);
        let later = then + READ_AGAIN;
        let failed = Err(ApiError::Refused { reason: "busy" });
        let never = Err(ApiError::NotSupported { reason: "none" });
        for (ended, on_keys, now, due) in [
            (&failed, false, soon, false),
            (&failed, false, later, true),
            (&failed, true, later, true),
            (&Ok(()), false, later, false),
            (&Ok(()), true, later, true),
            (&never, false, later, false),
        ] {
            assert_eq!(
                open.keys_are_due(on_keys, Some(ended), now),
                due,
                "{ended:?} {on_keys}"
            );
        }
    }
}
