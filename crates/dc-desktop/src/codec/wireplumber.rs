//! Headset codecs through WirePlumber (PipeWire's session manager): `pw-dump` reads,
//! `wpctl set-profile` switches. Both run as programs with a bounded wait (the microphone's
//! [`run`]); their output is parsed here and never logged (it holds addresses and device names).
//!
//! What is read (`pw-dump`'s JSON; derived-doc: PipeWire `spa/plugins/bluez5/bluez5-device.c`
//! and WirePlumber `src/tools/wpctl.c`, see `docs/codec-capture.md`):
//! - a headset is a `PipeWire:Interface:Device` with `device.api` `bluez5`, its address
//!   `api.bluez5.address`, its active profile the name and index of its `Profile` param, and the
//!   profiles it offers its `EnumProfile` param;
//! - a music profile is `a2dp-sink-<codec>`, except for the codec the sound system ranks first,
//!   whose profile is the bare `a2dp-sink`; a call profile starts `headset-head-unit`; `off` has
//!   no audio;
//! - the codec in use is `api.bluez5.codec` of the headset's internal audio node (`device.id`
//!   is the headset's object id; observed: `Audio/Sink/Internal`, and in a call
//!   `Audio/Source/Internal` too), a sink first.
//!
//! The shape is observed (the owner's XM4 captures, PipeWire 1.6.2, 2026-12-06,
//! `tests/fixtures/pw_dump_codec_*_observed.json`).
//!
//! A switch is `wpctl set-profile <headset object id> <profile index>` (WirePlumber saves it),
//! confirmed only when the node's codec reads back as the one asked for. `wpctl` exits 0 even
//! when PipeWire refuses the switch (observed: "failed to switch codec (-19)" while a second
//! headset held the AAC endpoint), so its success says nothing.

use std::cmp::Reverse;

use dc_core::DeviceId;
use serde_json::Value;

use super::{CONFIRM_EVERY, CONFIRM_TRIES, Codec, CodecReading, Codecs, HeadsetCodec, Link, Offer};
use crate::DesktopError;
use crate::mic::wireplumber::{TIMEOUT, run};
use crate::mic::{DeviceIds, confirm, parse_address};

/// The music profile of the codec the sound system ranks first; the others add `-<codec>`.
const MUSIC: &str = "a2dp-sink";
/// Call profiles start with this.
const CALL: &str = "headset-head-unit";
/// The profile with no audio.
const OFF: &str = "off";

/// The headset codecs of this user's PipeWire, through WirePlumber.
#[derive(Debug)]
pub struct WirePlumber {
    ids: DeviceIds,
}

impl WirePlumber {
    /// Reaches WirePlumber on each call (nothing is run here).
    #[must_use]
    pub fn new(ids: DeviceIds) -> Self {
        Self { ids }
    }

    fn cards(&self) -> Result<Vec<Card>, DesktopError> {
        let json = run("pw-dump", &[], TIMEOUT)?;
        parse(&json, &self.ids)
    }
}

impl Codecs for WirePlumber {
    fn read(&mut self) -> Result<CodecReading, DesktopError> {
        self.cards().map(|cards| reading(&cards))
    }

    fn switch(&mut self, device: DeviceId, to: &Offer) -> Result<CodecReading, DesktopError> {
        let cards = self.cards()?;
        let (object, index) = target(&cards, device, to)?;
        if reading(&cards).is_on(device, to) {
            return Ok(reading(&cards));
        }
        run(
            "wpctl",
            &["set-profile", &object.to_string(), &index.to_string()],
            TIMEOUT,
        )?;
        confirm(
            CONFIRM_TRIES,
            CONFIRM_EVERY,
            "the codec",
            || self.read(),
            |r| r.is_on(device, to),
        )
    }
}

/// One profile a headset offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Profile {
    pub(crate) index: i64,
    pub(crate) name: String,
    pub(crate) priority: Option<i64>,
}

/// A Bluetooth headset as `pw-dump` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Card {
    /// Its object id (what `wpctl` takes).
    pub(crate) object: u64,
    pub(crate) device: DeviceId,
    /// What its link carries; `None` in a shape this reader does not know.
    pub(crate) link: Option<Link>,
    /// The name of its active profile.
    pub(crate) active: String,
    /// Its music profiles, the sound system's first choice first.
    pub(crate) music: Vec<Profile>,
}

/// The headset's object id and the profile index that puts it on `to`; refused while it is in a
/// call (a switch would end the call), when it is not listed, or when it does not offer `to`.
pub(crate) fn target(
    cards: &[Card],
    device: DeviceId,
    to: &Offer,
) -> Result<(u64, i64), DesktopError> {
    let refused = |why: &str| DesktopError::Refused(why.to_owned());
    let card = cards
        .iter()
        .find(|c| c.device == device && c.link.is_some())
        .ok_or_else(|| refused("the sound system does not list this headset"))?;
    if matches!(card.link, Some(Link::Call(_))) {
        return Err(refused("a call is using the headset"));
    }
    let profile = match to {
        Offer::Best => card.music.iter().find(|p| p.name == MUSIC),
        Offer::Named(codec) => card
            .music
            .iter()
            .find(|p| codec_of_profile(card, p).as_ref() == Some(codec)),
    };
    profile
        .map(|p| (card.object, p.index))
        .ok_or_else(|| refused("the headset does not offer this codec here"))
}

/// The codec of a music profile: from its name, or for the bare one, from the node while it
/// is the active profile. `None` when the sound system does not name it.
fn codec_of_profile(card: &Card, profile: &Profile) -> Option<Codec> {
    match profile.name.strip_prefix(MUSIC)? {
        "" => match (&card.link, card.active == MUSIC) {
            (Some(Link::Music(codec)), true) => Some(codec.clone()),
            (Some(Link::Music(_) | Link::Call(_) | Link::Off) | None, _) => None,
        },
        suffix => suffix.strip_prefix('-').map(Codec::from_name),
    }
}

/// The reading the app sees: each headset in a known shape, by device.
pub(crate) fn reading(cards: &[Card]) -> CodecReading {
    let headsets = cards
        .iter()
        .filter_map(|card| {
            let link = card.link.clone()?;
            let offered = card
                .music
                .iter()
                .map(|p| codec_of_profile(card, p).map_or(Offer::Best, Offer::Named))
                .collect();
            Some((card.device, HeadsetCodec { link, offered }))
        })
        .collect();
    CodecReading { headsets }
}

/// Reads `pw-dump`'s JSON into the Bluetooth headsets it lists.
pub(crate) fn parse(json: &str, ids: &DeviceIds) -> Result<Vec<Card>, DesktopError> {
    let objects: Vec<Value> = serde_json::from_str(json).map_err(|_| {
        DesktopError::Refused("the sound system's answer could not be read".to_owned())
    })?;
    Ok(objects
        .iter()
        .filter_map(|object| card(object, &objects, ids))
        .collect())
}

fn card(object: &Value, objects: &[Value], ids: &DeviceIds) -> Option<Card> {
    let props = props_of(object, "Device")?;
    if text(props, "device.api") != Some("bluez5") {
        return None;
    }
    let address = parse_address(text(props, "api.bluez5.address")?)?;
    let id = object.get("id")?.as_u64()?;
    let params = object.get("info")?.get("params")?;
    let active = profiles(params.get("Profile")?).into_iter().next()?;
    let mut music: Vec<Profile> = params
        .get("EnumProfile")
        .map_or_else(Vec::new, profiles)
        .into_iter()
        .filter(|p| p.name.starts_with(MUSIC))
        .collect();
    // The sound system's first choice first: the bare profile is that one by its name; the
    // rest by priority (observed: every profile has one), else by index.
    music.sort_by_key(|p| (p.name != MUSIC, Reverse((p.priority, p.index))));
    let codec = node_codec(objects, id);
    let link = if active.name == OFF {
        Some(Link::Off)
    } else if active.name.starts_with(CALL) {
        codec.map(Link::Call)
    } else if active.name == MUSIC || active.name.starts_with("a2dp-sink-") {
        codec.map(Link::Music)
    } else {
        // Another kind of profile (LE Audio, a duplex one): not read until it is seen.
        None
    };
    Some(Card {
        object: id,
        device: ids.of(address),
        link,
        active: active.name,
        music,
    })
}

/// A `Profile` or `EnumProfile` param's entries.
fn profiles(param: &Value) -> Vec<Profile> {
    param.as_array().map_or_else(Vec::new, |entries| {
        entries
            .iter()
            .filter_map(|e| {
                Some(Profile {
                    index: e.get("index")?.as_i64()?,
                    name: e.get("name")?.as_str()?.to_owned(),
                    priority: e.get("priority").and_then(Value::as_i64),
                })
            })
            .collect()
    })
}

/// `api.bluez5.codec` of the headset's audio nodes, a sink's before a source's.
fn node_codec(objects: &[Value], device: u64) -> Option<Codec> {
    let mut nodes: Vec<(bool, &str)> = objects
        .iter()
        .filter_map(|o| {
            let props = props_of(o, "Node")?;
            if props.get("device.id")?.as_u64()? != device {
                return None;
            }
            let codec = text(props, "api.bluez5.codec")?;
            let sink = text(props, "media.class").is_some_and(|c| c.starts_with("Audio/Sink"));
            Some((!sink, codec))
        })
        .collect();
    nodes.sort_by_key(|(not_sink, _)| *not_sink);
    nodes.first().map(|(_, name)| Codec::from_name(name))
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

#[cfg(test)]
mod tests;
