//! The window itself: its sizes, how it is framed, and where its edges are.
//!
//! Everything here is a pure function of numbers, so it is tested without a window. The shell
//! draws with it (`screens::chrome`, `screens::rail`) and `DcApp` sends the size commands.

// Layout maths in points (rule A8 allows floats in dc-app).
#![expect(
    clippy::float_arithmetic,
    reason = "window sizes and hit zones are layout maths in points; rule A8 allows it in dc-app"
)]

use eframe::egui_wgpu::SurfaceErrorAction;
use eframe::wgpu::{CurrentSurfaceTexture, PresentMode};
use egui::viewport::ResizeDirection;
use egui::{CursorIcon, Pos2, Rect, Vec2, ViewportBuilder, pos2, vec2};

use crate::render_health::RenderWatch;

/// The window's default size when the monitor is not known (design/mock/NOTES.md, "P0-1
/// Window": 1140 x 780).
pub const DEFAULT_SIZE: Vec2 = vec2(1140.0, 780.0);
/// The smallest the window may be (NOTES.md, "P0-1 Window": 720 x 560).
pub const MIN_SIZE: Vec2 = vec2(720.0, 560.0);
/// The share of the monitor the default size may take (NOTES.md: "clamped to 90% of the
/// monitor").
const MONITOR_SHARE: f32 = 0.9;
/// Below this window width, in points, the sidebar is the rail (NOTES.md: "Below 900 pt wide";
/// design/mock/index.html:1107, `+S.mock.win < 900`).
pub const RAIL_BELOW: f32 = 900.0;
/// How far inside the window's edge a press starts a resize (review P0-1: 6 pt edges).
pub const RESIZE_EDGE: f32 = 6.0;
/// How big the corner zones are (review P0-1: 12 pt corners).
pub const RESIZE_CORNER: f32 = 12.0;

/// The window as it is first created.
pub fn viewport() -> ViewportBuilder {
    ViewportBuilder::default()
        .with_title("Device Center")
        .with_app_id("device-center")
        .with_inner_size(DEFAULT_SIZE)
        .with_min_inner_size(MIN_SIZE)
        .with_decorations(false)
        .with_transparent(true)
}

/// The options the window is created with: its [`viewport`], and what the renderer does when it
/// cannot get a frame to draw into: a frame that times out reconfigures the surface. With
/// NVIDIA's driver on Wayland it draws without vsync (`present_mode`). With a `watch` (`--log`),
/// every such status and the action taken are told to it as well.
pub fn native_options(watch: Option<&RenderWatch>) -> eframe::NativeOptions {
    let mut options = eframe::NativeOptions {
        viewport: viewport(),
        ..eframe::NativeOptions::default()
    };
    options.wgpu_options.surface.present_mode = system_present_mode();
    options.wgpu_options.on_surface_status = match watch {
        None => std::sync::Arc::new(surface_action),
        Some(watch) => {
            let watch = watch.clone();
            std::sync::Arc::new(move |status: &CurrentSurfaceTexture| {
                let action = surface_action(status);
                watch.surface(status, &action);
                action
            })
        }
    };
    options
}

/// How finished frames are handed to the window system.
///
/// On Wayland, NVIDIA's driver times vsync (FIFO) frames itself: it asks the compositor to hold
/// each one until a target time (`wp_commit_timer_v1`). After the window was hidden for a while,
/// those targets lay minutes ahead, and the window stood still until each had passed (observed
/// 2026-12-23, driver 580.196.07, RTX 4090, GNOME Shell 51.0: targets 231 s and 234 s ahead, and
/// the frame callback came at the target both times; also NVIDIA developer forum, thread 386504).
/// Without vsync the driver sent no such request in a trace of the same system, and the window
/// still draws only when the compositor asks for a frame.
/// `AutoNoVsync` rather than `Mailbox`: wgpu picks a mode the surface has instead of failing.
const fn present_mode(wayland: bool, nvidia: bool) -> PresentMode {
    if wayland && nvidia {
        PresentMode::AutoNoVsync
    } else {
        PresentMode::AutoVsync
    }
}

/// The [`present_mode`] of the system the app runs on. A computer with a second GPU counts as
/// NVIDIA's too: which one draws is not known before the window is made.
fn system_present_mode() -> PresentMode {
    let wayland = ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()));
    present_mode(
        cfg!(target_os = "linux") && wayland,
        std::path::Path::new("/proc/driver/nvidia/version").exists(),
    )
}

/// What the renderer does when it gets no frame to draw into.
///
/// A frame that times out reconfigures the surface, which also asks for the next frame.
/// egui-wgpu 0.36.2 skips it and asks for nothing, and with the NVIDIA driver on Wayland a
/// window left behind others for a while then times out on every frame: it kept showing its
/// last frame and took no clicks until a resize reconfigured the surface (observed 2026-12-06,
/// NVIDIA 580.196.07, GNOME). The other statuses keep egui-wgpu's handling.
fn surface_action(status: &CurrentSurfaceTexture) -> SurfaceErrorAction {
    match status {
        CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Outdated => {
            SurfaceErrorAction::Reconfigure
        }
        CurrentSurfaceTexture::Lost => SurfaceErrorAction::RecreateSurface,
        // Hidden or minimised: the window system asks for a frame when it shows the window.
        // Success and Suboptimal never reach here (egui-wgpu draws them); a validation error
        // skips the frame, as egui-wgpu does.
        CurrentSurfaceTexture::Occluded
        | CurrentSurfaceTexture::Success(_)
        | CurrentSurfaceTexture::Suboptimal(_)
        | CurrentSurfaceTexture::Validation => SurfaceErrorAction::SkipFrame,
    }
}

/// How the window's own buttons are drawn: each desktop has its own (NOTES.md, "P0-1 Window":
/// chrome follows the OS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chrome {
    /// Minimize, maximize and close with standard glyphs at the right (Linux and Windows).
    Right,
    /// Traffic lights at the left (macOS).
    Mac,
}

impl Chrome {
    /// The chrome of the OS the app runs on.
    pub const fn native() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Right
        }
    }
}

/// Whether the window is maximised. The window system says so everywhere but on macOS, where
/// egui-winit reads it once at start and never again (egui#3494), so there the app's own `tracked`
/// flag, flipped each time it sends a maximise command, is the truth.
pub const fn is_maximized(chrome: Chrome, reported: Option<bool>, tracked: bool) -> bool {
    match chrome {
        Chrome::Mac => tracked,
        Chrome::Right => match reported {
            Some(on) => on,
            None => false,
        },
    }
}

/// What the Maximize button and a double click on the title bar do now: the state to ask for
/// (the opposite of the current one) and the value the app's own flag takes.
pub const fn toggle_maximized(
    chrome: Chrome,
    reported: Option<bool>,
    tracked: bool,
) -> (bool, bool) {
    let want = !is_maximized(chrome, reported, tracked);
    (want, want)
}

/// The size the window is first drawn at, in points, for a monitor of `monitor` points when
/// the platform says so: 1140 x 780, or 90% of the monitor where that is smaller, and never
/// below [`MIN_SIZE`].
pub fn initial_size(monitor: Option<Vec2>) -> Vec2 {
    match monitor {
        None => DEFAULT_SIZE,
        Some(m) => vec2(
            DEFAULT_SIZE.x.min(m.x * MONITOR_SHARE).max(MIN_SIZE.x),
            DEFAULT_SIZE.y.min(m.y * MONITOR_SHARE).max(MIN_SIZE.y),
        ),
    }
}

/// The size to ask for once the monitor is known, when the window opened at `current` is bigger
/// than [`initial_size`] allows; `None` when it already fits.
pub fn shrink_to_monitor(monitor: Vec2, current: Vec2) -> Option<Vec2> {
    let wanted = initial_size(Some(monitor));
    (current.x > wanted.x || current.y > wanted.y)
        .then(|| vec2(current.x.min(wanted.x), current.y.min(wanted.y)))
}

/// Whether a window `width` points wide shows the rail instead of the sidebar.
pub fn is_rail(width: f32) -> bool {
    width < RAIL_BELOW
}

/// The eight resize zones of a window of `window`, edges first and corners last: where zones
/// overlap, the later one is the one under the pointer (a corner wins over the edges).
pub fn resize_zones(window: Rect) -> [(ResizeDirection, Rect); 8] {
    let (e, c) = (RESIZE_EDGE, RESIZE_CORNER);
    let (min, max) = (window.min, window.max);
    let strip = |l: f32, t: f32, r: f32, b: f32| Rect::from_min_max(pos2(l, t), pos2(r, b));
    [
        (
            ResizeDirection::North,
            strip(min.x, min.y, max.x, min.y + e),
        ),
        (
            ResizeDirection::South,
            strip(min.x, max.y - e, max.x, max.y),
        ),
        (ResizeDirection::West, strip(min.x, min.y, min.x + e, max.y)),
        (ResizeDirection::East, strip(max.x - e, min.y, max.x, max.y)),
        (
            ResizeDirection::NorthWest,
            strip(min.x, min.y, min.x + c, min.y + c),
        ),
        (
            ResizeDirection::NorthEast,
            strip(max.x - c, min.y, max.x, min.y + c),
        ),
        (
            ResizeDirection::SouthWest,
            strip(min.x, max.y - c, min.x + c, max.y),
        ),
        (
            ResizeDirection::SouthEast,
            strip(max.x - c, max.y - c, max.x, max.y),
        ),
    ]
}

/// Which way a press at `pos` resizes a window of `window`, when it is in a zone.
pub fn resize_dir(pos: Pos2, window: Rect) -> Option<ResizeDirection> {
    resize_zones(window)
        .into_iter()
        .rev()
        .find(|(_, zone)| zone.contains(pos))
        .map(|(dir, _)| dir)
}

/// The mouse cursor over a zone.
pub fn resize_cursor(dir: ResizeDirection) -> CursorIcon {
    match dir {
        ResizeDirection::North => CursorIcon::ResizeNorth,
        ResizeDirection::South => CursorIcon::ResizeSouth,
        ResizeDirection::East => CursorIcon::ResizeEast,
        ResizeDirection::West => CursorIcon::ResizeWest,
        ResizeDirection::NorthEast => CursorIcon::ResizeNorthEast,
        ResizeDirection::NorthWest => CursorIcon::ResizeNorthWest,
        ResizeDirection::SouthEast => CursorIcon::ResizeSouthEast,
        ResizeDirection::SouthWest => CursorIcon::ResizeSouthWest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::viewport::ResizeDirection as D;

    fn action(status: &CurrentSurfaceTexture) -> SurfaceErrorAction {
        (native_options(None).wgpu_options.on_surface_status)(status)
    }

    // `--log` watches the statuses without changing what is done about them.
    #[test]
    fn a_watched_surface_keeps_its_handling() {
        let watch = RenderWatch::default();
        let watched = native_options(Some(&watch)).wgpu_options.on_surface_status;
        for status in [
            CurrentSurfaceTexture::Timeout,
            CurrentSurfaceTexture::Outdated,
            CurrentSurfaceTexture::Lost,
            CurrentSurfaceTexture::Occluded,
            CurrentSurfaceTexture::Validation,
        ] {
            assert_eq!(
                std::mem::discriminant(&watched(&status)),
                std::mem::discriminant(&action(&status)),
                "{status:?}"
            );
        }
    }

    // Observed 2026-12-06 on 0.1.8, Ubuntu GNOME (Wayland), NVIDIA RTX 4090, driver 580.196.07,
    // Vulkan: after the window sat behind other windows for a while, every frame timed out and
    // egui-wgpu 0.36.2's default skipped it without asking for another, so the window showed its
    // last frame and took no clicks until a resize reconfigured the surface.
    #[test]
    fn a_frame_that_times_out_reconfigures_the_surface() {
        assert!(matches!(
            action(&CurrentSurfaceTexture::Timeout),
            SurfaceErrorAction::Reconfigure
        ));
    }

    // Observed 2026-12-23 on GNOME Shell 51.0 (Wayland), NVIDIA RTX 4090, driver 580.196.07: after
    // the window was hidden, the driver asked for its vsync frames to be held 231 s and 234 s
    // (`wp_commit_timer_v1`), and the window stood still for that long.
    #[test]
    fn nvidia_on_wayland_draws_without_the_drivers_vsync() {
        assert_eq!(present_mode(true, true), PresentMode::AutoNoVsync);
        for (wayland, nvidia) in [(true, false), (false, true), (false, false)] {
            assert_eq!(
                present_mode(wayland, nvidia),
                PresentMode::AutoVsync,
                "wayland={wayland} nvidia={nvidia}"
            );
        }
    }

    #[test]
    fn the_window_is_created_with_this_systems_present_mode() {
        assert_eq!(
            native_options(None).wgpu_options.surface.present_mode,
            system_present_mode()
        );
        if !cfg!(target_os = "linux") {
            assert_eq!(system_present_mode(), PresentMode::AutoVsync);
        }
    }

    // The other statuses keep egui-wgpu 0.36.2's handling (`WgpuConfiguration::default`).
    #[test]
    fn the_other_surface_statuses_keep_their_handling() {
        assert!(matches!(
            action(&CurrentSurfaceTexture::Outdated),
            SurfaceErrorAction::Reconfigure
        ));
        assert!(matches!(
            action(&CurrentSurfaceTexture::Lost),
            SurfaceErrorAction::RecreateSurface
        ));
        assert!(matches!(
            action(&CurrentSurfaceTexture::Occluded),
            SurfaceErrorAction::SkipFrame
        ));
    }

    #[test]
    fn the_window_is_created_with_its_viewport() {
        let options = native_options(None);
        assert_eq!(options.viewport.inner_size, Some(DEFAULT_SIZE));
        assert_eq!(options.viewport.min_inner_size, Some(MIN_SIZE));
    }

    // The desktop finds the window's name and icon by this ID: the Wayland app_id and the X11
    // class (winit 0.30.13 `with_name`, which egui-winit 0.36.2 calls with `app_id`).
    #[test]
    fn the_windows_id_is_the_one_in_the_desktop_file() {
        let desktop = include_str!("../../../packaging/linux/device-center.desktop");
        let class = desktop
            .lines()
            .find_map(|l| l.strip_prefix("StartupWMClass="));
        assert_eq!(class, Some("device-center"));
        assert_eq!(viewport().app_id.as_deref(), class);
    }

    #[test]
    fn the_window_opens_at_the_mocks_size_when_the_monitor_is_unknown() {
        // derived-doc: design/mock/NOTES.md "P0-1 Window" (default 1140 x 780).
        assert_eq!(initial_size(None), vec2(1140.0, 780.0));
    }

    #[test]
    fn a_big_monitor_keeps_the_default_size() {
        assert_eq!(
            initial_size(Some(vec2(2560.0, 1440.0))),
            vec2(1140.0, 780.0)
        );
    }

    #[test]
    fn a_small_monitor_takes_ninety_percent_of_it() {
        // derived-doc: NOTES.md "clamped to 90% of the monitor's work area"; 1366 x 768 is the
        // review's laptop (P0-1): 90% of 768 is 691.2 high, 90% of 1366 is 1229 wide (so 1140 stays).
        let size = initial_size(Some(vec2(1366.0, 768.0)));
        assert_eq!(size.x, 1140.0);
        assert!((size.y - 691.2).abs() < 0.01, "{size:?}");
        let half = initial_size(Some(vec2(1000.0, 800.0)));
        assert!((half.x - 900.0).abs() < 0.01 && (half.y - 720.0).abs() < 0.01);
    }

    #[test]
    fn a_tiny_monitor_never_goes_under_the_minimum() {
        assert_eq!(initial_size(Some(vec2(640.0, 480.0))), vec2(720.0, 560.0));
    }

    #[test]
    fn a_window_that_fits_is_left_alone_and_a_big_one_is_shrunk() {
        let laptop = vec2(1366.0, 768.0);
        assert_eq!(shrink_to_monitor(laptop, vec2(1000.0, 600.0)), None);
        let shrunk = shrink_to_monitor(laptop, vec2(1140.0, 780.0));
        let s = shrunk.expect("a 780 high window is too tall for a 768 high screen");
        assert_eq!(s.x, 1140.0);
        assert!((s.y - 691.2).abs() < 0.01, "{s:?}");
    }

    #[test]
    fn the_rail_starts_below_900() {
        // derived-doc: design/mock/index.html:1107 (`+S.mock.win < 900`).
        assert!(!is_rail(900.0));
        assert!(is_rail(899.9));
        assert!(is_rail(720.0));
        assert!(!is_rail(1140.0));
    }

    #[test]
    fn edges_are_six_points_and_corners_twelve() {
        // derived-doc: docs/reviews/2026-12-01-ux-review.md P0-1 ("6 px hit zones on all edges
        // and 12 px corners").
        let w = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        assert_eq!(resize_dir(pos2(400.0, 3.0), w), Some(D::North));
        assert_eq!(resize_dir(pos2(400.0, 5.9), w), Some(D::North));
        assert_eq!(resize_dir(pos2(400.0, 6.1), w), None);
        assert_eq!(resize_dir(pos2(400.0, 597.0), w), Some(D::South));
        assert_eq!(resize_dir(pos2(2.0, 300.0), w), Some(D::West));
        assert_eq!(resize_dir(pos2(797.0, 300.0), w), Some(D::East));
        assert_eq!(resize_dir(pos2(400.0, 300.0), w), None);
    }

    #[test]
    fn a_corner_wins_over_the_edges() {
        let w = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        assert_eq!(resize_dir(pos2(11.0, 2.0), w), Some(D::NorthWest));
        assert_eq!(resize_dir(pos2(2.0, 11.0), w), Some(D::NorthWest));
        assert_eq!(resize_dir(pos2(12.1, 2.0), w), Some(D::North));
        assert_eq!(resize_dir(pos2(789.0, 2.0), w), Some(D::NorthEast));
        assert_eq!(resize_dir(pos2(2.0, 589.0), w), Some(D::SouthWest));
        assert_eq!(resize_dir(pos2(789.0, 589.0), w), Some(D::SouthEast));
    }

    #[test]
    fn outside_the_window_is_no_zone() {
        let w = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        assert_eq!(resize_dir(pos2(-1.0, 300.0), w), None);
        assert_eq!(resize_dir(pos2(400.0, 601.0), w), None);
    }
}
