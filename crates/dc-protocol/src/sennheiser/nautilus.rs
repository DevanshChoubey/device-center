// Facts (the service, the packet, the commands and their values, and which model has which) from the maker's own app, Sennheiser Smart
// Control 4.9.4, as Omega-Destroyer/PairFree (GPL-3.0) read its product files m3.json, pxc550.json and pxc550II.json:
// `docs/sennheiser/PROTOCOL.md` section 4.10 and `data/sennheiser/nautilus.json`, commit 67877f47, read 2026-12-29. PairFree tried them on
// no real pair. No code or file taken.

//! The Momentum 3 and the PXC 550 and 550-II: a packet and a service of their own.
//!
//! A packet is a fixed start, the length of what follows the check (two bytes, the low one first), a check byte (and a zero), and the
//! body: module, sometimes a submodule, command, each two bytes, then the payload. On the serial port it stands between two `2A`.
//!
//! They never say which model they are, so the whole Bluetooth name decides ([`model`]). As with [`super::older`], a request that they
//! know has a row in [`SENT`], and an answer comes back as the message that the newer ones would have sent. An answer has the numbers of
//! its question and nothing else to tell it by. A question and a change can share them (smart pause), so what was asked decides.

use super::guard::Refusal;
use super::messages::{Codec, Message, Origin, Prompts, Request, Switch, level};
use super::models::{SENNHEISER_MODELS, SennheiserModel};
use super::picks::Pick;
use crate::model::Uuid128;

/// Their service.
pub const NAUTILUS_UUID: Uuid128 = Uuid128([
    0x1d, 0xdc, 0xe6, 0x2a, 0xec, 0xb1, 0x44, 0x55, 0x81, 0x53, 0x07, 0x43, 0xc8, 0x7a, 0xec, 0x9f,
]);
const START: [u8; 8] = [0xEB, 0xFE, 1, 0, 1, 0, 0, 0];
/// The first and the last byte of a packet.
pub(super) const EDGE: u8 = 0x2A;
const ESCAPE: u8 = 0x3F;
const ESCAPED_EDGE: u8 = 0x2F;
/// More than any packet read here has.
const LONGEST: usize = 256;

/// The numbers of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Header {
    module: u8,
    part: Option<u8>,
    command: u8,
}

impl Header {
    fn bytes(self) -> Vec<u8> {
        [Some(self.module), self.part, Some(self.command)]
            .into_iter()
            .flatten()
            .flat_map(|number| [number, 0])
            .collect()
    }

    /// What follows it in a body that starts with it.
    fn payload(self, body: &[u8]) -> Option<&[u8]> {
        body.strip_prefix(self.bytes().as_slice())
    }
}

const fn plain(module: u8, command: u8) -> Header {
    Header {
        module,
        part: None,
        command,
    }
}

const fn part(module: u8, part: u8, command: u8) -> Header {
    Header {
        module,
        part: Some(part),
        command,
    }
}

/// A command they are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    header: Header,
    /// What it does, in our words.
    pub what: &'static str,
}

impl Sent {
    /// Its numbers as one: the submodule, or else the module, and the command.
    #[must_use]
    pub const fn code(&self) -> u16 {
        code(self.header)
    }
}

const fn code(header: Header) -> u16 {
    let high = match header.part {
        Some(part) => part,
        None => header.module,
    };
    u16::from_be_bytes([high, header.command])
}

const BATTERY: Header = plain(0x12, 0x03);
const BATTERY_STEPS: Header = plain(0x12, 0x01);
const SMART_PAUSE: Header = part(0x08, 0xEF, 0x01);
const PROMPTS: Header = plain(0x07, 0x05);
const SET_PROMPTS: Header = plain(0x07, 0x01);
const CODEC: Header = plain(0x0A, 0x10);

macro_rules! rows {
    ($($header:expr, $what:literal;)*) => { &[$(Sent { header: $header, what: $what }),*] };
}

/// Every command they are sent. Closed on purpose, though the maker's app has them (`docs/sennheiser-id-audit.md`): the equalizer of the
/// Momentum 3, which is written as raw filters; transparency, which has only a command that turns it over; the strength of the adaptive
/// noise cancelling and the middle of the switch, whose meaning no source gives.
pub static SENT: &[Sent] = rows! {
    BATTERY, "ask for the battery level";
    BATTERY_STEPS, "ask for the battery level in five steps";
    SMART_PAUSE, "ask or change whether playback pauses when they are taken off";
    PROMPTS, "ask what the device says and plays by itself";
    SET_PROMPTS, "change what the device says and plays by itself";
    CODEC, "ask which codec is in use";
    plain(0x17, 0x09), "ask what noise cancelling is made for";
    plain(0x17, 0x08), "change what noise cancelling is made for";
    plain(0x17, 0x04), "ask for the noise cancelling mode";
    plain(0x17, 0x03), "change the noise cancelling mode";
    plain(0x0A, 0x04), "ask for call enhancement";
    plain(0x0A, 0x03), "change call enhancement";
    plain(0x0A, 0x08), "ask for the sound";
    plain(0x0A, 0x07), "change the sound";
    part(0x0A, 0xFF, 0x08), "ask for the boost of the director's sound";
    part(0x0A, 0xFF, 0x07), "change the boost of the director's sound";
    part(0x0A, 0xFF, 0x02), "ask for the virtual speakers of the director's sound";
    part(0x0A, 0xFF, 0x01), "change the virtual speakers of the director's sound";
    part(0x0A, 0xFF, 0x04), "ask for the reverb of the director's sound";
    part(0x0A, 0xFF, 0x03), "change the reverb of the director's sound";
    part(0x0A, 0xFF, 0x0A), "ask for the dynamic loudness of the director's sound";
    part(0x0A, 0xFF, 0x09), "change the dynamic loudness of the director's sound";
    plain(0x07, 0x03), "ask for the language of the voice";
    plain(0x07, 0x02), "change the language of the voice";
};

/// The question for a pick, and its change.
const fn of_pick(pick: Pick) -> (Header, Header) {
    match pick {
        Pick::NoisePlace => (plain(0x17, 0x09), plain(0x17, 0x08)),
        Pick::NoiseMode => (plain(0x17, 0x04), plain(0x17, 0x03)),
        Pick::CallEnhancement => (plain(0x0A, 0x04), plain(0x0A, 0x03)),
        Pick::Sound => (plain(0x0A, 0x08), plain(0x0A, 0x07)),
        Pick::Boost => (part(0x0A, 0xFF, 0x08), part(0x0A, 0xFF, 0x07)),
        Pick::Distance => (part(0x0A, 0xFF, 0x02), part(0x0A, 0xFF, 0x01)),
        Pick::Reverb => (part(0x0A, 0xFF, 0x04), part(0x0A, 0xFF, 0x03)),
        Pick::Loudness => (part(0x0A, 0xFF, 0x0A), part(0x0A, 0xFF, 0x09)),
        Pick::Language => (plain(0x07, 0x03), plain(0x07, 0x02)),
    }
}

/// The model with this Bluetooth name.
#[must_use]
pub fn model(name: &str) -> Option<&'static SennheiserModel> {
    SENNHEISER_MODELS
        .iter()
        .find(|m| m.is_nautilus() && m.id.eq_ignore_ascii_case(name.trim()))
}

/// Whether a device has their service.
#[must_use]
pub fn is_nautilus(uuids: &[Uuid128]) -> bool {
    uuids.contains(&NAUTILUS_UUID)
}

/// The numbers and the payload of a request, if `model` knows it.
fn parts(model: &SennheiserModel, request: Request) -> Option<(Header, Vec<u8>)> {
    let two = |value: u16| value.to_le_bytes().to_vec();
    Some(match request {
        Request::Battery if model.battery_in_steps() => (BATTERY_STEPS, Vec::new()),
        Request::Battery => (BATTERY, Vec::new()),
        // The question is the change with a value of its own.
        Request::Switch(Switch::SmartPause) => (SMART_PAUSE, two(2)),
        Request::SetSwitch(Switch::SmartPause, on) => (SMART_PAUSE, two(u16::from(on))),
        Request::Prompts => (PROMPTS, Vec::new()),
        Request::SetPrompts(prompts) => (SET_PROMPTS, vec![raw_prompts(prompts)]),
        Request::Codec => (CODEC, Vec::new()),
        Request::Pick(pick) => {
            let index = if pick.of_the_director() {
                two(u16::from(Pick::DIRECTOR))
            } else {
                Vec::new()
            };
            (of_pick(pick).0, index)
        }
        Request::SetPick(pick, place) => {
            let value = two(*pick.values().get(usize::from(place))?);
            let index = pick
                .of_the_director()
                .then(|| two(u16::from(Pick::DIRECTOR)));
            let payload = index.into_iter().flatten().chain(value).collect();
            (of_pick(pick).1, payload)
        }
        Request::ModelId
        | Request::Subscribe(_)
        | Request::Charging
        | Request::NoiseCancelling
        | Request::SetNoiseCancelling(_)
        | Request::Modes
        | Request::SetAdaptive(_)
        | Request::SetAntiWind(_)
        | Request::Switch(_)
        | Request::SetSwitch(..)
        | Request::Dial(_)
        | Request::SetDial(..)
        | Request::PowerOff
        | Request::SetPowerOff(_)
        | Request::Sidetone
        | Request::SetSidetone(_)
        | Request::SoundMode
        | Request::SetSoundMode(_)
        | Request::Equalizer
        | Request::SetBand { .. }
        | Request::EqConfig
        | Request::TapSensitivity
        | Request::SetTapSensitivity(_)
        | Request::Press(_)
        | Request::SetPress(..)
        | Request::PairedCount
        | Request::Paired(_) => return None,
    })
}

/// They have the two the other way round.
const fn raw_prompts(prompts: Prompts) -> u8 {
    match prompts {
        Prompts::Off => 0,
        Prompts::Voice => 1,
        Prompts::Tones => 2,
    }
}

/// The bytes of a request to `model`: the only way to build any.
///
/// # Errors
/// [`Refusal`] for a request it does not know.
pub fn encode(model: &SennheiserModel, request: Request) -> Result<Vec<u8>, Refusal> {
    let refused = Refusal::NotListed(request.command());
    let (header, payload) = parts(model, request).ok_or(refused)?;
    if !SENT.iter().any(|s| s.header == header) {
        return Err(refused);
    }
    let mut body = header.bytes();
    body.extend(payload);
    packet(&body).ok_or(Refusal::Payload(request.command()))
}

/// The whole packet of a body, between its edges.
fn packet(body: &[u8]) -> Option<Vec<u8>> {
    let len = u16::try_from(body.len()).ok()?;
    let mut inside = START.to_vec();
    inside.extend(len.to_le_bytes());
    inside.extend([check(body), 0]);
    inside.extend(body);
    let mut out = vec![EDGE];
    for byte in inside {
        match byte {
            EDGE => out.extend([ESCAPE, ESCAPED_EDGE]),
            ESCAPE => out.extend([ESCAPE, ESCAPE]),
            other => out.push(other),
        }
    }
    out.push(EDGE);
    Some(out)
}

/// CRC-8: polynomial 07, from FF, the highest bit first.
fn check(body: &[u8]) -> u8 {
    body.iter().fold(0xFF, |crc, byte| {
        (0..8).fold(crc ^ byte, |c: u8, _| {
            let over = c & 0x80 != 0;
            let next = c << 1;
            if over { next ^ 0x07 } else { next }
        })
    })
}

/// Turns received bytes into bodies.
#[derive(Debug, Default)]
pub struct Decoder {
    inside: Option<Vec<u8>>,
}

impl Decoder {
    /// An empty decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes received bytes and returns the bodies of the packets they complete. What is damaged or too long is dropped.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for byte in bytes {
            if *byte == EDGE {
                // Every edge can be the end of one packet and the start of the next.
                let packet = self.inside.replace(Vec::new());
                out.extend(packet.and_then(|raw| body(&raw)));
            } else if let Some(raw) = self.inside.as_mut() {
                raw.push(*byte);
                if raw.len() > LONGEST {
                    self.inside = None;
                }
            }
        }
        out
    }
}

/// The body of a packet, which stood escaped between two edges.
fn body(raw: &[u8]) -> Option<Vec<u8>> {
    let mut plain = Vec::with_capacity(raw.len());
    let mut bytes = raw.iter();
    while let Some(byte) = bytes.next() {
        plain.push(match (*byte, *byte == ESCAPE) {
            (byte, false) => byte,
            (_, true) => match *bytes.next()? {
                ESCAPED_EDGE => EDGE,
                ESCAPE => ESCAPE,
                _ => return None,
            },
        });
    }
    let [low, high, crc, 0, body @ ..] = plain.strip_prefix(START.as_slice())? else {
        return None;
    };
    let whole = usize::from(u16::from_le_bytes([*low, *high])) == body.len();
    (whole && check(body) == *crc).then(|| body.to_vec())
}

/// The command a body is about, by [`Sent::code`]; `None` for one this app does not send.
#[must_use]
pub fn code_of(body: &[u8]) -> Option<u16> {
    let row = SENT.iter().find(|s| s.header.payload(body).is_some())?;
    Some(row.code())
}

/// What a body says, and the number of the newer question or change it is about. `asked` is the request in flight, which decides
/// between a question and a change with the same numbers. `None` for one this app does not send.
#[must_use]
pub fn answer(
    model: &SennheiserModel,
    asked: Option<Request>,
    body: &[u8],
) -> Option<(Message, u16)> {
    let about = |request: Request| {
        let (header, _) = parts(model, request)?;
        Some((request, header.payload(body)?))
    };
    let (request, payload) = asked
        .and_then(about)
        .or_else(|| known(model).into_iter().find_map(about))?;
    let message = value(request, payload)
        // A change is answered with nothing, or with a number that no source explains.
        .unwrap_or(Message::Acknowledged(request.command()));
    Some((message, request.command()))
}

/// Every question and change the model knows, a change by its first value.
fn known(model: &SennheiserModel) -> Vec<Request> {
    let mut all = vec![
        Request::Battery,
        Request::Switch(Switch::SmartPause),
        Request::Prompts,
        Request::SetPrompts(Prompts::Off),
        Request::Codec,
    ];
    let picks = Pick::ALL
        .into_iter()
        .filter(|pick| model.reads(super::models::Feature::Pick(*pick)));
    all.extend(picks.flat_map(|pick| [Request::Pick(pick), Request::SetPick(pick, 0)]));
    all
}

/// The value in the answer to a question; `None` for a change.
fn value(request: Request, payload: &[u8]) -> Option<Message> {
    let first = payload.first().copied();
    let two = |at: usize| {
        let [low, high] = payload.get(at..at.checked_add(2)?)? else {
            return None;
        };
        Some(u16::from_le_bytes([*low, *high]))
    };
    // A number that does not fit into a byte is none of these values.
    let small = |value: u16| u8::try_from(value).unwrap_or(u8::MAX);
    Some(match request {
        Request::Battery => {
            // Alone it is a percentage. After a voltage it is one of five steps.
            let percent = match payload.len() {
                2 => two(0).map(small),
                4 => two(2).map(|step| small(step).saturating_mul(20)),
                _ => None,
            };
            Message::Battery(Origin::Answer, vec![level(percent.unwrap_or(u8::MAX))])
        }
        Request::Switch(switch) => {
            let raw = first.unwrap_or(u8::MAX);
            let on = match raw {
                0 => Ok(false),
                1 => Ok(true),
                other => Err(other),
            };
            Message::Switch(Origin::Answer, switch, on)
        }
        Request::Prompts => Message::Prompts(match first {
            Some(0) => Ok(Prompts::Off),
            Some(1) => Ok(Prompts::Voice),
            Some(2) => Ok(Prompts::Tones),
            other => Err(other.unwrap_or(u8::MAX)),
        }),
        Request::Codec => Message::Codec(
            Origin::Answer,
            match first {
                Some(0) => Ok(Codec::Sbc),
                Some(6) => Ok(Codec::AptX),
                Some(10) => Ok(Codec::Aac),
                Some(90) => Ok(Codec::AptXLowLatency),
                other => Err(other.unwrap_or(u8::MAX)),
            },
        ),
        Request::Pick(pick) => {
            Message::Pick(pick, two(0).map_or(Err(u16::MAX), |raw| pick.place(raw)))
        }
        Request::ModelId
        | Request::Subscribe(_)
        | Request::Charging
        | Request::NoiseCancelling
        | Request::SetNoiseCancelling(_)
        | Request::Modes
        | Request::SetAdaptive(_)
        | Request::SetAntiWind(_)
        | Request::SetSwitch(..)
        | Request::Dial(_)
        | Request::SetDial(..)
        | Request::PowerOff
        | Request::SetPowerOff(_)
        | Request::Sidetone
        | Request::SetSidetone(_)
        | Request::SoundMode
        | Request::SetSoundMode(_)
        | Request::Equalizer
        | Request::SetBand { .. }
        | Request::EqConfig
        | Request::SetPrompts(_)
        | Request::TapSensitivity
        | Request::SetTapSensitivity(_)
        | Request::Press(_)
        | Request::SetPress(..)
        | Request::SetPick(..)
        | Request::PairedCount
        | Request::Paired(_) => return None,
    })
}

#[cfg(test)]
mod tests;
