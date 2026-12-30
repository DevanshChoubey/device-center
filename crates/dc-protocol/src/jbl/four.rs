// The frame layout, the tags and the values are facts from NeoHBz/JBLProtocol4 `notes/protocol.md` (e7a5a50, MIT): a capture of the
// maker's app with a real Tune 780NC, and the changes its owner made from a computer and read back; and from hellzyeahh/earshot
// `docs/research/research_notes/Top brand headset protocols/jbl.md` L229-L249 and L359-L391 (2da98aa, MIT), notes of JBL Headphones 5.37.10. Read
// 2026-12-29. The code is ours.

//! JBL's newest frames, which its app calls "Protocol 4": other bytes for the same requests and messages.
//!
//! `00 DD`, the command (`0001` get, `0002` set, `0003` the device reports, each low byte first), how many packets and which one,
//! the payload length, the payload. What is asked or set is a tag of two bytes; a value has its tag and its length before it. An answer
//! and a report start with a status, 0 when it went well. There is no checksum.

use super::messages::{
    Batteries, Info, Message, NoiseMode, PowerOff, Request, SpatialSound, Unit, Unreadable,
    VoiceLevel,
};
use super::models::{BALANCE_MIDDLE, JblModel};
use dc_core::DeviceClass;

/// The first two bytes of every frame.
const START: [u8; 2] = [0x00, 0xDD];
/// Ask for tags; also the answer.
pub(super) const GET: u16 = 0x0001;
/// Set tags; also the acknowledgement, which has the status alone.
const SET: u16 = 0x0002;
/// The device says what a tag is now.
const REPORT: u16 = 0x0003;

/// A tag this app asks for or sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Tag {
    /// The product id.
    Product = 0x0004,
    /// The device's own address.
    Address = 0x000A,
    /// The firmware version.
    Firmware = 0x000C,
    /// The battery of the left earbud, or of the headphones.
    Left = 0x000D,
    /// The battery of the right earbud.
    Right = 0x000E,
    /// The automatic power off.
    PowerOff = 0x0012,
    /// The balance.
    Balance = 0x0015,
    /// Noise cancelling.
    Cancelling = 0x0018,
    /// Ambient Aware.
    Ambient = 0x0019,
    /// `TalkThru`.
    Talk = 0x001A,
    /// Adaptive noise cancelling.
    Adaptive = 0x001B,
    /// Automatic compensation.
    Compensation = 0x0020,
    /// Spatial sound.
    Spatial = 0x0022,
    /// `VoiceAware`.
    Voice = 0x0023,
    /// What kind of host this is, which the maker's app says first.
    Host = 0x002F,
    /// Spoken prompts.
    Prompts = 0x0C40,
    /// The battery of the case.
    Case = 0x1F03,
}

impl Tag {
    /// Every tag this app asks for or sets.
    pub const ALL: [Self; 17] = [
        Self::Product,
        Self::Address,
        Self::Firmware,
        Self::Left,
        Self::Right,
        Self::PowerOff,
        Self::Balance,
        Self::Cancelling,
        Self::Ambient,
        Self::Talk,
        Self::Adaptive,
        Self::Compensation,
        Self::Spatial,
        Self::Voice,
        Self::Host,
        Self::Prompts,
        Self::Case,
    ];

    /// Its number.
    #[must_use]
    pub const fn id(self) -> u16 {
        self as u16
    }

    /// Whether this app may set it: a setting, or what kind of host this is.
    #[must_use]
    pub const fn is_set(self) -> bool {
        match self {
            Self::Product
            | Self::Address
            | Self::Firmware
            | Self::Left
            | Self::Right
            | Self::Case => false,
            Self::PowerOff
            | Self::Balance
            | Self::Cancelling
            | Self::Ambient
            | Self::Talk
            | Self::Adaptive
            | Self::Compensation
            | Self::Spatial
            | Self::Voice
            | Self::Host
            | Self::Prompts => true,
        }
    }
}

/// A frame of one packet.
fn assemble(command: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let mut out = START.to_vec();
    out.extend(command.to_le_bytes());
    // one packet, the first
    out.extend([1, 0]);
    out.extend(u16::try_from(payload.len()).ok()?.to_le_bytes());
    out.extend(payload);
    Some(out)
}

fn get(tags: &[Tag]) -> Option<Vec<u8>> {
    let payload: Vec<u8> = tags.iter().flat_map(|t| t.id().to_le_bytes()).collect();
    assemble(GET, &payload)
}

fn set(tag: Tag, value: &[u8]) -> Option<Vec<u8>> {
    let mut payload = tag.id().to_le_bytes().to_vec();
    payload.extend(u16::try_from(value.len()).ok()?.to_le_bytes());
    payload.extend(value);
    assemble(SET, &payload)
}

/// On or off, and a level of seven bits. `7F` leaves the level as it is.
const fn state(on: bool, level: u8) -> [u8; 1] {
    [if on { 0x80 | level } else { level & 0x7F }]
}

const KEEP: u8 = 0x7F;

/// The bytes of `request`, if this protocol has it; its values were checked by the guard.
pub(super) fn encode(model: &JblModel, request: Request) -> Option<Vec<u8>> {
    match request {
        Request::Hello => set(Tag::Host, &[1]),
        Request::Info => get(&[Tag::Product, Tag::Address, Tag::Firmware]),
        Request::Battery if model.class == DeviceClass::Headphones => get(&[Tag::Left]),
        Request::Battery => get(&[Tag::Left, Tag::Right, Tag::Case]),
        Request::NoiseMode => get(&[Tag::Cancelling, Tag::Ambient, Tag::Talk]),
        Request::Spatial => get(&[Tag::Spatial]),
        Request::VoicePrompts => get(&[Tag::Prompts]),
        Request::VoiceAware => get(&[Tag::Voice]),
        Request::Balance => get(&[Tag::Balance]),
        Request::Status => get(&[Tag::PowerOff]),
        Request::Adaptive => get(&[Tag::Adaptive]),
        Request::Compensation => get(&[Tag::Compensation]),
        Request::SetNoiseMode(mode) => {
            let (tag, on) = match mode {
                NoiseMode::NoiseCancelling => (Tag::Cancelling, true),
                NoiseMode::AmbientAware => (Tag::Ambient, true),
                NoiseMode::TalkThru => (Tag::Talk, true),
                NoiseMode::Off => (Tag::Cancelling, false),
            };
            set(tag, &state(on, KEEP))
        }
        Request::SetSpatial(sound) => {
            let value = match sound {
                // what the maker's app sent with off
                SpatialSound::Off => state(false, 3),
                SpatialSound::Movie => state(true, 1),
                SpatialSound::Music => state(true, 2),
                SpatialSound::Game => state(true, 3),
            };
            set(Tag::Spatial, &value)
        }
        Request::SetVoicePrompts(on) => set(Tag::Prompts, &state(on, KEEP)),
        Request::SetVoiceAware(on, level) => set(Tag::Voice, &state(on, level.wire())),
        Request::SetBalance(steps) => {
            let level =
                u8::try_from(i16::from(steps).saturating_add(i16::from(BALANCE_MIDDLE))).ok()?;
            set(Tag::Balance, &state(true, level))
        }
        Request::SetPowerOff(when) => {
            // seconds; off as the maker's app sent it, with 2 hours
            let (on, minutes) = match when {
                PowerOff::Never => (0, 120),
                PowerOff::After(minutes) => (0x8000, minutes),
            };
            let seconds = minutes.checked_mul(60)?;
            set(Tag::PowerOff, &(on | seconds).to_le_bytes())
        }
        Request::SetAdaptive(on) => set(Tag::Adaptive, &state(on, KEEP)),
        Request::SetCompensation(on) => set(Tag::Compensation, &state(on, KEEP)),
        // Not in this protocol, or in a form no source has whole.
        Request::AncLevel
        | Request::Equalizer
        | Request::LowVolumeEq
        | Request::AutoPlay
        | Request::Touch
        | Request::SetTouch(..)
        | Request::SetAncLevel(_)
        | Request::SetEqualizer(_)
        | Request::SetLowVolumeEq(_)
        | Request::SetAutoPlay(_) => None,
    }
}

/// What this app asks for with a frame it built: the command, and each tag with whether it is set.
#[must_use]
pub fn asked(bytes: &[u8]) -> Option<(u16, Vec<u16>)> {
    let (command, payload, rest) = frame(bytes)?;
    if !rest.is_empty() {
        return None;
    }
    let tags = match command {
        GET => {
            let (pairs, odd) = payload.as_chunks::<2>();
            odd.is_empty()
                .then(|| pairs.iter().map(|p| u16::from_le_bytes(*p)).collect())?
        }
        SET => values(payload)?.into_iter().map(|(tag, _)| tag).collect(),
        _ => return None,
    };
    Some((command, tags))
}

/// The command and the payload of the frame `bytes` starts with, and what follows it. A frame of several packets is not read: this app
/// asks for nothing that long.
fn frame(bytes: &[u8]) -> Option<(u16, &[u8], &[u8])> {
    let ([a, b, c0, c1, count, index, l0, l1], rest) = bytes.split_first_chunk::<8>()?;
    if [*a, *b] != START || (*count, *index) != (1, 0) {
        return None;
    }
    let length = usize::from(u16::from_le_bytes([*l0, *l1]));
    let (payload, rest) = rest.split_at_checked(length)?;
    Some((u16::from_le_bytes([*c0, *c1]), payload, rest))
}

/// The tags and values one after the other; `None` when they do not add up.
fn values(mut bytes: &[u8]) -> Option<Vec<(u16, &[u8])>> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let ([t0, t1, l0, l1], rest) = bytes.split_first_chunk::<4>()?;
        let (value, rest) = rest.split_at_checked(usize::from(u16::from_le_bytes([*l0, *l1])))?;
        out.push((u16::from_le_bytes([*t0, *t1]), value));
        bytes = rest;
    }
    Some(out)
}

/// What the frames of one notification say to a device of `model`.
#[must_use]
pub fn messages(model: &JblModel, mut bytes: &[u8]) -> Vec<Message> {
    let mut out = Vec::new();
    while let Some((command, payload, rest)) = frame(bytes) {
        bytes = rest;
        let Some(([0, 0], said)) = payload.split_first_chunk::<2>() else {
            continue;
        };
        if command == GET || command == REPORT {
            out.extend(values(said).map_or_else(Vec::new, |v| read(model, &v)));
        }
    }
    out
}

fn read(model: &JblModel, said: &[(u16, &[u8])]) -> Vec<Message> {
    let value = |tag: Tag| said.iter().find(|(id, _)| *id == tag.id()).map(|(_, v)| *v);
    let byte = |tag: Tag| match value(tag) {
        Some([one]) => Some(*one),
        Some(_) | None => None,
    };
    let on = |tag: Tag| byte(tag).map(|b| Ok(b & 0x80 != 0));
    [
        info(
            value(Tag::Product),
            value(Tag::Address),
            value(Tag::Firmware),
        )
        .map(Message::Info),
        batteries(model, byte(Tag::Left), byte(Tag::Right), byte(Tag::Case)).map(Message::Battery),
        noise(byte(Tag::Cancelling), byte(Tag::Ambient), byte(Tag::Talk)).map(Message::NoiseMode),
        byte(Tag::Spatial).map(|b| Message::Spatial(spatial(b))),
        byte(Tag::Voice).map(|b| Message::VoiceAware(voice(b))),
        byte(Tag::Balance).map(|b| Message::Balance(balance(b))),
        on(Tag::Prompts).map(Message::VoicePrompts),
        on(Tag::Adaptive).map(Message::Adaptive),
        on(Tag::Compensation).map(Message::Compensation),
        value(Tag::PowerOff).map(|v| Message::PowerOff(power_off(v))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The numbers of a frame for a list of messages: the command and the first tag. `to_device`: whether this app sent it.
#[must_use]
pub fn about(to_device: bool, bytes: &[u8]) -> Option<(u16, u16)> {
    if to_device {
        let (command, tags) = asked(bytes)?;
        return Some((command, *tags.first()?));
    }
    let (command, payload, _) = frame(bytes)?;
    let (_, said) = payload.split_first_chunk::<2>()?;
    let first = values(said)?.first().map(|(tag, _)| *tag);
    // An acknowledgement is about no tag.
    Some((command, first.unwrap_or_default()))
}

/// Whether `chunk` is one of these frames, and not one that starts with `AA`.
pub(super) fn is_one(chunk: &[u8]) -> bool {
    chunk.starts_with(&START)
}

/// The frames of `chunk` for a recording (rule D7): of a tag this app reads its value, of the device's own address `recorded` or zeros, of
/// any other tag zeros. What is no whole frame becomes zeros. The second value counts the frames with something masked, the
/// third the pieces that are no frame.
pub(super) fn scrub(mut chunk: &[u8], own: [u8; 6], recorded: [u8; 6]) -> (Vec<u8>, u32, u32) {
    let (mut out, mut masked) = (Vec::new(), 0_u32);
    while !chunk.is_empty() {
        let Some((command, payload, rest)) = frame(chunk) else {
            out.resize(out.len().saturating_add(chunk.len()), 0);
            return (out, masked, 1);
        };
        let shown = shown(command, payload, own, recorded);
        if shown != payload {
            masked = masked.saturating_add(1);
        }
        out.extend(chunk.iter().take(8));
        out.extend(shown);
        chunk = rest;
    }
    (out, masked, 0)
}

fn shown(command: u16, payload: &[u8], own: [u8; 6], recorded: [u8; 6]) -> Vec<u8> {
    let zeros = || vec![0; payload.len()];
    let known = |tag: u16| Tag::ALL.iter().any(|t| t.id() == tag);
    // A question is a list of tags; an answer and a report have a status first.
    if command == GET && !payload.starts_with(&[0, 0]) {
        let (pairs, odd) = payload.as_chunks::<2>();
        let plain = odd.is_empty() && pairs.iter().all(|p| known(u16::from_le_bytes(*p)));
        return if plain { payload.to_vec() } else { zeros() };
    }
    let (status, said) = match payload.split_first_chunk::<2>() {
        Some((status, said)) if *status == [0, 0] => (status.as_slice(), said),
        Some(_) | None => (&[][..], payload),
    };
    let Some(all) = values(said) else {
        return zeros();
    };
    let mut out = status.to_vec();
    for (tag, value) in all {
        out.extend(tag.to_le_bytes());
        out.extend(u16::try_from(value.len()).unwrap_or(u16::MAX).to_le_bytes());
        if tag == Tag::Address.id() {
            let mut turned = own;
            turned.reverse();
            let address = if value == own || value == turned {
                recorded
            } else {
                [0; 6]
            };
            out.extend(
                address
                    .iter()
                    .copied()
                    .chain(std::iter::repeat(0))
                    .take(value.len()),
            );
        } else if known(tag) && value.len() <= 4 {
            out.extend(value);
        } else {
            out.resize(out.len().saturating_add(value.len()), 0);
        }
    }
    out
}

/// The three are asked for together.
fn info(
    product: Option<&[u8]>,
    address: Option<&[u8]>,
    firmware: Option<&[u8]>,
) -> Option<Result<Info, Unreadable>> {
    let (product, address, firmware) = (product?, address?, firmware?);
    let read = || {
        Some(Info {
            product_id: u16::from_le_bytes(product.try_into().ok()?),
            address: address.try_into().ok()?,
            firmware: firmware.try_into().ok()?,
            battery: None,
        })
    };
    Some(read().ok_or(Unreadable {
        what: "device information",
        raw: 0,
    }))
}

/// Headphones have one battery, which this app keeps on both sides as the older ones report it.
fn batteries(
    model: &JblModel,
    left: Option<u8>,
    right: Option<u8>,
    case: Option<u8>,
) -> Option<Result<Batteries, Unreadable>> {
    let unit = |b: u8| Unit::new(b & 0x7F, b >> 7);
    let left = unit(left?);
    let right = if model.class == DeviceClass::Headphones {
        left
    } else {
        unit(right?)
    };
    Some(Ok(Batteries {
        left,
        right,
        // a case that is not said is not there now
        case: unit(case.unwrap_or(KEEP)),
    }))
}

/// At most one of the three is on.
fn noise(
    cancelling: Option<u8>,
    ambient: Option<u8>,
    talk: Option<u8>,
) -> Option<Result<NoiseMode, Unreadable>> {
    let on = |b: u8| b & 0x80 != 0;
    let (cancelling, ambient, talk) = (cancelling?, ambient?, talk?);
    Some(match (on(cancelling), on(ambient), on(talk)) {
        (true, false, false) => Ok(NoiseMode::NoiseCancelling),
        (false, true, false) => Ok(NoiseMode::AmbientAware),
        (false, false, true) => Ok(NoiseMode::TalkThru),
        (false, false, false) => Ok(NoiseMode::Off),
        (true, true, _) | (true, _, true) | (_, true, true) => Err(Unreadable {
            what: "noise control modes",
            raw: u32::from_be_bytes([0, cancelling, ambient, talk]),
        }),
    })
}

const fn wrong(what: &'static str, raw: u8) -> Unreadable {
    Unreadable {
        what,
        raw: raw as u32,
    }
}

const fn spatial(b: u8) -> Result<SpatialSound, Unreadable> {
    match b {
        0..=0x7F => Ok(SpatialSound::Off),
        0x81 => Ok(SpatialSound::Movie),
        0x82 => Ok(SpatialSound::Music),
        0x83 => Ok(SpatialSound::Game),
        other => Err(wrong("spatial sound kind", other)),
    }
}

const fn voice(b: u8) -> Result<(bool, VoiceLevel), Unreadable> {
    let level = match b & 0x7F {
        1 => VoiceLevel::Low,
        2 => VoiceLevel::Mid,
        3 => VoiceLevel::High,
        other => return Err(wrong("VoiceAware level", other)),
    };
    Ok((b & 0x80 != 0, level))
}

/// The middle is 50; 16 steps to each side. Off is the middle.
fn balance(b: u8) -> Result<i8, Unreadable> {
    if b & 0x80 == 0 {
        return Ok(0);
    }
    let level = b & 0x7F;
    i8::try_from(i16::from(level).saturating_sub(i16::from(BALANCE_MIDDLE)))
        .ok()
        .filter(|steps| (-16..=16).contains(steps))
        .ok_or(wrong("balance", level))
}

/// Whether it is on, and seconds.
fn power_off(value: &[u8]) -> Result<PowerOff, Unreadable> {
    let raw = value
        .try_into()
        .map(u16::from_le_bytes)
        .map_err(|_| Unreadable {
            what: "automatic power off length",
            raw: u32::try_from(value.len()).unwrap_or(u32::MAX),
        })?;
    let seconds = raw & 0x7FFF;
    if raw & 0x8000 == 0 {
        return Ok(PowerOff::Never);
    }
    match (seconds / 60, seconds % 60) {
        (0, _) | (_, 1..) => Err(Unreadable {
            what: "automatic power off seconds",
            raw: u32::from(seconds),
        }),
        (minutes, 0) => Ok(PowerOff::After(minutes)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::tests::hex;
    use super::super::models::JBL_MODELS;
    use super::*;

    fn model(name: &str) -> &'static JblModel {
        JBL_MODELS.iter().find(|m| m.name == name).unwrap()
    }

    fn told(said: &[Message]) -> Option<Info> {
        said.iter().find_map(|m| {
            if let Message::Info(Ok(info)) = m {
                Some(*info)
            } else {
                None
            }
        })
    }

    // provenance: observed, NeoHBz/JBLProtocol4 `proto/fixtures/gatt.public.tsv` t00043 (e7a5a50): the answer of a real Tune 780NC to 25 tags at
    // once, with its serial number and address already blanked by its owner.
    const REAL: &str = "00dd01000100a1000000040002005f2105000100090a00060000000000000008001000585858585858585858585858585858580d000100300e00010050180001007f190001007f1a0001007f0c000300192b0a0f100800c5002e009600ffff230001000200100100801200020008070b1001007f400c010000420c0300010800410c0100012200010002800b0100001500010032860b010080a00b0100003300070000000000000000";

    #[test]
    fn a_real_answer_is_read() {
        let said = messages(model("JBL Tune 780NC"), &hex(REAL));
        for message in [
            Message::NoiseMode(Ok(NoiseMode::Off)),
            Message::Spatial(Ok(SpatialSound::Off)),
            Message::VoiceAware(Ok((false, VoiceLevel::Mid))),
            Message::Balance(Ok(0)),
            Message::VoicePrompts(Ok(false)),
            Message::PowerOff(Ok(PowerOff::Never)),
        ] {
            assert!(said.contains(&message), "{message:?}");
        }
        let info = told(&said).map(|info| (info.product_id, info.firmware));
        assert_eq!(info, Some((0x215F, [0x19, 0x2B, 0x0A])));
        // Its right side is `50` in the same answer, which is no second battery of headphones.
        let level = Unit::new(48, 0);
        let one = |m: &Message| matches!(m, Message::Battery(Ok(b)) if b.left == level && b.right == level);
        assert!(said.iter().any(one));
    }

    // Synthetic: values no source has, and frames that do not add up.
    #[test]
    fn what_cannot_be_read_is_an_error_or_nothing() {
        let tune = model("JBL Tune 780NC");
        let one = |tag: Tag, value: &[u8]| {
            let mut payload = vec![0, 0];
            payload.extend(tag.id().to_le_bytes());
            payload.extend([u8::try_from(value.len()).unwrap(), 0]);
            payload.extend(value);
            messages(tune, &assemble(REPORT, &payload).unwrap())
        };
        assert_eq!(
            one(Tag::Spatial, &[0x84]),
            [Message::Spatial(Err(wrong("spatial sound kind", 0x84)))]
        );
        assert_eq!(
            one(Tag::Voice, &[0x80]),
            [Message::VoiceAware(Err(wrong("VoiceAware level", 0)))]
        );
        assert_eq!(
            one(Tag::Balance, &[0xC6]),
            [Message::Balance(Err(wrong("balance", 70)))]
        );
        for value in [&[0x3C][..], &[0x01, 0x80], &[0x00, 0x80]] {
            assert!(
                matches!(one(Tag::PowerOff, value)[..], [Message::PowerOff(Err(_))]),
                "{value:?}"
            );
        }
        // One of the three modes alone does not say which is on.
        assert_eq!(one(Tag::Cancelling, &[0xFF]), []);
        // Another status, a second packet, a length that runs over, and too little.
        for bytes in [
            "00dd0300010007000100220001 0082",
            "00dd0300020107000000220001 0082",
            "00dd0300010007000000220009 0082",
            "00dd03",
        ] {
            assert_eq!(messages(tune, &hex(bytes)), [], "{bytes}");
        }
    }

    // rule D7
    #[test]
    fn a_recording_keeps_no_serial_number_and_no_address() {
        let own = [0x02, 0x11, 0x22, 0x33, 0x44, 0x55];
        let recorded = [2, 0, 0, 0, 0, 1];
        let real = REAL.replace("0a000600000000000000", "0a000600554433221102");
        let (bytes, masked, rest) = scrub(&hex(&real), own, recorded);
        assert_eq!((bytes.len(), masked, rest), (hex(REAL).len(), 1, 0));
        let tune = model("JBL Tune 780NC");
        let address = told(&messages(tune, &bytes)).map(|info| info.address);
        assert_eq!(address, Some(recorded));
        assert!(
            !bytes
                .windows(3)
                .any(|w| w == [0x58; 3] || w == [0x33, 0x22, 0x11])
        );
        // What this app sends stays as it is, so that a recording replays.
        for asked in [
            "00dd01000100060018001900 1a00",
            "00dd02000100050018000100ff",
            "00dd0200010002000000",
        ] {
            assert_eq!(
                scrub(&hex(asked), own, recorded),
                (hex(asked), 0, 0),
                "{asked}"
            );
        }
        assert_eq!(scrub(&hex("00dd0100010002000800"), own, recorded).1, 1);
        assert_eq!(scrub(&[0x00, 0xDD, 9], own, recorded), (vec![0; 3], 0, 1));
    }
}
