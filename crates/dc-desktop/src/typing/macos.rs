//! Typing on a Mac: `CGEvent`, through `dc-desktop-macos`, once the person has allowed it under Accessibility. That leave is for the pointer, too.

use dc_core::input_keys::KeyStroke;
use dc_core::pointer::{ClickButton, PointerStep, WheelWay};
use dc_desktop_macos::typing::{self, Button, Input, Mouse};

use super::{Hands, TypeError};
use crate::DesktopError;

/// The keys and the pointer of macOS.
pub(super) struct Posted {
    /// How many clicks went out: the second is that of a double click only when it says so.
    clicks: u8,
}

/// A key, or something of the mouse.
pub(super) enum Stroke {
    Key(Input),
    Mouse(Mouse),
}

impl Posted {
    pub(super) fn new() -> Result<Self, TypeError> {
        if typing::is_allowed() {
            Ok(Self { clicks: 0 })
        } else {
            Err(TypeError::NotAllowed)
        }
    }
}

fn posted(made: bool) -> Result<(), TypeError> {
    if made {
        Ok(())
    } else {
        Err(DesktopError::Refused("macOS did not make an event".to_owned()).into())
    }
}

impl Hands for Posted {
    type Stroke = Stroke;

    fn letters(&mut self, text: &str) -> Result<Vec<Stroke>, TypeError> {
        let letters = text.chars().map(typing::of_letter);
        Ok(letters.map(Stroke::Key).collect())
    }

    fn key(&mut self, key: KeyStroke) -> Result<Stroke, TypeError> {
        let input = typing::of_key(key.modifiers(), key.usage());
        input.map(Stroke::Key).ok_or(TypeError::Layout)
    }

    fn pointer(&mut self, step: PointerStep) -> Result<Stroke, TypeError> {
        let wheel = |up, left| Mouse::Wheel { up, left };
        Ok(Stroke::Mouse(match step {
            PointerStep::Click(ClickButton::Left) => Mouse::Button(Button::Left),
            PointerStep::Click(ClickButton::Middle) => Mouse::Button(Button::Middle),
            PointerStep::Click(ClickButton::Right) => Mouse::Button(Button::Right),
            PointerStep::Wheel(WheelWay::Up) => wheel(1, 0),
            PointerStep::Wheel(WheelWay::Down) => wheel(-1, 0),
            PointerStep::Wheel(WheelWay::Left) => wheel(0, 1),
            PointerStep::Wheel(WheelWay::Right) => wheel(0, -1),
            PointerStep::Move(right, down) => Mouse::Move(right, down),
        }))
    }

    fn held(&mut self) -> Result<bool, TypeError> {
        Ok(typing::modifier_held())
    }

    fn down(&mut self, stroke: &Stroke) -> Result<(), TypeError> {
        match stroke {
            Stroke::Key(input) => posted(typing::post(input, true)),
            Stroke::Mouse(mouse) => {
                self.clicks = self.clicks.saturating_add(1);
                posted(typing::post_mouse(*mouse, true, self.clicks))
            }
        }
    }

    fn up(&mut self, stroke: &Stroke) -> Result<(), TypeError> {
        match stroke {
            Stroke::Key(input) => posted(typing::post(input, false)),
            Stroke::Mouse(mouse @ Mouse::Button(_)) => {
                posted(typing::post_mouse(*mouse, false, self.clicks))
            }
            Stroke::Mouse(Mouse::Wheel { .. } | Mouse::Move(..)) => Ok(()),
        }
    }
}
