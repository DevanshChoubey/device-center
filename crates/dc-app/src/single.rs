//! One app per user: a second start brings the first one's window to the front.

use std::sync::Arc;
use std::time::Duration;

use dc_api::Repaint;
use dc_api::control::{self, Claim, Client, ControlError, Listener};
use eframe::egui;

/// How often to look again while another app is just starting or just closing.
const TRIES: u32 = 20;
const PAUSE: Duration = Duration::from_millis(50);

/// What a start leads to.
#[derive(Debug)]
pub enum Start {
    /// Open a window; with the listener, `dcx` can ask this app.
    Open(Option<Listener>),
    /// Another app runs, and its window was brought to the front.
    Shown,
}

/// Looks for another running app. Call it before there is a window: it can take some seconds when
/// the other app is still starting.
#[must_use]
pub fn start() -> Start {
    start_with(control::claim, || Client::find(Arc::new(|| {})))
}

fn start_with(
    claim: impl Fn() -> Claim,
    find: impl Fn() -> Result<Option<Client>, ControlError>,
) -> Start {
    for _ in 0..TRIES {
        match claim() {
            Claim::Only(listener) => return Start::Open(Some(listener)),
            Claim::NoPlace(why) => {
                tracing::info!(%why, "dcx cannot ask this app");
                return Start::Open(None);
            }
            Claim::AnotherRuns => {}
        }
        match find() {
            Ok(Some(client)) if client.show().wait().is_ok() => return Start::Shown,
            // It has the lock and no socket: it is starting or closing.
            Ok(Some(_) | None) => std::thread::sleep(PAUSE),
            // A start that shows nothing would look broken.
            Err(error) => {
                tracing::warn!(%error, "another app runs");
                return Start::Open(None);
            }
        }
    }
    tracing::warn!("another app runs and does not listen");
    Start::Open(None)
}

/// Brings the window of `ctx` to the front. Wayland may only mark it as wanting attention.
#[must_use]
pub fn to_front(ctx: egui::Context) -> Repaint {
    Arc::new(move || {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showing_restores_and_focuses_the_window() {
        let ctx = egui::Context::default();
        to_front(ctx.clone())();
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(commands.contains(&egui::ViewportCommand::Minimized(false)));
        assert!(commands.contains(&egui::ViewportCommand::Focus));
    }

    #[cfg(unix)]
    mod with_a_socket {
        use std::os::unix::fs::PermissionsExt as _;
        use std::path::Path;
        use std::sync::atomic::{AtomicBool, Ordering};

        use dc_api::testing::{self, ReplayOptions};
        use dc_api::{DeviceManager, ManagerConfig};
        use dc_core::Clock;

        use super::super::*;
        use crate::boot::REPLAY_ID_KEY;

        // derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (header of the fixture).
        const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");

        fn start_in(base: &Path) -> Start {
            start_with(
                || control::claim_in(base),
                || Client::find_in(base, Arc::new(|| {})),
            )
        }

        fn first(base: &Path) -> Listener {
            match start_in(base) {
                Start::Open(Some(listener)) => listener,
                other @ (Start::Open(None) | Start::Shown) => panic!("{other:?}"),
            }
        }

        #[test]
        fn a_second_start_shows_the_first_window() {
            let dir = tempfile::tempdir().unwrap();
            let listener = first(dir.path());
            let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
            let config = ManagerConfig::new(REPLAY_ID_KEY);
            let manager =
                DeviceManager::start(transport, Clock::system(), Arc::new(|| {}), config).unwrap();
            let shown = Arc::new(AtomicBool::new(false));
            let flag = Arc::clone(&shown);
            manager.serve(
                listener,
                Arc::new(move || flag.store(true, Ordering::SeqCst)),
            );
            assert!(matches!(start_in(dir.path()), Start::Shown));
            assert!(shown.load(Ordering::SeqCst));
        }

        #[test]
        fn a_start_while_the_first_app_closes_takes_its_place() {
            let dir = tempfile::tempdir().unwrap();
            let listener = first(dir.path());
            // As an app that is closing: no socket, the lock still held until we looked once.
            std::fs::remove_file(dir.path().join("device-center/control.sock")).unwrap();
            let closing = std::cell::Cell::new(Some(listener));
            let start = start_with(
                || control::claim_in(dir.path()),
                || {
                    let found = Client::find_in(dir.path(), Arc::new(|| {}));
                    drop(closing.take());
                    found
                },
            );
            assert!(matches!(start, Start::Open(Some(_))), "{start:?}");
        }

        #[test]
        fn a_start_without_a_safe_place_opens_a_window_anyway() {
            let dir = tempfile::tempdir().unwrap();
            let ours = dir.path().join("device-center");
            std::fs::create_dir(&ours).unwrap();
            std::fs::set_permissions(&ours, std::fs::Permissions::from_mode(0o777)).unwrap();
            assert!(matches!(start_in(dir.path()), Start::Open(None)));
        }
    }
}
