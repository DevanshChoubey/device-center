//! For each reading of a device, whether the page can show a value, and why not.
//!
//! It walks the snapshot as `serde` writes it, so a reading that a brand adds is in the report
//! without a word here. Only the names of our own fields and our own reasons are taken from it,
//! never a value.

use dc_core::ReadError;
use serde_json::Value;

use crate::DeviceSnapshot;

/// Why a reading has no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum State {
    /// It has one, from the device.
    Shown,
    /// It has one from an earlier connection only.
    Old,
    /// The device, its model or this app has no such thing; the reason.
    NotHere(String),
    /// It was asked for and is missing.
    Missing(ReadError),
}

/// One reading, by the name of its field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Setting {
    pub(crate) name: String,
    pub(crate) state: State,
}

/// The fields of the snapshot that hold the readings of one family.
const FAMILIES: [&str; 17] = [
    "galaxy",
    "pixel",
    "nothing",
    "soundcore",
    "bose",
    "gfps",
    "oppo",
    "cambridge",
    "xiaomi",
    "sennheiser",
    "airpods",
    "edifier",
    "vivo",
    "earbuds",
    "jbl",
    "huawei",
    "jabra",
];

/// Every reading of `snapshot`, in the order of its fields. The readings of Sony devices stand in
/// every snapshot; for a device of another family they say nothing and are left out.
pub(crate) fn settings(snapshot: &DeviceSnapshot) -> Vec<Setting> {
    let Ok(Value::Object(fields)) = serde_json::to_value(snapshot) else {
        return Vec::new();
    };
    let family = FAMILIES
        .iter()
        .find_map(|name| fields.get(*name).filter(|v| v.is_object()));
    let mut out = Vec::new();
    for shared in ["battery", "firmware"] {
        if let Some(value) = fields.get(shared) {
            walk(shared, value, &mut out);
        }
    }
    match family {
        Some(value) => walk("", value, &mut out),
        None => {
            for (name, value) in &fields {
                let done = ["battery", "firmware"].contains(&name.as_str());
                if !done && !FAMILIES.contains(&name.as_str()) {
                    walk(name, value, &mut out);
                }
            }
        }
    }
    out
}

fn walk(name: &str, value: &Value, out: &mut Vec<Setting>) {
    if let Some(state) = state(value) {
        out.push(Setting {
            name: name.replace('_', " "),
            state,
        });
        return;
    }
    match value {
        Value::Object(fields) => {
            // A part of the device with its reading: `battery left`.
            let part = fields.get("part").and_then(Value::as_str);
            for (key, value) in fields {
                let name = match (part, key.as_str()) {
                    (Some(part), "reading") => format!("{name} {}", part.to_lowercase()),
                    _ if name.is_empty() => key.clone(),
                    _ => format!("{name} {key}"),
                };
                walk(name.trim(), value, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                walk(name, item, out);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The state of `value` if it is a [`dc_core::Reading`].
fn state(value: &Value) -> Option<State> {
    let fields = value.as_object().filter(|fields| fields.len() == 1)?;
    let (kind, inner) = fields.iter().next()?;
    match kind.as_str() {
        "Value" => {
            let freshness = inner.get("freshness")?;
            let old = freshness.get("Stale").is_some();
            Some(if old { State::Old } else { State::Shown })
        }
        "Unsupported" => {
            let reason = inner.get("reason")?.as_str()?;
            Some(State::NotHere(reason.to_owned()))
        }
        "Error" => {
            let error = serde_json::from_value(inner.clone()).ok()?;
            Some(State::Missing(error))
        }
        _ => None,
    }
}
