//! The kittest rig: the app on a recorded XM4 session, on a paused clock, at the mock's size.
//!
//! A [`Rig`] runs a current-thread tokio runtime on a paused clock (the manager's tasks only run
//! while the rig drives it), a [`Clock`] fixed at the mock's 14:28:00Z that moves with the
//! runtime, UTC, and an `egui_kittest::Harness<DcApp>` at 1140 x 780, one pixel per point.
//! [`Rig::state`] builds any state id of `docs/m2-mock-checklist.md`.
//!
//! Frames: `egui_kittest` steps 250 ms a frame by default, longer than a 200 ms slide such as the
//! switch's, so an animation ends in one frame here and a test cannot tell a slide from a jump.
//! Pin an animation on a bare context at a real frame step instead (see `tests/headphones.rs`).
//!
//! Time: the link opens at 14:28:00 on the rig clock and a fixture's millisecond times count from
//! then, so t = 1000 ms is 14:28:01. The mock's "now" is 14:32:00.

// The rig is shared by the screen tests of Task 12 on; a test file uses part of it.
#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test crate that includes the rig uses a part of it; its API is `pub` as the plan names it"
)]
// Task 3 is the only writer of this file. `galaxy` is Task 16's (`plan_of` for the Galaxy state ids)
// and `add` is Task 12's (`Rig::with_radio`, an `impl Rig` block); each writes only its own file.
pub mod add;
pub mod batteries;
mod galaxy;
pub mod inputs;
pub mod window;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dc_api::frames::{FrameDirection, FrameSink};
use dc_api::testing::{self, ForgetProbe, ReplayOptions};
use dc_api::{DeviceSnapshot, ManagerConfig, Repaint};
use dc_app::DcApp;
use dc_app::boot::{Boot, REPLAY_ID_KEY, Source};
use dc_app::core::AppCore;
use dc_app::route::{Route, SubPage};
pub use dc_app::theme::tokens::ThemeMode;
use dc_core::{Clock, Reading, Timestamp, WriteState};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use tokio::runtime::{Builder, Runtime};

/// The window of the mock, in points.
const SIZE: (f32, f32) = (1140.0, 780.0);
/// The runtime and the clock move in steps of this many milliseconds, so a session's timers
/// (a write confirming, a link dropping) fire in order with the clock they stamp readings with.
const STEP_MS: i64 = 100;
/// The rig clock when the link opens: the mock's 14:28:00Z on 2026-11-25.
const START: &str = "2026-11-25T14:28:00Z";

/// The egui system theme that makes the app pick `theme` (`ThemeMode::from_system`).
fn system_theme(theme: ThemeMode) -> egui::Theme {
    match theme {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    }
}

/// A page of the XM4 or the app, without the XM4's id (the rig knows it once the session runs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The device list.
    Home,
    /// The headphones page.
    Device,
    /// A sub-page of the headphones.
    Sub(SubPage),
    /// The app's settings.
    Settings,
}

/// One thing a state id needs done, in order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// Let the session run until this time of day on the rig clock (`hh:mm:ss`).
    At(&'static str),
    /// Open a page.
    Show(Screen),
    /// Click the widget with this label.
    Click(&'static str),
    /// Click the first button with this name, where the page has it twice (a banner's and a row's).
    ClickFirst(&'static str),
    /// Scroll the content by this many points.
    Scroll(f32),
}

/// The variant of a state id: what differs from the default state (live, battery known).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// The default state: live, battery known.
    Default,
    /// The link is up, the readings are polled, not pushed.
    Snapshot,
    /// The link dropped and the device is gone.
    Stale,
    /// The link dropped and the app is reconnecting.
    Reconnecting,
    /// The link is up again and no value has been read on it yet.
    Earlier,
    /// The battery has not been reported.
    BattUnknown,
    /// The battery is charging.
    BattCharging,
    /// The battery is low.
    BattLow,
    /// A mode write is waiting for the device.
    Pending,
    /// A mode write was not confirmed.
    Failed,
    /// Ambient Sound is confirmed.
    Ambient,
    /// Off is confirmed.
    Off,
    /// The "Focus on voice" write is waiting for the device.
    VoicePending,
}

/// How a state id is built: the fixture, the replay options, and the steps.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The variant of the id.
    pub variant: Variant,
    /// A file of `tests/fixtures`.
    pub fixture: &'static str,
    /// The replay options.
    pub opts: ReplayOptions,
    /// The reconnect backoff, in milliseconds, if the state sets one.
    pub backoff_ms: Option<Vec<u64>>,
    /// The theme.
    pub theme: ThemeMode,
    /// What to do, in order.
    pub steps: Vec<Step>,
}

/// The id of a state of the checklist is not one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownState(pub String);

const BASE: &str = "xm4_mock_base_derived.txt";
/// The mock's "now".
const NOW: &str = "14:32:00";
/// The link drops, and the device goes away, one minute after the link opened: 14:29:00.
const DROP_MS: u64 = 60_000;
/// Long enough that the link does not come back during a test.
const BACKOFF_MS: u64 = 600_000;

impl Plan {
    /// The plan of a state id (`<screen>.<theme>[.<variant>]`, as in `docs/m2-mock-checklist.md`).
    ///
    /// # Errors
    /// [`UnknownState`] when the id is not a state of the checklist's grammar.
    #[expect(
        clippy::too_many_lines,
        reason = "one table of the checklist's state ids, as long as the checklist is"
    )]
    pub fn of(id: &str) -> Result<Plan, UnknownState> {
        // A Galaxy state id builds through this same `Plan` and `Rig::build`.
        if let Some(plan) = galaxy::plan_of(id) {
            return Ok(plan);
        }
        let unknown = || UnknownState(id.to_owned());
        let mut parts = id.split('.');
        let screen = parts.next().ok_or_else(unknown)?;
        let theme = match parts.next() {
            Some("dark") => ThemeMode::Dark,
            Some("light") => ThemeMode::Light,
            _ => return Err(unknown()),
        };
        let variant = parts.next();
        if parts.next().is_some() {
            return Err(unknown());
        }
        let page = match screen {
            "home" => Screen::Home,
            "headphones" | "headphones-scrolled" | "forget" => Screen::Device,
            "sound" => Screen::Sub(SubPage::Sound),
            "controls" => Screen::Sub(SubPage::Controls),
            "battery" => Screen::Sub(SubPage::Battery),
            "about" => Screen::Sub(SubPage::About),
            "settings" => Screen::Settings,
            _ => return Err(unknown()),
        };
        let variant = match variant {
            None => Variant::Default,
            Some("snapshot") => Variant::Snapshot,
            Some("stale") => Variant::Stale,
            Some("reconnecting") => Variant::Reconnecting,
            Some("earlier") => Variant::Earlier,
            Some("batt-unknown") => Variant::BattUnknown,
            Some("batt-charging") => Variant::BattCharging,
            Some("batt-low") => Variant::BattLow,
            Some("pending") => Variant::Pending,
            Some("failed") => Variant::Failed,
            Some("ambient") => Variant::Ambient,
            Some("off") => Variant::Off,
            Some("voice-pending") => Variant::VoicePending,
            Some(_) => return Err(unknown()),
        };
        let mut plan = Plan {
            variant,
            fixture: BASE,
            opts: ReplayOptions::default(),
            backoff_ms: None,
            theme,
            steps: vec![Step::At(NOW)],
        };
        // A write is clicked at 14:28:01 (the fixtures' writes are at t = 1000 ms), and the state
        // is captured at `last`.
        let click = |label, last| {
            vec![
                Step::At("14:28:01"),
                Step::Show(Screen::Device),
                Step::Click(label),
                Step::At(last),
            ]
        };
        match variant {
            Variant::Default => {}
            Variant::Snapshot => {
                plan.fixture = "xm4_mock_snapshot_derived.txt";
                plan.steps = vec![Step::At("14:30:00")];
            }
            Variant::Stale => {
                plan.opts.disconnect_at_ms = Some(DROP_MS);
                plan.opts.gone_at_ms = Some(DROP_MS);
            }
            Variant::Reconnecting => {
                plan.opts.disconnect_at_ms = Some(DROP_MS);
                plan.backoff_ms = Some(vec![BACKOFF_MS]);
            }
            Variant::Earlier => {
                // Dropped at 14:29, connected again a second later: the values are from the
                // earlier link until the device answers (G8).
                plan.opts.disconnect_at_ms = Some(DROP_MS);
                plan.backoff_ms = Some(vec![1_000]);
                plan.steps = vec![Step::At("14:29:01")];
            }
            Variant::BattUnknown => plan.fixture = "xm4_mock_batt_unknown_derived.txt",
            Variant::BattCharging => plan.fixture = "xm4_mock_batt_charging_derived.txt",
            Variant::BattLow => plan.fixture = "xm4_mock_batt_low_derived.txt",
            Variant::Pending => {
                plan.fixture = "xm4_mock_write_slow_derived.txt";
                plan.steps = click("Ambient Sound", "14:28:02");
            }
            Variant::Failed => {
                // The session gives a write up after its 5 s reply wait (dc-api `REPLY_WAIT`),
                // not the mock's 2.5 s (mock :868): the state is captured once it has.
                plan.fixture = "xm4_mock_write_never_derived.txt";
                plan.steps = click("Ambient Sound", "14:28:07");
            }
            Variant::Ambient => {
                plan.fixture = "xm4_mock_write_confirms_derived.txt";
                plan.steps = click("Ambient Sound", "14:28:02");
            }
            Variant::Off => {
                plan.fixture = "xm4_mock_off_derived.txt";
                plan.steps = click("Off", "14:28:02");
            }
            Variant::VoicePending => {
                plan.fixture = "xm4_mock_voice_pending_derived.txt";
                plan.steps = click("Ambient Sound", "14:28:02");
                plan.steps
                    .extend([Step::Click("Focus on voice"), Step::At("14:28:03")]);
            }
        }
        // The page: `home.*.failed` goes back to Home after the failed write.
        match screen {
            "headphones-scrolled" => plan.steps.extend([Step::Show(page), Step::Scroll(160.0)]),
            // The row is below the fold at the window's size: the page is scrolled to its end
            // first, as a user's would be.
            "forget" => plan.steps.extend([
                Step::Show(page),
                Step::Scroll(500.0),
                Step::Click("Forget This Device\u{2026}"),
            ]),
            _ => plan.steps.push(Step::Show(page)),
        }
        Ok(plan)
    }
}

/// The text of a fixture of `tests/fixtures`.
#[expect(
    clippy::panic,
    reason = "test support: a fixture that cannot be read must stop the test"
)]
pub fn fixture_text(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Milliseconds since the Unix epoch of an RFC 3339 time.
#[expect(
    clippy::unwrap_used,
    reason = "test support: a literal timestamp that does not parse must stop the test"
)]
fn epoch_ms(rfc3339: &str) -> i64 {
    let t: jiff::Timestamp = rfc3339.parse().unwrap();
    t.as_millisecond()
}

/// Where the spinner is frozen in a snapshot (see [`Rig::snapshot`]).
#[cfg(feature = "snapshots")]
const SNAPSHOT_SPINNER_SECONDS: f64 = 7.016_666_667;

/// Where the skeletons' sweep is frozen in a snapshot: the mock's review aid `#skt=0.45`
/// (design/mock/NOTES.md, "Review aids"), as a time on the frame clock.
#[cfg(feature = "snapshots")]
pub const SNAPSHOT_SKELETON_SECONDS: f64 = 0.8;

/// The app on a recorded session. See the module documentation.
pub struct Rig {
    // The harness (and with it the app and the manager handle) drops before the runtime its
    // manager tasks run on.
    harness: Harness<'static, DcApp>,
    rt: Runtime,
    clock: Clock,
    /// The Unix time of 00:00:00 UTC on the day of the session, to turn `hh:mm:ss` into a time.
    midnight_ms: i64,
    /// What the transport saw of forgets, in a rig made by [`Rig::state_probed`].
    probe: ForgetProbe,
    /// Every chunk the app wrote to the device, across all links ([`Rig::written_chunks`]).
    written: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Rig {
    /// A rig on the fixture `fixture` (a file of `tests/fixtures`), with these replay options and
    /// the default reconnect backoff.
    pub fn new(fixture: &str, opts: ReplayOptions, theme: ThemeMode) -> Rig {
        Rig::with_backoff(fixture, opts, None, theme)
    }

    /// As [`Rig::new`], with a reconnect backoff schedule in milliseconds (`None`: the default).
    pub fn with_backoff(
        fixture: &str,
        opts: ReplayOptions,
        backoff_ms: Option<Vec<u64>>,
        theme: ThemeMode,
    ) -> Rig {
        Rig::probed(fixture, opts, backoff_ms, theme, false, None, true)
    }

    /// As [`Rig::new`], for a test that makes many rigs on several threads and compares no picture: no graphics device is
    /// opened. The system's Vulkan loader (1.4 of Ubuntu 26.04) can crash when some threads open devices while others close theirs.
    pub fn without_pictures(fixture: &str, opts: ReplayOptions, theme: ThemeMode) -> Rig {
        Rig::probed(fixture, opts, None, theme, false, None, false)
    }

    #[expect(
        clippy::unwrap_used,
        clippy::arithmetic_side_effects,
        reason = "test support: a rig that cannot start must stop the test; millisecond counters are bounded"
    )]
    fn probed(
        fixture: &str,
        opts: ReplayOptions,
        backoff_ms: Option<Vec<u64>>,
        theme: ThemeMode,
        watch_forgets: bool,
        second: Option<String>,
        pictures: bool,
    ) -> Rig {
        let probe = ForgetProbe::default();
        let probe_of_transport = probe.clone();
        let written: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
        let written_by_manager = Arc::clone(&written);
        let text = fixture_text(fixture);
        let rt = Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap();
        let start = epoch_ms(START);
        let clock = Clock::fixed(Timestamp::from_millis(start));
        let midnight_ms = start - (14 * 3600 + 28 * 60) * 1000;
        let handle = rt.handle().clone();
        let app_clock = clock.clone();
        let builder: HarnessBuilder<DcApp> = Harness::<DcApp>::builder()
            .with_size(egui::vec2(SIZE.0, SIZE.1))
            .with_pixels_per_point(1.0)
            .with_theme(system_theme(theme));
        #[cfg(feature = "snapshots")]
        let builder = if pictures { builder.wgpu() } else { builder };
        #[cfg(not(feature = "snapshots"))]
        let _ = pictures;
        let harness = builder.build_eframe(move |cc| {
            dc_app::theme::fonts::install(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let repaint: Repaint = Arc::new(move || ctx.request_repaint());
            let manager_clock = app_clock.clone();
            let manager_repaint = Arc::clone(&repaint);
            let source = Source::Built(Box::new(move || {
                let transport = if let Some(second) = &second {
                    testing::recorded_many(&[(&text, opts), (second, opts)])
                } else if watch_forgets {
                    testing::recorded_probed(&text, opts, &probe_of_transport)
                } else {
                    testing::recorded(&text, opts)
                }
                .map_err(|e| e.to_string())?;
                let mut config = ManagerConfig::new(REPLAY_ID_KEY);
                config.xiaomi_challenge = testing::replay_challenge(&text);
                // A fixture of a Mac says so: there the link to AirPods is chosen first.
                config.asks_before_apples_link = text.contains("# apple-link: asks");
                config.frames = Some(FrameSink::new(move |record| {
                    if record.direction == FrameDirection::ToDevice {
                        written_by_manager
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(record.bytes.clone());
                    }
                }));
                if let Some(backoff) = backoff_ms {
                    config.reconnect_backoff_ms = backoff;
                }
                Ok(testing::start_on(
                    &handle,
                    transport,
                    manager_clock,
                    manager_repaint,
                    config,
                ))
            }));
            let boot = Boot::start(source, app_clock.clone(), repaint);
            DcApp::from_core(AppCore::new(boot, app_clock, jiff::tz::TimeZone::UTC))
        });
        let mut rig = Rig {
            harness,
            rt,
            clock,
            midnight_ms,
            probe,
            written,
        };
        rig.wait_for_boot();
        rig
    }

    /// As [`Rig::new`], with the transport's forgets counted and refusable ([`Rig::forget_calls`],
    /// [`Rig::refuse_forgets`]).
    pub fn new_probed(
        fixture: &str,
        opts: ReplayOptions,
        backoff_ms: Option<Vec<u64>>,
        theme: ThemeMode,
    ) -> Rig {
        Rig::probed(fixture, opts, backoff_ms, theme, true, None, true)
    }

    /// A rig with two paired devices: the fixture's device ("Studio Cans") and a second one made
    /// from the same fixture with another address (02:00:00:00:00:02) and name ("Desk Buds"), a
    /// change of two header lines only. No forget probe (the transport is the pair).
    pub fn new_two_devices(fixture: &str, theme: ThemeMode) -> Rig {
        let second = fixture_text(fixture)
            .replace(
                "# address: 02:00:00:00:00:01",
                "# address: 02:00:00:00:00:02",
            )
            .replace("# name: Studio Cans", "# name: Desk Buds");
        Rig::probed(
            fixture,
            ReplayOptions::default(),
            None,
            theme,
            false,
            Some(second),
            true,
        )
    }

    /// The description of the widget with this exact label (a row's second line).
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn description_of(&self, label: &str) -> Option<String> {
        self.harness
            .get_by_label(label)
            .accesskit_node()
            .description()
    }

    /// The line under a row's title: the title's own text carries it (a switch in the row has
    /// the same name, so [`Rig::description_of`] would find two).
    ///
    /// # Panics
    /// When no plain text, or more than one, has this label.
    pub fn sub_of(&self, title: &str) -> Option<String> {
        let mut texts: Vec<_> = self
            .harness
            .query_all_by_label(title)
            .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Label)
            .collect();
        assert_eq!(texts.len(), 1, "{title}");
        texts.pop().and_then(|n| n.accesskit_node().description())
    }

    /// The lines under every plain text with this label that has one: a group's title has
    /// none, so a group whose one row has the group's title gives that row's line.
    pub fn subs_of(&self, title: &str) -> Vec<String> {
        self.harness
            .query_all_by_label(title)
            .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Label)
            .filter_map(|n| n.accesskit_node().description())
            .collect()
    }

    /// The top edge of the plain text with this label (a row's title, beside a switch of the
    /// same name).
    ///
    /// # Panics
    /// When no plain text has this label.
    pub fn text_top(&self, label: &str) -> f32 {
        let mut texts: Vec<_> = self
            .harness
            .query_all_by_label(label)
            .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Label)
            .collect();
        assert!(!texts.is_empty(), "no text {label}");
        texts.swap_remove(0).rect().top()
    }

    /// The rig for a state id of `docs/m2-mock-checklist.md`, with every step done.
    ///
    /// # Panics
    /// On an id that is not a state, and when a click or scroll step finds no widget: the screen
    /// it needs is not built yet.
    pub fn state(id: &str) -> Rig {
        Rig::build(id, true, false)
    }

    /// The rig for a state id with the steps done up to the first click or scroll: the session
    /// is at the time the state needs and on its page, and no widget has been used. Until the
    /// screens exist (Task 12 on) this is as far as a state with a click can be built.
    pub fn state_before_ui(id: &str) -> Rig {
        Rig::build(id, false, false)
    }

    /// Gives the app a Bluetooth settings panel started as `program` (no arguments), so the
    /// "Open Bluetooth settings" buttons are drawn: the rig is built before a test knows which
    /// program it wants. A program that does not exist makes a click end in the typed error.
    pub fn with_panel(&mut self, program: &'static str) {
        let target = dc_app::bluetooth_settings::Target { program, args: &[] };
        self.harness
            .state_mut()
            .core_mut()
            .use_bluetooth(dc_app::bluetooth_settings::Detection::found(Some(target)));
        self.settle();
    }

    /// Lets the worker that started the panel report back: the real thread needs a moment, the
    /// rig's clock does not move it.
    ///
    /// # Panics
    /// When `shown` is not on the page after two seconds.
    #[expect(
        clippy::panic,
        reason = "test support: a page that never answers must stop the test"
    )]
    pub fn wait_until_shown(&mut self, shown: &str) {
        for _ in 0..200 {
            self.advance_ms(100);
            if self.has(shown) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{shown:?} never appeared");
    }

    /// As [`Rig::state`], with the transport's forgets counted ([`Rig::forget_calls`]) and
    /// refusable ([`Rig::refuse_forgets`]).
    pub fn state_probed(id: &str) -> Rig {
        Rig::build(id, true, true)
    }

    /// Every chunk the app has written to the device so far, in order (the frames the manager's
    /// tap saw going out): what a test counts to show that nothing was sent.
    pub fn written_chunks(&self) -> Vec<Vec<u8>> {
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// How many times the manager asked the transport to forget a device (a rig of
    /// [`Rig::state_probed`]).
    pub fn forget_calls(&self) -> usize {
        self.probe.calls()
    }

    /// Makes the transport answer every later forget Ok while the device stays listed (a rig of
    /// [`Rig::state_probed`]): the time between the answer and the device leaving the list.
    pub fn keep_listed_after_forget(&self) {
        self.probe.keep_listed(true);
    }

    /// How the OS answers every later connect and disconnect (a rig of [`Rig::state_probed`]).
    pub fn answer_links(&self, answer: dc_api::testing::LinkAnswer) {
        self.probe.answer_links(answer);
    }

    /// The Bluetooth service of the computer stops, or runs again (a rig of [`Rig::state_probed`]).
    pub fn service_runs(&self, runs: bool) {
        self.probe.service_runs(runs);
    }

    /// Makes the transport refuse every later forget, as the OS would (a rig of
    /// [`Rig::state_probed`]).
    pub fn refuse_forgets(&self) {
        self.probe.refuse(true);
    }

    #[expect(
        clippy::panic,
        reason = "test support: an unknown state id must stop the test"
    )]
    fn build(id: &str, with_ui_steps: bool, watch_forgets: bool) -> Rig {
        let plan = Plan::of(id).unwrap_or_else(|e| panic!("`{}` is not a state id", e.0));
        let mut rig = Rig::probed(
            plan.fixture,
            plan.opts,
            plan.backoff_ms,
            plan.theme,
            watch_forgets,
            None,
            true,
        );
        for step in plan.steps {
            match step {
                Step::At(time) => rig.at(time),
                Step::Show(screen) => rig.show(screen),
                Step::Click(label) if with_ui_steps => rig.click(label),
                Step::ClickFirst(label) if with_ui_steps => rig.click_first(label),
                Step::Scroll(points) if with_ui_steps => rig.scroll(points),
                Step::Click(_) | Step::ClickFirst(_) | Step::Scroll(_) => break,
            }
        }
        rig
    }

    /// Lets the session run until this time of day (`hh:mm:ss`, UTC), moving the runtime and the
    /// clock together, then draws frames until the app is idle.
    ///
    /// # Panics
    /// When the time is before the rig's time: time does not go back.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "test support: a time of day in milliseconds; millisecond counters are bounded"
    )]
    pub fn at(&mut self, hh_mm_ss: &str) {
        let target = self.midnight_ms + seconds_of_day(hh_mm_ss) * 1000;
        assert!(
            target >= self.clock.now().as_millis(),
            "{hh_mm_ss} is in the past of the rig"
        );
        self.run_until(target);
    }

    /// As [`Rig::at`], for `ms` milliseconds from now.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "test support: millisecond counters are bounded"
    )]
    pub fn advance_ms(&mut self, ms: i64) {
        self.run_until(self.clock.now().as_millis() + ms);
    }

    #[expect(
        clippy::unwrap_used,
        clippy::arithmetic_side_effects,
        reason = "test support: a step is a few milliseconds; millisecond counters are bounded"
    )]
    fn run_until(&mut self, target: i64) {
        self.wait_for_boot();
        while self.clock.now().as_millis() < target {
            let step = (target - self.clock.now().as_millis()).min(STEP_MS);
            self.clock.advance(step);
            let wait = Duration::from_millis(u64::try_from(step).unwrap());
            self.rt.block_on(async move {
                tokio::time::sleep(wait).await;
                // Let what became ready at this instant run before the clock moves on, so a
                // reading is stamped with the time of the event that made it.
                for _ in 0..32 {
                    tokio::task::yield_now().await;
                }
            });
            // Take events in as they come, so the bounded event channel never fills.
            self.harness.state_mut().core_mut().tick();
        }
        self.settle_spinning();
    }

    /// Clicks the widget with this label, then draws frames until the app is idle. The write the
    /// click starts runs when the rig next moves time ([`Rig::at`]).
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn click(&mut self, label: &str) {
        // A row's switch has the row's title for its name, so the title's own text is a second
        // widget with this label: the click goes to the one that is not plain text.
        let named = self
            .harness
            .query_all_by_label(label)
            .filter(|n| n.accesskit_node().role() != egui::accesskit::Role::Label);
        let mut named = named.collect::<Vec<_>>();
        if named.len() == 1 {
            if let Some(node) = named.pop() {
                node.click();
            }
        } else {
            self.harness.get_by_label(label).click();
        }
        self.settle_spinning();
    }

    /// Clicks the switch of this name: its row has the same.
    pub fn click_switch(&mut self, name: &str) {
        let role = egui::accesskit::Role::CheckBox;
        self.harness.get_by_role_and_label(role, name).click();
        self.settle();
    }

    /// The same, and draws two frames: a change that waits has a spinner, so the page does not settle.
    pub fn switch_and_step(&mut self, name: &str) {
        let role = egui::accesskit::Role::CheckBox;
        self.harness.get_by_role_and_label(role, name).click();
        self.harness.step();
        self.harness.step();
    }

    /// Clicks the first button with this name: a page can have it twice (a banner's and a row's).
    ///
    /// # Panics
    /// When no button has this name.
    #[expect(
        clippy::panic,
        reason = "test support: a button that is not there must stop the test"
    )]
    pub fn click_first(&mut self, name: &str) {
        self.harness
            .query_all_by_role_and_label(egui::accesskit::Role::Button, name)
            .next()
            .unwrap_or_else(|| panic!("no button is named {name:?}"))
            .click();
        self.settle_spinning();
    }

    /// Clicks the last widget with this name that is not plain text.
    ///
    /// # Panics
    /// When there is none.
    #[expect(
        clippy::panic,
        reason = "test support: a button that is not there must stop the test"
    )]
    pub fn click_last(&mut self, name: &str) {
        self.harness
            .query_all_by_label(name)
            .rfind(|n| n.accesskit_node().role() != egui::accesskit::Role::Label)
            .unwrap_or_else(|| panic!("nothing is named {name:?}"))
            .click();
        self.settle_spinning();
    }

    /// The whole label of the first button that starts with `name`: a button in a drawing says what it does after its name.
    ///
    /// # Panics
    /// When there is none.
    #[expect(
        clippy::panic,
        reason = "test support: a button that is not there must stop the test"
    )]
    pub fn button_starting(&self, name: &str) -> String {
        self.harness
            .query_all_by_role(egui::accesskit::Role::Button)
            .filter_map(|n| n.accesskit_node().label())
            .find(|label| label.starts_with(name))
            .unwrap_or_else(|| panic!("no button starts with {name:?}"))
    }

    /// The line under the first row with this title, whatever kind of row it is.
    pub fn sub_of_row(&self, title: &str) -> Option<String> {
        self.harness
            .query_all_by_label(title)
            .find_map(|n| n.accesskit_node().description())
    }

    /// The top edge of the widget with this label.
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn top_of(&self, label: &str) -> f32 {
        self.rect_of(label).top()
    }

    /// Has the app write its preferences into `dir` (and read nothing from it).
    pub fn use_prefs_dir(&mut self, dir: &std::path::Path) {
        self.harness
            .state_mut()
            .core_mut()
            .write_prefs_into(dir.to_owned());
    }

    /// The theme egui draws now (`ctx.theme()`).
    pub fn egui_theme(&self) -> egui::Theme {
        self.harness.ctx.theme()
    }

    /// The theme preference egui holds now.
    pub fn egui_preference(&self) -> egui::ThemePreference {
        self.harness.ctx.options(|o| o.theme_preference)
    }

    /// What the operating system says its theme is: `Some` of a theme, or `None` for a system
    /// that does not say. Takes effect on the next frame.
    pub fn set_os_theme(&mut self, theme: Option<egui::Theme>) {
        self.harness.input_mut().system_theme = theme;
        self.harness.run();
    }

    /// The theme choice the app holds.
    pub fn appearance(&self) -> dc_app::prefs::Appearance {
        self.harness.state().core().appearance()
    }

    /// Clicks every widget with this label, one after another, drawing frames until the app is
    /// idle after each. Returns how many it clicked.
    pub fn click_each(&mut self, label: &str) -> usize {
        let count = self.harness.query_all_by_label(label).count();
        for n in 0..count {
            if let Some(node) = self.harness.query_all_by_label(label).nth(n) {
                node.click();
            }
            self.settle_spinning();
        }
        count
    }

    /// Scrolls the page to its end and clicks "Forget This Device…", as a user does.
    pub fn open_forget(&mut self) {
        // More than any page is long: the scroll stops at the end.
        self.scroll(2000.0);
        self.click("Forget This Device\u{2026}");
    }

    /// Presses `key` with `modifiers` held, then draws frames until the app is idle.
    pub fn press_keys(&mut self, modifiers: egui::Modifiers, key: egui::Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.settle_spinning();
    }

    /// Says that the window has the keyboard, or that another one has it.
    pub fn window_focus(&mut self, has: bool) {
        self.harness.input_mut().focused = has;
        self.harness.event(egui::Event::WindowFocused(has));
        self.settle_spinning();
    }

    /// Presses Escape, then draws frames until the app is idle.
    pub fn press_escape(&mut self) {
        self.harness.key_press(egui::Key::Escape);
        self.settle_spinning();
    }

    /// Clicks at this point of the window, then draws frames until the app is idle.
    pub fn click_at(&mut self, at: egui::Pos2) {
        self.harness.hover_at(at);
        self.settle_spinning();
        self.harness.drag_at(at);
        self.settle_spinning();
        self.harness.drop_at(at);
        self.settle_spinning();
    }

    /// Puts a fake desktop under the app (`dc_api::desktop::fake`: no thread, no D-Bus, nothing
    /// shown on this machine), has it report `events`, and draws until idle. The test keeps the
    /// other end, to see the commands and report more.
    pub fn use_desktop(
        &mut self,
        events: Vec<dc_api::desktop::service::Event>,
        patient: bool,
    ) -> dc_api::desktop::fake::Remote {
        let (desktop, remote) = dc_api::desktop::fake::desktop();
        let now = std::time::Instant::now();
        let icons = dc_app::desktop::icon::pictures();
        let marked = dc_app::desktop::icon::marked_pictures();
        let mut hub = dc_app::desktop::DesktopHub::new(desktop, now).with_icons(icons, marked);
        if !patient {
            hub = hub.without_patience(now);
        }
        self.harness.state_mut().core_mut().use_desktop(hub);
        for event in events {
            assert!(remote.emit(event));
        }
        self.settle_spinning();
        remote
    }

    /// Gives the app a fake updater and draws until idle. The test keeps the other end: it sets
    /// the status and reads what was asked.
    pub fn use_updates(&mut self) -> dc_api::update::fake::Remote {
        let (updater, remote) = dc_api::update::fake::updater();
        self.harness.state_mut().core_mut().updates = dc_app::updates::UpdateHub::new(updater);
        self.settle_spinning();
        remote
    }

    /// One tick of the core with no frame, and what it asks of the window.
    pub fn tick_and_take_asks(&mut self) -> Vec<dc_app::core::WindowAsk> {
        let core = self.harness.state_mut().core_mut();
        core.tick();
        core.take_window_asks()
    }

    /// Gives the app these headsets with a USB dongle and draws until idle.
    pub fn use_headsets(&mut self, hub: dc_app::headsets::HeadsetHub) {
        self.harness.state_mut().core_mut().headsets = hub;
        self.harness.ctx.request_repaint();
        self.settle_spinning();
    }

    /// Minimises the window, or brings it back, and draws a frame.
    pub fn minimise(&mut self, minimised: bool) {
        let input = self.harness.input_mut();
        let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        root.minimized = Some(minimised);
        self.harness.step();
    }

    /// The app's state, to say what the window would.
    pub fn core_mut(&mut self) -> &mut dc_app::core::AppCore {
        self.harness.state_mut().core_mut()
    }

    /// Gives the app these mice and keyboards on USB and draws until idle.
    pub fn use_inputs(&mut self, hub: dc_app::input_devices::InputHub) {
        self.harness.state_mut().core_mut().input_devices = hub;
        self.harness.ctx.request_repaint();
        self.settle_spinning();
    }

    /// Has the app save its reports where these checks say.
    pub fn use_checks(&mut self, checks: dc_app::checks::Checks) {
        self.harness.state_mut().core_mut().checks = checks;
    }

    /// Clicks the widget with this label and draws one frame at a time; what the app asked the
    /// system to do on the way, such as to copy a text.
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn click_and_copy(&mut self, label: &str) -> Vec<egui::OutputCommand> {
        self.harness.get_by_label(label).click();
        let mut asked = Vec::new();
        for _ in 0..8 {
            self.harness.step();
            asked.extend(self.harness.output().platform_output.commands.clone());
        }
        asked
    }

    /// Puts `batteries` in place of the system's list of wireless devices and draws until idle.
    pub fn use_batteries(&mut self, batteries: dc_api::peripherals::SystemBatteries) {
        self.harness.state_mut().core_mut().use_batteries(batteries);
        self.settle_spinning();
    }

    /// The desktop of the mock's `settings` scene: a notification service, open at login on, and
    /// the tray icon shown.
    pub fn mock_desktop(&mut self) -> dc_api::desktop::fake::Remote {
        use dc_api::desktop::login::LoginState;
        use dc_api::desktop::service::{Event, TrayStatus};
        use dc_api::desktop::shortcuts::{Bound, ShortcutEvent, Style};
        self.use_desktop(
            vec![
                Event::Notifier(Ok(())),
                Event::Login {
                    asked: None,
                    change: Ok(()),
                    read: Ok(LoginState::On),
                },
                Event::Tray(TrayStatus::Shown),
                // The mock's default `fSettings` (`keys`): a desktop that offers shortcuts and
                // has set none yet.
                Event::Shortcuts(ShortcutEvent::Ready(Ok(Bound::none(Style::Desktop)))),
            ],
            true,
        )
    }

    /// Reports `event` from the desktop and draws until idle.
    pub fn desktop_says(
        &mut self,
        remote: &dc_api::desktop::fake::Remote,
        event: dc_api::desktop::service::Event,
    ) {
        assert!(remote.emit(event));
        self.settle_spinning();
    }

    /// The app's state, read only.
    pub fn core(&self) -> &AppCore {
        self.harness.state().core()
    }

    /// The status line the headphones page drew under the mode buttons in the last frame.
    pub fn drawn_mode_status(&self) -> Option<dc_app::view::labels::ModeStatus> {
        dc_app::testing::mode_status(&self.harness.ctx)
    }

    /// Whether the shell marked the last frame as the first of a page.
    pub fn page_entered(&self) -> bool {
        dc_app::widgets::page_entered(&self.harness.ctx)
    }

    /// Goes to a page and draws exactly one frame, returning whether another was asked for (an
    /// animation under way asks for one; a page that is at rest does not).
    pub fn go_one_frame(&mut self, route: Route) -> bool {
        self.harness.state_mut().core_mut().go(route);
        self.harness.step();
        self.harness.ctx.has_requested_repaint()
    }

    /// Clicks the widget with this label and draws the frames of the click only. For a service that answers on a
    /// thread of its own: whether its answer comes while frames are drawn is not up to the test.
    pub fn click_and_step(&mut self, label: &str) {
        self.harness.get_by_label(label).click();
        self.harness.step();
        self.harness.step();
    }

    /// Draws one frame.
    pub fn step(&mut self) {
        self.harness.step();
    }

    /// Moves the clock and the manager's runtime `ms` on, taking the manager's events in, without
    /// drawing (a page that keeps repainting, such as one closing its links, never settles).
    #[expect(
        clippy::unwrap_used,
        reason = "test support: a step is a few milliseconds"
    )]
    pub fn drive_ms(&mut self, ms: i64) {
        self.clock.advance(ms);
        let wait = Duration::from_millis(u64::try_from(ms).unwrap());
        self.rt.block_on(async move {
            tokio::time::sleep(wait).await;
            for _ in 0..32 {
                tokio::task::yield_now().await;
            }
        });
        self.harness.state_mut().core_mut().tick();
    }

    /// Draws one frame and returns the window commands the app sent in it.
    pub fn step_commands(&mut self) -> Vec<egui::ViewportCommand> {
        self.harness.step();
        self.harness
            .output()
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or_else(Vec::new, |v| v.commands.clone())
    }

    /// Draws a frame with windows of their own beside the app's (the harness has none by itself), and
    /// says whether the window for the batteries was asked for.
    pub fn keeps_tray_batteries(&mut self) -> bool {
        let id = dc_app::tray_window::id();
        self.harness.ctx.set_embed_viewports(false);
        self.harness.step();
        let kept = self.harness.output().viewport_output.contains_key(&id);
        // The window system lists it from then on.
        let listed = &mut self.harness.input_mut().viewports;
        if kept {
            listed.entry(id).or_default();
        } else {
            listed.remove(&id);
        }
        kept
    }

    /// The window's close button: one frame with a close request; returns that frame's window
    /// commands.
    pub fn close_window(&mut self) -> Vec<egui::ViewportCommand> {
        self.harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        self.step_commands()
    }

    /// Closes to the tray as `mode` says (the Windows and macOS way is [`CloseMode::Hide`]), and
    /// starts hidden when `starts_hidden`.
    ///
    /// [`CloseMode::Hide`]: dc_app::CloseMode::Hide
    pub fn set_close_mode(&mut self, mode: dc_app::CloseMode, starts_hidden: bool) {
        self.harness.state_mut().set_close_mode(mode, starts_hidden);
    }

    /// The app is started a second time; the answer comes once this window is in front.
    pub fn start_again(&mut self) -> tokio::sync::oneshot::Receiver<()> {
        self.harness.state().start_again()
    }

    /// Whether the window is hidden in the tray.
    pub fn is_hidden(&self) -> bool {
        self.harness.state().is_hidden()
    }

    /// Presses the (only) slider at its thumb and drags it past its right end, keeping the
    /// button down, then draws frames until idle. [`Rig::release_slider`] lets go.
    ///
    /// # Panics
    /// When there is no slider, or more than one.
    #[expect(
        clippy::float_arithmetic,
        clippy::arithmetic_side_effects,
        reason = "test support: points past the slider's end"
    )]
    pub fn drag_slider_to_the_end(&mut self) {
        let rect = self
            .harness
            .get_by_role(egui::accesskit::Role::Slider)
            .rect();
        let from = rect.center();
        let to = egui::pos2(rect.right() + 40.0, from.y);
        self.harness.hover_at(from);
        self.settle_spinning();
        self.harness.drag_at(from);
        self.settle_spinning();
        self.harness.hover_at(to);
        self.settle_spinning();
        self.harness.hover_at(to + egui::vec2(1.0, 0.0));
        self.settle_spinning();
    }

    /// Lets go of the button where [`Rig::drag_slider_to_the_end`] left it.
    #[expect(
        clippy::float_arithmetic,
        reason = "test support: points past the slider's end"
    )]
    pub fn release_slider(&mut self) {
        let at = self
            .harness
            .get_by_role(egui::accesskit::Role::Slider)
            .rect();
        self.harness
            .drop_at(egui::pos2(at.right() + 41.0, at.center().y));
        self.settle_spinning();
    }

    /// The switches the sub page drew in the last frame, as the screen gave them to the widget.
    pub fn drawn_switches(&self) -> Vec<dc_app::testing::DrawnSwitch> {
        dc_app::testing::drawn_switches(&self.harness.ctx)
    }

    /// Every text the last frame painted (a painted line has no label): the text, its colour and
    /// where it starts.
    pub fn painted_texts(&self) -> Vec<(String, egui::Color32, egui::Pos2)> {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "test support: only text shapes matter, whatever other shapes egui adds"
        )]
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Color32, egui::Pos2)>) {
            match shape {
                egui::Shape::Vec(inner) => inner.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(t) => {
                    if let Some(section) = t.galley.job.sections.first() {
                        out.push((t.galley.text().to_owned(), section.format.color, t.pos));
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &self.harness.output().shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    /// Every text the last frame painted with the box it covers (its galley's rows, not just
    /// where it starts) and the number of rows it was laid out in.
    pub fn painted_text_boxes(&self) -> Vec<(String, egui::Rect, usize)> {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "test support: only text shapes matter, whatever other shapes egui adds"
        )]
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect, usize)>) {
            match shape {
                egui::Shape::Vec(inner) => inner.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(t) => {
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    out.push((t.galley.text().to_owned(), rect, t.galley.rows.len()));
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &self.harness.output().shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    /// The bounds of every textured mesh (an icon) the last frame painted.
    pub fn painted_icon_boxes(&self) -> Vec<egui::Rect> {
        #[expect(
            clippy::wildcard_enum_match_arm,
            reason = "test support: only meshes matter, whatever other shapes egui adds"
        )]
        fn walk(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Vec(inner) => inner.iter().for_each(|s| walk(s, out)),
                egui::Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => {
                    out.push(m.calc_bounds());
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &self.harness.output().shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    /// Every slider on the page with whether it is disabled and its value, in the order of the
    /// page: top to bottom, then left to right (the EQ bands, then Clear Bass).
    #[expect(
        clippy::float_arithmetic,
        clippy::cast_possible_truncation,
        reason = "test support: rows of the page are told apart by their top edge in points"
    )]
    pub fn sliders(&self) -> Vec<(egui::Rect, bool, f64)> {
        let mut found: Vec<(egui::Rect, bool, f64)> = self
            .harness
            .query_all_by_role(egui::accesskit::Role::Slider)
            .map(|n| {
                (
                    n.rect(),
                    n.accesskit_node().is_disabled(),
                    n.accesskit_node().numeric_value().unwrap_or(f64::NAN),
                )
            })
            .collect();
        found.sort_by(|a, b| {
            let row = |r: &egui::Rect| (r.top() / 8.0).round() as i64;
            row(&a.0)
                .cmp(&row(&b.0))
                .then(a.0.left().total_cmp(&b.0.left()))
        });
        found
    }

    /// The value each slider has for a screen reader, from the top.
    pub fn slider_words(&self) -> Vec<String> {
        let mut found: Vec<(f32, String)> = self
            .harness
            .query_all_by_role(egui::accesskit::Role::Slider)
            .map(|n| {
                (
                    n.rect().top(),
                    n.accesskit_node().value().unwrap_or_default(),
                )
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, words)| words).collect()
    }

    /// Presses the `n`th slider (see [`Rig::sliders`]) at its middle and drags it past its
    /// maximum end (above the top of a vertical slider, right of a horizontal one), keeping the
    /// button down, then draws frames until idle. Returns where the button is held, for
    /// [`Rig::release_at`].
    ///
    /// # Panics
    /// When the page has no `n`th slider.
    #[expect(
        clippy::expect_used,
        clippy::float_arithmetic,
        clippy::arithmetic_side_effects,
        reason = "test support: points past the slider's end"
    )]
    pub fn drag_nth_slider_to_max(&mut self, n: usize) -> egui::Pos2 {
        let (rect, ..) = *self.sliders().get(n).expect("the page has this slider");
        let from = rect.center();
        let to = if rect.height() > rect.width() {
            egui::pos2(from.x, rect.top() - 40.0)
        } else {
            egui::pos2(rect.right() + 40.0, from.y)
        };
        self.harness.hover_at(from);
        self.settle_spinning();
        self.harness.drag_at(from);
        self.settle_spinning();
        self.harness.hover_at(to);
        self.settle_spinning();
        self.harness.hover_at(to + egui::vec2(1.0, 0.0));
        self.settle_spinning();
        to + egui::vec2(1.0, 0.0)
    }

    /// Moves the pointer to `at` with the button as it is.
    pub fn move_held_to(&mut self, at: egui::Pos2) {
        self.harness.hover_at(at);
        self.settle_spinning();
    }

    /// Lets go of the button at `at` (where [`Rig::drag_nth_slider_to_max`] left it).
    pub fn release_at(&mut self, at: egui::Pos2) {
        self.harness.drop_at(at);
        self.settle_spinning();
    }

    /// The page the window shows.
    pub fn route(&self) -> Route {
        *self.harness.state().core().route()
    }

    /// Goes to any page, including one the XM4 does not have.
    pub fn go(&mut self, route: Route) {
        self.harness.state_mut().core_mut().go(route);
        self.settle_spinning();
    }

    /// Makes the app ask for another frame after every frame (a page that never rests), then
    /// draws frames until idle.
    ///
    /// # Panics
    /// Always: such a page never settles (rule D9).
    pub fn repaint_forever(&mut self) {
        self.harness
            .state_mut()
            .core_mut()
            .set_repaint_forever(true);
        self.settle();
    }

    /// As [`Rig::repaint_forever`], settling as a step that can leave a write pending does.
    ///
    /// # Panics
    /// Unless a write is pending, whose spinner repaints on purpose.
    pub fn repaint_forever_spinning(&mut self) {
        self.harness
            .state_mut()
            .core_mut()
            .set_repaint_forever(true);
        self.settle_spinning();
    }

    /// Stores a refusal of `setting` for the device, then draws frames until idle.
    pub fn refuse_write(&mut self, setting: dc_api::Setting, error: dc_api::ApiError) {
        let id = self.device().id;
        self.harness
            .state_mut()
            .core_mut()
            .refuse_write(id, setting, error);
        self.settle();
    }

    /// Clicks the widget whose label contains this text, then draws frames until idle.
    ///
    /// # Panics
    /// When no widget, or more than one, has such a label.
    pub fn click_containing(&mut self, text: &str) {
        self.harness.get_by_label_contains(text).click();
        self.settle();
    }

    /// Clicks the widget with this label and draws frames one at a time until idle, returning
    /// every viewport command the app sent on the way (a run of frames keeps only the last).
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn click_and_collect(&mut self, label: &str) -> Vec<egui::ViewportCommand> {
        self.harness.get_by_label(label).click();
        let mut sent = Vec::new();
        for _ in 0..8 {
            self.harness.step();
            sent.extend(
                self.harness
                    .output()
                    .viewport_output
                    .get(&egui::ViewportId::ROOT)
                    .map_or_else(Vec::new, |v| v.commands.clone()),
            );
        }
        sent
    }

    /// The rectangle of the widget with this exact label.
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn rect_of(&self, label: &str) -> egui::Rect {
        self.harness.get_by_label(label).rect()
    }

    /// The rectangle of the one widget whose label contains `text`.
    ///
    /// # Panics
    /// When no widget, or more than one, has such a label.
    pub fn rect_containing(&self, text: &str) -> egui::Rect {
        self.harness.get_by_label_contains(text).rect()
    }

    /// The rectangles of every widget whose label contains `text`.
    pub fn rects_containing(&self, text: &str) -> Vec<egui::Rect> {
        self.harness
            .query_all_by_label_contains(text)
            .map(|n| n.rect())
            .collect()
    }

    /// Gives the window `width` x `height` pixels at `scale` pixels per point (the window is
    /// `width / scale` points wide), and draws frames until the page has taken the new size.
    #[expect(
        clippy::float_arithmetic,
        reason = "test support: a size in pixels to points"
    )]
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        // The scale first: egui drops a size that comes in the same frame as another scale.
        self.harness.set_pixels_per_point(scale);
        self.harness.run_steps(1);
        self.harness
            .set_size(egui::vec2(width / scale, height / scale));
        // A size or a scale applies on the next frame, and a card measures its text one frame
        // before it draws it at the height it found.
        self.harness.run_steps(6);
        // A page with a spinner behind a dialog never rests; the sizes are taken by now.
        let _ = self.harness.try_run();
    }

    /// The name of the bell button, which says how many things need attention.
    ///
    /// # Panics
    /// When there is no bell, or more than one.
    pub fn bell_name(&self) -> String {
        self.harness
            .get_by(|n| {
                n.role() == egui::accesskit::Role::Button
                    && n.label().is_some_and(|l| l.starts_with("Notifications"))
            })
            .accesskit_node()
            .label()
            .unwrap_or_default()
    }

    /// Opens the notifications popover with a click on the bell.
    pub fn open_notices(&mut self) {
        let name = self.bell_name();
        self.click(&name);
    }

    /// How many widgets have exactly this label.
    pub fn count(&self, label: &str) -> usize {
        self.harness.query_all_by_label(label).count()
    }

    /// The numeric values of the widgets with exactly this label that have one.
    pub fn numbers_of(&self, label: &str) -> Vec<f64> {
        self.harness
            .query_all_by_label(label)
            .filter_map(|n| n.accesskit_node().numeric_value())
            .collect()
    }

    /// How many widgets have this role and exactly this label.
    pub fn count_with_role(&self, role: egui::accesskit::Role, label: &str) -> usize {
        self.harness
            .query_all_by_role_and_label(role, label)
            .count()
    }

    /// The heading level of the one widget with this role and exactly this label; `None` when it
    /// has none, or when no widget, or more than one, matches.
    pub fn level_of(&self, role: egui::accesskit::Role, label: &str) -> Option<usize> {
        let mut nodes = self.harness.query_all_by_role_and_label(role, label);
        let first = nodes.next()?;
        if nodes.next().is_some() {
            return None;
        }
        first.accesskit_node().level()
    }

    /// Whether the widget with this exact label is marked selected (a toggle state); `None` when
    /// it has none.
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn selected(&self, label: &str) -> Option<bool> {
        self.harness
            .get_by_label(label)
            .accesskit_node()
            .toggled()
            .map(|t| t != egui::accesskit::Toggled::False)
    }

    /// As [`Rig::selected`], for the widget with this role and label, when the label is shared.
    ///
    /// # Panics
    /// When no widget, or more than one, has this role and label.
    pub fn selected_with_role(&self, role: egui::accesskit::Role, label: &str) -> Option<bool> {
        self.harness
            .get_by_role_and_label(role, label)
            .accesskit_node()
            .toggled()
            .map(|t| t != egui::accesskit::Toggled::False)
    }

    /// Whether the switch with this label is on.
    ///
    /// # Panics
    /// When there is no switch, or more than one, with this label.
    pub fn switch_on(&self, label: &str) -> bool {
        self.harness
            .get_by_role_and_label(egui::accesskit::Role::CheckBox, label)
            .accesskit_node()
            .toggled()
            .is_some_and(|t| t != egui::accesskit::Toggled::False)
    }

    /// The accessibility role of the widget with this exact label.
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn role_of(&self, label: &str) -> egui::accesskit::Role {
        self.harness.get_by_label(label).accesskit_node().role()
    }

    /// Whether the widget with this exact label is disabled.
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn disabled(&self, label: &str) -> bool {
        self.harness
            .get_by_label(label)
            .accesskit_node()
            .is_disabled()
    }

    /// Whether at least one widget has this label and every one of them is disabled.
    pub fn all_disabled(&self, label: &str) -> bool {
        let nodes = self.harness.query_all_by_label(label).collect::<Vec<_>>();
        !nodes.is_empty() && nodes.iter().all(|n| n.accesskit_node().is_disabled())
    }

    /// The column the screen was given and the space its content took, in the last frame.
    pub fn screen_probe(&self) -> Option<(egui::Rect, egui::Rect)> {
        dc_app::testing::screen_probe(&self.harness.ctx)
    }

    /// The id the screen's widgets hang from, in the last frame.
    pub fn screen_id(&self) -> Option<egui::Id> {
        dc_app::testing::screen_id(&self.harness.ctx)
    }

    /// Makes the screen of the next frame return `intent`, and draws it.
    pub fn inject_intent(&mut self, intent: dc_app::screens::Intent) {
        dc_app::testing::inject_intent(&self.harness.ctx, intent);
        self.settle_spinning();
    }

    /// Whether some widget's label contains this text.
    pub fn has(&self, text: &str) -> bool {
        self.harness
            .query_all_by_label_contains(text)
            .next()
            .is_some()
    }

    /// Scrolls the content by `points`, with the pointer over it.
    pub fn scroll(&mut self, points: f32) {
        self.scroll_at(egui::pos2(700.0, 400.0), points);
    }

    /// Scrolls what is at `at` by `points`.
    #[expect(
        clippy::float_arithmetic,
        reason = "a scroll distance in points, as egui takes it"
    )]
    pub fn scroll_at(&mut self, at: egui::Pos2, points: f32) {
        self.harness.hover_at(at);
        self.harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -points),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        // A long scroll animates over many frames.
        self.harness.state_mut().core_mut().tick();
        self.harness.run_steps(60);
        // The pointer is not part of the page (it would show in a snapshot).
        self.harness.remove_cursor();
        // A page can be scrolled while something on it waits (a disconnect's spinner).
        self.settle_spinning();
    }

    /// Goes to a page of the XM4 or the app.
    ///
    /// # Panics
    /// When the XM4 is not listed yet.
    pub fn show(&mut self, screen: Screen) {
        let id = self.device().id;
        let route = match screen {
            Screen::Home => Route::Home,
            Screen::Device => Route::Device(id),
            Screen::Sub(page) => Route::Sub(id, page),
            Screen::Settings => Route::Settings,
        };
        self.harness.state_mut().core_mut().go(route);
        self.settle_spinning();
    }

    /// The XM4's snapshot as the app shows it.
    ///
    /// # Panics
    /// When no device is listed.
    #[expect(
        clippy::expect_used,
        reason = "test support: the replayed session has one device"
    )]
    pub fn device(&self) -> &DeviceSnapshot {
        self.harness
            .state()
            .core()
            .devices()
            .first()
            .expect("the session lists the XM4")
    }

    /// The rig's time.
    pub fn now(&self) -> Timestamp {
        self.clock.now()
    }

    /// Checks the frame against the stored snapshot of the state `id` (`tests/snapshots/<id>.png`).
    ///
    /// # Panics
    /// When the frame differs from the snapshot.
    #[cfg(feature = "snapshots")]
    pub fn snapshot(&mut self, id: &str) {
        // The pointer of the click that built the state is not part of the page.
        self.harness.remove_cursor();
        // A pending segment's spinner turns with the frame clock, 0.25 s a frame, so the picture
        // would depend on how many frames ran, and a loaded machine runs more. The clock is frozen
        // at the time the committed pictures were taken at (the frame clock read 7.0167 s).
        dc_app::testing::freeze_spinner(&self.harness.ctx, SNAPSHOT_SPINNER_SECONDS);
        // The skeletons' sweep is frozen the same way (the mock's `#skt`).
        dc_app::testing::freeze_skeleton(&self.harness.ctx, SNAPSHOT_SKELETON_SECONDS);
        self.settle_spinning();
        self.harness.snapshot(id);
    }

    /// As [`Rig::snapshot`], against `<dir>/<name>.png` instead of `tests/snapshots/` (the
    /// comparison pairs of `design/compare`).
    ///
    /// # Panics
    /// When the frame differs from the stored image.
    #[cfg(feature = "snapshots")]
    pub fn snapshot_in(&mut self, dir: &std::path::Path, name: &str) {
        self.harness.remove_cursor();
        // As in `snapshot`: a pending segment's spinner must not depend on how many frames ran.
        dc_app::testing::freeze_spinner(&self.harness.ctx, SNAPSHOT_SPINNER_SECONDS);
        dc_app::testing::freeze_skeleton(&self.harness.ctx, SNAPSHOT_SKELETON_SECONDS);
        self.settle_spinning();
        let options = egui_kittest::SnapshotOptions::new().output_path(dir);
        self.harness.snapshot_options(name, &options);
    }

    /// The first and last pixel row, in `y`, that have a pixel in `x` whose three colour channels
    /// are all above `above` (light ink on a dark ground), in a fresh render of the frame.
    ///
    /// # Panics
    /// When the frame cannot be rendered.
    #[cfg(feature = "snapshots")]
    #[expect(
        clippy::expect_used,
        reason = "test support: a frame that cannot be rendered must stop the test"
    )]
    pub fn ink_rows(
        &mut self,
        x: std::ops::Range<u32>,
        y: std::ops::Range<u32>,
        above: u8,
    ) -> Option<(u32, u32)> {
        self.harness.remove_cursor();
        self.settle_spinning();
        let frame = self.harness.render().expect("the frame renders");
        let mut rows = y.filter(|&row| {
            x.clone()
                .any(|col| frame.get_pixel(col, row).0[..3].iter().all(|&c| c > above))
        });
        let first = rows.next()?;
        Some((first, rows.next_back().unwrap_or(first)))
    }

    /// The first pixel column, in `x`, that has a pixel in `y` whose three colour channels are all
    /// above `above`, in a fresh render of the frame.
    ///
    /// # Panics
    /// When the frame cannot be rendered.
    #[cfg(feature = "snapshots")]
    #[expect(
        clippy::expect_used,
        reason = "test support: a frame that cannot be rendered must stop the test"
    )]
    pub fn first_ink_column(
        &mut self,
        x: std::ops::Range<u32>,
        y: std::ops::Range<u32>,
        above: u8,
    ) -> Option<u32> {
        self.harness.remove_cursor();
        self.settle_spinning();
        let frame = self.harness.render().expect("the frame renders");
        x.into_iter().find(|&col| {
            y.clone()
                .any(|row| frame.get_pixel(col, row).0[..3].iter().all(|&c| c > above))
        })
    }

    /// The colour (red, green, blue) of each pixel asked for, in a fresh render of the frame.
    ///
    /// # Panics
    /// When the frame cannot be rendered.
    #[cfg(feature = "snapshots")]
    #[expect(
        clippy::expect_used,
        reason = "test support: a frame that cannot be rendered must stop the test"
    )]
    pub fn pixels(&mut self, at: &[(u32, u32)]) -> Vec<[u8; 3]> {
        self.harness.remove_cursor();
        self.settle_spinning();
        let frame = self.harness.render().expect("the frame renders");
        at.iter()
            .map(|&(x, y)| {
                let [r, g, b, _] = frame.get_pixel(x, y).0;
                [r, g, b]
            })
            .collect()
    }

    /// The results of the snapshots checked so far, to be merged with those of the other rigs
    /// of a test (`egui_kittest` wants every result of a test handled together).
    #[cfg(feature = "snapshots")]
    pub fn take_snapshot_results(&mut self) -> egui_kittest::SnapshotResults {
        self.harness.take_snapshot_results()
    }

    /// Draws frames until the app is idle.
    ///
    /// # Panics
    /// When the frames never stop: a page that asks for another frame after every frame is a bug
    /// (rule D9). A page with a spinner does that on purpose: see [`Rig::settle_spinning`].
    fn settle(&mut self) {
        self.harness.state_mut().core_mut().tick();
        if self.harness.try_run().is_ok() || self.a_worker_is_awaited() {
            return;
        }
        // The worker may have answered during these frames: then the page must rest now.
        if let Err(error) = self.harness.try_run() {
            // Frames that go on are the wait, not a page that never rests.
            assert!(
                self.a_worker_is_awaited(),
                "the page never settled (rule D9): {error}"
            );
        }
    }

    /// As [`Rig::settle`], for a step that can leave a write pending: a pending segment's spinner
    /// asks for a frame after every frame, so frames that never stop are accepted while one is on
    /// screen, and only then.
    ///
    /// The answer can come from its worker thread during these frames: then the spinner asked for them
    /// and is gone after them. The page must then rest without it, so it is run once more.
    ///
    /// # Panics
    /// When the frames never stop and no write is pending.
    fn settle_spinning(&mut self) {
        self.harness.state_mut().core_mut().tick();
        if self.harness.try_run().is_ok() || self.may_go_on() {
            return;
        }
        if let Err(error) = self.harness.try_run() {
            assert!(
                self.may_go_on(),
                "the page never settled and shows no spinner (rule D9): {error}"
            );
        }
    }

    /// Whether frames that go on are a wait that ends, not a page that never rests.
    fn may_go_on(&self) -> bool {
        self.a_spinner_is_shown() || self.a_worker_is_awaited()
    }

    /// Whether the app looks every 100 ms for the answer of a real worker thread: the Bluetooth
    /// hand-off, or the file with the old sound of the headphones.
    fn a_worker_is_awaited(&self) -> bool {
        let core = self.harness.state().core();
        core.bluetooth_settings_waiting() || core.sound_preset_file_busy()
    }

    /// Whether a write or a disconnect is pending: what waits for the device or the OS draws a
    /// spinner.
    fn a_spinner_is_shown(&self) -> bool {
        // A skeleton that sweeps asks for a frame about 16 ms later; egui takes the frame step
        // off that wait, so under the harness's 0.25 s step it is a frame after every frame.
        if dc_app::testing::skeletons_painted(&self.harness.ctx) > 0 {
            return true;
        }
        if dc_app::testing::spinner_drawn(&self.harness.ctx) {
            return true;
        }
        let core = self.harness.state().core();
        if core.headsets.waiting() || core.input_devices.waiting() {
            return true;
        }
        // "Check my device" turns while its check runs.
        if core.checks.stage() == dc_app::checks::Stage::Running {
            return true;
        }
        // The Microphone page's "Waiting for the sound system to confirm…" turns while a change
        // waits.
        if core.mic_write_pending() {
            return true;
        }
        // Settings' "Waiting for your desktop…" turns while its shortcuts window is open.
        if matches!(
            core.keys_view(),
            dc_app::desktop::shortcuts::KeysView::Desktop { waiting: true, .. }
        ) {
            return true;
        }
        // The Connection page's "Waiting for the sound system to switch to …" turns while a
        // codec switch waits.
        if core.codec_write_pending() {
            return true;
        }
        // The Sound presets page's line turns while a change runs, also between its requests.
        if core.sound_preset_running() {
            return true;
        }
        // The Sound correction page's "Waiting for PipeWire…" turns while a change waits.
        if core.soundfix_write_pending() {
            return true;
        }
        // Settings' "Waiting for the system to confirm…" turns while open at login waits.
        if matches!(
            core.desktop_rows().1,
            dc_app::desktop::LoginRow::Switch { waiting: true, .. }
        ) {
            return true;
        }
        core.devices().iter().any(|d| {
            core.write_pending(d.id)
                // The Disconnect row's "Disconnecting…" turns while the OS has not answered.
                || core.link_request(d.id) == Some(dc_app::link_requests::LinkRequest::Disconnecting)
                // The find row's "Starting…" and "Stopping…" turn while the earbuds have not answered.
                || matches!(
                    core.find_ring(d.id),
                    Some(dc_app::finds::Ring::Starting | dc_app::finds::Ring::Stopping(_))
                )
                || matches!(
                    &d.listening,
                    Reading::Value {
                        value: WriteState::Pending { .. },
                        ..
                    }
                )
        })
    }

    /// Waits (in real time, with the runtime not running) until the boot thread has started the
    /// manager.
    #[expect(
        clippy::panic,
        reason = "test support: a boot that never finishes must stop the test"
    )]
    fn wait_for_boot(&mut self) {
        let started = Instant::now();
        loop {
            let core = self.harness.state_mut().core_mut();
            core.tick();
            if let Some(error) = core.boot_error() {
                panic!("the manager did not start: {error}");
            }
            if !core.booting() {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the boot thread did not answer"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Seconds since midnight of `hh:mm:ss`.
#[expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test support: a time that does not parse must stop the test; seconds of one day"
)]
fn seconds_of_day(hh_mm_ss: &str) -> i64 {
    let mut parts = hh_mm_ss.split(':').map(|p| p.parse::<i64>().unwrap());
    let (h, m, s) = (
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
    );
    h * 3600 + m * 60 + s
}

/// The state ids of `docs/m2-mock-checklist.md`'s covering set, built from its rules (the
/// checklist's own rows are checked against this list by `the_rig_knows_exactly_the_checklists_states`).
pub fn all_state_ids() -> Vec<String> {
    let mut ids = Vec::new();
    for theme in ["dark", "light"] {
        for screen in [
            "home",
            "headphones",
            "headphones-scrolled",
            "sound",
            "controls",
            "battery",
            "about",
            "forget",
            "settings",
        ] {
            ids.push(format!("{screen}.{theme}"));
        }
        for variant in [
            "snapshot",
            "stale",
            "reconnecting",
            "batt-unknown",
            "batt-charging",
            "batt-low",
            "pending",
            "failed",
            "ambient",
            "off",
            "voice-pending",
        ] {
            ids.push(format!("headphones.{theme}.{variant}"));
        }
        for variant in ["stale", "reconnecting", "batt-low", "failed"] {
            ids.push(format!("home.{theme}.{variant}"));
        }
        ids.push(format!("sound.{theme}.stale"));
        ids.push(format!("about.{theme}.earlier"));
    }
    ids
}

// ---- Pages drawn on a bare context (G41) ----

/// What one frame of a page painted on a bare context: its texts, and the fills of its rectangles.
pub struct Painted {
    /// Every text, in paint order (a banner is one text: its bold lead, a space, the rest).
    pub texts: Vec<String>,
    /// The format (font, weight, colour) of each text's non-empty runs, in the order of
    /// [`Painted::texts`].
    pub fonts: Vec<Vec<egui::TextFormat>>,
    /// The fill of every rectangle.
    pub fills: Vec<egui::Color32>,
    /// The palette the page was drawn with.
    pub pal: dc_app::theme::tokens::Palette,
    /// The accessible label of every widget of the frame.
    pub labels: Vec<String>,
    /// How many skeleton blocks the frame painted.
    pub skeletons: u32,
    /// Whether the frame asked for another one (a repaint request of any delay).
    pub repaint_requested: bool,
}

impl Painted {
    /// Whether some text equals `want`.
    pub fn has(&self, want: &str) -> bool {
        self.texts.iter().any(|t| t == want)
    }

    /// The formats of the runs of the text equal to `want`, if it was painted.
    pub fn fonts_of(&self, want: &str) -> Option<&[egui::TextFormat]> {
        self.texts
            .iter()
            .position(|t| t == want)
            .and_then(|i| self.fonts.get(i))
            .map(Vec::as_slice)
    }

    /// Whether a `.banner.warn` is on the page: a rectangle with its fill
    /// (design/mock/index.html:248, the orange tint over the surface).
    pub fn has_warn_banner(&self) -> bool {
        let fill = dc_app::theme::color::mix(
            self.pal.orange,
            12,
            dc_app::theme::color::Mix::Color(self.pal.surface),
        );
        self.fills.contains(&fill)
    }
}

/// The formats of each text's runs.
type Fonts = Vec<Vec<egui::TextFormat>>;
/// Collects every text, its run formats and every rectangle fill of `shape`.
fn walk(
    shape: &egui::Shape,
    texts: &mut Vec<String>,
    fonts: &mut Fonts,
    fills: &mut Vec<egui::Color32>,
) {
    match shape {
        egui::Shape::Vec(inner) => inner.iter().for_each(|s| walk(s, texts, fonts, fills)),
        egui::Shape::Text(t) => {
            texts.push(t.galley.text().to_owned());
            fonts.push(
                t.galley
                    .job
                    .sections
                    .iter()
                    .filter(|sec| !sec.byte_range.is_empty())
                    .map(|sec| sec.format.clone())
                    .collect(),
            );
        }
        egui::Shape::Rect(r) => fills.push(r.fill),
        egui::Shape::Noop
        | egui::Shape::Circle(_)
        | egui::Shape::Ellipse(_)
        | egui::Shape::LineSegment { .. }
        | egui::Shape::Path(_)
        | egui::Shape::Mesh(_)
        | egui::Shape::QuadraticBezier(_)
        | egui::Shape::CubicBezier(_)
        | egui::Shape::Callback(_) => {}
    }
}

/// Draws one frame of `draw` on a bare context at 700 x 1200 points, in `theme`, and returns what
/// it painted. A new helper: it does not touch the rig's own `painted_texts`.
pub fn painted_screen(
    theme: ThemeMode,
    mut draw: impl FnMut(&mut egui::Ui, &mut dc_app::paint::svg::Svgs, &dc_app::theme::tokens::Palette),
) -> Painted {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    dc_app::theme::fonts::install(&ctx);
    let pal = dc_app::theme::tokens::palette(theme, dc_app::theme::tokens::Material::Solid);
    let mut svgs = dc_app::paint::svg::Svgs::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(700.0, 1200.0),
        )),
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input.clone(), |ui| {
        draw(ui, &mut svgs, &pal);
        // What the app does once a frame, after its screens.
        dc_app::paint::skeleton::end_frame(ui.ctx());
    });
    output.textures_delta.clear();
    let skeletons = dc_app::testing::skeletons_painted(&ctx);
    // egui asks for frames of its own while it settles (fonts, the first layout); frames a
    // second apart show only what the page itself asks for.
    let mut repaint_requested = false;
    for step in 1..=6 {
        let mut next = input.clone();
        next.time = Some(f64::from(step));
        let later = ctx.run_ui(next, |ui| {
            draw(ui, &mut svgs, &pal);
            dc_app::paint::skeleton::end_frame(ui.ctx());
        });
        repaint_requested = later
            .viewport_output
            .values()
            .any(|v| v.repaint_delay != std::time::Duration::MAX);
    }
    let (mut texts, mut fonts, mut fills) = (Vec::new(), Vec::new(), Vec::new());
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut texts, &mut fonts, &mut fills);
    }
    let labels = output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter())
        .filter_map(|(_, node)| node.label().or_else(|| node.value()).map(str::to_owned))
        .collect();
    Painted {
        texts,
        fonts,
        fills,
        pal,
        labels,
        skeletons,
        repaint_requested,
    }
}

impl Rig {
    /// What one frame of the sub `page` painted on a bare context, for `device` (a rig's device,
    /// changed), in the dark theme. A new helper: it does not touch the rig's own `painted_texts`.
    pub fn painted_page(&self, device: &DeviceSnapshot, page: SubPage) -> Painted {
        painted_screen(ThemeMode::Dark, |ui, svgs, pal| {
            dc_app::screens::sub::show(ui, self.core(), device, page, svgs, pal);
        })
    }
}

/// `now` less `minutes` minutes.
fn before(now: Timestamp, minutes: i64) -> Timestamp {
    Timestamp::from_millis(
        now.as_millis()
            .saturating_sub(minutes.saturating_mul(60_000)),
    )
}

/// `base` as a snapshot whose drawn readings come from different drops, and whose readings no Sony
/// page but Connection draws (`paired_hosts`, `voice_notifications`) are newer than all of them. Every value is stale. The
/// times, before `now`: batteries, listening mode and firmware 32 min (14:00 at the rig's 14:32),
/// equalizer 27 (14:05), DSEE 22 (14:10), auto power off 17 (14:15), pause when taken off 14
/// (14:18; the Controls page draws it with Speak-to-Chat, so its banner still names the newer
/// 14:20), Speak-to-Chat 12 (14:20), the undrawn readings 3 (14:29).
pub fn mixed_drops(base: &DeviceSnapshot, now: Timestamp) -> DeviceSnapshot {
    fn stale<T>(reading: &mut Reading<T>, now: Timestamp, minutes: i64) {
        if let Reading::Value { freshness, .. } = reading {
            *freshness = dc_core::Freshness::Stale {
                since: before(now, minutes),
            };
        }
    }
    let mut d = base.clone();
    for part in &mut d.battery {
        stale(&mut part.reading, now, 32);
    }
    stale(&mut d.listening, now, 32);
    stale(&mut d.firmware, now, 32);
    stale(&mut d.equalizer, now, 27);
    stale(&mut d.dsee, now, 22);
    stale(&mut d.auto_power_off, now, 17);
    stale(&mut d.speak_to_chat, now, 12);
    d.paired_hosts = Reading::Value {
        value: Vec::new(),
        freshness: dc_core::Freshness::Stale {
            since: before(now, 3),
        },
    };
    d.pause_when_taken_off = Reading::Value {
        value: WriteState::Confirmed(true),
        freshness: dc_core::Freshness::Stale {
            since: before(now, 14),
        },
    };
    d.voice_notifications = Reading::Value {
        value: WriteState::Confirmed(true),
        freshness: dc_core::Freshness::Stale {
            since: before(now, 3),
        },
    };
    d
}

/// Checks the frame of `draw` in both themes against `tests/snapshots/<name>_<theme>.png`, on a
/// bare `Harness::new_ui`-style harness (the replay rig cannot hold some links).
#[cfg(feature = "snapshots")]
pub fn snapshot_screen(
    name: &str,
    height: f32,
    draw: impl Fn(&mut egui::Ui, &mut dc_app::paint::svg::Svgs, &dc_app::theme::tokens::Palette),
) {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let pal = dc_app::theme::tokens::palette(mode, dc_app::theme::tokens::Material::Solid);
        let mut svgs = dc_app::paint::svg::Svgs::default();
        let mut h = Harness::builder()
            .with_size(egui::vec2(700.0, height))
            .with_pixels_per_point(1.0)
            .wgpu()
            .build_ui(|ui| {
                // The whole frame, not just the panel inside its margin.
                ui.ctx()
                    .layer_painter(egui::LayerId::background())
                    .rect_filled(
                        ui.ctx().content_rect(),
                        egui::CornerRadius::ZERO,
                        pal.window,
                    );
                draw(ui, &mut svgs, &pal);
            });
        dc_app::theme::fonts::install(&h.ctx);
        h.run();
        h.snapshot(format!("{name}_{theme}"));
        results.extend_harness(&mut h);
    }
}
