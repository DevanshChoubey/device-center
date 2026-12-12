//! `device-center --log <LEVEL>`: diagnostics on stderr, off by default, as `dcx --log`.
//!
//! It shows device-center's own targets at the level asked for, and the rendering stack's own
//! messages, so a window that stops drawing says why. Those crates log through `log`, which is
//! bridged into `tracing` here. Every other crate stays out: bluer and zbus log object paths that
//! hold Bluetooth addresses, accesskit trees carry widget labels (device names), and egui itself
//! is not needed (rule D7).

use std::io;

use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{Layer as _, fmt};

use crate::args::LogLevel;

/// device-center's own targets beyond [`dc_api::LOG_TARGETS`]: the app. Its events name no
/// device; their `%error` fields are `DesktopError`s, whose text never carries a device name or
/// address (dc-desktop's contract).
pub const APP_TARGETS: &[&str] = &["dc_app"];

/// The rendering stack's targets and the most each may show. Each one was read for what it
/// logs at that level: GPU adapters, surfaces, window-system errors and eframe's window life,
/// never a Bluetooth address, a device name or text the user typed.
///
/// - `egui_wgpu` (debug): adapters, surface creation and recreation, zero-size windows.
/// - `eframe` (debug): window creation (its title is the fixed "Device Center"), close and exit.
/// - `wgpu`, `wgpu_core`, `wgpu_hal` (warn): surface configure, acquire and present errors, and
///   Vulkan validation messages, whose object names are egui's own labels. Their debug output
///   is per frame ("Suboptimal present"), so it is left out.
/// - `winit` (warn): Wayland and X11 protocol errors and unsupported requests.
/// - `egui_winit` (error only): clipboard failures. Its warnings are left out: one prints the
///   input method's text in full, which can be a pairing passkey being typed.
pub const RENDER_TARGETS: &[(&str, LevelFilter)] = &[
    ("egui_wgpu", LevelFilter::DEBUG),
    ("eframe", LevelFilter::DEBUG),
    ("wgpu", LevelFilter::WARN),
    ("wgpu_core", LevelFilter::WARN),
    ("wgpu_hal", LevelFilter::WARN),
    ("winit", LevelFilter::WARN),
    ("egui_winit", LevelFilter::ERROR),
];

/// The level filter of `level`.
fn level_filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
    }
}

/// The filter `--log` uses: device-center's own targets at `level`, and each of
/// [`RENDER_TARGETS`] at `level` or its own cap, whichever shows less. Nothing else.
pub fn filter(level: LogLevel) -> Targets {
    let level = level_filter(level);
    let own = dc_api::LOG_TARGETS
        .iter()
        .chain(APP_TARGETS)
        .fold(Targets::new(), |t, target| t.with_target(*target, level));
    RENDER_TARGETS.iter().fold(own, |t, (target, cap)| {
        t.with_target(*target, level.min(*cap))
    })
}

/// Sends what [`filter`] lets through to stderr, and bridges `log` records into `tracing`. Does
/// nothing when a logger is already installed.
pub fn install(level: LogLevel) {
    let layer = fmt::layer()
        .with_ansi(false)
        .with_writer(io::stderr)
        .with_filter(filter(level));
    if tracing_subscriber::registry()
        .with(layer)
        .try_init()
        .is_ok()
    {
        let max = match level {
            LogLevel::Error => log::LevelFilter::Error,
            LogLevel::Warn => log::LevelFilter::Warn,
            LogLevel::Info => log::LevelFilter::Info,
            LogLevel::Debug => log::LevelFilter::Debug,
        };
        // Fails only when another `log` logger is installed; then its records are not ours.
        let _ = tracing_log::LogTracer::builder().with_max_level(max).init();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A writer that collects what the log layer writes.
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl io::Write for Capture {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if let Ok(mut inner) = self.0.lock() {
                inner.extend_from_slice(buf);
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Runs `f` under the `--log` subscriber at `level` and returns what it wrote.
    fn captured(level: LogLevel, f: impl FnOnce()) -> String {
        let capture = Capture::default();
        let layer = fmt::layer()
            .with_ansi(false)
            .with_writer({
                let capture = capture.clone();
                move || capture.clone()
            })
            .with_filter(filter(level));
        tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), f);
        let bytes = capture.0.lock().map_or_else(|_| Vec::new(), |b| b.clone());
        String::from_utf8(bytes).unwrap_or_default()
    }

    /// A `log` record sent through the same bridge `install` uses.
    fn log_record(level: log::Level, target: &str, text: &str) {
        let args = format_args!("{text}");
        let record = log::Record::builder()
            .level(level)
            .target(target)
            .args(args)
            .build();
        let _ = tracing_log::format_trace(&record);
    }

    const PATH: &str = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF";

    #[test]
    fn third_party_records_that_can_carry_addresses_or_names_are_dropped() {
        let text = captured(LogLevel::Debug, || {
            for target in [
                "bluer",
                "zbus",
                "ksni",
                "accesskit_unix",
                "accesskit_winit",
                "egui",
                "btleplug",
            ] {
                log_record(
                    log::Level::Error,
                    target,
                    &format!("{target} object {PATH}"),
                );
                tracing::error!(target: "zbus", "zbus tracing object {PATH}");
            }
        });
        assert!(!text.contains("AA_BB_CC_DD_EE_FF"), "{text}");
        assert!(!text.contains("object"), "{text}");
    }

    #[test]
    fn egui_winit_warnings_stay_out_and_its_errors_come_through() {
        let text = captured(LogLevel::Debug, || {
            log_record(
                log::Level::Warn,
                "egui_winit",
                "ignoring Preedit(\"123456\")'s range because it is invalid",
            );
            log_record(
                log::Level::Error,
                "egui_winit::clipboard",
                "arboard copy/cut error: no clipboard",
            );
        });
        assert!(!text.contains("123456"), "{text}");
        assert!(text.contains("arboard copy/cut error"), "{text}");
    }

    #[test]
    fn the_rendering_stack_comes_through_the_bridge() {
        let text = captured(LogLevel::Debug, || {
            log_record(
                log::Level::Error,
                "wgpu_core::present",
                "acquire error: timeout",
            );
            log_record(log::Level::Debug, "egui_wgpu", "wgpu adapter: RTX");
            log_record(
                log::Level::Error,
                "egui_wgpu::winit",
                "Failed to recreate surface",
            );
            log_record(
                log::Level::Debug,
                "eframe::native::run",
                "eframe window closed",
            );
            tracing::error!(target: "winit::platform_impl", "Error dispatching event loop");
            tracing::info!(target: "dc_app::render_health", "render: first frame drawn");
            tracing::info!(target: "dc_api", "own event");
        });
        for line in [
            "acquire error: timeout",
            "wgpu adapter: RTX",
            "Failed to recreate surface",
            "eframe window closed",
            "Error dispatching event loop",
            "render: first frame drawn",
            "own event",
        ] {
            assert!(text.contains(line), "{line} missing from {text}");
        }
    }

    #[test]
    fn per_frame_gpu_debug_output_stays_out() {
        let text = captured(LogLevel::Debug, || {
            log_record(
                log::Level::Debug,
                "wgpu_hal::vulkan::swapchain",
                "Suboptimal present of frame 2",
            );
            log_record(log::Level::Info, "wgpu_core::device", "created a buffer");
        });
        assert!(text.is_empty(), "{text}");
    }

    #[test]
    fn the_level_asked_for_caps_every_target() {
        let text = captured(LogLevel::Warn, || {
            log_record(log::Level::Debug, "egui_wgpu", "wgpu adapter: RTX");
            tracing::info!(target: "dc_app", "info line");
            tracing::warn!(target: "dc_app", "warn line");
            log_record(log::Level::Warn, "wgpu_hal", "validation warning");
        });
        assert!(!text.contains("wgpu adapter"), "{text}");
        assert!(!text.contains("info line"), "{text}");
        assert!(text.contains("warn line"), "{text}");
        assert!(text.contains("validation warning"), "{text}");
        let text = captured(LogLevel::Error, || {
            log_record(log::Level::Warn, "wgpu_hal", "validation warning");
        });
        assert!(text.is_empty(), "{text}");
    }
}
