//! The colour of each key and the brightness of a Wooting keyboard, in the profile in use.
//!
//! Sources, written apart from each other: `eng1n88r/wooting` 7d4c6ad0, `docs/protocol.md` L31-L33, L93, L99 and L108-L115 (captured from Wootility 5.4.2 on a
//! real 60HE+), and `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/wooting-support.md` L290-L346 (the same app, 60HE+ firmware 2.13.0).
//!
//! The colours are two messages of three rows each (`23`, `24` read, `0E`, `0F` written), a 16-bit colour for each of the 126 places. The brightness is the first
//! number of the first field of the light's core (`32` read, `16` written). A change is sent to the memory in use and then stored with `08`, which saves all of
//! the profile's lights: so the core and both pages go out as they were read, with the change in them, before that command; what another program had set and not
//! stored is replaced by what is stored. **What is typed is never read**: a report of live depths ends the conversation at once.

use std::time::Duration;

use dc_core::ReadError;
use dc_core::input::Colour;
use dc_core::input_keys::KeyPosition;

use super::proto::{Field, Value, fields, message, numbers};
use super::values::{codes, places};
use super::{Ask, DONE, Model, READS, SENDS, SLOTS, STORES, is_known, is_live};
use crate::input::Exchange;
use crate::input::guard::Frame;
use crate::input::key_colours::{End, KeyColours, LightCopy, Talk, Wish};

/// A code for no key.
const NOTHING: u8 = 0xFF;
/// Rows of one message, and places of a row.
const ROWS: usize = 3;
const COLS: usize = 21;

const ONLY_COLOURS: &str = "on this keyboard only colours and brightness are changed from here";
const NOT_A_KEY: &str = "this key has no light of its own";
/// "Tachyon (also sets field 9 = 1 and limits brightness to 179)": `eng1n88r/wooting` 7d4c6ad0, `docs/protocol.md` L120-L121. The number
/// of the field is the same in the app's own descriptors (`OpenMouse` 518e27c7, `docs/wooting-support.md` L103).
const TACHYON_FIELD: u32 = 5;
const TACHYON_MOST: u8 = 179;
const TOO_BRIGHT: &str =
    "with Tachyon mode on, the brightness of this keyboard goes to 70% at most";
const OTHER_COPY: &str = "the copy is of a keyboard with other lights";
const OTHER_PROFILE: &str = "another profile of the keyboard is in use now; read the colours again";

/// A colour as the keyboard has it: five bits of red, six of green, five of blue.
pub(in crate::input) fn to_565(Colour { r, g, b }: Colour) -> u16 {
    u16::from(r >> 3) << 11 | u16::from(g >> 2) << 5 | u16::from(b >> 3)
}

/// The same back, with the low bits filled from the high ones.
pub(in crate::input) fn from_565(value: u16) -> Colour {
    let byte = |bits: u16, width: u32| {
        let value = u8::try_from(bits).unwrap_or(0);
        let up = 8_u32.saturating_sub(width);
        value.wrapping_shl(up) | value.wrapping_shr(width.saturating_mul(2).saturating_sub(8))
    };
    Colour {
        r: byte(value >> 11 & 0x1F, 5),
        g: byte(value >> 5 & 0x3F, 6),
        b: byte(value & 0x1F, 5),
    }
}

/// The 63 colours of one page; `None` when the message is not three rows of 21 colours.
pub(super) fn page(bytes: &[u8]) -> Option<Vec<u16>> {
    let mut all = Vec::new();
    for field in fields(bytes)? {
        let (1, Value::Bytes(row)) = (field.number, &field.value) else {
            return None;
        };
        let row = fields(row)?;
        if row.iter().any(|f| f.number != 1) {
            return None;
        }
        let colours = numbers(&row, 1)?;
        if colours.len() != COLS {
            return None;
        }
        for colour in colours {
            all.push(u16::try_from(colour).ok()?);
        }
    }
    (all.len() == ROWS * COLS).then_some(all)
}

/// The same written: each row packed, as the keyboard packs it.
pub(super) fn page_message(colours: &[u16]) -> Vec<u8> {
    let rows: Vec<Field> = colours
        .chunks(COLS)
        .map(|row| {
            let mut packed = Vec::new();
            for colour in row {
                let mut value = *colour;
                loop {
                    let low = u8::try_from(value & 0x7F).unwrap_or(0);
                    value >>= 7;
                    if value == 0 {
                        packed.push(low);
                        break;
                    }
                    packed.push(low | 0x80);
                }
            }
            Field::bytes(1, message(&[Field::bytes(1, packed)]))
        })
        .collect();
    message(&rows)
}

/// The brightness in the core of the light; `None` when the core is not what the sources have.
pub(super) fn brightness(core: &[u8]) -> Option<u8> {
    let all = fields(core)?;
    // The base, the old effects, and the new ones.
    if all.iter().any(|f| !matches!(f.number, 1 | 3 | 4)) {
        return None;
    }
    let Value::Bytes(base) = &all.iter().find(|f| f.number == 1)?.value else {
        return None;
    };
    let base = fields(base)?;
    u8::try_from(base.iter().find_map(|f| f.is(1))?).ok()
}

/// The same core with another brightness, everything else as it was.
pub(super) fn with_brightness(core: &[u8], new: u8) -> Option<Vec<u8>> {
    brightness(core)?;
    let all = fields(core)?
        .into_iter()
        .map(|field| match (field.number, &field.value) {
            (1, Value::Bytes(base)) => {
                let base: Vec<Field> = fields(base)?
                    .into_iter()
                    .map(|f| {
                        if f.number == 1 {
                            Field::number(1, new)
                        } else {
                            f
                        }
                    })
                    .collect();
                Some(Field::bytes(1, message(&base)))
            }
            _ => Some(field),
        })
        .collect::<Option<Vec<_>>>()?;
    Some(message(&all))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Version,
    Active,
    Codes,
    /// What all keys have: with Tachyon mode on the brightness has a limit.
    Base,
    Core,
    First,
    Second,
    /// Nothing: whether another program reads the keyboard now.
    Listen,
    Write(usize),
    Over,
}

/// What was read: the core and the two pages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Light {
    core: Vec<u8>,
    first: Vec<u16>,
    second: Vec<u16>,
}

impl Light {
    fn all(&self) -> impl Iterator<Item = u16> + '_ {
        self.first.iter().chain(&self.second).copied()
    }

    fn copy(&self, profile: u8) -> LightCopy {
        LightCopy {
            profile: Some(profile),
            lights: self
                .all()
                .map(|c| {
                    let [low, high] = c.to_le_bytes();
                    [low, high, 0]
                })
                .collect(),
            rgb565: true,
            brightness: brightness(&self.core),
            ..LightCopy::default()
        }
    }
}

/// Reads the colours, and changes them once.
#[derive(Debug)]
pub(in crate::input) struct Colours {
    model: &'static Model,
    wish: Option<Wish>,
    /// Nothing is changed unless this profile is in use, when it is given.
    only: Option<u8>,
    step: Step,
    reads: u8,
    sends: u8,
    firmware: Option<[u8; 3]>,
    slot: u8,
    places: Vec<(u8, u8)>,
    now: Light,
    asked: Option<Light>,
    writes: Vec<Ask>,
    /// Tachyon mode is on.
    tachyon: bool,
    wrote: bool,
    /// Another profile was chosen on the keyboard while the colours were written.
    switched: bool,
    end: Option<End>,
}

impl Colours {
    pub(in crate::input) fn begin(
        model: &'static Model,
        wish: Option<Wish>,
        only: Option<u8>,
    ) -> Box<dyn Talk> {
        Box::new(Self {
            model,
            wish,
            only,
            step: Step::Version,
            reads: 0,
            sends: SENDS,
            firmware: None,
            slot: 0,
            places: Vec::new(),
            now: Light::default(),
            asked: None,
            writes: Vec::new(),
            tachyon: false,
            wrote: false,
            switched: false,
            end: None,
        })
    }

    fn asking(&self) -> Option<Ask> {
        let slot = self.slot;
        match self.step {
            Step::Version => Some(Ask::Version),
            Step::Active => Some(Ask::Active),
            Step::Codes => Some(Ask::Codes(slot)),
            Step::Base => Some(Ask::Base(slot)),
            Step::Core => Some(Ask::Core(slot)),
            Step::First => Some(Ask::ColoursA(slot)),
            Step::Second => Some(Ask::ColoursB(slot)),
            Step::Write(index) => self.writes.get(index).cloned(),
            Step::Listen | Step::Over => None,
        }
    }

    fn go_to(&mut self, step: Step) {
        self.step = step;
        self.reads = 0;
        self.sends = if self.asking().is_some_and(|a| a.changes()) {
            1
        } else {
            SENDS
        };
    }

    fn end_with(&mut self, end: End) {
        self.step = Step::Over;
        self.end = Some(end);
    }

    fn fail(&mut self, error: ReadError) {
        let end = if self.wrote {
            End::NotConfirmed(error)
        } else {
            End::NotRead(error)
        };
        self.end_with(end);
    }

    fn state(&self) -> KeyColours {
        KeyColours::of(self.places.clone(), self.now.copy(self.slot))
            .with_most_brightness(self.tachyon.then_some(TACHYON_MOST))
    }

    fn take(&mut self, message: &[u8]) {
        match self.step {
            Step::Version => match message {
                [major, minor, patch] if is_known([*major, *minor, *patch]) => {
                    self.firmware = Some([*major, *minor, *patch]);
                    self.go_to(Step::Active);
                }
                _ => self.fail(ReadError::ModelNotRecognised),
            },
            Step::Active => match message {
                [slot, ..] if *slot < SLOTS => {
                    // A change goes only into the profile that was read first.
                    if self.asked.is_some() && *slot != self.slot {
                        return self.fail(ReadError::NotReported);
                    }
                    if self.only.is_some_and(|only| only != *slot) {
                        return self.end_with(End::Refused(OTHER_PROFILE));
                    }
                    self.slot = *slot;
                    self.go_to(if self.asked.is_some() {
                        Step::Core
                    } else {
                        Step::Codes
                    });
                }
                _ => self.fail(ReadError::NotReported),
            },
            Step::Codes => match codes(message) {
                Some(codes) => {
                    self.places = places()
                        .zip(codes)
                        .filter(|(_, code)| *code != NOTHING)
                        .map(|(place, _)| (place, place))
                        .collect();
                    self.go_to(Step::Base);
                }
                None => self.fail(ReadError::NotReported),
            },
            Step::Base => match fields(message) {
                Some(all) => {
                    let on = all.iter().find_map(|f| f.is(TACHYON_FIELD));
                    self.tachyon = on.unwrap_or(0) != 0;
                    self.go_to(Step::Core);
                }
                None => self.fail(ReadError::NotReported),
            },
            Step::Core => {
                if brightness(message).is_none() {
                    return self.fail(ReadError::NotReported);
                }
                self.now.core = message.to_vec();
                self.go_to(Step::First);
            }
            Step::First => match page(message) {
                Some(colours) => {
                    self.now.first = colours;
                    self.go_to(Step::Second);
                }
                None => self.fail(ReadError::NotReported),
            },
            Step::Second => match page(message) {
                Some(colours) => {
                    self.now.second = colours;
                    self.all_is_read();
                }
                None => self.fail(ReadError::NotReported),
            },
            Step::Write(index) => {
                let asked_which = matches!(self.writes.get(index), Some(Ask::Active));
                // Nothing is stored unless it says that the profile is still the one whose colours were written.
                if asked_which && message.first() != Some(&self.slot) {
                    let Some(now) = message.first() else {
                        return self.fail(ReadError::NotReported);
                    };
                    // The profile in use is loaded again, which drops what was written into its working memory.
                    self.switched = true;
                    self.writes.truncate(index.saturating_add(1));
                    self.writes.push(Ask::Reload(*now));
                }
                self.write(index.saturating_add(1));
            }
            Step::Listen | Step::Over => {}
        }
    }

    fn all_is_read(&mut self) {
        if let Some(asked) = &self.asked {
            if *asked == self.now {
                return self.end_with(End::Confirmed(self.state()));
            }
            let wrong: Vec<KeyPosition> = self
                .places
                .iter()
                .filter(|(place, _)| {
                    let at = usize::from(*place);
                    asked.all().nth(at) != self.now.all().nth(at)
                })
                .map(|(place, _)| (*place).into())
                .collect();
            return self.end_with(End::Differs(self.state(), wrong));
        }
        let Some(wish) = self.wish.clone() else {
            return self.end_with(End::Read(self.state()));
        };
        match self.wanted(&wish) {
            Err(why) => self.end_with(End::Refused(why)),
            Ok(asked) if asked == self.now => self.end_with(End::Confirmed(self.state())),
            Ok(asked) => {
                self.writes = vec![
                    Ask::SetCore(asked.core.clone()),
                    Ask::SetColoursA(page_message(&asked.first)),
                    Ask::SetColoursB(page_message(&asked.second)),
                    // The profile can have been switched on the keyboard meanwhile: then nothing is stored.
                    Ask::Active,
                    Ask::SaveLight(self.slot),
                    Ask::Reload(self.slot),
                    Ask::Active,
                ];
                self.asked = Some(asked);
                self.go_to(Step::Listen);
                self.reads = READS;
            }
        }
    }

    fn wanted(&self, wish: &Wish) -> Result<Light, &'static str> {
        let mut asked = self.now.clone();
        let mut colours: Vec<u16> = asked.all().collect();
        let has = |position: &KeyPosition| {
            let mut places = self.places.iter();
            let found = places.find(|(p, _)| KeyPosition::from(*p) == *position);
            found.map(|(p, _)| usize::from(*p)).ok_or(NOT_A_KEY)
        };
        let from_copy = |copy: &LightCopy, at: usize| {
            let [low, high, _] = *copy.lights.get(at).ok_or(OTHER_COPY)?;
            Ok::<_, &'static str>(u16::from_le_bytes([low, high]))
        };
        match wish {
            Wish::Paint(keys, copy) => {
                for (position, colour) in keys {
                    let at = has(position)?;
                    let old = copy
                        .as_ref()
                        .filter(|c| c.rgb565 && c.profile == Some(self.slot))
                        .map(|c| from_copy(c, at))
                        .transpose()?;
                    let new = match old {
                        // The same colour as then is the same number as then.
                        Some(old) if from_565(old) == *colour => old,
                        Some(_) | None => to_565(*colour),
                    };
                    *colours.get_mut(at).ok_or(NOT_A_KEY)? = new;
                }
            }
            Wish::Back(keys, copy) => {
                if !copy.rgb565 {
                    return Err(OTHER_COPY);
                }
                if copy.profile != Some(self.slot) {
                    return Err(OTHER_PROFILE);
                }
                for position in keys {
                    let at = has(position)?;
                    *colours.get_mut(at).ok_or(NOT_A_KEY)? = from_copy(copy, at)?;
                }
            }
            Wish::Brightness(new) => {
                if self.tachyon && *new > TACHYON_MOST {
                    return Err(TOO_BRIGHT);
                }
                asked.core = with_brightness(&asked.core, *new).ok_or(ONLY_COLOURS)?;
            }
            Wish::Show
            | Wish::ShowZones
            | Wish::EffectBack(_)
            | Wish::Zone(..)
            | Wish::ZoneLook(..)
            | Wish::ZonesBack(_) => return Err(ONLY_COLOURS),
        }
        let (first, second) = colours.split_at(ROWS * COLS);
        asked.first = first.to_vec();
        asked.second = second.to_vec();
        Ok(asked)
    }

    fn write(&mut self, index: usize) {
        if index < self.writes.len() {
            self.go_to(Step::Write(index));
        } else if self.switched {
            self.fail(ReadError::NotReported);
        } else {
            // Everything is read again.
            self.go_to(Step::Core);
        }
    }

    fn is_silent(&mut self) {
        if let Step::Write(index) = self.step
            && self
                .writes
                .get(index)
                .is_some_and(|ask| ask.message().is_some())
        {
            // A change has no answer. What is read afterwards says what became of it.
            self.write(index.saturating_add(1));
        } else {
            self.fail(ReadError::NoReply);
        }
    }
}

impl Talk for Colours {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            if self.step == Step::Over {
                return None;
            }
            if self.reads > 0 {
                self.reads = self.reads.saturating_sub(1);
                return Some(Exchange {
                    frame: None,
                    wait: Duration::ZERO,
                    read: true,
                });
            }
            if self.step == Step::Listen {
                self.write(0);
            }
            let ask = self.asking()?;
            let Some(sends) = self.sends.checked_sub(1) else {
                self.is_silent();
                continue;
            };
            self.sends = sends;
            let bytes = ask.report().unwrap_or_default();
            let Ok(frame) = Frame::wooting(self.model, self.firmware, bytes) else {
                self.fail(ReadError::FeatureNotOnModel);
                continue;
            };
            let has_answer = ask.message().is_none();
            self.wrote |= ask.changes();
            self.reads = if has_answer { READS } else { 0 };
            return Some(Exchange {
                frame: Some(frame),
                wait: if ask.changes() {
                    STORES
                } else {
                    Duration::ZERO
                },
                read: true,
            });
        }
    }

    fn answer(&mut self, report: &[u8]) {
        if self.step == Step::Over {
            return;
        }
        if is_live(report) {
            return self.fail(ReadError::ControlChannelBusy);
        }
        if report.is_empty() {
            self.reads = 0;
            return;
        }
        let Some(ask) = self.asking() else { return };
        let [number, 0xD1, 0xDA, command, status, low, high, rest @ ..] = report else {
            return;
        };
        if ask.message().is_some() || *command != ask.command().0 {
            return;
        }
        let length = usize::from(u16::from_le_bytes([*low, *high]));
        if !super::REPORTS
            .iter()
            .any(|(id, size)| id == number && length <= size.saturating_sub(6))
        {
            return self.fail(ReadError::NotReported);
        }
        match (*status, rest.get(..length)) {
            (DONE, Some(message)) => {
                let message = message.to_vec();
                self.take(&message);
            }
            _ => self.fail(ReadError::NotReported),
        }
    }

    fn end(&self) -> End {
        let unfinished = || {
            if self.wrote {
                End::NotConfirmed(ReadError::NotReadYet)
            } else {
                End::NotRead(ReadError::NotReadYet)
            }
        };
        self.end.clone().unwrap_or_else(unfinished)
    }
}

#[cfg(test)]
mod tests;
