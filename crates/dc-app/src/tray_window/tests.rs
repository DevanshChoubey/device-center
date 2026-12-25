use egui::vec2;

use super::*;

const WINDOW: Vec2 = vec2(330.0, 250.0);

fn screen(x: f32, y: f32, w: f32, h: f32, scale: f32) -> Screen {
    Screen {
        min: pos2(x, y),
        size: vec2(w, h),
        scale,
    }
}

fn icon(x: i32, y: i32, width: i32, height: i32) -> IconPlace {
    IconPlace {
        x,
        y,
        width,
        height,
    }
}

fn at(icon: IconPlace, screens: &[Screen]) -> (f32, f32) {
    let place = position(icon, screens, WINDOW, 1.0);
    (place.pixels.x, place.pixels.y)
}

#[test]
fn it_stands_above_a_taskbar_and_under_a_menu_bar() {
    let one = [screen(0.0, 0.0, 1920.0, 1080.0, 1.0)];
    // Windows: the icon in the taskbar at the bottom; centred on it, 8 above.
    let taskbar = icon(1600, 1040, 24, 40);
    assert_eq!(at(taskbar, &one), (1447.0, 1040.0 - 8.0 - 250.0));
    // macOS: in the menu bar at the top.
    assert_eq!(at(icon(1600, 0, 24, 24), &one), (1447.0, 32.0));
}

#[test]
fn it_stays_on_the_screen_of_its_icon() {
    let one = [screen(0.0, 0.0, 1920.0, 1080.0, 1.0)];
    // The icon in the very corner.
    let corner = icon(1890, 1040, 24, 40);
    assert_eq!(at(corner, &one).0, 1920.0 - 330.0 - 8.0);
    assert_eq!(at(icon(0, 1040, 24, 40), &one).0, 8.0);
    // A second screen at the left with twice the pixels per point: its own scale counts.
    let two = [one[0], screen(-3840.0, 0.0, 3840.0, 2160.0, 2.0)];
    let place = position(icon(-200, 2080, 48, 80), &two, WINDOW, 1.0);
    assert_eq!(place.scale, 2.0);
    assert_eq!(
        (place.pixels.x, place.pixels.y),
        (-676.0, 2080.0 - 16.0 - 500.0)
    );
    // No screen is known: beside the icon still.
    assert_eq!(at(corner, &[]), (1890.0, 1080.0));
}

/// A window whose viewport is there, as after the first frame of the app's window.
fn ready() -> (TrayWindow, Context, Instant) {
    let ctx = Context::default();
    let mut input = egui::RawInput::default();
    input.viewports.insert(id(), egui::ViewportInfo::default());
    ctx.run_ui(input, |_| {}).textures_delta.clear();
    (TrayWindow::default(), ctx, Instant::now())
}

fn later(at: Instant, ms: u64) -> Instant {
    at.checked_add(Duration::from_millis(ms)).unwrap()
}

/// What the window asked of the window system since the last call.
fn asked(ctx: &Context) -> Vec<ViewportCommand> {
    let out = ctx.run_logic(&egui::RawInput::default(), |_| {});
    let mut commands = out.viewport_commands;
    commands.remove(&id()).unwrap_or_default()
}

fn step(window: &mut TrayWindow, ctx: &Context, now: Instant) -> Option<Outcome> {
    window.step(ctx, TrayList::default, Vec::new, now)
}

#[test]
fn a_click_shows_it_once_and_the_next_click_hides_it() {
    let (mut window, ctx, now) = ready();
    let place = icon(100, 100, 20, 20);
    assert!(window.click(&ctx, place, now));
    // The step comes later than the click; it still puts the window in its place.
    assert_eq!(step(&mut window, &ctx, later(now, 5)), None);
    let commands = asked(&ctx);
    assert!(
        commands.contains(&ViewportCommand::Visible(true)),
        "{commands:?}"
    );
    assert!(matches!(commands[0], ViewportCommand::OuterPosition(_)));
    // Open with nothing new to show, it asks for nothing more.
    assert_eq!(step(&mut window, &ctx, later(now, 10)), None);
    assert_eq!(asked(&ctx), []);
    assert!(window.click(&ctx, place, later(now, 900)));
    assert_eq!(asked(&ctx), [ViewportCommand::Visible(false)]);
    assert!(!window.is_open());
}

// The press on the icon takes the focus first, which closes the window; the same click must not open
// it again.
#[test]
fn the_click_that_took_its_focus_does_not_open_it_again() {
    let (mut window, ctx, now) = ready();
    let place = icon(100, 100, 20, 20);
    assert!(window.click(&ctx, place, now));
    step(&mut window, &ctx, now);
    lock(&window.shared).told.push(Told::Left);
    step(&mut window, &ctx, later(now, 1000));
    assert!(!window.is_open());
    assert!(window.click(&ctx, place, later(now, 1080)));
    assert!(!window.is_open());
    // Another click does, however soon.
    assert!(window.click(&ctx, place, later(now, 1200)));
    assert!(window.is_open());
}

#[test]
fn a_click_that_brings_up_nothing_opens_the_apps_window() {
    // No viewport was ever made.
    let ctx = Context::default();
    let mut window = TrayWindow::default();
    assert!(!window.click(&ctx, icon(0, 0, 1, 1), Instant::now()));
    // It is there and never draws.
    let (mut window, ctx, now) = ready();
    assert!(window.click(&ctx, icon(0, 0, 1, 1), now));
    assert_eq!(step(&mut window, &ctx, later(now, 100)), None);
    let outcome = step(&mut window, &ctx, later(now, 1500));
    assert_eq!(outcome, Some(Outcome::NotShown));
    assert!(!window.is_open());
}

// Closed, it must cost nothing: the list is not even made, and no frame is asked for.
#[test]
fn closed_it_asks_for_nothing() {
    let (mut window, ctx, now) = ready();
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    ctx.set_request_repaint_callback(move |_| {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    let never = || -> TrayList { panic!("the list is made only while it is open") };
    for ms in [0, 1000, 60_000] {
        assert_eq!(window.step(&ctx, never, Vec::new, later(now, ms)), None);
    }
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
}
