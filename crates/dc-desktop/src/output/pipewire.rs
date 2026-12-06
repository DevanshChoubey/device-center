//! The default output through PipeWire: `pw-dump`'s `default` metadata names the sink in use
//! (`default.audio.sink`, `{"name": …}`); a Bluetooth sink is a node whose name begins with
//! `bluez_output.` followed by the address, or which carries `api.bluez5.address`. The output
//! of `pw-dump` holds addresses and device names: it is parsed here and never logged.

use std::io::{ErrorKind, Read as _};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{Output, Outputs};
use crate::DesktopError;
use crate::mic::{DeviceIds, parse_address};

/// `pw-dump` that has not finished in this time is stopped and taken as failed.
const TIMEOUT: Duration = Duration::from_secs(3);
/// More output than this is not read.
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
/// The node name prefix of a Bluetooth sink (WirePlumber's `bluez_output.<address>…`).
const BLUEZ_OUTPUT: &str = "bluez_output.";

/// The default output of this user's PipeWire.
#[derive(Debug)]
pub(super) struct PipeWireOutput {
    ids: DeviceIds,
}

impl PipeWireOutput {
    /// Reaches PipeWire on each read (nothing is run here).
    pub(super) fn new(ids: DeviceIds) -> Self {
        Self { ids }
    }
}

impl Outputs for PipeWireOutput {
    fn read(&mut self) -> Result<Output, DesktopError> {
        parse(&run_pw_dump()?, &self.ids)
    }
}

/// What `pw-dump`'s JSON says this computer plays to.
pub(super) fn parse(json: &str, ids: &DeviceIds) -> Result<Output, DesktopError> {
    let objects: Vec<Value> = serde_json::from_str(json).map_err(|_| {
        DesktopError::Refused("the sound system's answer could not be read".to_owned())
    })?;
    let Some(name) = objects.iter().find_map(default_sink) else {
        return Ok(Output::NoDefault);
    };
    let props = objects
        .iter()
        .filter(|o| o.get("type").and_then(Value::as_str) == Some("PipeWire:Interface:Node"))
        .filter_map(|o| o.get("info")?.get("props"))
        .find(|p| p.get("node.name").and_then(Value::as_str) == Some(name));
    let address = props
        .and_then(|p| p.get("api.bluez5.address")?.as_str())
        .or_else(|| name.strip_prefix(BLUEZ_OUTPUT))
        .and_then(parse_address);
    Ok(address.map_or(Output::NotBluetooth, |a| Output::Bluetooth(ids.of(a))))
}

/// The name of the sink in use, from the `default` metadata object.
fn default_sink(object: &Value) -> Option<&str> {
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
    if text(object, "type").as_deref() != Some("PipeWire:Interface:Metadata")
        || object
            .get("props")
            .and_then(|p| text(p, "metadata.name"))
            .as_deref()
            != Some("default")
    {
        return None;
    }
    object
        .get("metadata")?
        .as_array()?
        .iter()
        .find(|m| m.get("key").and_then(Value::as_str) == Some("default.audio.sink"))?
        .get("value")?
        .get("name")?
        .as_str()
}

/// Runs `pw-dump` with a bounded wait. Not installed (or failing) means PipeWire cannot be read
/// ([`DesktopError::NoService`]).
fn run_pw_dump() -> Result<String, DesktopError> {
    let mut child = Command::new("pw-dump")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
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
    let until = Instant::now().checked_add(TIMEOUT);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if until.is_none_or(|until| Instant::now() >= until) {
            let _ignored = child.kill();
            let _ignored = child.wait();
            return Err(DesktopError::Refused(
                "pw-dump did not answer in time".to_owned(),
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if !status.success() {
        return Err(DesktopError::NoService);
    }
    match output.recv_timeout(TIMEOUT) {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(e)) => Err(DesktopError::Io(e.kind().to_string())),
        Err(_) => Err(DesktopError::Refused(
            "pw-dump did not answer in time".to_owned(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use dc_core::DeviceId;
    use serde_json::json;

    use super::*;

    const A2DP: &str = include_str!("../../tests/fixtures/pw_dump_a2dp_observed.json");
    const HEADSET: [u8; 6] = [0x02, 0, 0, 0, 0, 0x01];

    fn ids() -> DeviceIds {
        DeviceIds::new(|a| {
            let mut bytes = [0u8; 16];
            for (out, b) in bytes.iter_mut().zip(a) {
                *out = b;
            }
            DeviceId::from_bytes(bytes)
        })
    }

    fn dump() -> Vec<Value> {
        let file: Value = serde_json::from_str(A2DP).unwrap();
        serde_json::from_value(file["dump"].clone()).unwrap()
    }

    fn parsed(dump: &[Value]) -> Result<Output, DesktopError> {
        parse(&serde_json::to_string(dump).unwrap(), &ids())
    }

    fn set_default_sink(dump: &mut [Value], name: &str) {
        let meta = dump
            .iter_mut()
            .find(|o| o["props"]["metadata.name"] == "default")
            .unwrap();
        for entry in meta["metadata"].as_array_mut().unwrap() {
            if entry["key"] == "default.audio.sink" {
                entry["value"] = json!({ "name": name });
            }
        }
    }

    // observed: tests/fixtures/pw_dump_a2dp_observed.json (its provenance line): the default
    // sink is the headset's `bluez_output.02:00:00:00:00:01`.
    #[test]
    fn the_observed_dump_plays_to_the_headset() {
        assert_eq!(parsed(&dump()), Ok(Output::Bluetooth(ids().of(HEADSET))));
    }

    // observed, changed: the same dump with the default sink set to its built-in card's name
    // form (`alsa_output.…`), which is no Bluetooth device.
    #[test]
    fn a_sink_that_is_not_bluetooth_is_not_headphones() {
        let mut dump = dump();
        set_default_sink(&mut dump, "alsa_output.pci-0000_00_1f.3.analog-stereo");
        assert_eq!(parsed(&dump), Ok(Output::NotBluetooth));
    }

    // observed, changed: the internal Bluetooth sink node (144) carries `api.bluez5.address`
    // although its name has the `_` form; the address is taken from the node.
    #[test]
    fn a_bluetooth_node_is_known_by_its_address_property() {
        let mut dump = dump();
        set_default_sink(&mut dump, "bluez_output.02_00_00_00_00_01.1");
        assert_eq!(parsed(&dump), Ok(Output::Bluetooth(ids().of(HEADSET))));
    }

    #[test]
    fn no_default_metadata_names_no_output_and_bad_json_is_an_error() {
        let dump: Vec<Value> = dump()
            .into_iter()
            .filter(|o| o["props"]["metadata.name"] != "default")
            .collect();
        assert_eq!(parsed(&dump), Ok(Output::NoDefault));
        assert!(matches!(parse("{", &ids()), Err(DesktopError::Refused(_))));
    }
}
