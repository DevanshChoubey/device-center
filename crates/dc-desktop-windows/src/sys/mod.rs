//! The Core Audio calls (COM). Every `unsafe` block holds one call, says why it is sound, and
//! hands back owned values: COM is set up and torn down by [`com::Com`], strings and
//! `PROPVARIANT`s are freed by guards, and every failure is an [`AudioError`](crate::AudioError)
//! with its `HRESULT`. Not reached by tests (rule E5); the hardware checklist covers it.

#![allow(
    unsafe_code,
    reason = "Core Audio is a COM API: every call is unsafe in the windows crate"
)]

pub(crate) mod ambient;
mod audio;
mod com;
pub(crate) mod front;
pub(crate) mod hotkey;
pub(crate) mod output;
pub(crate) mod running;
pub(crate) mod screen;
pub(crate) mod security;
pub(crate) mod typing;
pub(crate) mod wake;

pub use audio::{capture_endpoints, set_mute};
