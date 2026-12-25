//! One colour, or none, on every connected mouse and keyboard whose lights can be set already.
//!
//! What each device will do is worked out from its own offers alone ([`plan`]), so nothing goes out that its own page
//! could not send. A [`Run`] takes one device after the other: it is read, what it has now is kept ([`Kept`]), then it
//! is changed, and each change counts only when the device confirms it. What was kept can be put back later, also by
//! another program or after a restart. Nothing here talks to a device: the app and `dcx` ask the run what is due.

mod kept;
mod plan;
mod run;
mod words;

pub use kept::{FILE, Kept, KeptError};
pub use plan::{Change, Deed, Plan, Shows, Wish, changed_elsewhere, has_light, plan, plan_back};
pub use run::{Do, End, Goal, Line, Run, State};
pub use words::not_read;

#[cfg(test)]
mod tests;
