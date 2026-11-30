//! The app's screens. [`shell()`] draws the window, the sidebar and the main bar, and calls the
//! screen of the current route inside the scrolling content.
//!
//! Every screen is one file with an entry point of this shape, so a screen can be built without
//! touching the shell or the other screens:
//!
//! ```text
//! pub fn show(ui: &mut egui::Ui, core: &AppCore, <what the route holds>, svgs: &mut Svgs,
//!             pal: &Palette) -> Option<Intent>
//! ```
//!
//! The shell has already read the route and passes what the screen needs of it: [`home::show`] and
//! [`settings::show`] nothing, [`headphones::show`] the `DeviceId`, [`sub::show`] the `DeviceId`
//! and the `SubPage`. No screen matches on the route.
//!
//! `ui` is the page's column: at most 700 points wide (`.content-inner`), centred, with the
//! content padding already applied and `item_spacing` zero (the widget kit's block flow). `core`
//! is read only: a screen reads `core.devices()` and draws only what the latest snapshot says. To
//! change the page it returns an [`Intent`]; the shell applies it after drawing, as it does its
//! own clicks.
//!
//! Task 17 (the device page) adds the write and dialog variants to [`Intent`] and owns whatever
//! `AppCore` write and dialog state they need. The other screen tasks (Home, Sub, Settings) must
//! not change `core.rs`.

// Layout maths in points and floats, as in the widget kit (rule A8).
#![expect(
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    reason = "layout maths in points; rule A8 allows it in dc-app"
)]

pub mod headphones;
pub mod home;
pub mod settings;
pub mod shell;
pub mod sub;

pub use shell::shell;

use crate::route::Route;

/// What a screen asks the shell to do after it has drawn.
///
/// More variants arrive with the writes and dialogs (Task 17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// Go to a page (a click on a device card, a row that opens a sub page).
    Go(Route),
    /// Go one page back: a sub page to its device, any other page Home.
    Back,
}
