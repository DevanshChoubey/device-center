//! A Galaxy device's view models: pure functions of a [`DeviceSnapshot`], no egui.
//!
//! Task 3 holds only the family test and the tone; Task 16 owns this file afterwards and adds the
//! view core. The pages' own models are in the child modules, each owned by the task its doc line
//! names.

use dc_api::DeviceSnapshot;

use crate::theme::tokens::ToneFamily;

pub mod about;
pub mod ambient;
pub mod controls;
pub mod home;
pub mod noise;
pub mod page;
pub mod sound;

/// Whether the device is a Galaxy device the app can read: dc-api reports Galaxy readings for it.
pub fn is_galaxy(s: &DeviceSnapshot) -> bool {
    s.galaxy.is_some()
}

/// Where the device's tone comes from: [`ToneFamily::Galaxy`] for a Galaxy device, otherwise its
/// list position.
pub fn tone_family(s: &DeviceSnapshot) -> ToneFamily {
    if is_galaxy(s) {
        ToneFamily::Galaxy
    } else {
        ToneFamily::Positional
    }
}
