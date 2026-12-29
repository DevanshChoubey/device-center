//! "Use the mouse" on the page that makes an action (mock `ac-mouse-*`): a click, the wheel, or a move of the pointer.

use dc_api::actions::{ClickButton, FARTHEST, MOST_TIMES, WheelWay};
use egui::Ui;

use super::make::{change, stepper};
use super::{footnote_of, spec};
use crate::actions::{Draft, DraftChange, Kind};
use crate::paint::svg::Svgs;
use crate::screens::Intent;
use crate::theme::tokens::Palette;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::row_with;
use crate::widgets::seg::seg_of;

const WHAT: &str = "What to do";
const DOES: [&str; 3] = ["Click", "Turn the wheel", "Move the pointer"];
const TIMES: &str = "How many times";
/// How much further the pointer goes with a click on `+`.
const FURTHER: i16 = 10;

/// Draws the group, for a draft of one of these three kinds.
pub(super) fn show(ui: &mut Ui, draft: &Draft, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    let (on, note) = match draft.kind {
        Kind::Wheel => (1, "What is under the pointer scrolls."),
        Kind::Move => (
            2,
            "From where the pointer is. Your system can make the way longer or shorter.",
        ),
        Kind::Click
        | Kind::Installed
        | Kind::Program
        | Kind::File
        | Kind::Web
        | Kind::Text
        | Kind::Keys
        | Kind::Scene => (
            0,
            "It clicks where the pointer is at that moment. What is there gets the click, as if you did it.",
        ),
    };
    group_title(ui, "The mouse", pal);
    group(ui, pal, |ui| {
        row_with(ui, svgs, &spec(WHAT, None), pal, |ui| {
            let kind = match seg_of(ui, WHAT, &DOES, Some(on), pal) {
                Some(0) => Kind::Click,
                Some(1) => Kind::Wheel,
                Some(_) => Kind::Move,
                None => return,
            };
            intent = Some(change(DraftChange::Kind(kind)));
        });
        let more = match on {
            0 => click(ui, draft, svgs, pal),
            1 => wheel(ui, draft, svgs, pal),
            _ => way(ui, draft, svgs, pal),
        };
        intent = more.or(intent.take());
    });
    footnote_of(ui, note, pal);
    intent
}

/// A row with some words of which one is chosen; the place of the one that was clicked.
fn one_of(
    ui: &mut Ui,
    title: &str,
    words: &[&str],
    on: Option<usize>,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<usize> {
    let mut clicked = None;
    row_with(ui, svgs, &spec(title, None), pal, |ui| {
        clicked = seg_of(ui, title, words, on, pal);
    });
    clicked
}

fn how_often(ui: &mut Ui, times: u8, svgs: &mut Svgs, pal: &Palette) -> Option<u8> {
    let mut to = None;
    row_with(ui, svgs, &spec(TIMES, None), pal, |ui| {
        let can = (times > 1, times < MOST_TIMES);
        to = stepper(ui, TIMES, &times.to_string(), can, pal).map(|up| {
            if up {
                times.saturating_add(1)
            } else {
                times.saturating_sub(1)
            }
        });
    });
    to
}

fn click(ui: &mut Ui, draft: &Draft, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (button, times) = draft.click;
    let on = ClickButton::ALL.iter().position(|b| *b == button);
    let words = ["Left", "Middle", "Right"];
    let chosen = one_of(ui, "Which button", &words, on, svgs, pal);
    let chosen = chosen.and_then(|n| ClickButton::ALL.get(n).copied());
    let often = how_often(ui, times, svgs, pal);
    let changed = chosen.is_some() || often.is_some();
    let to = DraftChange::Click(chosen.unwrap_or(button), often.unwrap_or(times));
    changed.then(|| change(to))
}

fn wheel(ui: &mut Ui, draft: &Draft, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (way, times) = draft.wheel;
    let on = WheelWay::ALL.iter().position(|w| *w == way);
    let words = ["Up", "Down", "Left", "Right"];
    let chosen = one_of(ui, "Which way", &words, on, svgs, pal);
    let chosen = chosen.and_then(|n| WheelWay::ALL.get(n).copied());
    let often = how_often(ui, times, svgs, pal);
    let changed = chosen.is_some() || often.is_some();
    let to = DraftChange::Wheel(chosen.unwrap_or(way), often.unwrap_or(times));
    changed.then(|| change(to))
}

fn way(ui: &mut Ui, draft: &Draft, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (right, down) = draft.way;
    let mut far = |title: &str, sub: &str, now: i16| {
        let mut to = None;
        row_with(ui, svgs, &spec(title, Some(sub)), pal, |ui| {
            let can = (now > -FARTHEST, now < FARTHEST);
            let text = now.to_string().replace('-', "\u{2212}");
            to = stepper(ui, title, &text, can, pal).map(|up| {
                if up {
                    now.saturating_add(FURTHER)
                } else {
                    now.saturating_sub(FURTHER)
                }
            });
        });
        to
    };
    let to_right = far("To the right", "A minus is to the left", right);
    let to_down = far("Down", "A minus is up", down);
    let changed = to_right.is_some() || to_down.is_some();
    let to = DraftChange::Way(to_right.unwrap_or(right), to_down.unwrap_or(down));
    changed.then(|| change(to))
}
