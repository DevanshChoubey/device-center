//! What a report may say of the bytes on a link: which message it is, whether it asks or answers,
//! and its bytes, masked.
//!
//! The bytes come from the maskers a recording uses (`frames.rs`), and are held to more here,
//! because the person who sends a report has no terminal and cannot be asked to look through it:
//! - only a whole message that its own family's decoder takes is shown. Everything else, a stray
//!   part of one included, is only counted;
//! - a message of a kind that carries names, serial numbers or what is playing is left out, and
//!   only its kind is told;
//! - so is any other message that still holds readable text, or bytes of a name or address we know.

use dc_protocol::galaxy::frame::Framing;
use dc_protocol::jabra::frame::Kind as JabraKind;
use dc_protocol::oppo::messages::{Message as OppoMessage, MessageError as OppoError};
use dc_protocol::sony::frame::MessageType;
use dc_protocol::soundcore::frame::Direction as SoundcoreDirection;
use dc_protocol::{
    airpods, bose, cambridge, earbuds, edifier, galaxy, gfps, huawei, jabra, jbl, nothing, oppo,
    sennheiser, sony, soundcore, vivo, xiaomi,
};

use crate::frames::FrameDirection;

/// The families whose messages can be told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Sony,
    Galaxy(Framing),
    Pixel,
    Nothing,
    Soundcore,
    Bose,
    Gfps,
    Oppo,
    Cambridge,
    Xiaomi,
    Sennheiser,
    Airpods,
    Edifier,
    Vivo,
    Earbuds(earbuds::Protocol),
    Jbl,
    Huawei,
    Jabra,
    /// A link whose messages have no known form.
    Unknown,
}

/// What a message is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// The app asks or changes something, and the answer carries the same key.
    Asks,
    /// The device answers the message with this key.
    Answers,
    /// Anything else: a report nobody asked for, an acknowledgement, our answer to the device.
    Tells,
}

/// One whole message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Told {
    pub(crate) role: Role,
    /// Pairs a question with its answer.
    pub(crate) key: u32,
    /// The message's number as the family writes it.
    pub(crate) code: String,
    /// Why it is not shown: what a message of this kind carries.
    pub(crate) left_out: Option<&'static str>,
    /// What the answer says about itself: refused, too short, the product number in it.
    pub(crate) note: Option<String>,
    /// Its bytes are known to be numbers, and all of them are kept.
    pub(crate) whole: bool,
}

const NAMES: &str = "names of devices";
const SERIAL: &str = "a serial number";
const PLAYING: &str = "what is playing";
const TYPED: &str = "names the person typed";
const TEXT: &str = "text";
const ANYTHING: &str = "something this app does not read";

impl Told {
    fn new(role: Role, key: u32, code: String) -> Self {
        Self {
            role,
            key,
            code,
            left_out: None,
            note: None,
            whole: false,
        }
    }

    fn without(mut self, what: Option<&'static str>) -> Self {
        self.left_out = what;
        self
    }
}

/// Whether the messages of this family come one or more to a chunk, whole: such a chunk is not a
/// piece of a stream.
pub(crate) fn whole_chunks(family: Family) -> bool {
    matches!(family, Family::Airpods | Family::Jbl)
}

/// Whether an answer of this family can be paired with its question for certain. Without that, a
/// question's "answer" is only the next message of the device.
pub(crate) fn pairs(family: Family) -> bool {
    match family {
        Family::Sony
        | Family::Oppo
        | Family::Nothing
        | Family::Soundcore
        | Family::Bose
        | Family::Gfps
        | Family::Cambridge
        | Family::Xiaomi
        | Family::Sennheiser
        | Family::Vivo
        | Family::Earbuds(_)
        | Family::Huawei
        | Family::Jabra
        | Family::Edifier => true,
        // Some of their requests are answered with another number, or not at all.
        Family::Galaxy(_) | Family::Pixel | Family::Airpods | Family::Jbl | Family::Unknown => {
            false
        }
    }
}

/// What `bytes` are, if they are exactly one whole message of `family`.
pub(crate) fn tell(family: Family, dir: FrameDirection, bytes: &[u8]) -> Option<Told> {
    let to_device = dir == FrameDirection::ToDevice;
    let mut told = message(family, to_device, bytes)?;
    // Exactly one: nothing less is one, and nothing that comes before it is taken along. A packet
    // of AirPods has no length in it, and comes whole.
    let (_, later) = bytes.split_first()?;
    let (_, earlier) = bytes.split_last()?;
    if family != Family::Airpods
        && (message(family, to_device, earlier).is_some()
            || message(family, to_device, later).is_some_and(|t| t == told))
    {
        return None;
    }
    // Some of Edifier's payloads are sent with every bit pattern turned over (`edifier::frame`).
    let turned = family == Family::Edifier && holds_text(&plain(bytes));
    if told.left_out.is_none() && !told.whole && (holds_text(bytes) || turned) {
        told.left_out = Some(TEXT);
    }
    Some(told)
}

/// `bytes` with the pattern of Edifier's payloads taken off.
pub(crate) fn plain(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().map(|b| b ^ 0xA5).collect()
}

/// Whether `bytes` hold something a person could read: four letters in a row (one byte per letter
/// or two), eight signs with a letter among them, or two letters of another script. The same byte
/// again and again is a number, and digits with dots are a version.
pub(crate) fn holds_text(bytes: &[u8]) -> bool {
    let letters = |run: &[u8]| {
        run.iter().all(u8::is_ascii_alphabetic) && run.iter().any(|b| Some(b) != run.first())
    };
    let wide = |run: &[u8]| {
        let (pairs, _) = run.as_chunks::<2>();
        pairs
            .iter()
            .all(|p| matches!(p, [letter, 0] if letter.is_ascii_alphabetic()))
            && run.iter().step_by(2).any(|b| Some(b) != run.first())
    };
    let other_script =
        |run: &[u8]| std::str::from_utf8(run).is_ok_and(|text| text.chars().count() == 2);
    let signs = |run: &[u8]| {
        run.iter().all(u8::is_ascii_graphic)
            && run.iter().any(u8::is_ascii_alphabetic)
            && run.iter().any(|b| Some(b) != run.first())
    };
    bytes.windows(4).any(letters)
        || bytes.windows(8).any(signs)
        || bytes.windows(8).any(wide)
        // Two letters of another script are four to eight bytes, all above the ASCII ones.
        || (4..=8).any(|n| {
            let mut runs = bytes.windows(n);
            runs.any(|run| run.iter().all(|b| *b >= 0x80) && other_script(run))
        })
}

/// The one frame in `frames`.
fn one<T>(mut frames: Vec<T>) -> Option<T> {
    let frame = frames.pop()?;
    frames.is_empty().then_some(frame)
}

/// The one frame in `frames`, with nothing beside it that did not decode.
fn one_good<T, E>(frames: Vec<Result<T, E>>) -> Option<T> {
    one(frames)?.ok()
}

fn asks_or(to_device: bool) -> Role {
    if to_device { Role::Asks } else { Role::Answers }
}

fn message(family: Family, to_device: bool, bytes: &[u8]) -> Option<Told> {
    match family {
        Family::Sony => sony_message(to_device, bytes),
        Family::Oppo => oppo_message(to_device, bytes),
        Family::Nothing => nothing_message(to_device, bytes),
        Family::Galaxy(framing) => {
            let frame = one_good(galaxy::frame::Decoder::new(framing).push(bytes))?;
            let left_out = matches!(frame.id, 0x29 | 0xCD).then_some(SERIAL);
            let told = Told::new(asks_or(to_device), frame.id.into(), hex2(frame.id));
            Some(told.without(left_out))
        }
        Family::Soundcore => soundcore_message(to_device, bytes),
        Family::Bose => bose_message(to_device, bytes),
        Family::Gfps => gfps_message(to_device, bytes),
        // The three share one frame layout (`crate::gaia` of the protocol crate).
        Family::Sennheiser if bytes.first() == Some(&0x2A) => nautilus_message(to_device, bytes),
        Family::Cambridge | Family::Sennheiser | Family::Vivo => gaia_message(bytes),
        Family::Earbuds(protocol) => {
            let frame = one(earbuds::frame::Decoder::new(protocol).push(bytes))?;
            Some(Told::new(
                asks_or(to_device),
                frame.command.into(),
                hex4(frame.command),
            ))
        }
        Family::Xiaomi => {
            let frame = one_good(xiaomi::frame::Decoder::new().push(bytes))?;
            let role = match (to_device, xiaomi::frame::is_request(frame.kind)) {
                (true, true) => Role::Asks,
                (false, false) => Role::Answers,
                (true, false) | (false, true) => Role::Tells,
            };
            let key = (u32::from(frame.opcode) << 8) | u32::from(frame.seq);
            Some(Told::new(role, key, hex2(frame.opcode)))
        }
        Family::Huawei => {
            let frame = one(huawei::frame::Decoder::new().push(bytes))?;
            let code = hex4(frame.command);
            Some(Told::new(asks_or(to_device), frame.command.into(), code))
        }
        Family::Jabra => jabra_message(to_device, bytes),
        Family::Edifier => edifier_message(to_device, bytes),
        Family::Jbl => {
            if let Some((command, tag)) = jbl::four::about(to_device, bytes) {
                // The answer about who the device is has its address in it.
                let left_out = (tag == 0x0004 && !to_device).then_some(NAMES);
                let key = 0x1_0000 | u32::from(tag);
                let role = if to_device && command <= 2 {
                    Role::Asks
                } else {
                    Role::Tells
                };
                return Some(Told::new(role, key, hex4(tag)).without(left_out));
            }
            let frame = one(jbl::frame::frames(bytes))?;
            // The device information has the device's name in it.
            let left_out = (frame.command == 0x12).then_some(NAMES);
            let told = Told::new(
                asks_or(to_device),
                frame.command.into(),
                hex2(frame.command),
            );
            Some(told.without(left_out))
        }
        Family::Airpods => {
            // One packet, whole as it came: `04 00 04 00`, then what it is.
            let id = match bytes {
                [0x04, 0x00, 0x04, 0x00, id, 0x00, ..] | [id, 0x00, 0x04, 0x00, ..] => *id,
                _ => return None,
            };
            let left_out = (id == 0x1D).then_some(NAMES);
            Some(Told::new(asks_or(to_device), id.into(), hex2(id)).without(left_out))
        }
        Family::Pixel | Family::Unknown => None,
    }
}

fn sony_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    let frame = one_good(sony::frame::Decoder::new().push(bytes))?;
    let kind = match frame.kind {
        MessageType::Ack => return Some(Told::new(Role::Tells, 0, "received".to_owned())),
        kind @ (MessageType::Command1 | MessageType::Command2 | MessageType::Unknown(_)) => {
            u32::from(kind.to_byte())
        }
    };
    let code = *frame.payload.first()?;
    let sub = frame.payload.get(1).copied().unwrap_or_default();
    // Hosts and their names; what is playing.
    let left_out = match code {
        0x36..=0x39 => Some(NAMES),
        0xA0..=0xAF => Some(PLAYING),
        // The masker passes a message it does not know; one this app never asks about can hold
        // anything. A question, its answer, a change and its report are four numbers in a row.
        _ => {
            let read = sony::guard::SENT_COMMANDS
                .iter()
                .any(|s| s.sub == sub && matches!(code.checked_sub(s.opcode), Some(0..=3)));
            (!to_device && !read).then_some(ANYTHING)
        }
    };
    // A question's number is even and its answer is the next one.
    let role = match (to_device, code % 2) {
        (true, _) => Role::Asks,
        (false, 1) => Role::Answers,
        (false, _) => Role::Tells,
    };
    let key = (kind << 16) | (u32::from(code & 0xFE) << 8) | u32::from(sub);
    Some(Told::new(role, key, format!("{code:02X} {sub:02X}")).without(left_out))
}

fn oppo_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    let frame = one_good(oppo::frame::Decoder::new().push(bytes))?;
    let left_out = match (frame.command, frame.payload.as_slice()) {
        // The list of paired devices, asked for or not.
        (0x8112, _) | (0x0204, [0x06 | 0xF2, ..]) | (0x8204, [_, 0xF2, ..]) => Some(NAMES),
        (0x0204, [0xF4, ..]) | (0x8204, [_, 0xF4, ..]) => Some(TEXT),
        (0x8122, _) => Some(TYPED),
        _ => None,
    };
    let answer = frame.command & 0x8000 != 0;
    let key = u32::from(frame.command & 0x7FFF);
    // The earbuds ask too, and are answered: neither is one of our questions.
    let role = match (to_device, answer) {
        (true, false) => Role::Asks,
        (false, true) => Role::Answers,
        (true, true) | (false, false) => Role::Tells,
    };
    let mut told = Told::new(role, key, hex4(frame.command)).without(left_out);
    if role == Role::Answers {
        told.note = oppo_note(&frame);
    }
    Some(told)
}

/// What an answer of the OPPO family says about itself.
fn oppo_note(frame: &oppo::frame::Frame) -> Option<String> {
    match oppo::messages::decode(frame) {
        Ok(OppoMessage::ProductId { id }) => Some(format!("product {id:06X}")),
        Ok(_) => None,
        Err(OppoError::Status { status, .. }) => Some(format!("refused, status {status}")),
        Err(OppoError::TooShort { .. }) => Some("too short to read".to_owned()),
        Err(OppoError::Invalid { .. }) => Some("holds a value this app does not know".to_owned()),
    }
}

fn nothing_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    use nothing::message::kind;
    let frame = one_good(nothing::frame::Decoder::new().push(bytes))?;
    let left_out = match frame.kind {
        kind::SERIAL_RET => Some(SERIAL),
        kind::DUAL_DEVICES_RET | kind::DUAL_DEVICES_PUSH | kind::DUAL_DEVICES_SET => Some(NAMES),
        _ => None,
    };
    // `Cxxx` is answered by `4xxx`, `Fxxx` by `7xxx`; `Exxx` nobody asked for.
    let role = match (to_device, frame.kind >> 12) {
        (true, _) => Role::Asks,
        (false, 0x4 | 0x7) => Role::Answers,
        (false, _) => Role::Tells,
    };
    let key = u32::from(frame.kind & 0x7FFF);
    Some(Told::new(role, key, hex4(frame.kind)).without(left_out))
}

fn soundcore_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    let dir = if to_device {
        SoundcoreDirection::HostToDevice
    } else {
        SoundcoreDirection::DeviceToHost
    };
    let frame = one_good(soundcore::frame::Decoder::new(dir).push(bytes))?;
    let left_out = (!to_device && frame.command == 0x0B01).then_some(NAMES);
    let mut told = Told::new(
        asks_or(to_device),
        frame.command.into(),
        hex4(frame.command),
    );
    told.whole = soundcore_numbers(to_device, &frame);
    Some(told.without(left_out))
}

/// The fewest `*` in a row that say a masker has taken the serial number out of a state.
const MASKED_SERIAL: usize = 8;

/// Whether a Soundcore message is one whose bytes are numbers, though some of them read as letters: an equalizer change with
/// presets and curves alone (`02 81`: 10 bytes; `02 83`: one channel or two), and a state whose serial number is masked.
fn soundcore_numbers(to_device: bool, frame: &soundcore::frame::Frame) -> bool {
    match (to_device, frame.command) {
        (true, 0x0281) => frame.body.len() == 10,
        (true, 0x0283) => matches!(frame.body.len(), 22 | 42),
        (false, 0x0101) => frame
            .body
            .windows(MASKED_SERIAL)
            .any(|run| run.iter().all(|b| *b == b'*')),
        _ => false,
    }
}

fn bose_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    let frame = one(bose::frame::Decoder::new().push(bytes))?;
    let left_out = match frame.function {
        0x0400..=0x04FF | 0x0102 => Some(NAMES),
        0x0007 => Some(SERIAL),
        0x0500..=0x05FF => Some(PLAYING),
        // The noise control modes, whose names a person can type.
        0x1F06 => Some(TYPED),
        _ => None,
    };
    let (key, code) = (frame.function.into(), hex4(frame.function));
    Some(Told::new(asks_or(to_device), key, code).without(left_out))
}

fn gfps_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    let frame = one_good(gfps::frame::Decoder::new().push(bytes))?;
    let key = |group: u8, code: u8| (u32::from(group) << 8) | u32::from(code);
    let (role, key) = match (to_device, frame.group, frame.code, frame.payload.as_slice()) {
        (true, group, code, _) => (Role::Asks, key(group, code)),
        // The state answers the question for it.
        (false, 0x08, 0x13, _) => (Role::Answers, key(0x08, 0x11)),
        // An acknowledgement, or a refusal, names the message.
        (false, 0xFF, _, [group, code, ..]) => (Role::Answers, key(*group, *code)),
        (false, group, code, _) => (Role::Tells, key(group, code)),
    };
    let code = format!("{:02X} {:02X}", frame.group, frame.code);
    Some(Told::new(role, key, code))
}

/// A command of the older Sennheiser headphones, with its vendor.
fn older_code(vendor: u16, command: u16) -> String {
    format!("{} {}", hex4(vendor), hex4(command))
}

fn gaia_message(bytes: &[u8]) -> Option<Told> {
    let frame = one(vivo::frame::Decoder::new().push(bytes))?;
    // The older Sennheiser headphones answer as vivo does, and their numbers mean other things than those of the newer ones.
    let older = matches!(
        frame.vendor,
        sennheiser::older::VENDOR | sennheiser::older::CHIP_VENDOR
    );
    let code = if older {
        older_code(frame.vendor, frame.command & 0x7FFF)
    } else {
        hex4(frame.command)
    };
    // vivo answers with the top bit set. The others put two bits above the number: a question, a
    // report, an answer, an error.
    let vivo = matches!(
        frame.vendor,
        vivo::frame::VENDOR | vivo::frame::GREETING_VENDOR
    );
    let (role, key) = if vivo || older {
        let answer = frame.command & 0x8000 != 0;
        let role = if answer { Role::Answers } else { Role::Asks };
        (role, frame.command & 0x7FFF)
    } else {
        let role = match (frame.command >> 7) & 0x03 {
            0 => Role::Asks,
            1 => Role::Tells,
            _ => Role::Answers,
        };
        (role, frame.command & !0x0180)
    };
    Some(Told::new(role, key.into(), code))
}

/// The Momentum 3 and PXC 550s: a question and its answer have the same number, so the direction says which it is.
fn nautilus_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    let body = one(sennheiser::nautilus::Decoder::new().push(bytes))?;
    let code = sennheiser::nautilus::code_of(&body)?;
    let role = if to_device { Role::Asks } else { Role::Answers };
    Some(Told::new(role, code.into(), nautilus_code(code)))
}

/// Their numbers mean other things than those of the other headphones.
fn nautilus_code(code: u16) -> String {
    format!("n {}", hex4(code))
}

fn jabra_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    // Seven models have Qualcomm's frames. No address in Jabra's own has this byte.
    if bytes.first() == Some(&0xFF) {
        return gaia_message(bytes);
    }
    // Its decoder takes only what is addressed to the app. Ours are written by the guard:
    // address, address, number, kind and length, command, setting.
    let (role, number, command, setting) = if to_device {
        let [_, _, number, shape, command, rest @ ..] = bytes else {
            return None;
        };
        if usize::from(shape & 0x3F) != bytes.len() {
            return None;
        }
        let setting = rest.first().copied().unwrap_or_default();
        (Role::Asks, *number, *command, setting)
    } else {
        let frame = one(jabra::frame::Decoder::new().push(bytes))?;
        let role = match frame.kind {
            JabraKind::Reply => Role::Answers,
            JabraKind::Event | JabraKind::Read | JabraKind::Write => Role::Tells,
        };
        let setting = frame.payload.first().copied().unwrap_or_default();
        (role, frame.sequence, frame.command, setting)
    };
    let code = format!("{command:02X} {setting:02X}");
    Some(Told::new(role, number.into(), code))
}

fn edifier_message(to_device: bool, bytes: &[u8]) -> Option<Told> {
    use edifier::frame::{Decoder, Dialect};
    // Its decoder takes only what the device sends; ours are written by the guard, with the
    // command as the third byte in both versions.
    let command = if to_device {
        match bytes {
            [0xAA, _, command, ..] => *command,
            _ => return None,
        }
    } else {
        let read = |dialect| one(Decoder::of(dialect).push(bytes));
        read(Dialect::V2Plain)
            .or_else(|| read(Dialect::V1))?
            .command
    };
    // The device's name and address, and the song.
    let left_out = match command {
        0xC8..=0xCA => Some(NAMES),
        0x01 => Some(PLAYING),
        _ => None,
    };
    Some(Told::new(asks_or(to_device), command.into(), hex2(command)).without(left_out))
}

fn hex2(n: u8) -> String {
    format!("{n:02X}")
}

fn hex4(n: u16) -> String {
    format!("{n:04X}")
}

/// What a message of the app asks for, in words, if our own lists of what may be sent say.
#[expect(
    clippy::too_many_lines,
    reason = "one table: a list of ours for each family"
)]
pub(crate) fn asked(family: Family, told: &Told) -> Option<String> {
    let key = told.key;
    let words: &str = match family {
        Family::Oppo => oppo_asked(key)?,
        Family::Nothing => {
            nothing::guard::SENT_IDS
                .iter()
                .find(|s| hex4(s.id) == told.code)?
                .budslink
        }
        Family::Galaxy(_) => {
            galaxy::guard::SENT_IDS
                .iter()
                .find(|s| u32::from(s.id) == key)?
                .budslink
        }
        Family::Sony => {
            sony::guard::SENT_COMMANDS
                .iter()
                .find(|s| format!("{:02X} {:02X}", s.opcode, s.sub) == told.code)?
                .budslink
        }
        Family::Soundcore => {
            soundcore::guard::SENT_IDS
                .iter()
                .find(|s| u32::from(s.id) == key)?
                .budslink
        }
        Family::Bose => {
            bose::guard::SENT
                .iter()
                .find(|s| u32::from(s.function) == key)?
                .budslink
        }
        Family::Gfps => {
            gfps::guard::SENT
                .iter()
                .find(|s| (u32::from(s.group) << 8) | u32::from(s.code) == key)?
                .budslink
        }
        Family::Cambridge => {
            cambridge::guard::SENT
                .iter()
                .find(|s| hex4(s.command) == told.code)?
                .budslink
        }
        Family::Xiaomi => {
            xiaomi::guard::SENT
                .iter()
                .find(|s| u32::from(s.opcode) == key >> 8)?
                .budslink
        }
        Family::Sennheiser => {
            let newer = sennheiser::guard::SENT
                .iter()
                .find(|s| hex4(s.command) == told.code);
            let older = sennheiser::older::SENT
                .iter()
                .find(|s| older_code(s.vendor, s.command) == told.code);
            let nautilus = sennheiser::nautilus::SENT
                .iter()
                .find(|s| nautilus_code(s.code()) == told.code);
            newer
                .map(|s| s.what)
                .or(older.map(|s| s.what))
                .or(nautilus.map(|s| s.what))?
        }
        Family::Vivo => {
            vivo::guard::SENT
                .iter()
                .find(|s| u32::from(s.command) == key)?
                .what
        }
        Family::Earbuds(protocol) => earbuds::guard::name_of(protocol, u16::try_from(key).ok()?)?,
        Family::Huawei => {
            let mut sent = huawei::guard::SENT_HUAWEI
                .iter()
                .chain(huawei::guard::SENT_HONOR);
            let official = || {
                let mut all = huawei::guard::OFFICIAL_HUAWEI.iter();
                all.find(|o| u32::from(o.command) == key).map(|o| o.what)
            };
            sent.find(|s| u32::from(s.command) == key)
                .map(|s| s.what)
                .or_else(official)?
        }
        Family::Jabra => {
            let code = |command: u8, setting: u8| format!("{command:02X} {setting:02X}");
            let extra = jabra::extra::Extra::ALL.into_iter().find(|e| {
                let [command, setting] = e.rests_on().0.to_be_bytes();
                code(command, setting) == told.code
            });
            let sent = jabra::guard::SENT
                .iter()
                .find(|s| code(s.command, s.setting) == told.code);
            let gaia = jabra::gaia::SENT
                .iter()
                .find(|s| hex4(s.command()) == told.code);
            sent.map(|s| s.what)
                .or(extra.map(jabra::extra::Extra::what))
                .or(gaia.map(|s| s.what))?
        }
        Family::Edifier => {
            edifier::guard::SENT
                .iter()
                .find(|s| u32::from(s.command) == key)?
                .what
        }
        Family::Jbl => {
            if let Some(tag) = key.checked_sub(0x1_0000) {
                jbl::guard::TAGS
                    .iter()
                    .find(|t| u32::from(t.id) == tag)?
                    .what
            } else {
                jbl::guard::SENT
                    .iter()
                    .find(|s| u32::from(s.id >> 8) == key)?
                    .what
            }
        }
        Family::Airpods => {
            airpods::guard::SENT
                .iter()
                .find(|s| u32::from(s.id >> 8) == key)?
                .what
        }
        Family::Pixel | Family::Unknown => return None,
    };
    Some(words.to_lowercase().replace('_', " "))
}

/// The questions and changes of the OPPO family (`dc_protocol::oppo::messages::Request`).
fn oppo_asked(command: u32) -> Option<&'static str> {
    Some(match command {
        0x0100 => "handshake",
        0x0103 => "which model it is",
        0x0105 => "firmware version",
        0x0106 => "battery",
        0x0108 => "what its touches do",
        0x010C => "noise control",
        0x010D => "switches",
        0x010F => "sound preset",
        0x0112 => "connected devices",
        0x0122 => "own sound presets",
        0x0124 => "bass level",
        0x012C => "three bass levels",
        0x012F => "several of these at once",
        0x0200 => "which reports it offers",
        0x0201 | 0x0205 => "send reports from now on",
        0x0400 => "find: play or stop the tone",
        0x0401 => "change what a touch does",
        0x0403 => "change a switch",
        0x0404 => "change noise control",
        0x0406 => "change the sound preset",
        0x041B => "change the bass level",
        _ => return None,
    })
}
