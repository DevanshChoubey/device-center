//! A colour for each key of a Keychron or Lemokey keyboard (`A8`).
//!
//! derived-upstream, facts only: the firmware the maker published, `Keychron/qmk_firmware` 57e682ca (GPL-2.0-or-later), `keyboards/keychron/common/rgb/`:
//! `keychron_rgb.c` L132-L209, L283-L291 and L331-L410 (the commands), `per_key_rgb.c` L28-L40 (the brightness is that of the whole light). No keyboard was read.
//!
//! The keyboard has a hue, a saturation and a brightness of 255 for every light, and does not use the last one: it goes back as it was read. A change is in its
//! working memory at once. Only one command writes to the memory that lasts, with everything else about its lights (`kc_rgb_save`), so that is sent once,
//! after every light was read back.
//!
//! **The firmware does not check the end of the list when colours are written:** beyond the last light it would write over something else. So a keyboard
//! is only spoken to when it says exactly the number of lights that the build files have for it (`colours.txt`), and a [`Piece`] cannot be made beyond it.

use dc_core::ReadError;
use dc_core::input_keys::KeyPosition;

use super::read::{colour as colour_of, hue_and_saturation};
use super::{Ask, LightForm, LightValue, Outcome, Question, boards, version};
use crate::input::Exchange;
use crate::input::key_colours::{End, KeyColours, LightCopy, Talk, Wish};

/// Which keyboard has how many lights: `scripts/keychron-colours.py`.
static LIGHTS: &str = include_str!("colours.txt");
/// The effect that shows the colours, on every keyboard in the list.
pub(in crate::input) const EFFECT: u8 = 23;
/// The version of these commands that is spoken: `PER_KEY_RGB_VER`.
const VERSION: [u8; 2] = [1, 0];
/// The most lights of a keyboard in the list, and the most in one message.
const MOST: u8 = 112;
const AT_ONCE: u8 = 9;
/// One question asks for so many columns.
const COLUMNS: [u8; 3] = [0xFF; 3];
/// What stands for a place without a light.
const NONE: u8 = 0xFF;

const OTHER_NUMBER: &str = "this keyboard says another number of lights than its firmware should have, so its colours are left alone";
const NOT_A_KEY: &str = "this key has no light of its own";
const NO_COLOUR: &str = "a light cannot show black; turn the brightness down";
const OTHER_COPY: &str = "the copy is of a keyboard with other lights";

/// How many lights the keyboard with these ids has; `None` for one that is not in the list, or whose keys are not known.
pub(in crate::input) fn lights_of(ids: (u16, u16)) -> Option<u8> {
    let start = format!("{:04x} {:04x} ", ids.0, ids.1);
    let line = LIGHTS.lines().find_map(|line| line.strip_prefix(&start))?;
    let count = line.split(' ').next()?.parse().ok()?;
    boards::find(ids).map(|_| count).filter(|c| *c <= MOST)
}

/// The colours of a few lights that lie side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Piece {
    from: u8,
    count: u8,
    colours: [[u8; 3]; AT_ONCE as usize],
}

impl Piece {
    /// `None` when one of them is beyond the last of the `lights` of the keyboard.
    fn new(lights: u8, from: u8, colours: &[[u8; 3]]) -> Option<Self> {
        let count = u8::try_from(colours.len()).ok()?;
        let fits = (1..=AT_ONCE).contains(&count) && from.checked_add(count)? <= lights;
        let mut all = [[0; 3]; AT_ONCE as usize];
        all.iter_mut().zip(colours).for_each(|(to, c)| *to = *c);
        (fits && lights <= MOST).then_some(Self {
            from,
            count,
            colours: all,
        })
    }
}

/// What is sent after `A8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lights {
    Version,
    Count,
    /// Which light each key of this row has.
    Row(u8),
    /// The colours of so many lights, from this one on.
    Colours(u8, u8),
    Set(Piece),
    /// Stores everything about its lights.
    Store,
}

impl Lights {
    /// The bytes that name it, with `A8`. The answer starts with the same ones, and then says whether it was taken.
    pub(super) fn head(self) -> Vec<u8> {
        let command = match self {
            Self::Version => 0x01,
            Self::Store => 0x02,
            Self::Count => 0x05,
            Self::Row(_) => 0x06,
            Self::Colours(..) => 0x09,
            Self::Set(_) => 0x0A,
        };
        vec![0xA8, command]
    }

    /// What follows them.
    pub(super) fn rest(self) -> Vec<u8> {
        match self {
            Self::Version | Self::Count | Self::Store => Vec::new(),
            Self::Row(row) => [&[row][..], &COLUMNS].concat(),
            Self::Colours(from, count) => vec![from, count],
            Self::Set(piece) => {
                let colours = piece.colours.iter().take(piece.count.into());
                let mut rest = vec![piece.from, piece.count];
                rest.extend(colours.flatten());
                rest
            }
        }
    }

    pub(super) fn changes(self) -> bool {
        match self {
            Self::Version | Self::Count | Self::Row(_) | Self::Colours(..) => false,
            Self::Set(_) | Self::Store => true,
        }
    }

    /// What has these bytes after `A8`, when it is one that may be sent.
    pub(super) fn of(after: &[u8]) -> Option<Self> {
        let [command, first, second, ..] = *after else {
            return None;
        };
        match command {
            0x01 => Some(Self::Version),
            0x02 => Some(Self::Store),
            0x05 => Some(Self::Count),
            0x06 => (first < super::MOST).then_some(Self::Row(first)),
            0x09 => {
                let fits = (1..=AT_ONCE).contains(&second) && first.checked_add(second)? <= MOST;
                fits.then_some(Self::Colours(first, second))
            }
            0x0A => {
                let (colours, _) = after.get(3..)?.as_chunks::<3>();
                let colours = colours.get(..usize::from(second))?;
                Piece::new(MOST, first, colours).map(Self::Set)
            }
            _ => None,
        }
    }
}

/// Where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Before,
    After,
    Storing,
}

/// Reads the colours, and changes them once.
#[derive(Debug)]
pub(in crate::input) struct Dialog {
    ids: (u16, u16),
    wish: Option<Wish>,
    stage: Stage,
    question: Option<Question>,
    /// Which light each key has, and what is read now.
    places: Vec<(u8, u8)>,
    now: LightCopy,
    asked: LightCopy,
    /// What is still to be sent, the last one first.
    writes: Vec<Ask>,
    sent: bool,
    end: Option<End>,
}

const NOTHING: LightCopy = LightCopy {
    lights: Vec::new(),
    effect: 0,
};

impl Dialog {
    pub(in crate::input) fn begin(ids: (u16, u16), wish: Option<Wish>) -> Box<dyn Talk> {
        Box::new(Self {
            ids,
            wish,
            stage: Stage::Before,
            question: Some(Question::new(Ask::Version)),
            places: Vec::new(),
            now: NOTHING,
            asked: NOTHING,
            writes: Vec::new(),
            sent: false,
            end: None,
        })
    }

    fn count(&self) -> u8 {
        lights_of(self.ids).unwrap_or(0)
    }

    fn finish(&mut self, end: End) -> Option<Ask> {
        self.end = Some(end);
        None
    }

    fn fail(&mut self, error: ReadError) -> Option<Ask> {
        self.finish(if self.sent {
            End::NotConfirmed(error)
        } else {
            End::NotRead(error)
        })
    }

    fn state(&self) -> KeyColours {
        KeyColours {
            places: self.places.clone(),
            had: self.now.clone(),
        }
    }

    /// The next colours to ask for, and the effect after the last.
    fn next_colours(&self) -> Ask {
        let from = u8::try_from(self.now.lights.len()).unwrap_or(u8::MAX);
        match self.count().saturating_sub(from) {
            0 => Ask::Light(LightForm::Matrix, LightValue::Effect),
            left => Ask::Colours(Lights::Colours(from, left.min(AT_ONCE))),
        }
    }

    fn next_row(&self, row: u8) -> Ask {
        let rows = boards::find(self.ids).map_or(0, |b| b.rows);
        if row < rows {
            Ask::Colours(Lights::Row(row))
        } else {
            self.next_colours()
        }
    }

    /// Takes in what came of `ask`, and says what is next.
    fn after(&mut self, ask: Ask, outcome: &Outcome) -> Option<Ask> {
        if let Ask::SetLight(..) | Ask::Colours(Lights::Set(_)) = ask {
            // Whatever it says to a change, only what is read counts.
            return self.write();
        }
        let values = match outcome {
            Outcome::Values(values) => values.as_slice(),
            Outcome::Refused => return self.fail(ReadError::NotReported),
            Outcome::Silent => return self.fail(ReadError::NoReply),
        };
        match (ask, values) {
            (Ask::Version, _) if version(outcome).is_some() => Some(Ask::Colours(Lights::Version)),
            (Ask::Colours(Lights::Version), [0, low, high, ..]) if [*low, *high] == VERSION => {
                Some(Ask::Colours(Lights::Count))
            }
            (Ask::Colours(Lights::Count), [0, count, ..]) => {
                if *count == self.count() && *count > 0 {
                    Some(self.next_row(0))
                } else {
                    self.finish(End::Refused(OTHER_NUMBER))
                }
            }
            (Ask::Colours(Lights::Row(row)), [0, lights @ ..]) => {
                if self.take_row(row, lights) {
                    Some(self.next_row(row.saturating_add(1)))
                } else {
                    self.finish(End::Refused(OTHER_NUMBER))
                }
            }
            (Ask::Colours(Lights::Colours(_, count)), [0, colours @ ..]) => {
                let (colours, _) = colours.as_chunks::<3>();
                self.now.lights.extend(colours.iter().take(count.into()));
                Some(self.next_colours())
            }
            (Ask::Light(..), [effect, ..]) => {
                self.now.effect = *effect;
                self.all_is_read()
            }
            (Ask::Colours(Lights::Store), [0, ..]) | (Ask::SaveLight(_), _) => {
                self.finish(End::Confirmed(self.state()))
            }
            _ => self.fail(ReadError::NotReported),
        }
    }

    /// Whether every light that a key has is one of those there are, and no two keys have the same.
    fn take_row(&mut self, row: u8, lights: &[u8]) -> bool {
        let Some(board) = boards::find(self.ids) else {
            return false;
        };
        for (col, light) in (0..board.cols).zip(lights) {
            let place = row.checked_mul(board.cols).and_then(|p| p.checked_add(col));
            let Some(place) = place.filter(|p| board.has((*p).into())) else {
                continue;
            };
            if *light == NONE {
                continue;
            }
            if *light >= self.count() || self.places.iter().any(|(_, l)| l == light) {
                return false;
            }
            self.places.push((place, *light));
        }
        true
    }

    fn all_is_read(&mut self) -> Option<Ask> {
        let Some(wish) = &self.wish else {
            return self.finish(End::Read(self.state()));
        };
        if self.stage == Stage::Before {
            let asked = match self.wanted(wish) {
                Ok(asked) => asked,
                Err(why) => return self.finish(End::Refused(why)),
            };
            if asked == self.now {
                return self.finish(End::Confirmed(self.state()));
            }
            self.writes = self.to_send(&asked);
            self.asked = asked;
            return self.write();
        }
        if self.now == self.asked {
            self.stage = Stage::Storing;
            let of_the_light = matches!(wish, Wish::Show | Wish::EffectBack(_));
            return Some(if of_the_light {
                Ask::SaveLight(LightForm::Matrix)
            } else {
                Ask::Colours(Lights::Store)
            });
        }
        let light = |of: &LightCopy, at: u8| of.lights.get(usize::from(at)).copied();
        let wrong = self.places.iter();
        let wrong = wrong.filter(|(_, at)| light(&self.now, *at) != light(&self.asked, *at));
        let wrong = wrong.map(|(place, _)| (*place).into()).collect();
        self.finish(End::Differs(self.state(), wrong))
    }

    /// What the keyboard should have then.
    fn wanted(&self, wish: &Wish) -> Result<LightCopy, &'static str> {
        let mut asked = self.now.clone();
        let light = |position: KeyPosition| {
            let of = |(place, _): &&(u8, u8)| KeyPosition::from(*place) == position;
            let found = self.places.iter().find(of);
            found.map(|(_, at)| usize::from(*at)).ok_or(NOT_A_KEY)
        };
        match wish {
            Wish::Paint(keys, copy) => {
                let copy = copy
                    .as_ref()
                    .filter(|c| c.lights.len() == asked.lights.len());
                for (position, colour) in keys {
                    let at = light(*position)?;
                    let light = asked.lights.get_mut(at).ok_or(NOT_A_KEY)?;
                    let old = copy.and_then(|copy| copy.lights.get(at));
                    if let Some(old) = old.filter(|[h, s, _]| colour_of(*h, *s) == *colour) {
                        *light = *old;
                        continue;
                    }
                    let [hue, saturation] = hue_and_saturation(*colour).ok_or(NO_COLOUR)?;
                    let [.., brightness] = *light;
                    *light = [hue, saturation, brightness];
                }
            }
            Wish::Back(keys, copy) => {
                if copy.lights.len() != asked.lights.len() {
                    return Err(OTHER_COPY);
                }
                for position in keys {
                    let at = light(*position)?;
                    let old = copy.lights.get(at).ok_or(NOT_A_KEY)?;
                    *asked.lights.get_mut(at).ok_or(NOT_A_KEY)? = *old;
                }
            }
            Wish::Show => asked.effect = EFFECT,
            Wish::EffectBack(copy) => asked.effect = copy.effect,
        }
        Ok(asked)
    }

    /// The messages for that, the last one first. Lights that stay as they are are sent only between two that change.
    fn to_send(&self, asked: &LightCopy) -> Vec<Ask> {
        let mut writes = Vec::new();
        let differs = |at: usize| asked.lights.get(at) != self.now.lights.get(at);
        let mut at = 0_usize;
        while at < asked.lights.len() {
            if !differs(at) {
                at = at.saturating_add(1);
                continue;
            }
            let end = at.saturating_add(AT_ONCE.into()).min(asked.lights.len());
            let last = (at..end).rev().find(|n| differs(*n)).unwrap_or(at);
            let colours = asked.lights.get(at..=last).unwrap_or_default();
            let piece = u8::try_from(at)
                .ok()
                .and_then(|from| Piece::new(self.count(), from, colours));
            writes.extend(piece.map(|piece| Ask::Colours(Lights::Set(piece))));
            at = last.saturating_add(1);
        }
        if asked.effect != self.now.effect {
            let effect = [asked.effect, 0];
            writes.push(Ask::SetLight(LightForm::Matrix, LightValue::Effect, effect));
        }
        writes.reverse();
        writes
    }

    fn write(&mut self) -> Option<Ask> {
        self.stage = Stage::After;
        self.sent = true;
        self.writes.pop().or_else(|| {
            self.now = NOTHING;
            Some(self.next_colours())
        })
    }
}

impl Talk for Dialog {
    fn next(&mut self) -> Option<Exchange> {
        loop {
            let question = self.question.as_mut()?;
            let ask = question.ask;
            if let Some(exchange) = question.next() {
                return Some(exchange);
            }
            self.question = self.after(ask, &Outcome::Silent).map(Question::new);
        }
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(question) = self.question.as_mut() else {
            return;
        };
        let ask = question.ask;
        if let Some(outcome) = question.answer(report) {
            self.question = self.after(ask, &outcome).map(Question::new);
        }
    }

    fn end(&self) -> End {
        let unfinished = || {
            if self.sent {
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
