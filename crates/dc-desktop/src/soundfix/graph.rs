//! What `pw-dump` says about the outputs and our filter. Its output holds addresses and device
//! names: it is parsed here and never logged.

use serde_json::Value;

use super::config::{NODE, OUT_NODE};
use crate::DesktopError;
use crate::mic::parse_address;

/// The sink `EasyEffects` creates (`EasyEffects` 7.1.0, `include/tags_pipewire.hpp`, `ee_sink_name`).
const EASY_EFFECTS_SINK: &str = "easyeffects_sink";

/// One Bluetooth output of this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sink {
    pub(crate) node: u64,
    pub(crate) address: [u8; 6],
    pub(crate) name: String,
}

/// Our filter, as `PipeWire` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Loaded {
    /// The node that takes the controls.
    pub(crate) node: u64,
    /// The nodes the corrected sound is linked into.
    pub(crate) plays_into: Vec<u64>,
}

/// What the sound system reads now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Graph {
    /// Whether the session manager can attach a filter to one output (WirePlumber 0.5, seen by
    /// its `sm-settings` metadata, as the microphone backend does).
    pub(crate) smart_filters: bool,
    pub(crate) easy_effects: bool,
    pub(crate) sinks: Vec<Sink>,
    pub(crate) filter: Option<Loaded>,
}

fn kind(object: &Value) -> &str {
    object
        .get("type")
        .and_then(Value::as_str)
        .and_then(|t| t.strip_prefix("PipeWire:Interface:"))
        .unwrap_or_default()
}

pub(crate) fn parse(json: &str) -> Result<Graph, DesktopError> {
    let objects: Vec<Value> = serde_json::from_str(json).map_err(|_| {
        DesktopError::Refused("the sound system's answer could not be read".to_owned())
    })?;
    let mut graph = Graph::default();
    let (mut capture, mut playback) = (None, None);
    let mut links = Vec::new();
    for object in &objects {
        let id = object.get("id").and_then(Value::as_u64);
        let info = object.get("info");
        match kind(object) {
            "Metadata" => {
                let name = object
                    .get("props")
                    .and_then(|p| p.get("metadata.name")?.as_str());
                if matches!(name, Some("sm-settings" | "schema-sm-settings")) {
                    graph.smart_filters = true;
                }
            }
            "Node" => {
                let Some(props) = info.and_then(|i| i.get("props")) else {
                    continue;
                };
                let text = |key: &str| props.get(key).and_then(Value::as_str);
                let (Some(id), Some(name)) = (id, text("node.name")) else {
                    continue;
                };
                if name == NODE {
                    capture = Some(id);
                } else if name == OUT_NODE {
                    playback = Some(id);
                } else if name == EASY_EFFECTS_SINK {
                    graph.easy_effects = true;
                } else if text("media.class") == Some("Audio/Sink")
                    && let Some(address) = text("api.bluez5.address").and_then(parse_address)
                {
                    let name = text("node.description").unwrap_or("Bluetooth output");
                    graph.sinks.push(Sink {
                        node: id,
                        address,
                        name: name.chars().filter(|c| !c.is_control()).collect(),
                    });
                }
            }
            "Link" => {
                let end = |key: &str| info.and_then(|i| i.get(key)?.as_u64());
                if info.and_then(|i| i.get("state")?.as_str()) != Some("error")
                    && let (Some(from), Some(to)) = (end("output-node-id"), end("input-node-id"))
                {
                    links.push((from, to));
                }
            }
            _ => {}
        }
    }
    graph.filter = capture.map(|node| Loaded {
        node,
        plays_into: links
            .iter()
            .filter(|(from, _)| Some(*from) == playback)
            .map(|(_, to)| *to)
            .collect(),
    });
    Ok(graph)
}
