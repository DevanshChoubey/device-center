//! Typing on a Mac: `CGEvent`, through `dc-desktop-macos`, once the person has allowed it under Accessibility.

use dc_core::input_keys::KeyStroke;
use dc_desktop_macos::typing::{self, Input};

use super::{Hands, TypeError};
use crate::DesktopError;

/// The keys of macOS.
pub(super) struct Posted(());

impl Posted {
    pub(super) fn new() -> Result<Self, TypeError> {
        if typing::is_allowed() {
            Ok(Self(()))
        } else {
            Err(TypeError::NotAllowed)
        }
    }
}

fn post(input: &Input, down: bool) -> Result<(), TypeError> {
    if typing::post(input, down) {
        Ok(())
    } else {
        Err(DesktopError::Refused("macOS did not make a key event".to_owned()).into())
    }
}

impl Hands for Posted {
    type Stroke = Input;

    fn letters(&mut self, text: &str) -> Result<Vec<Input>, TypeError> {
        Ok(text.chars().map(typing::of_letter).collect())
    }

    fn key(&mut self, key: KeyStroke) -> Result<Input, TypeError> {
        typing::of_key(key.modifiers(), key.usage()).ok_or(TypeError::Layout)
    }

    fn held(&mut self) -> Result<bool, TypeError> {
        Ok(typing::modifier_held())
    }

    fn down(&mut self, stroke: &Input) -> Result<(), TypeError> {
        post(stroke, true)
    }

    fn up(&mut self, stroke: &Input) -> Result<(), TypeError> {
        post(stroke, false)
    }
}
