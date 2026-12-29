//! Game controllers through Apple's `GameController` framework: their names and batteries.
//!
//! Only those are asked for. No handler is set, and no button or stick is looked at. The framework fills its list from the
//! main thread's run loop some time after it was first asked, so the first look waits for it a little.
//!
//! derived-doc: Apple's headers as objc2-game-controller 0.3.2 has them, `GCController.controllers`, `GCController.battery`
//! (macOS 11) and `GCDevice.vendorName`, read 2026-12-28. Not reached by tests (rule E5).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use objc2::rc::autoreleasepool;
use objc2_game_controller::{GCController, GCDevice as _};

use crate::controllers::RawController;

/// How long and how often the first look waits.
const PAUSE: Duration = Duration::from_millis(100);
const TRIES: usize = 10;

/// The controllers that are connected and have a battery. Not for the main thread, whose run loop fills the list.
#[must_use]
pub fn controllers() -> Vec<RawController> {
    static LOOKED: AtomicBool = AtomicBool::new(false);
    let mut found = now();
    if !LOOKED.swap(true, Ordering::Relaxed) {
        for _ in 0..TRIES {
            if !found.is_empty() {
                break;
            }
            std::thread::sleep(PAUSE);
            found = now();
        }
    }
    found
}

fn now() -> Vec<RawController> {
    autoreleasepool(|_| {
        // SAFETY: a class method without arguments that returns a new array.
        let list = unsafe { GCController::controllers() };
        let told = list.iter().filter_map(|controller| {
            // SAFETY: a getter; the controller is held by `list`.
            let battery = unsafe { controller.battery() }?;
            // SAFETY: a getter of an object that is held.
            let level = unsafe { battery.batteryLevel() };
            // SAFETY: as above.
            let state = unsafe { battery.batteryState() };
            // SAFETY: as above.
            let name = unsafe { controller.vendorName() };
            // SAFETY: as above.
            let category = unsafe { controller.productCategory() };
            Some((
                category.to_string(),
                name.map(|n| n.to_string()),
                level,
                state.0,
            ))
        });
        RawController::numbered(told)
    })
}
