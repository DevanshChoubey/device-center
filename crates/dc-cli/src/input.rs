//! `dcx input …`: the settings of mice and keyboards on USB, by their receiver or cable. They are not Bluetooth
//! devices, so none of this starts Bluetooth or asks the running app.

use std::sync::Arc;

use clap::Subcommand;
use dc_api::check::Report;
use dc_api::input_devices::{
    self, InputDevices, InputField, InputKeys, InputSetting, InputSettings, InputSnapshot,
    InputState, KeyChange, KeyPosition, Light, NO_ACCESS_SETTINGS, Offer, field_word, timer_word,
    zone_word,
};
use dc_api::{ApiError, WriteOutcome};
use dc_core::{Clock, DeviceId, Reading};

use crate::args::Cli;
use crate::args_input::InputChange;
use crate::render_input::{allowed, key_lines, keys_not_confirmed, line, setting_line};
use crate::select::MIN_PREFIX;
use crate::{Failure, NOT_CONFIRMED, USAGE, app, check, say};

/// What to do with the mice and keyboards on USB.
#[derive(Debug, Subcommand)]
pub(crate) enum InputCommand {
    /// One line per device: short id, name, whether it is on, battery.
    List,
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
        #[command(subcommand)]
        change: Option<InputChange>,
    },
    /// What each key or button of one device does, in the profile it uses. With `restore`, puts them all back.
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
        /// `play-pause`, `next-track`, `previous-track`, `stop`; or a key as on a US keyboard, with what is held
        /// with it: `a`, `f5`, `enter`, `arrow-up`, `keypad-1`, `ctrl+shift+c`, `right-alt`.
        #[arg(value_parser = key_change_of)]
        action: KeyChange,
    },
}

/// What to do with all keys of a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub(crate) enum KeysCommand {
    /// Put every key of the profile in use back as it was before the first change.
    Restore,
}

fn key_change_of(text: &str) -> Result<KeyChange, String> {
    input_devices::key_change(text)
        .ok_or_else(|| "not something a key can do; see `dcx input key --help`".to_owned())
}

/// Runs the command.
pub(crate) fn run(cli: &Cli, command: &InputCommand) -> Result<u8, Failure> {
    let devices = start(cli)?;
    // Where the app keeps them too: the first copy is of both.
    devices.keep_backups_in(&app::data_dir()?);
    devices.listed().wait().map_err(|e| failed(&e))?;
    match command {
        InputCommand::List => list(&devices, cli.json),
        InputCommand::Status { device } => status(&devices, device, cli.json),
        InputCommand::Keys { device, command } => match command {
            None => keys(&devices, device, cli.json),
            Some(KeysCommand::Restore) => change_keys(&devices, device, None, cli.json),
        },
        InputCommand::Key {
            device,
            key,
            action,
        } => change_keys(&devices, device, Some((key.as_str(), *action)), cli.json),
        InputCommand::Set { device, change } => set(&devices, device, change.as_ref(), cli.json),
    }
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

fn start(cli: &Cli) -> Result<InputDevices, Failure> {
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
    InputDevices::start(key, Clock::system(), repaint).map_err(|e| failed(&e))
}

/// The devices, each once: not the receiver of one that is on its cable.
fn shown(devices: &InputDevices) -> Vec<InputSnapshot> {
    input_devices::once_each(&devices.snapshots())
}

fn list(devices: &InputDevices, json: bool) -> Result<u8, Failure> {
    let all = shown(devices);
    if json {
        say(&input_devices::json_devices(&all))?;
    } else if all.is_empty() {
        say("No supported mouse or keyboard is plugged in.")?;
    } else {
        for s in &all {
            say(&line(s))?;
        }
    }
    if all.iter().any(|s| s.state == InputState::NoAccess) {
        return Err(Failure::new(1, format!("{NO_ACCESS_SETTINGS}.")));
    }
    Ok(0)
}

/// The one device `query` names.
fn find(devices: &InputDevices, query: &str) -> Result<InputSnapshot, Failure> {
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
fn now(devices: &InputDevices, device: InputSnapshot) -> InputSnapshot {
    let same = |s: &InputSnapshot| s.peripheral.id == device.peripheral.id;
    devices.snapshots().into_iter().find(same).unwrap_or(device)
}

fn status(devices: &InputDevices, query: &str, json: bool) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let read = devices.read_settings(device.peripheral.id).wait();
    let device = now(devices, device);
    if json {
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
    }
    read.map_err(|e| failed(&e))?;
    Ok(0)
}

/// Reads the settings of the device, for what it takes.
fn settings(devices: &InputDevices, id: DeviceId) -> Result<InputSettings, Failure> {
    let read = devices.read_settings(id).wait();
    read.map_err(|e| failed(&e))?;
    let all = devices.snapshots();
    let device = all.into_iter().find(|s| s.peripheral.id == id);
    device
        .and_then(|s| s.settings)
        .ok_or_else(|| Failure::new(1, "The device is not there any more."))
}

fn set(
    devices: &InputDevices,
    query: &str,
    change: Option<&InputChange>,
    json: bool,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    let has = settings(devices, id)?;
    let Some(change) = change else {
        return Err(Failure::new(
            USAGE,
            format!("Give a setting.{}", choices(&has)),
        ));
    };
    let setting = change.setting(&has).map_err(|e| Failure::new(USAGE, e))?;
    let field = setting.field();
    match devices.set(id, setting).wait() {
        Ok(outcome) => {
            let device = now(devices, device);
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
                WriteOutcome::NotConfirmed => {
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

fn keys(devices: &InputDevices, query: &str, json: bool) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let read = devices.read_keys(device.peripheral.id).wait();
    let device = now(devices, device);
    if json {
        say(&input_devices::json_device(&device))?;
    } else {
        say(&line(&device))?;
        for text in device.keys.iter().flat_map(key_lines) {
            say(&text)?;
        }
    }
    read.map_err(|e| failed(&e))?;
    Ok(0)
}

/// The key `query` names, of a device that has these.
fn key_of(has: &InputKeys, query: &str) -> Result<KeyPosition, Failure> {
    let plain = |text: &str| text.trim().to_lowercase().replace(' ', "-");
    let number = query.strip_prefix('#').and_then(|n| n.parse().ok());
    let mut found = has.offers.iter().filter(|o| match number {
        Some(number) => o.position == KeyPosition(number),
        None => plain(&o.name) == plain(query),
    });
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one.position),
        (Some(one), Some(other)) => Err(Failure::new(
            USAGE,
            format!(
                "\"{query}\" is the name of several keys. Give the number: \"#{}\" or \"#{}\".",
                one.position.0, other.position.0
            ),
        )),
        (None, _) => {
            let names: Vec<&str> = has.offers.iter().map(|o| o.name.as_str()).collect();
            Err(Failure::new(
                USAGE,
                format!(
                    "This device has no key \"{query}\". It has: {}.",
                    names.join("; ")
                ),
            ))
        }
    }
}

/// Changes one key, or puts all of them back (`None`).
fn change_keys(
    devices: &InputDevices,
    query: &str,
    one: Option<(&str, KeyChange)>,
    json: bool,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    let change = match one {
        None => devices.restore_keys(id),
        Some((key, action)) => {
            devices.read_keys(id).wait().map_err(|e| failed(&e))?;
            let read = now(devices, device.clone());
            let has = read
                .keys
                .ok_or_else(|| Failure::new(1, "The device is not there any more."))?;
            devices.set_key(id, key_of(&has, key)?, action)
        }
    };
    let outcome = change.wait().map_err(|e| failed(&e))?;
    let device = now(devices, device);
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
        WriteOutcome::NotConfirmed => {
            if !json {
                say(&keys_not_confirmed(&device))?;
            }
            Ok(NOT_CONFIRMED)
        }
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
        InputField::Dpi
        | InputField::ArrowSwap
        | InputField::Layers
        | InputField::LayoutOptions
        | InputField::DpiStages
        | InputField::PollingRate
        | InputField::SleepAfter
        | InputField::Debounce
        | InputField::Wheel
        | InputField::WheelAcceleration
        | InputField::SmartReel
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

fn failed(error: &ApiError) -> Failure {
    let text = match error {
        // The common sentence is about connecting over Bluetooth.
        ApiError::NotConnected => "the device is asleep, switched off or unplugged".to_owned(),
        ApiError::DeviceUnknown => "the device is not there any more".to_owned(),
        ApiError::FeatureNotOnModel { .. }
        | ApiError::WritePending
        | ApiError::InvalidValue { .. }
        | ApiError::Refused { .. }
        | ApiError::ControlChannelBusy
        | ApiError::HeldBySystem
        | ApiError::ConnectionRefused
        | ApiError::Transport(_)
        | ApiError::StateUnknown { .. }
        | ApiError::ConnectFailed
        | ApiError::LinkNotConfirmed { .. }
        | ApiError::BluetoothOff
        | ApiError::NoBluetoothAdapter
        | ApiError::PermissionDenied
        | ApiError::TooManyRequests
        | ApiError::NotSupported { .. }
        | ApiError::IdKey(_)
        | ApiError::Startup(_)
        | ApiError::Shutdown => error.to_string(),
    };
    Failure::new(1, sentence(&text))
}

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(char::to_uppercase);
    let text: String = first.into_iter().flatten().chain(chars).collect();
    format!("{}.", text.trim_end_matches('.'))
}
