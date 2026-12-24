//! The headset microphone through WirePlumber (PipeWire's session manager): `pw-dump` reads,
//! `wpctl` writes. Both are run as programs with a bounded wait; their output is parsed here and
//! never logged (it holds addresses and device names).
//!
//! What is read (`pw-dump`'s JSON):
//! - a Bluetooth headset is a `PipeWire:Interface:Device` with `device.api` `bluez5`; its
//!   address is `api.bluez5.address`, its link the name of its active `Profile` param
//!   (`headset-head-unit…` is call quality, anything else music quality). Its audio nodes name
//!   the profile too (`api.bluez5.profile`), and they win: they are made anew at each change,
//!   while `Profile` was seen one change behind (PipeWire 1.6.8, `docs/music-quality.md`);
//! - its microphone is the `Audio/Source` node named `bluez_input.…` whose `device.id` is the
//!   headset's object id; muted is the node's `Props` param `mute`;
//! - another microphone is any other `Audio/Source` node, unless its sound card says nothing is
//!   plugged into it (its active `Route` has `available` `no`: an empty microphone socket);
//! - Keep music quality is WirePlumber 0.5's `bluetooth.autoswitch-to-headset-profile` in the
//!   `sm-settings` metadata, turned off. Without it the session manager is not WirePlumber 0.5,
//!   and nothing can be changed ([`DesktopError::NoService`]).
//!
//! WirePlumber keeps the setting over its own restart, the headset's reconnect and the
//! computer's. What the setting does not do is end call quality: turned off while an app uses the
//! headset microphone, WirePlumber also drops the hook that would put the music profile back, and
//! the headset stays in call quality for good. So Keep music quality also puts it back itself.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Read as _};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use dc_core::DeviceId;
use serde_json::Value;

use super::{
    CONFIRM_EVERY, CONFIRM_TRIES, DeviceIds, Headset, Keep, MicReading, Microphones, Quality,
    confirm, keep_is, mute_is, parse_address,
};
use crate::DesktopError;
use crate::codec::wireplumber::{Card, parse as parse_cards};

/// A program that has not finished in this time is stopped and taken as failed.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(3);
/// More output than this is not read (a `pw-dump` of a busy system is well under it).
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
/// The WirePlumber setting that switches a headset to call quality when an app records.
const AUTOSWITCH: &str = "bluetooth.autoswitch-to-headset-profile";

/// The microphones of this user's PipeWire, through WirePlumber.
#[derive(Debug)]
pub struct WirePlumber {
    ids: DeviceIds,
    /// The music profile each headset was last seen on, to put back after call quality.
    music: BTreeMap<DeviceId, String>,
    /// WirePlumber's settings were read in this run, so this computer has it: when they are
    /// missing later it is restarting, not absent.
    seen: bool,
}

impl WirePlumber {
    /// Reaches WirePlumber on each call (nothing is run here).
    #[must_use]
    pub fn new(ids: DeviceIds) -> Self {
        Self {
            ids,
            music: BTreeMap::new(),
            seen: false,
        }
    }

    /// The reading, with each headset's microphone node id (what `wpctl` takes).
    fn dump(&mut self) -> Result<(MicReading, BTreeMap<DeviceId, u64>), DesktopError> {
        let json = run("pw-dump", &[], TIMEOUT);
        self.take(json)
    }

    /// Takes in what `pw-dump` printed.
    pub(crate) fn take(
        &mut self,
        json: Result<String, DesktopError>,
    ) -> Result<(MicReading, BTreeMap<DeviceId, u64>), DesktopError> {
        let read = json.and_then(|json| {
            let read = parse(&json, &self.ids)?;
            self.remember(&json, &read.0);
            Ok(read)
        });
        match read {
            Ok(read) => {
                self.seen = true;
                Ok(read)
            }
            Err(DesktopError::NoService) if self.seen => Err(DesktopError::Refused(
                "the sound system is not running now".to_owned(),
            )),
            Err(error) => Err(error),
        }
    }

    /// Remembers the music profile of each headset that is on one.
    fn remember(&mut self, json: &str, reading: &MicReading) {
        for card in parse_cards(json, &self.ids).unwrap_or_default() {
            let in_call = reading
                .headsets
                .get(&card.device)
                .is_some_and(|h| h.quality == Quality::Call);
            if !in_call && card.music.iter().any(|p| p.name == card.active) {
                self.music.insert(card.device, card.active);
            }
        }
    }

    /// Puts every headset in call quality back on its music profile, and returns what reads
    /// then. A headset that stays in call quality reads so: the setting itself was confirmed.
    fn put_back(&mut self, reading: MicReading) -> Result<MicReading, DesktopError> {
        if !in_call(&reading) {
            return Ok(reading);
        }
        let json = run("pw-dump", &[], TIMEOUT)?;
        for (object, index) in to_put_back(&json, &self.ids, &self.music)? {
            run(
                "wpctl",
                &["set-profile", &object.to_string(), &index.to_string()],
                TIMEOUT,
            )?;
        }
        confirm(
            CONFIRM_TRIES,
            CONFIRM_EVERY,
            "the music profile",
            || self.read(),
            |r| !in_call(r),
        )
        .or_else(|_| self.read())
    }
}

impl Microphones for WirePlumber {
    fn read(&mut self) -> Result<MicReading, DesktopError> {
        self.dump().map(|(reading, _)| reading)
    }

    fn set_mute(&mut self, device: DeviceId, mute: bool) -> Result<MicReading, DesktopError> {
        let (_, nodes) = self.dump()?;
        let node = nodes.get(&device).ok_or_else(|| {
            DesktopError::Refused("the sound system does not list this headset".to_owned())
        })?;
        run(
            "wpctl",
            &["set-mute", &node.to_string(), if mute { "1" } else { "0" }],
            TIMEOUT,
        )?;
        confirm(
            CONFIRM_TRIES,
            CONFIRM_EVERY,
            "the mute",
            || self.read(),
            |r| mute_is(r, device, mute),
        )
    }

    fn set_keep(&mut self, keep: bool) -> Result<MicReading, DesktopError> {
        // Keep on is the switch to call quality turned off; saved, so it lasts.
        let autoswitch = if keep { "false" } else { "true" };
        run(
            "wpctl",
            &["settings", "--save", AUTOSWITCH, autoswitch],
            TIMEOUT,
        )?;
        confirm(
            CONFIRM_TRIES,
            CONFIRM_EVERY,
            "the setting",
            || self.read(),
            |r| keep_is(r, keep),
        )
        .and_then(|reading| {
            if keep {
                self.put_back(reading)
            } else {
                Ok(reading)
            }
        })
    }
}

fn in_call(reading: &MicReading) -> bool {
    reading
        .headsets
        .values()
        .any(|h| h.quality == Quality::Call)
}

/// For each headset in call quality, its object id and the index of the music profile to put it
/// on: the one it was last seen on, else the one WirePlumber keeps for it, else the first.
pub(crate) fn to_put_back(
    json: &str,
    ids: &DeviceIds,
    seen: &BTreeMap<DeviceId, String>,
) -> Result<Vec<(u64, i64)>, DesktopError> {
    let objects = objects(json)?;
    let (reading, _) = parse(json, ids)?;
    let calls = |card: &Card| {
        reading
            .headsets
            .get(&card.device)
            .is_some_and(|h| h.quality == Quality::Call)
    };
    Ok(parse_cards(json, ids)?
        .iter()
        .filter(|card| calls(card))
        .filter_map(|card| {
            let named = |name: &str| card.music.iter().find(|p| p.name == name);
            let kept = || named(kept_profile(&objects, card.object)?);
            seen.get(&card.device)
                .and_then(|name| named(name))
                .or_else(kept)
                .or_else(|| card.music.first())
                .map(|p| (card.object, p.index))
        })
        .collect())
}

/// The profile WirePlumber keeps for the device `object`: its `default-profile` metadata, by the
/// device's name.
fn kept_profile(objects: &[Value], object: u64) -> Option<&str> {
    let device = objects
        .iter()
        .find(|o| o.get("id").and_then(Value::as_u64) == Some(object))?;
    let name = text(props_of(device, "Device")?, "device.name")?;
    objects
        .iter()
        .find_map(|o| metadata(o, "default-profile"))?
        .iter()
        .find(|m| m.get("key").and_then(Value::as_str) == Some(name))?
        .get("value")?
        .as_str()
}

/// The entries of the metadata object of this name.
fn metadata<'a>(object: &'a Value, name: &str) -> Option<&'a [Value]> {
    (object.get("type")?.as_str()? == "PipeWire:Interface:Metadata"
        && object.get("props")?.get("metadata.name")?.as_str()? == name)
        .then(|| object.get("metadata")?.as_array())
        .flatten()
        .map(Vec::as_slice)
}

fn objects(json: &str) -> Result<Vec<Value>, DesktopError> {
    serde_json::from_str(json).map_err(|_| {
        DesktopError::Refused("the sound system's answer could not be read".to_owned())
    })
}

/// Runs `program` with `args` and returns what it printed. A program that is not installed, or
/// that fails, means WirePlumber cannot be used ([`DesktopError::NoService`]); one that does not
/// finish in `timeout` is stopped.
pub(crate) fn run(program: &str, args: &[&str], timeout: Duration) -> Result<String, DesktopError> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                // Not installed: this computer's sound system is not WirePlumber.
                DesktopError::NoService
            } else {
                DesktopError::Io(e.kind().to_string())
            }
        })?;
    let (sender, output) = mpsc::sync_channel(1);
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut text = String::new();
            let read = stdout.take(MAX_OUTPUT).read_to_string(&mut text);
            let _ignored = sender.send(read.map(|_| text));
        });
    }
    let until = Instant::now().checked_add(timeout);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if until.is_none_or(|until| Instant::now() >= until) {
            let _ignored = child.kill();
            let _ignored = child.wait();
            return Err(DesktopError::Refused(format!(
                "{program} did not answer in time"
            )));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if !status.success() {
        tracing::debug!(program, code = ?status.code(), "the sound system program failed");
        return Err(DesktopError::NoService);
    }
    match output.recv_timeout(timeout) {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(e)) => Err(DesktopError::Io(e.kind().to_string())),
        Err(_) => Err(DesktopError::Refused(format!(
            "{program} did not answer in time"
        ))),
    }
}

/// Reads `pw-dump`'s JSON: the reading, and each headset's microphone node id.
pub(crate) fn parse(
    json: &str,
    ids: &DeviceIds,
) -> Result<(MicReading, BTreeMap<DeviceId, u64>), DesktopError> {
    let objects = objects(json)?;
    let keep = objects
        .iter()
        .find_map(|o| autoswitch(o, "sm-settings"))
        .or_else(|| {
            objects
                .iter()
                .find_map(|o| autoswitch(o, "schema-sm-settings"))
        })
        .ok_or(DesktopError::NoService)?;
    // Headset object id: (device id, call quality).
    let mut cards = BTreeMap::new();
    for object in &objects {
        if let Some((object_id, address, quality)) = card(object) {
            let quality = quality_of_nodes(&objects, object_id).unwrap_or(quality);
            cards.insert(object_id, (ids.of(address), quality));
        }
    }
    let mut reading = MicReading {
        headsets: BTreeMap::new(),
        keep: if keep { Keep::Off } else { Keep::On },
        other_mic: false,
    };
    let mut nodes = BTreeMap::new();
    for object in &objects {
        let Some(props) = props_of(object, "Node") else {
            continue;
        };
        if text(props, "media.class") != Some("Audio/Source") {
            continue;
        }
        let headset_mic = text(props, "node.name").is_some_and(|n| n.starts_with("bluez_input."));
        if !headset_mic {
            if text(props, "node.name").is_some_and(|n| !n.starts_with("bluez_"))
                && !unplugged(&objects, props)
            {
                reading.other_mic = true;
            }
            continue;
        }
        let card = props
            .get("device.id")
            .and_then(Value::as_u64)
            .and_then(|id| cards.get(&id));
        let (Some((device, quality)), Some(muted), Some(node)) = (
            card,
            muted(object),
            object.get("id").and_then(Value::as_u64),
        ) else {
            // A microphone whose headset or mute cannot be read is left out, never guessed.
            continue;
        };
        reading.headsets.insert(
            *device,
            Headset {
                muted,
                quality: *quality,
            },
        );
        nodes.insert(*device, node);
    }
    Ok((reading, nodes))
}

/// The `info.props` of an object of this interface (`Node`, `Device`).
fn props_of<'a>(object: &'a Value, interface: &str) -> Option<&'a Value> {
    let kind = object.get("type")?.as_str()?;
    (kind == format!("PipeWire:Interface:{interface}"))
        .then(|| object.get("info")?.get("props"))
        .flatten()
}

fn text<'a>(props: &'a Value, key: &str) -> Option<&'a str> {
    props.get(key)?.as_str()
}

/// A Bluetooth headset: its object id, address and what its link carries.
fn card(object: &Value) -> Option<(u64, [u8; 6], Quality)> {
    let props = props_of(object, "Device")?;
    if text(props, "device.api") != Some("bluez5") {
        return None;
    }
    let address = parse_address(text(props, "api.bluez5.address")?)?;
    let profile = object
        .get("info")?
        .get("params")?
        .get("Profile")?
        .as_array()?
        .first()?
        .get("name")?
        .as_str()?;
    Some((object.get("id")?.as_u64()?, address, quality_of(profile)))
}

/// What the audio nodes of the headset `card` carry; `None` when none names its profile.
fn quality_of_nodes(objects: &[Value], card: u64) -> Option<Quality> {
    let mut found = None;
    for object in objects {
        let Some(props) = props_of(object, "Node") else {
            continue;
        };
        if props.get("device.id").and_then(Value::as_u64) != Some(card) {
            continue;
        }
        match text(props, "api.bluez5.profile").map(quality_of) {
            Some(Quality::Call) => return Some(Quality::Call),
            Some(Quality::Music) => found = Some(Quality::Music),
            None => {}
        }
    }
    found
}

/// Whether the sound card of this microphone says nothing is plugged into it. Not known is not
/// "unplugged".
fn unplugged(objects: &[Value], node: &Value) -> bool {
    let route = || {
        let card = node.get("device.id")?.as_u64()?;
        let part = node.get("card.profile.device")?.as_u64()?;
        objects
            .iter()
            .find(|o| o.get("id").and_then(Value::as_u64) == Some(card))?
            .get("info")?
            .get("params")?
            .get("Route")?
            .as_array()?
            .iter()
            .find(|r| {
                r.get("device").and_then(Value::as_u64) == Some(part)
                    && r.get("direction").and_then(Value::as_str) == Some("Input")
            })?
            .get("available")?
            .as_str()
    };
    route() == Some("no")
}

/// What a headset's active profile carries.
pub(crate) fn quality_of(profile: &str) -> Quality {
    if profile.starts_with("headset-head-unit") {
        Quality::Call
    } else {
        Quality::Music
    }
}

/// The node's `Props` param `mute`.
fn muted(object: &Value) -> Option<bool> {
    object
        .get("info")?
        .get("params")?
        .get("Props")?
        .as_array()?
        .iter()
        .find_map(|p| p.get("mute")?.as_bool())
}

/// WirePlumber's switch to call quality, from its `sm-settings` metadata (the value in force),
/// or from `schema-sm-settings` (the default, used while no value is set).
fn autoswitch(object: &Value, metadata: &str) -> Option<bool> {
    self::metadata(object, metadata)?
        .iter()
        .filter(|m| m.get("key").and_then(Value::as_str) == Some(AUTOSWITCH))
        .find_map(|m| {
            let value = m.get("value")?;
            // The schema holds an object whose `default` is the value.
            bool_of(value.get("default").unwrap_or(value))
        })
}

fn bool_of(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(b) => Some(*b),
        Value::String(s) => s.parse().ok(),
        Value::Null | Value::Number(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

#[cfg(test)]
mod tests;
