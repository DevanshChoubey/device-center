//! The app's screens. [`shell`] draws the window, the sidebar and the main bar, and calls the
//! screen of the current route inside the scrolling content.
//!
//! Every screen is one file with the same entry point, so a screen can be built without touching
//! the shell or the other screens:
//!
//! ```text
//! pub fn show(ui: &mut egui::Ui, core: &mut AppCore, svgs: &mut Svgs, pal: &Palette)
//! ```
//!
//! `ui` is the page's column: at most 700 points wide (`.content-inner`), centred, with the
//! content padding already applied and `item_spacing` zero (the widget kit's block flow). A
//! screen reads its device and route from `core` (`core.devices()`, `core.route()`), changes the
//! page with `core.go(..)`, and draws only what the latest snapshot says. The shell routes
//! `Route::Home`, `Route::Device`, `Route::Sub` and `Route::Settings` to [`home`],
//! [`headphones`], [`sub`] and [`settings`].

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
