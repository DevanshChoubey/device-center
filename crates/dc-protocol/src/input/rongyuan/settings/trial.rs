//! What a person can try on their own keyboard: which number means one fixed colour, and whether the light at the sides can be set. The
//! rules are in [`crate::input::trial`].
//!
//! The report of the light holds the effect, the speed, the brightness, the colour and that number, and nothing else. The old
//! one goes back byte for byte. The light at the sides has a report of the same layout: only its brightness is changed.

use dc_core::input::{InputField, InputSetting, LightEffect, LightZone};

use super::super::boards::{self, Board, Lights};
use super::super::keymap::{self, jobs};
use super::super::parse;
use super::super::wire::{self, RawLight};
use super::{Goal, Stage, Talk, getter, new_talk};
use crate::input::guard::{Frame, Proof, Purpose, Sent};
use crate::input::trial::{self, Before, Heard, NotSent, Opened, Permit, Send, Trial, ways};
use crate::input::{Exchange, Family, Model, Plug};

/// The one colour that is tried, and the one that takes its place where the keyboard has it already.
const BLUE: [u8; 3] = [0, 0, 0xFF];
const RED: [u8; 3] = [0xFF, 0, 0];
/// One fixed colour without movement.
const STILL: u8 = 1;
/// The brightness for a light that is dark: nobody could see the answer.
const HALF: u8 = 2;
/// The change of the light at the sides, which nobody was seen to send. The layout and the effects, 0 to 5, are the same in three sources.
static SET_SIDES: Sent = Sent {
    command: wire::SET_SIDES as u16,
    name: "set the light at the sides",
    purpose: Purpose::Change {
        read_back: wire::GET_SIDES as u16,
    },
    proofs: [
        Proof {
            url: "https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/b9bce32ba9aaeb8e8c4703946f7c5bc980b3deaa/iot_driver_linux/monsgeek-keyboard/src/lib.rs#L484-L502",
            real: false,
        },
        Proof {
            url: "https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/protocol.py#L256-L282",
            real: false,
        },
    ],
};

/// The entry of a report that is only tried, for [`Frame::trial`].
pub(in crate::input) fn listed(bytes: &[u8]) -> Option<&'static Sent> {
    wire::is_set_sides(bytes).then_some(&SET_SIDES)
}

/// A change of the light at the sides of a keyboard where the person said that it works.
pub(super) fn opened_frame(report: Vec<u8>) -> Option<Frame> {
    Permit::new(Trial::SideLight, report)
        .frame(Family::RongYuan)
        .ok()
}

/// The number for the colours in an old value.
pub(in crate::input) fn colours_of(old: &[u8]) -> u8 {
    old.get(3).map_or(0, |kind| kind & 0x0F)
}

/// The old brightness of the light at the sides, as a setting.
pub(in crate::input) fn brightness(old: &[u8]) -> Option<InputSetting> {
    let percent = parse::percent(light_of(old)?.brightness)?;
    Some(InputSetting::Brightness(LightZone::Sides, percent))
}

/// The firmware of a keyboard that did not say it. Then nothing is tried: a yes would still count after an update.
pub(super) const NOT_SAID: u16 = 0;

/// What can be tried on `board` with this firmware.
pub(super) fn can_try(board: Board, firmware: u16, plug: Plug) -> Vec<Trial> {
    if firmware == NOT_SAID {
        Vec::new()
    } else {
        let mut all = of(board, plug);
        if plug == Plug::Cable && jobs::can_try(board.id, firmware) {
            all.extend([Trial::LastWins, Trial::TapHold]);
        }
        if plug == Plug::Cable && keymap::can_try_let_go(board.id, firmware) {
            all.push(Trial::LetGo);
        }
        if plug == Plug::Cable && keymap::can_try_top(board.id, firmware) {
            all.push(Trial::Top);
        }
        all
    }
}

/// What can be tried on `board`. Its light must be one that is changed here already: a board that has none, or whose light is
/// known to take harm, has no effects ([`Board::may`]).
fn of(board: Board, plug: Plug) -> Vec<Trial> {
    let Lights {
        colours, effects, ..
    } = board.may.lights;
    if plug != Plug::Cable {
        return Vec::new();
    }
    let colour = colours.is_none() && effects.contains(&LightEffect::Static);
    let sides = boards::has_sides(board) && !board.may.lights.sides;
    let all = [(colour, Trial::LightColour), (sides, Trial::SideLight)];
    all.into_iter().filter(|t| t.0).map(|t| t.1).collect()
}

/// What the person found out on the model `id` with this firmware, where it is not known anyway. Nothing for a keyboard that did not
/// say its firmware ([`NOT_SAID`]).
fn found(trial: Trial, id: u32, firmware: u16, opened: &[Opened]) -> Option<&Opened> {
    if firmware == NOT_SAID {
        return None;
    }
    let is_open =
        boards::board(id).is_some_and(|b| can_try(b, firmware, Plug::Cable).contains(&trial));
    let ours = |o: &&Opened| {
        o.trial == trial
            && (o.model, o.firmware) == (id, firmware)
            && ways(o.trial).contains(&o.way)
    };
    opened.iter().rev().filter(|_| is_open).find(ours)
}

/// All of them.
pub(super) fn all_found(id: u32, firmware: u16, opened: &[Opened]) -> Vec<Opened> {
    let all = [
        Trial::LightColour,
        Trial::SideLight,
        Trial::LastWins,
        Trial::TapHold,
        Trial::LetGo,
        Trial::Top,
    ]
    .into_iter();
    let found = all.filter_map(|t| found(t, id, firmware, opened));
    found.cloned().collect()
}

/// `board` with what the person found out on it. Nothing changes for another firmware, or where it is known anyway.
pub(super) fn with_opened(mut board: Board, firmware: u16, opened: &[Opened]) -> Board {
    let found = |trial| found(trial, board.id, firmware, opened);
    let sides = found(Trial::SideLight).is_some();
    if let Some(found) = found(Trial::LightColour) {
        // For all colours, what the keyboard itself used before. When that was the same number, nothing else was seen.
        let all = if found.was <= 8 { found.was } else { found.way };
        board.may.lights.colours = Some((found.way, all));
    }
    board.may.lights.sides = sides;
    board
}

/// How far a trial is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Step {
    trial: Trial,
    /// What is sent, and for which old value. `None` only looks.
    wanted: Option<(Before, Send)>,
    profile: Option<u8>,
    light: Option<RawLight>,
    change: Option<Vec<u8>>,
    heard: Heard,
}

fn bytes_of(light: RawLight) -> Vec<u8> {
    let RawLight {
        effect,
        speed,
        brightness,
        kind,
        rgb,
    } = light;
    [&[effect, speed, brightness, kind][..], &rgb].concat()
}

/// The light in the bytes of an old value.
fn light_of(old: &[u8]) -> Option<RawLight> {
    (old.len() == 7).then(|| wire::raw_light(&[&[wire::GET_LIGHT], old].concat()))?
}

/// `now` with its brightness turned round: dark, or as bright as it gets.
fn other_brightness(now: RawLight) -> RawLight {
    RawLight {
        brightness: if now.brightness >= HALF {
            0
        } else {
            wire::BRIGHTEST
        },
        ..now
    }
}

/// `now` as one still colour, with `way` for the number.
fn with_way(now: RawLight, way: u8) -> RawLight {
    let is_blue = now.effect == STILL && now.rgb == BLUE;
    RawLight {
        effect: STILL,
        brightness: if now.brightness == 0 {
            HALF
        } else {
            now.brightness
        },
        kind: way,
        rgb: if is_blue { RED } else { BLUE },
        ..now
    }
}

impl Step {
    fn new(trial: Trial, wanted: Option<(Before, Send)>) -> Self {
        Self {
            trial,
            wanted,
            profile: None,
            light: None,
            change: None,
            heard: Heard::default(),
        }
    }

    /// The question for the light it is about.
    pub(super) fn getter(&self) -> u8 {
        if self.trial == Trial::SideLight {
            wire::GET_SIDES
        } else {
            wire::GET_LIGHT
        }
    }

    /// The report for that light.
    fn report(&self, light: RawLight) -> Option<Vec<u8>> {
        if self.trial == Trial::SideLight {
            wire::set_sides(light)
        } else {
            wire::set_light(light)
        }
    }

    /// What is asked before a trial, the last one first. The light comes last, right before it is changed.
    pub(super) fn questions(&self, board: Board) -> Vec<u8> {
        let profile = getter(board.commands, InputField::Profile);
        std::iter::once(self.getter()).chain(profile).collect()
    }

    /// The answer to one of [`Self::questions`].
    pub(super) fn hear(&mut self, board: Board, command: u8, report: Option<&[u8]>) {
        let Some(report) = report else { return };
        if command == self.getter() {
            self.light = wire::raw_light(report);
            return;
        }
        for (_, value) in parse::read(board, command, report) {
            if let Ok(InputSetting::Profile(profile)) = value {
                self.profile = Some(profile);
            }
        }
    }

    /// Everything was asked: the report to send, if there is one.
    fn decide(&mut self, board: Board, firmware: u16) -> Option<Vec<u8>> {
        let (light, profile) = (self.light?, self.profile?);
        let now = Before {
            trial: self.trial,
            model: board.id,
            firmware,
            profile,
            old: bytes_of(light),
        };
        // One that the guard would not take back is no old value.
        let can_go_back = self.report(light).is_some();
        self.heard.before = can_go_back.then(|| now.clone());
        let (before, what) = self.wanted.clone()?;
        let same_device = (before.model, before.firmware) == (now.model, now.firmware);
        let wanted = match what {
            Send::Back => light_of(&before.old)?,
            Send::Try(_) if self.trial == Trial::SideLight => other_brightness(light),
            Send::Try(way) => with_way(light, way),
        };
        self.heard.refused = if !same_device {
            Some(NotSent::AnotherDevice)
        } else if before.profile != now.profile {
            Some(NotSent::AnotherProfile)
        } else if what != Send::Back && (before.old != now.old || !can_go_back) {
            Some(NotSent::Changed)
        } else {
            None
        };
        if self.heard.refused.is_some() {
            return None;
        }
        if light == wanted {
            self.heard.has_it = true;
            return None;
        }
        self.change = self.report(wanted);
        self.change.clone()
    }

    /// The light after the change; `None` when the keyboard did not say it.
    pub(super) fn hear_again(&mut self, report: Option<&[u8]>) {
        self.heard.after = report.and_then(wire::raw_light).map(bytes_of);
        let sent = self.change.as_deref().and_then(wire::raw_light);
        let sent = sent.map(bytes_of);
        self.heard.has_it = sent.is_some() && self.heard.after == sent;
    }

    pub(super) fn is_change(&self, report: &[u8]) -> bool {
        self.change.as_deref() == Some(report)
    }

    pub(super) fn frame(&self) -> Option<Frame> {
        let permit = Permit::new(self.trial, self.change.clone()?);
        permit.frame(Family::RongYuan).ok()
    }
}

impl Talk {
    /// Everything of [`Stage::Read`] was asked.
    pub(super) fn after_reading(&mut self, board: Board) -> Stage {
        let firmware = self.firmware;
        let Goal::Trial(step) = &mut self.goal else {
            return Stage::Done;
        };
        step.decide(board, firmware)
            .map_or(Stage::Done, Stage::Rest)
    }
}

impl trial::Talk for Talk {
    fn next(&mut self) -> Option<Exchange> {
        let Goal::Trial(Step { trial, .. }) = self.goal else {
            return None;
        };
        // A board on which it is not open gets no further than its proof.
        if self
            .board
            .is_some_and(|b| !can_try(b, self.firmware, self.line.model.plug).contains(&trial))
        {
            return None;
        }
        let writes = matches!(self.stage, Stage::Write(_));
        let next = super::Dialog::next(self)?;
        if let (true, Goal::Trial(step)) = (writes, &mut self.goal) {
            step.heard.sent.clone_from(&step.change);
        }
        Some(next)
    }

    fn answer(&mut self, report: &[u8]) {
        super::Dialog::answer(self, report);
    }

    fn heard(&self) -> Heard {
        match &self.goal {
            Goal::Trial(step) => step.heard.clone(),
            Goal::Read | Goal::Profile | Goal::Change(_) => Heard::default(),
        }
    }
}

fn start(model: &'static Model, slot: u8, step: Step) -> Option<Box<dyn trial::Talk>> {
    let by_cable = model.plug == Plug::Cable;
    let talk = by_cable.then(|| new_talk(model, slot, Goal::Trial(step)))??;
    Some(Box::new(talk))
}

/// See [`trial::look`].
pub(in crate::input) fn look(
    model: &'static Model,
    slot: u8,
    trial: Trial,
) -> Option<Box<dyn trial::Talk>> {
    start(model, slot, Step::new(trial, None))
}

/// See [`trial::send`].
pub(in crate::input) fn send(
    model: &'static Model,
    slot: u8,
    before: &Before,
    what: Send,
) -> Option<Box<dyn trial::Talk>> {
    start(
        model,
        slot,
        Step::new(before.trial, Some((before.clone(), what))),
    )
}

#[cfg(test)]
mod tests;
