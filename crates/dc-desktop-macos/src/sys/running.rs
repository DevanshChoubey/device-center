//! `NSWorkspace`: the apps that run.

use objc2_app_kit::NSWorkspace;

use crate::front::bundle_name;

/// Shows each app to `each`: the name of its bundle, as in "Quake" for `Quake.app`, and its path when `with_path`. Whether the
/// system gave the list, which is never empty.
pub fn programs(with_path: bool, each: &mut dyn FnMut(&str, Option<&str>)) -> bool {
    let all = NSWorkspace::sharedWorkspace().runningApplications();
    for app in &all {
        // A game that is no bundle has only its program.
        let Some(place) = app.bundleURL().or_else(|| app.executableURL()) else {
            continue;
        };
        let Some(last) = place.lastPathComponent().map(|n| n.to_string()) else {
            continue;
        };
        let path = with_path.then(|| place.path()).flatten();
        let path = path.map(|p| p.to_string());
        if let Some(name) = bundle_name(&last) {
            each(name, path.as_deref());
        }
    }
    !all.is_empty()
}
