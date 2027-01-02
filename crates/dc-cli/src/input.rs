//! `dcx input …`: the settings of mice and keyboards on USB, by their receiver or cable. They are not Bluetooth
//! devices, so none of this starts Bluetooth or asks the running app.

use std::sync::Arc;
use std::time::Instant;
use std::{io, io::Write as _};

use clap::Subcommand;
use dc_api::check::Report;
use dc_api::input_devices::{
    self, Access, DeeperChange, DepthChange, InputDevices, InputField, InputSetting, InputSettings,
    InputSnapshot, InputState, KeptCopy, KeyChange, Light, NO_ACCESS_SETTINGS, Offer, PressDepth,
    WHOLE_BLOCK, WHOLE_BLOCK_TITLE, field_word, kept_file, lit_word, lock_word, timer_word,
    zone_word,
};
use dc_api::peripherals::{SystemBatteries, SystemStatus};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{Clock, DeviceId, Reading};

use crate::args::Cli;
use crate::args::OnOff;
use crate::args_input::InputChange;
use crate::batteries::{SYSTEM_LIMIT, TICK};
use crate::input_colours::{self, ColoursCommand};
use crate::input_keys::{self, Asked, GuardCommand, JobCommand, KeysCommand};
use crate::input_macros::{self, MacrosCommand};
use crate::input_more;
use crate::input_ready::{self, ReadyCommand};
use crate::input_send;
use crate::input_try::{self, TryCommand};
use crate::render_input::{allowed, line, setting_line};
use crate::select::MIN_PREFIX;
use crate::{Failure, NOT_CONFIRMED, USAGE, app, check, lights_all, say};

/// What to do with the mice and keyboards on USB.
#[derive(Debug, Subcommand)]
pub(crate) enum InputCommand {
    /// One line per device: short id, name, whether it is on, battery.
    List,
    /// Send a PNG to a wired Apex Pro TKL (2023) or Apex Pro Gen 3 (4.16) for 30 seconds.
    /// Keep dcx open and the cable plugged in. Ctrl+C requests an early release.
    /// The keyboard cannot confirm what it shows.
    Screen(crate::input_screen::Screen),
    /// All settings of one device, each with the values it takes.
    Status {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
    },
    /// Change a setting; waits for the device to confirm it. Without a setting: which ones this device has, and
    /// the values they take.
    Set {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// Once the mouse confirmed it, have it keep in its memory everything it has now, also what another program set. For a
        /// `SteelSeries` mouse that forgets changes when it is unplugged. It does not say whether it kept them.
        #[arg(long)]
        keep: bool,
        #[command(subcommand)]
        change: Option<InputChange>,
    },
    /// The knobs, layout options and times for tapping and holding that a keyboard keeps. Without a name: all of them. The value something
    /// had before its first change is kept, for `original`.
    More {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// One of the names this lists.
        name: Option<String>,
        /// Its new value, or `original`.
        value: Option<String>,
    },
    /// The colour of each key, on Keychron and Lemokey keyboards that keep one for every light. Without a command: all of them. What the keys had before
    /// the first change is kept, for `back`.
    Colours {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        #[command(subcommand)]
        command: Option<ColoursCommand>,
    },
    /// The buttons of a Logitech mouse that do actions while Device Center runs. Without a command: all of them. Nothing is written to the
    /// mouse.
    Buttons {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        #[command(subcommand)]
        command: Option<crate::input_buttons::ButtonsCommand>,
    },
    /// Send a mouse or keyboard to another computer it knows. It is gone from this one then; the key or button on the device brings it back.
    /// `dcx input more` lists its computers.
    Leave {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The number of the computer, from 1.
        #[arg(value_parser = clap::value_parser!(u8).range(1..=3))]
        computer: u8,
        /// Switch. Without this, only what would happen is shown.
        #[arg(long)]
        yes: bool,
    },
    /// Linux: the rule that lets Device Center open a keyboard for which none is installed with it, to read, copy and install yourself. Or why
    /// there is none. Changes nothing.
    Access {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
    },
    /// Write back the settings a mouse had before they were first changed here, on a mouse that takes all of them at once.
    /// Only while it holds what was written here; `dcx input status` says when there is something to put back.
    PutSettingsBack {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
    },
    /// Keep the settings such a mouse holds now, after a write was cut off or when its saved copy cannot be read, or
    /// dismiss the note that other settings changed. Nothing is sent to the mouse, and no saved settings are deleted.
    KeepSettings {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
    },
    /// Send a value to a mouse that never says how it is set. Nobody can check whether it took it, there is no old value to put back,
    /// and `status` does not show it. Without a value: what can be sent.
    Send {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// What to set.
        #[arg(requires = "value")]
        what: Option<input_send::What>,
        /// One of the values listed for it; `never` for a time.
        #[arg(value_parser = input_send::value_of)]
        value: Option<input_send::Given>,
        /// Then have it keep in its memory everything it has now, also what another program set. It does not say whether it did.
        #[arg(long, requires = "what")]
        keep: bool,
    },
    /// Ready sets for games on a keyboard with magnetic keys: depth and rapid trigger of a few keys in one step, and back.
    Ready {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        #[command(subcommand)]
        command: Option<ReadyCommand>,
    },
    /// What each key or button of one device does, in the profile it uses. With `restore`, puts them all
    /// back; with `use-copy`, says which older copy counts.
    Keys {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        #[command(subcommand)]
        command: Option<KeysCommand>,
    },
    /// Change what one key or button does; waits for the device to confirm it. Before the first change, a copy of
    /// what all of them do is kept, for `original` and `dcx input keys <device> restore`.
    Key {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// Its name in `dcx input keys <device>`, with a space or a - between words, or # and its number.
        key: String,
        /// `off`; `original`, what it did before the first change; `mouse-left`, `mouse-right`, `mouse-middle`,
        /// `mouse-back`, `mouse-forward`, `wheel-up`, `wheel-down`; `volume-up`, `volume-down`, `mute`,
        /// `play-pause`, `next-track`, `previous-track`, `stop`; what a mouse does to itself, of those
        /// `dcx input keys <device>` lists: `dpi-up`, `dpi-next`, `layer-2`, or `dpi-400` for that DPI while held; or a key as on a US keyboard, with what is held
        /// with it: `a`, `f5`, `enter`, `arrow-up`, `keypad-1`, `ctrl+shift+c`, `right-alt`. On a keyboard with layers also `hold-layer-2`,
        /// `toggle-layer-2`, `layer-below`, and for tap and hold `a/hold-ctrl` or `a/hold-layer-2`.
        #[arg(value_parser = input_keys::action_of)]
        action: KeyChange,
    },
    /// Change how far a magnetic key is pressed when it counts as pressed; waits for the device to confirm it. The
    /// copy kept before the first change is the same as for `key`.
    Depth {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The key, as for `dcx input key`; several with a comma between them, such as w,a,s,d; or `all`.
        key: String,
        /// Millimetres, such as 1.5, or `original`. `dcx input keys <device>` shows the limits.
        /// Where a profile default is listed, `all` only changes or restores that default.
        /// Naming keys sets individual overrides. For those keys, `original` also restores which settings follow the profile.
        #[arg(value_parser = input_keys::depth_of)]
        depth: DepthChange,
    },
    /// Change the dead zone at the bottom of a magnetic key: this close to the end of its way, small movements do not count. Only where `dcx input
    /// keys <device>` shows one; waits for the device to confirm it. `dcx input depth <device> <key> original` puts it back with the depth.
    DeadZone {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The key, as for `dcx input key`; several with a comma between them, such as w,a,s,d; or `all`.
        key: String,
        /// Millimetres, such as 0.3, or 0 for none. The most is 1 mm, and on many keys and keyboards less.
        #[arg(value_parser = input_keys::distance_of)]
        zone: PressDepth,
        /// The one at the top, the first bit of the way: one key at a time. On `MonsGeek`, Akko and related keyboards only once you said yes in `dcx
        /// input try <device> start top-zone`.
        #[arg(long)]
        top: bool,
    },
    /// Change the number that says when a magnetic key counts as let go, one key at a time. The sources disagree on whether it counts from the top or
    /// from the bottom, so it is closed until you said yes in `dcx input try <device> start let-go`. Waits for the device to confirm it.
    LetGo {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The key, as for `dcx input key`.
        key: String,
        /// Millimetres, 0.1 to 3.3 less the dead zone at the bottom.
        #[arg(value_parser = input_keys::distance_of)]
        to: PressDepth,
    },
    /// Give a magnetic key a second job, or take it off: last key wins (Snap Tap), one of two, tap and hold, stays on. Only where `dcx input keys
    /// <device>` lists "Second jobs"; waits for the device to confirm it. The copy kept before the first change is the same as for `key`.
    Job {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The key, as for `dcx input key`.
        key: String,
        #[command(subcommand)]
        command: JobCommand,
    },
    /// Where a second press of a magnetic key starts, further down than the first: millimetres, or `bottom` for the very bottom. Only where `dcx
    /// input keys <device>` lists "Second press"; waits for the device to confirm it. What it does is set with `dcx input key <device> "Layer 2, W"`.
    SecondPress {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The key, as for `dcx input key`.
        key: String,
        /// `bottom`, or millimetres such as 3.0.
        #[arg(value_parser = input_keys::second_of)]
        depth: DeeperChange,
    },
    /// Guard a magnetic key against slips: for a moment after a key next to it was pressed, it must go deeper to count. Only where `dcx input
    /// keys <device>` lists "Second press"; waits for the device to confirm it.
    Guard {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The key, as for `dcx input key`.
        key: String,
        #[command(subcommand)]
        command: GuardCommand,
    },
    /// The macros in a mouse, which it plays by itself: how many, and those that were stored from here. With `store`, `give`,
    /// `show` or `delete`, does that.
    Macros {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        #[command(subcommand)]
        command: Option<MacrosCommand>,
    },
    /// What is not certain on this model, and can be tried on yours: the old value is saved and goes back unless you say that it
    /// worked. Without a command, lists what can be tried.
    Try {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        #[command(subcommand)]
        command: Option<TryCommand>,
    },
    /// Turn rapid trigger of a magnetic key on or off: it then also reacts when it changes direction further down. Waits
    /// for the device to confirm it. `dcx input depth <device> <key> original` puts this back, too.
    RapidTrigger {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The key, as for `dcx input key`; several with a comma between them, such as w,a,s,d; or `all`.
        key: String,
        /// On or off. Where a profile default is listed, name individual keys instead of `all`.
        state: OnOff,
    },
    /// Set how far a magnetic key moves for rapid trigger, each from 0.1 to 2 mm; waits for the device to confirm it.
    /// Rapid trigger stays on or off. `dcx input depth <device> <key> original` puts this back, too.
    RapidDistances {
        /// Id prefix (at least 4 hex characters, see `dcx input list`) or exact name.
        device: String,
        /// The key, as for `dcx input key`; several with a comma between them, such as w,a,s,d; or `all`.
        key: String,
        /// Down, until it counts as pressed again, in millimetres, such as 0.2.
        /// Where a profile default is listed, name individual keys instead of `all`.
        #[arg(value_parser = input_keys::distance_of)]
        press: PressDepth,
        /// Up, until it counts as let go.
        #[arg(value_parser = input_keys::distance_of)]
        release: PressDepth,
    },
    /// One colour, or none, on every connected mouse and keyboard whose lights can be set. Says what each device
    /// would do; with `--yes` sends it, one device after the other, and waits for each to confirm it.
    LightsAll {
        /// Six hex digits, such as 2f6bff; `off`; `put-back`, for what the lights showed before the first colour; or
        /// `forget`, to give that up for good.
        #[arg(value_name = "COLOUR|off|put-back|forget", value_parser = lights_all::asked)]
        light: lights_all::Asked,
        /// Only say what each device would do, and send nothing. So it is without `--yes`, too.
        #[arg(long, conflicts_with = "yes")]
        dry_run: bool,
        /// Send it.
        #[arg(long)]
        yes: bool,
        /// Also change this device, though what its lights show now cannot be put back: id prefix or exact name. Give it
        /// once for each such device.
        #[arg(long, value_name = "DEVICE")]
        no_way_back: Vec<String>,
        /// With `put-back`: also this device, though something else changed its lights since. Give it once for each such
        /// device.
        #[arg(long, value_name = "DEVICE")]
        changed_elsewhere: Vec<String>,
        /// With `put-back`: this is the device whose lights were kept at another port or by another connection. Give it
        /// once for each such device.
        #[arg(long, value_name = "DEVICE")]
        same_device: Vec<String>,
    },
}

/// The service, once it has its first list.
fn listed(cli: &Cli) -> Result<InputDevices, Failure> {
    let devices = start(cli)?;
    // Where the app keeps them too: the first copy is of both.
    devices.keep_backups_in(&app::data_dir()?);
    devices.listed().wait().map_err(|e| failed(&e))?;
    Ok(devices)
}

/// Runs the command.
pub(crate) fn run(cli: &Cli, command: &InputCommand) -> Result<u8, Failure> {
    let devices = listed(cli)?;
    match command {
        InputCommand::List => list(cli, &devices),
        InputCommand::Screen(screen) => screen.run(&devices, cli.json),
        InputCommand::Status { device } => status(cli, &devices, device),
        InputCommand::Keys { device, command } => {
            input_keys::keys(&devices, device, command.as_ref(), cli.json)
        }
        InputCommand::Key { .. }
        | InputCommand::Depth { .. }
        | InputCommand::RapidTrigger { .. }
        | InputCommand::RapidDistances { .. }
        | InputCommand::DeadZone { .. }
        | InputCommand::LetGo { .. }
        | InputCommand::SecondPress { .. }
        | InputCommand::Guard { .. } => change_of_a_key(&devices, command, cli.json),
        InputCommand::Job {
            device,
            key,
            command,
        } => input_keys::job(&devices, device, key, command, cli.json),
        InputCommand::Macros { device, command } => {
            input_macros::macros(&devices, device, command.as_ref(), cli.json)
        }
        InputCommand::LightsAll {
            light,
            dry_run,
            yes,
            no_way_back,
            changed_elsewhere,
            same_device,
        } => {
            let options = lights_all::Options {
                yes: *yes && !dry_run,
                no_way_back,
                changed_elsewhere,
                same_device,
            };
            lights_all::run(cli, &devices, *light, &options)
        }
        InputCommand::Try { device, command } => input_try::run(&devices, device, command.as_ref()),
        InputCommand::Ready { device, command } => {
            input_ready::run(&devices, device, command.as_ref())
        }
        InputCommand::Set {
            device,
            keep,
            change,
        } => set_and_keep(cli, &devices, device, change.as_ref(), *keep),
        InputCommand::More {
            device,
            name,
            value,
        } => input_more::run(&devices, device, name.as_deref(), value.as_deref()),
        InputCommand::Colours { device, command } => {
            input_colours::run(&devices, device, command.as_ref())
        }
        InputCommand::Buttons { device, command } => {
            crate::input_buttons::run(&devices, device, command.as_ref())
        }
        InputCommand::Leave {
            device,
            computer,
            yes,
        } => input_more::leave(&devices, device, *computer, *yes),
        InputCommand::Access { device } => access(&devices, device),
        InputCommand::PutSettingsBack { device } => put_settings_back(cli, &devices, device),
        InputCommand::KeepSettings { device } => keep_settings(&devices, device),
        InputCommand::Send {
            device,
            what,
            value,
            keep,
        } => input_send::run(&devices, device, what.zip(*value), *keep),
    }
}

/// The commands that change one thing of a key, or of several.
fn change_of_a_key(
    devices: &InputDevices,
    command: &InputCommand,
    json: bool,
) -> Result<u8, Failure> {
    let change = |device: &str, key: &str, asked: Asked| {
        input_keys::change(devices, device, key, asked, json)
    };
    match command {
        InputCommand::Key {
            device,
            key,
            action,
        } => change(device, key, Asked::Does(*action)),
        InputCommand::Depth { device, key, depth } => change(device, key, Asked::Depth(*depth)),
        InputCommand::SecondPress { device, key, depth } => {
            change(device, key, Asked::Deeper(*depth))
        }
        InputCommand::Guard {
            device,
            key,
            command,
        } => change(device, key, Asked::Deeper(command.change())),
        InputCommand::RapidTrigger { device, key, state } => {
            let rapid = DepthChange::Rapid(state.is_on());
            change(device, key, Asked::Depth(rapid))
        }
        InputCommand::RapidDistances {
            device,
            key,
            press,
            release,
        } => {
            let both = input_keys::distances(*press, *release);
            change(device, key, Asked::Depth(both))
        }
        InputCommand::DeadZone {
            device,
            key,
            zone,
            top,
        } => change(device, key, Asked::Depth(input_keys::zone(*zone, *top))),
        InputCommand::LetGo { device, key, to } => {
            change(device, key, Asked::Depth(DepthChange::LetGo(*to)))
        }
        InputCommand::List
        | InputCommand::Screen(_)
        | InputCommand::Status { .. }
        | InputCommand::Keys { .. }
        | InputCommand::Job { .. }
        | InputCommand::Macros { .. }
        | InputCommand::LightsAll { .. }
        | InputCommand::Try { .. }
        | InputCommand::Ready { .. }
        | InputCommand::Set { .. }
        | InputCommand::More { .. }
        | InputCommand::Colours { .. }
        | InputCommand::Buttons { .. }
        | InputCommand::Leave { .. }
        | InputCommand::Access { .. }
        | InputCommand::PutSettingsBack { .. }
        | InputCommand::KeepSettings { .. }
        | InputCommand::Send { .. } => Err(Failure::new(USAGE, "This changes no key.")),
    }
}

/// `dcx input put-settings-back`.
fn put_settings_back(cli: &Cli, devices: &InputDevices, query: &str) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    let read = devices.read_settings(id).wait();
    read.map_err(|e| failed(&e))?;
    let outcome = devices.put_settings_back(id).wait();
    let outcome = outcome.map_err(|e| failed(&e))?;
    if cli.json {
        say(&input_devices::json_outcome(&now(devices, device), outcome))?;
    }
    match outcome {
        WriteOutcome::Confirmed => {
            if !cli.json {
                say("Confirmed: the mouse has the settings it had before.")?;
            }
            Ok(0)
        }
        WriteOutcome::NotStored | WriteOutcome::NotConfirmed => {
            if !cli.json {
                say("Not confirmed: the mouse does not hold all of the old settings.")?;
            }
            Ok(NOT_CONFIRMED)
        }
    }
}

/// `dcx input keep-settings`.
fn keep_settings(devices: &InputDevices, query: &str) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    // The mouse need not answer for this; what it says now only says what there is to keep.
    if let Err(error) = devices.read_settings(id).wait() {
        writeln!(io::stderr().lock(), "{error}")?;
    }
    let kept = devices.keep_settings_as_they_are(id).wait();
    kept.map_err(|e| failed(&e))?;
    say("Done. Nothing was sent to the mouse, and no saved settings were deleted.")?;
    Ok(0)
}

/// `dcx input access`.
fn access(devices: &InputDevices, query: &str) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    match device.access() {
        Some(Access::Rule(rule)) => {
            say(rule.text().unwrap_or_default().trim_end())?;
            let (price, more) = rule.price();
            // Comments, so that all of it can go into the file.
            for text in [
                &format!("{price} {more}"),
                "Device Center never installs this rule. To do it yourself:",
                &format!("  1. Put it into {}", rule.file()),
                "  2. sudo udevadm control --reload",
                "  3. Unplug the keyboard and plug it in again. `dcx input list` then shows it as on.",
                "To undo it, delete the file and do steps 2 and 3 again. We have not tried it on a real keyboard.",
            ] {
                say(&format!("# {text}"))?;
            }
            Ok(0)
        }
        Some(Access::No(why)) => Err(Failure::new(1, why.reason())),
        None if device.state == InputState::NoAccess => Err(Failure::new(
            1,
            "Device Center has no rule of its own for this device. `dcx input status` says what to do.",
        )),
        None => Err(Failure::new(
            1,
            "Device Center can open this device already, or it is not there.",
        )),
    }
}

/// Changes a setting, and has the mouse keep everything once it confirmed that.
fn set_and_keep(
    cli: &Cli,
    devices: &InputDevices,
    device: &str,
    change: Option<&InputChange>,
    keep: bool,
) -> Result<u8, Failure> {
    let code = set(cli, devices, device, change)?;
    if keep && code == 0 {
        input_send::keep(devices, device)?;
    }
    Ok(code)
}

/// `dcx check` of a mouse or keyboard on USB; `None` when `query` names none, so it is one on Bluetooth.
/// What the app itself last changed is only in the report the app writes: this is another program.
pub(crate) fn check(cli: &Cli, query: &str) -> Option<Result<Report, Failure>> {
    let devices = start(cli).ok()?;
    devices.listed().wait().ok()?;
    let device = find(&devices, query).ok()?;
    check::announce(&line_name(&device));
    let report = devices.check(device.peripheral.id).wait();
    Some(report.map_err(|e| failed(&e)))
}

fn line_name(device: &InputSnapshot) -> String {
    let name = device.peripheral.name.as_deref();
    name.unwrap_or("the device").to_owned()
}

pub(crate) fn start(cli: &Cli) -> Result<InputDevices, Failure> {
    let key = dc_api::load_or_create_id_key(&app::data_dir()?)
        .map_err(|e| Failure::new(1, e.to_string()))?;
    let repaint: dc_api::Repaint = Arc::new(|| {});
    #[cfg(feature = "replay")]
    if let Some(path) = cli.replay.first() {
        let recording = std::fs::read_to_string(path)
            .map_err(|e| Failure::new(USAGE, format!("Cannot read {}: {e}", path.display())))?;
        return InputDevices::replay(&recording, key, Clock::system(), repaint)
            .map_err(|_| Failure::new(USAGE, "This is not a recording of a mouse or keyboard."));
    }
    #[cfg(not(feature = "replay"))]
    let _ = cli;
    let dir = app::data_dir()?;
    InputDevices::start(key, Some(&dir), Clock::system(), repaint).map_err(|e| failed(&e))
}

/// The devices, each once: not the receiver of one that is on its cable.
pub(crate) fn shown(devices: &InputDevices) -> Vec<InputSnapshot> {
    input_devices::once_each(&devices.snapshots())
}

/// `devices` with the batteries that the system reads: those come from the system's list, which is asked only when one
/// of them needs it. Never beside replayed ones. Without the list the line says where the battery is.
fn with_batteries(cli: &Cli, devices: Vec<InputSnapshot>) -> Vec<InputSnapshot> {
    #[cfg(feature = "replay")]
    let replayed = !cli.replay.is_empty();
    #[cfg(not(feature = "replay"))]
    let replayed = {
        let _ = cli;
        false
    };
    if replayed || devices.iter().all(|s| !s.battery_from_system) {
        return devices;
    }
    // The devices themselves were read with the same key, so it is there.
    let key = app::data_dir().map(|dir| dc_api::load_or_create_id_key(&dir));
    let Ok(Ok(key)) = key else { return devices };
    let wake = Arc::new(app::Wake::default());
    let woken = Arc::clone(&wake);
    let system = SystemBatteries::start(key, Clock::system(), Arc::new(move || woken.notify()));
    let start = Instant::now();
    while system.view().status() == SystemStatus::NotReadYet && start.elapsed() < SYSTEM_LIMIT {
        wake.wait(TICK);
    }
    let (_, others) = system.view().beside(&[]);
    input_devices::with_system_batteries(&devices, &others)
}

/// `device` as it is now, with its battery also where the system reads it.
fn whole(cli: &Cli, devices: &InputDevices, device: InputSnapshot) -> InputSnapshot {
    let id = device.peripheral.id;
    let all = with_batteries(cli, devices.snapshots());
    all.into_iter()
        .find(|s| s.peripheral.id == id)
        .unwrap_or(device)
}

fn list(cli: &Cli, devices: &InputDevices) -> Result<u8, Failure> {
    let all = input_devices::once_each(&with_batteries(cli, devices.snapshots()));
    if cli.json {
        say(&input_devices::json_devices(&all))?;
    } else if all.is_empty() {
        say("No supported mouse or keyboard is plugged in.")?;
    } else {
        for s in &all {
            say(&line(s))?;
        }
    }
    let closed = |s: &&InputSnapshot| s.state == InputState::NoAccess;
    let mut why: Vec<&str> = all
        .iter()
        .filter(closed)
        .map(|s| s.left_alone().unwrap_or(NO_ACCESS_SETTINGS))
        .collect();
    why.sort_unstable();
    why.dedup();
    if !why.is_empty() {
        return Err(Failure::new(1, format!("{}.", why.join(".\n"))));
    }
    Ok(0)
}

/// The one device `query` names.
pub(crate) fn find(devices: &InputDevices, query: &str) -> Result<InputSnapshot, Failure> {
    let prefix = (query.len() >= MIN_PREFIX && query.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| query.to_ascii_lowercase());
    let mut found: Vec<InputSnapshot> = shown(devices)
        .into_iter()
        .filter(|s| {
            s.peripheral.name.as_deref() == Some(query)
                || prefix
                    .as_deref()
                    .is_some_and(|p| s.peripheral.id.to_string().starts_with(p))
        })
        .collect();
    match (found.pop(), found.is_empty()) {
        (Some(one), true) => Ok(one),
        (Some(_), false) => Err(Failure::new(
            USAGE,
            format!(
                "\"{query}\" matches several devices. Give the id instead (at least {MIN_PREFIX} \
                 characters of it)."
            ),
        )),
        (None, _) => Err(Failure::new(
            USAGE,
            format!(
                "No mouse or keyboard matches \"{query}\". Give its exact name or at least \
                 {MIN_PREFIX} characters of its id; `dcx input list` shows both."
            ),
        )),
    }
}

/// `device` as it is now.
pub(crate) fn now(devices: &InputDevices, device: InputSnapshot) -> InputSnapshot {
    let same = |s: &InputSnapshot| s.peripheral.id == device.peripheral.id;
    devices.snapshots().into_iter().find(same).unwrap_or(device)
}

fn status(cli: &Cli, devices: &InputDevices, query: &str) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let read =
        crate::corsair_wake::after_wake(|| devices.read_settings(device.peripheral.id).wait());
    let device = whole(cli, devices, device);
    if cli.json {
        say(&input_devices::json_device(&device))?;
    } else {
        say(&line(&device))?;
        if device
            .settings
            .as_ref()
            .is_some_and(|s| s.offers.is_empty())
        {
            say("  Nothing to set.")?;
        }
        for offer in device.settings.iter().flat_map(|s| &s.offers) {
            say(&setting_line(&device, offer))?;
            say(&crate::render::value_line("", &allowed(offer)))?;
        }
        if let Some(text) = device.through_helper() {
            say(text)?;
        }
        if let Some(text) = device.settings_not_tried() {
            say(&text)?;
        }
        if let Some(text) = device.settings_change_notice() {
            say(text)?;
        }
        if let Some(kept) = device.settings.as_ref().and_then(|s| s.kept_copy) {
            let file = (kept == KeptCopy::Damaged).then(|| kept_file(device.peripheral.id));
            let file = file.map_or_else(String::new, |f| format!(" {f}"));
            say(&format!("{} {}{file}", kept.title(), kept.words()))?;
            if kept.can_put_back() {
                say("`dcx input put-settings-back <device>` writes them back.")?;
            }
            if kept.can_keep() {
                say(if kept.blocks() {
                    "`dcx input keep-settings <device>` keeps what the mouse holds."
                } else {
                    "`dcx input keep-settings <device>` dismisses this."
                })?;
            }
        }
        let first = device.settings.as_ref();
        if first.is_some_and(|s| s.by_hand_only && s.kept_copy.is_none()) {
            say(&format!("{WHOLE_BLOCK_TITLE} {WHOLE_BLOCK}"))?;
        }
        if let Some(why) = device.settings.as_ref().and_then(|s| s.left_out) {
            say(why)?;
        }
    }
    match read {
        // Of some keyboards only how the keys react is known.
        Err(ApiError::NotSupported { .. })
            if !cli.json && devices.read_keys(device.peripheral.id).wait().is_ok() =>
        {
            say(ONLY_KEYS)?;
        }
        read => read.map_err(|e| failed(&e))?,
    }
    Ok(0)
}

const ONLY_KEYS: &str = "Device Center knows no other settings of this device yet. `dcx input keys` shows its keys and how they react.";

/// Reads the settings of the device, for what it takes.
fn settings(devices: &InputDevices, id: DeviceId) -> Result<InputSettings, Failure> {
    let read = crate::corsair_wake::after_wake(|| devices.read_settings(id).wait());
    read.map_err(|e| failed(&e))?;
    let all = devices.snapshots();
    let device = all.into_iter().find(|s| s.peripheral.id == id);
    device
        .and_then(|s| s.settings)
        .ok_or_else(|| Failure::new(1, "The device is not there any more."))
}

fn set(
    cli: &Cli,
    devices: &InputDevices,
    query: &str,
    change: Option<&InputChange>,
) -> Result<u8, Failure> {
    let json = cli.json;
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    let has = settings(devices, id)?;
    let device = now(devices, device);
    let Some(change) = change else {
        return Err(Failure::new(
            USAGE,
            format!("Give a setting.{}", choices(&has)),
        ));
    };
    let setting = change.setting(&has).map_err(|e| Failure::new(USAGE, e))?;
    let field = setting.field();
    // Before the change goes out.
    if has.by_hand_only && has.kept_copy.is_none() {
        writeln!(io::stderr().lock(), "{WHOLE_BLOCK_TITLE} {WHOLE_BLOCK}")?;
    }
    if let Some(text) = device.settings_change_notice()
        && has
            .offers
            .iter()
            .any(|offer| offer.field == field && offer.read_only.is_none() && offer.takes(&setting))
    {
        let mut stderr = io::stderr().lock();
        writeln!(stderr, "{text}")?;
        if has.not_tried.contains(&field) {
            writeln!(
                stderr,
                "This change has not been tested on this model with Device Center."
            )?;
        }
    }
    match crate::corsair_wake::after_wake(|| devices.set(id, setting.clone()).wait()) {
        Ok(outcome) => {
            let device = if json {
                whole(cli, devices, device)
            } else {
                now(devices, device)
            };
            if json {
                say(&input_devices::json_outcome(&device, outcome))?;
            }
            match outcome {
                WriteOutcome::Confirmed => {
                    if !json {
                        say("Confirmed")?;
                    }
                    Ok(0)
                }
                WriteOutcome::NotStored | WriteOutcome::NotConfirmed => {
                    if !json {
                        say(&not_confirmed(&device, field))?;
                    }
                    Ok(NOT_CONFIRMED)
                }
            }
        }
        Err(ApiError::InvalidValue { what }) => {
            let offer = has.offers.iter().find(|o| o.field == field);
            Err(Failure::new(
                USAGE,
                format!(
                    "That is not a {what} this device takes. It takes {}.",
                    offer.map_or_else(String::new, allowed)
                ),
            ))
        }
        Err(e @ ApiError::FeatureNotOnModel { .. }) => Err(Failure::new(
            USAGE,
            format!("{}{}", sentence(&e.to_string()), choices(&has)),
        )),
        Err(e) => Err(failed(&e)),
    }
}

fn not_confirmed(device: &InputSnapshot, field: InputField) -> String {
    let settings = device.settings.as_ref();
    let offer = settings.and_then(|s| s.offers.iter().find(|o| o.field == field));
    let now = offer.map_or_else(String::new, |o| {
        format!(" {}", setting_line(device, o).trim_start())
    });
    format!("Not confirmed by the device.{now}")
}

/// The settings that can be changed, and what each takes.
fn choices(has: &InputSettings) -> String {
    let mut text = String::new();
    for offer in has.offers.iter().filter(|o| o.read_only.is_none()) {
        text.push_str("\n  ");
        text.push_str(&word(offer));
        text.push_str(": ");
        text.push_str(&allowed(offer));
    }
    if text.is_empty() {
        return " Nothing can be changed on this device.".to_owned();
    }
    format!(" This device has:{text}")
}

fn word(offer: &Offer) -> String {
    let word = field_word(offer.field);
    match offer.field {
        InputField::Light(zone) | InputField::Brightness(zone) => {
            format!("{word} --zone {}", zone_word(zone))
        }
        InputField::Sleep(timer) => format!("{word} {}", timer_word(timer)),
        InputField::KeyOff(key) => format!("{word} {}", lock_word(key)),
        InputField::LitFor(state) => format!("{word} {}", lit_word(state)),
        InputField::Dpi
        | InputField::LiftOff
        | InputField::StraightLines
        | InputField::MotionSync
        | InputField::RippleControl
        | InputField::SensorMode
        | InputField::ArrowSwap
        | InputField::OnboardProfiles
        | InputField::Layers
        | InputField::KeySystem
        | InputField::LayoutOptions
        | InputField::DpiStages
        | InputField::StageColours
        | InputField::DpiShift
        | InputField::DpiStart
        | InputField::DpiActive
        | InputField::PollingRate
        | InputField::SleepAfter
        | InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
        | InputField::Haptics
        | InputField::WheelForce
        | InputField::WheelRelease
        | InputField::WheelStage
        | InputField::KeyLight
        | InputField::ScrollReversed
        | InputField::KeysLit
        | InputField::PerformanceMode
        | InputField::ThumbWheelReversed
        | InputField::Rotation
        | InputField::DynamicSensitivity
        | InputField::SensitivityCurve
        | InputField::ReceiverLamp
        | InputField::ReceiverLamps
        | InputField::ScreenBrightness
        | InputField::More(_)
        | InputField::CrownSmooth
        | InputField::PointerSpeed
        | InputField::RapidAllTheWay
        | InputField::FnKeysFirst
        | InputField::Profile => word.to_owned(),
    }
}

/// The light a zone has now, when that is known.
pub(crate) fn current(has: &InputSettings, field: InputField) -> Option<&InputSetting> {
    match has.values.get(&field)? {
        Reading::Value { value, .. } => Some(value.shown()),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

/// The light in a setting.
pub(crate) fn light_of(setting: &InputSetting) -> Option<Light> {
    if let InputSetting::Light(_, light) = setting {
        Some(*light)
    } else {
        None
    }
}

pub(crate) fn failed(error: &ApiError) -> Failure {
    let text = match error {
        // The common sentence is about connecting over Bluetooth.
        ApiError::NotConnected => "the device is asleep, switched off or unplugged".to_owned(),
        ApiError::DeviceUnknown => "the device is not there any more".to_owned(),
        ApiError::FeatureNotOnModel { .. }
        | ApiError::WritePending
        | ApiError::InvalidValue { .. }
        | ApiError::Refused { .. }
        | ApiError::TimerNotOurs { .. }
        | ApiError::ChangedMore { .. }
        | ApiError::SentInPart
        | ApiError::ControlChannelBusy
        | ApiError::HeldBySystem
        | ApiError::ConnectionRefused
        | ApiError::Transport(_)
        | ApiError::StateUnknown { .. }
        | ApiError::ConnectFailed
        | ApiError::LinkNotConfirmed { .. }
        | ApiError::BluetoothOff
        | ApiError::NoBluetoothAdapter
        | ApiError::BluetoothServiceGone
        | ApiError::PermissionDenied
        | ApiError::TooManyRequests
        | ApiError::NotSupported { .. }
        | ApiError::IdKey(_)
        | ApiError::Startup(_)
        | ApiError::CorsairCoolingDown { .. }
        | ApiError::CorsairWakeUnavailable
        | ApiError::Shutdown => error.to_string(),
    };
    Failure::new(1, sentence(&text))
}

pub(crate) fn sentence(text: &str) -> String {
    format!("{}.", crate::capitalised(text).trim_end_matches('.'))
}
