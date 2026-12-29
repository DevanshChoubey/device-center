//! The Core Audio and Core Foundation calls. Every `unsafe` block holds one call and says why it
//! is sound: each buffer passed is sized by the call that reads into it, each Core Foundation
//! string returned is released by a guard, and every failure is an
//! [`AudioError`](crate::AudioError) with its `OSStatus`. Not reached by tests (rule E5); the
//! hardware checklist covers it.

#![allow(unsafe_code, reason = "Core Audio is a C API")]

mod audio;
mod ffi;
pub(crate) mod front;
pub(crate) mod hotkey;
pub(crate) mod output;
pub(crate) mod running;
pub(crate) mod screen;
pub(crate) mod typing;
pub(crate) mod wake;

pub use audio::{default_input, input_devices, set_default_input, set_mute};
