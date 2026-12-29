//! One colour, or none, on every connected mouse and keyboard whose lights can be set already.
//!
//! What each device will do is worked out from its own offers alone ([`plan`]), so nothing goes out that its own page
//! could not send. A [`Run`] takes one device after the other: it is read, what it has now is kept ([`Kept`]), then it
//! is changed, and each change counts only when the device confirms it. What was kept can be put back later, also by
//! another program or after a restart. A keyboard that never says which colours it has is only told, counts as sent and
//! not as confirmed, and goes back to its own lights. Nothing here talks to a device: the app and `dcx` ask the run what is due.

mod back;
mod disk;
mod kept;
mod line;
mod plan;
mod run;
mod words;

pub use back::{
    MayBeSame, changed_elsewhere, changes_elsewhere, may_be_same, own_by_itself, plan_back,
    what_is_kept,
};
pub use disk::{FILE, KeptError, Store};
pub use kept::{Before, Edit, Kept};
pub use line::{End, Line, State};
pub use plan::{Change, Deed, Losses, Plan, Shows, Wish, has_light, plan};
pub use run::{Do, Goal, Run};
pub use words::not_read;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_kept;
#[cfg(test)]
mod tests_told;
#[cfg(test)]
mod tests_turn;
