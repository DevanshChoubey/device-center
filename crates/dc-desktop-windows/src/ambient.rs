//! The average colour of the main screen, for lights that follow it. The calls are in `src/sys/ambient.rs`; not
//! reached by tests (rule E5). Nothing of the picture is kept.

#[cfg(windows)]
pub use crate::sys::ambient::screen_colour;
