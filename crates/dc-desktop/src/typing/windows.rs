//! Typing on Windows: `SendInput`, through `dc-desktop-windows`.

use dc_core::input_keys::KeyStroke;
use dc_core::pointer::{ClickButton, PointerStep, WheelWay};
use dc_desktop_windows::typing::{self, Button, Input};

use super::{Hands, TypeError};
use crate::DesktopError;

/// The keys of Windows. What it pressed and did not let go is let go when it is dropped.
#[derive(Default)]
pub(super) struct Injected {
    down: Vec<Input>,
}

fn send(inputs: &[Input], up: bool) -> Result<(), TypeError> {
    if typing::send(inputs, up) {
        Ok(())
    } else {
        Err(DesktopError::Refused("Windows did not take a key".to_owned()).into())
    }
}

impl Hands for Injected {
    type Stroke = Vec<Input>;

    fn letters(&mut self, text: &str) -> Result<Vec<Self::Stroke>, TypeError> {
        Ok(text.chars().map(typing::of_letter).collect())
    }

    fn key(&mut self, key: KeyStroke) -> Result<Self::Stroke, TypeError> {
        typing::of_key(key.modifiers(), key.usage()).ok_or(TypeError::Layout)
    }

    fn pointer(&mut self, step: PointerStep) -> Result<Self::Stroke, TypeError> {
        Ok(vec![match step {
            PointerStep::Click(button) => Input::Button(typing::as_set(match button {
                ClickButton::Left => Button::Left,
                ClickButton::Middle => Button::Middle,
                ClickButton::Right => Button::Right,
            })),
            PointerStep::Wheel(WheelWay::Up) => Input::Wheel(typing::NOTCH),
            PointerStep::Wheel(WheelWay::Down) => Input::Wheel(-typing::NOTCH),
            PointerStep::Wheel(WheelWay::Left) => Input::SideWheel(-typing::NOTCH),
            PointerStep::Wheel(WheelWay::Right) => Input::SideWheel(typing::NOTCH),
            PointerStep::Move(right, down) => Input::Move(right.into(), down.into()),
        }])
    }

    fn held(&mut self) -> Result<bool, TypeError> {
        Ok(typing::modifier_held())
    }

    fn down(&mut self, stroke: &Self::Stroke) -> Result<(), TypeError> {
        self.down.clone_from(stroke);
        send(stroke, false)
    }

    fn up(&mut self, stroke: &Self::Stroke) -> Result<(), TypeError> {
        let back: Vec<Input> = stroke
            .iter()
            .rev()
            .copied()
            .filter(Input::is_held)
            .collect();
        self.down.clear();
        if back.is_empty() {
            return Ok(());
        }
        send(&back, true)
    }
}

impl Drop for Injected {
    fn drop(&mut self) {
        let left: Vec<Input> = self.down.drain(..).rev().filter(Input::is_held).collect();
        if !left.is_empty() {
            let _sent = typing::send(&left, true);
        }
    }
}
