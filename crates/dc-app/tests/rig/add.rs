//! The rig of the Add a device tests: the app on a scripted radio (`dc_api::testing::FakeRadio`),
//! on the same paused clock and window as the rest of the rig.
//!
//! Provenance: the radio scripts are ours (a scripted radio is not a device); the names, classes
//! and codes are the mock's (`design/mock/index.html:1099-1113`, commit ad7aa27: `TARGETS`, and
//! the codes 482 915 and 519 047 of `addDialog`, :1203-1212). No expected value is copied from
//! the app's own output.
//!
//! The Add page draws a spinner while it scans or pairs, so [`Rig::settle_spinning`] (which accepts
//! one only for a pending write) does not serve it: the drivers here accept frames that never
//! stop only on a page that shows a spinner, and name which pages those are.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_api::testing::{
    self, AdapterState, BtAddr, Expect, FakeRadio, GALAXY_MEP_UUID, Nearby, PairError, PairScript,
    PairStep, PairedDevice, RadioScript, SONY_V2_UUID, SPP_UUID, ScanEvent,
};
use dc_api::{CodeKind, ManagerConfig, Prompt, Repaint};
use dc_app::DcApp;
use dc_app::add::AddIntent;
use dc_app::boot::{Boot, REPLAY_ID_KEY, Source};
use dc_app::core::AppCore;
use dc_app::route::Route;
use dc_app::screens::Intent;
use dc_app::view::add::{AddView, add_view};
use dc_core::{Clock, DeviceId, Timestamp};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, HarnessBuilder};
use tokio::runtime::Builder;

use super::{Rig, SIZE, START, STEP_MS, ThemeMode, UnknownState, epoch_ms, system_theme};

/// A scan step far in the future, so a script's scan channel stays open for the whole test.
const HOLD: u64 = 3_000_000_000;
/// The class of a classic device that is not for audio (major class 1, computer). A device with no
/// class at all is one heard over Bluetooth LE only.
const COMPUTER: Option<u32> = Some(0x0000_010C);
/// The class of an audio/video device (Class of Device, major class 4).
const AUDIO_VIDEO: Option<u32> = Some(0x0024_0404);

/// The scanned devices of the mock's `TARGETS` (design/mock/index.html:1109-1113).
pub mod names {
    /// `TARGETS.gbp`.
    pub const GBP: &str = "Galaxy Buds Pro";
    /// `TARGETS.xm5`.
    pub const XM5: &str = "WH-1000XM5";
    /// `TARGETS.buds2`.
    pub const BUDS2: &str = "Galaxy Buds2";
    /// `TARGETS.audio`.
    pub const SPEAKER: &str = "Speaker 3C";
    /// `TARGETS.tv`.
    pub const TV: &str = "Living room TV";
}
use names::{BUDS2, GBP, SPEAKER, TV, XM5};

/// The address of a scanned device.
pub fn addr_of(name: &str) -> BtAddr {
    let n = match name {
        GBP => 1,
        XM5 => 2,
        BUDS2 => 3,
        SPEAKER => 4,
        _ => 5,
    };
    BtAddr([2, 0, 0, 0, 0, n])
}

fn nearby(name: &str, paired: bool) -> Nearby {
    let class = if name == TV { COMPUTER } else { AUDIO_VIDEO };
    Nearby {
        addr: addr_of(name),
        name: Some(name.to_owned()),
        class,
        uuids: Vec::new(),
        modalias: None,
        appearance: None,
        paired,
    }
}

fn galaxy_uuids() -> Vec<dc_api::testing::Uuid128> {
    vec![GALAXY_MEP_UUID, SPP_UUID]
}

/// A script that shows the five devices of the mock in its scan, none paired unless `paired_gbp`.
pub fn script(paired_gbp: bool, pairs: Vec<(&str, PairScript)>) -> RadioScript {
    let mut scan: Vec<(u64, ScanEvent)> = [GBP, XM5, BUDS2, SPEAKER, TV]
        .into_iter()
        .map(|n| (0, ScanEvent::Found(nearby(n, n == GBP && paired_gbp))))
        .collect();
    scan.push((HOLD, ScanEvent::Stopped));
    RadioScript {
        adapter: Vec::new(),
        scan,
        pairs: pairs.into_iter().map(|(n, p)| (addr_of(n), p)).collect(),
        paired: if paired_gbp {
            vec![PairedDevice {
                addr: addr_of(GBP),
                name: Some(GBP.to_owned()),
                modalias: None,
                uuids: galaxy_uuids(),
                connected: false,
                identity_known: true,
            }]
        } else {
            Vec::new()
        },
    }
}

/// As [`script`] with no pairing scripted, and the Galaxy Buds Pro going out of range `ms` after
/// the scan began.
pub fn script_gbp_leaves(ms: u64) -> RadioScript {
    let mut s = script(false, Vec::new());
    let stopped = s.scan.len().saturating_sub(1);
    s.scan.insert(stopped, (ms, ScanEvent::Gone(addr_of(GBP))));
    s
}

/// The scene `scan-le` of the mock: the mock's devices, an earbud and a mouse heard over Bluetooth
/// LE only, four nameless devices, and two paired devices that are not in the scan.
pub fn script_low_energy() -> RadioScript {
    let mut s = script(false, Vec::new());
    let stopped = s.scan.len().saturating_sub(1);
    // The Appearance: 0x0941 an earbud, 0x03C2 a mouse (Bluetooth Assigned Numbers).
    let heard = [
        (10, Some("Buds Air"), Some(0x0941)),
        (11, Some("Travel Mouse"), Some(0x03C2)),
        (12, None, None),
        (13, None, None),
        (14, None, None),
        (15, None, None),
    ];
    for (n, name, appearance) in heard {
        let device = Nearby {
            addr: BtAddr([2, 0, 0, 0, 0, n]),
            name: name.map(str::to_owned),
            class: None,
            uuids: Vec::new(),
            modalias: None,
            appearance,
            paired: false,
        };
        s.scan.insert(stopped, (0, ScanEvent::Found(device)));
    }
    s.paired = [(20, "Clip Mic", true), (21, "Car Kit", false)]
        .into_iter()
        .map(|(n, name, connected)| PairedDevice {
            addr: BtAddr([2, 0, 0, 0, 0, n]),
            name: Some(name.to_owned()),
            modalias: None,
            uuids: vec![SPP_UUID],
            connected,
            identity_known: true,
        })
        .collect();
    s
}

/// A scan that finds nothing.
pub fn empty_script() -> RadioScript {
    RadioScript {
        adapter: Vec::new(),
        scan: vec![(HOLD, ScanEvent::Stopped)],
        pairs: Vec::new(),
        paired: Vec::new(),
    }
}

/// A scan that finds only the living-room TV: a device the audio filter hides.
pub fn script_tv_only() -> RadioScript {
    RadioScript {
        adapter: Vec::new(),
        scan: vec![
            (0, ScanEvent::Found(nearby(TV, false))),
            (HOLD, ScanEvent::Stopped),
        ],
        pairs: Vec::new(),
        paired: Vec::new(),
    }
}

/// A scan that reports the Galaxy Buds Pro, then ends 5 s later (its event channel closes).
pub fn script_scan_ends() -> RadioScript {
    RadioScript {
        adapter: vec![(0, AdapterState::Ready)],
        scan: vec![
            (0, ScanEvent::Found(nearby(GBP, false))),
            (5_000, ScanEvent::Changed(nearby(GBP, false))),
        ],
        pairs: Vec::new(),
        paired: Vec::new(),
    }
}

/// A script whose adapter is in `state` from the start.
pub fn adapter_script(state: AdapterState) -> RadioScript {
    RadioScript {
        adapter: vec![(0, state)],
        scan: vec![(HOLD, ScanEvent::Stopped)],
        pairs: Vec::new(),
        paired: Vec::new(),
    }
}

/// A pairing that bonds, trusts, connects, and resolves its services, with `uuids` set first.
pub fn pairs_and_resolves(uuids: Vec<dc_api::testing::Uuid128>) -> PairScript {
    PairScript {
        steps: vec![
            (0, PairStep::Uuids(uuids)),
            (0, PairStep::Bond),
            (0, PairStep::Trust(true)),
            (0, PairStep::Connect(Some(0))),
            (0, PairStep::ServicesResolved),
        ],
    }
}

/// A Galaxy Buds Pro that pairs and is recognised.
pub fn galaxy_pairs() -> PairScript {
    pairs_and_resolves(galaxy_uuids())
}

/// A WH-1000XM5 that pairs and is recognised: the Sony v2 service UUID, then the model information
/// after `modalias_ms`. derived-upstream: BudsLink `deviceConfigs/WH-1000XM5.js` modaliasPrefix
/// 'v054Cp0DF0', commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
pub fn sony_pairs(modalias_ms: u64) -> PairScript {
    PairScript {
        steps: vec![
            (0, PairStep::Uuids(vec![SONY_V2_UUID])),
            (0, PairStep::Bond),
            (0, PairStep::Trust(true)),
            (0, PairStep::Connect(Some(0))),
            (0, PairStep::ServicesResolved),
            (
                modalias_ms,
                PairStep::Modalias("bluetooth:v054Cp0DF0d0C00".to_owned()),
            ),
        ],
    }
}

/// A pairing that bonds and connects but whose services never resolve: the model stays unknown.
pub fn pairs_unresolved() -> PairScript {
    PairScript {
        steps: vec![
            (0, PairStep::Bond),
            (0, PairStep::Trust(true)),
            (0, PairStep::Connect(Some(0))),
        ],
    }
}

/// A pairing that bonds and connects, resolves its services, and has no model UUID.
pub fn pairs_to_no_match() -> PairScript {
    PairScript {
        steps: vec![
            (0, PairStep::Bond),
            (0, PairStep::Trust(true)),
            (0, PairStep::Connect(Some(0))),
            (0, PairStep::ServicesResolved),
        ],
    }
}

/// A pairing that bonds, trusts and fails to connect: paired, not connected.
pub fn pairs_not_connected() -> PairScript {
    PairScript {
        steps: vec![
            (0, PairStep::Uuids(galaxy_uuids())),
            (0, PairStep::Bond),
            (0, PairStep::Trust(true)),
            (0, PairStep::Connect(None)),
        ],
    }
}

/// A pairing that waits `ms` before the bond (it is "in progress" until then).
pub fn pairs_after(ms: u64) -> PairScript {
    PairScript {
        steps: vec![(ms, PairStep::Bond)],
    }
}

/// A pairing that fails with `error` at once.
pub fn fails(error: PairError) -> PairScript {
    PairScript {
        steps: vec![(0, PairStep::Fail(error))],
    }
}

/// A pairing that asks to compare 482 915 (mock :1203) and goes on with `tail` on a yes.
pub fn compares(tail: PairScript) -> PairScript {
    let mut steps = vec![(
        0,
        PairStep::Prompt {
            prompt: Prompt::ConfirmNumber { passkey: 482_915 },
            expect: Expect::Yes,
        },
    )];
    steps.extend(tail.steps);
    PairScript { steps }
}

/// A pairing that asks for a code, wants `code`, and goes on with `tail`.
pub fn asks_for(code: &str, tail: PairScript) -> PairScript {
    let mut steps = vec![(
        0,
        PairStep::Prompt {
            prompt: Prompt::EnterCode {
                kind: CodeKind::Passkey,
            },
            expect: Expect::Code(code.to_owned()),
        },
    )];
    steps.extend(tail.steps);
    PairScript { steps }
}

/// A pairing that shows 519 047 (mock :1211) for the user to type on the device (closing after
/// 30 s), then goes on with `tail`.
pub fn shows_code(tail: PairScript) -> PairScript {
    let mut steps = vec![(
        0,
        PairStep::Prompt {
            prompt: Prompt::ShowCode {
                code: "519047".to_owned(),
                entered: None,
            },
            expect: Expect::Nothing,
        },
    )];
    steps.push((30_000, PairStep::PromptEnded));
    steps.extend(tail.steps);
    PairScript { steps }
}

/// Whether the page shows a spinner: it scans or pairs, or reads the device.
fn page_spins(view: &AddView) -> bool {
    match view {
        AddView::Scanning { .. }
        | AddView::ScanEmpty
        | AddView::Confirm { .. }
        | AddView::Pairing { .. }
        | AddView::Checking { .. } => true,
        AddView::Success { support, .. } => dc_app::view::add::has_controls(*support),
        AddView::BtOff
        | AddView::NoAdapter
        | AddView::BtUnavailable { .. }
        | AddView::NotOnThisPlatform
        | AddView::NotConnected { .. }
        | AddView::NoMatch { .. }
        | AddView::NotReported { .. }
        | AddView::Failed { .. } => false,
    }
}

impl Rig {
    /// The app on a scripted radio, in `theme`, with the radio's counters.
    pub fn with_radio_handle(script: RadioScript, theme: ThemeMode) -> (Rig, Arc<FakeRadio>) {
        let radio = testing::radio(script);
        let transport: testing::ReplayTransport = Arc::<FakeRadio>::clone(&radio);
        Rig::on_transport(radio, transport, theme)
    }

    /// As [`Rig::with_radio_handle`], through dc-api's `relay` with `opts`: the pairing events end
    /// right after `Bonded` with no `Done`, or the paired list hides a device.
    pub fn with_relay_handle(
        script: RadioScript,
        theme: ThemeMode,
        opts: testing::RelayOpts,
    ) -> (Rig, Arc<FakeRadio>) {
        let radio = testing::radio(script);
        let transport = testing::relay(&radio, opts);
        Rig::on_transport(radio, transport, theme)
    }

    /// The app on `transport`, which wraps `radio`.
    #[expect(
        clippy::unwrap_used,
        reason = "test support: a rig that cannot start must stop the test"
    )]
    fn on_transport(
        radio: Arc<FakeRadio>,
        transport: testing::ReplayTransport,
        theme: ThemeMode,
    ) -> (Rig, Arc<FakeRadio>) {
        let rt = Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap();
        let start = epoch_ms(START);
        let clock = Clock::fixed(Timestamp::from_millis(start));
        let midnight_ms = start.saturating_sub((14 * 3600 + 28 * 60) * 1000);
        let handle = rt.handle().clone();
        let app_clock = clock.clone();
        let builder: HarnessBuilder<DcApp> = Harness::<DcApp>::builder()
            .with_size(egui::vec2(SIZE.0, SIZE.1))
            .with_pixels_per_point(1.0)
            .with_theme(system_theme(theme));
        #[cfg(feature = "snapshots")]
        let builder = builder.wgpu();
        let harness = builder.build_eframe(move |cc| {
            dc_app::theme::fonts::install(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let repaint: Repaint = Arc::new(move || ctx.request_repaint());
            let manager_clock = app_clock.clone();
            let manager_repaint = Arc::clone(&repaint);
            let source = Source::Built(Box::new(move || {
                Ok(testing::start_on(
                    &handle,
                    transport,
                    manager_clock,
                    manager_repaint,
                    ManagerConfig::new(REPLAY_ID_KEY),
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
            probe: dc_api::testing::ForgetProbe::default(),
            written: Arc::new(Mutex::default()),
        };
        rig.wait_for_boot();
        (rig, radio)
    }

    /// As [`Rig::with_radio_handle`], without the radio's counters.
    pub fn with_radio(script: RadioScript, theme: ThemeMode) -> Rig {
        Rig::with_radio_handle(script, theme).0
    }

    /// Opens the Add a device page and lets the scan report.
    pub fn open_add(&mut self) {
        self.harness.state_mut().core_mut().go(Route::AddDevice);
        self.add_run_ms(300);
    }

    /// What the page says now.
    pub fn add_view(&self) -> AddView {
        add_view(&self.core().add)
    }

    /// The id of the scanned device called `name`.
    ///
    /// # Panics
    /// When the scan lists no such device.
    #[expect(
        clippy::panic,
        reason = "test support: a missing row must stop the test"
    )]
    pub fn scanned_id(&self, name: &str) -> DeviceId {
        self.core()
            .add
            .scan_view()
            .and_then(|v| v.rows.into_iter().find(|r| r.name.as_deref() == Some(name)))
            .map_or_else(|| panic!("the scan lists no device named {name}"), |r| r.id)
    }

    /// Moves the clock and the runtime on by `ms`, taking in what the flow publishes as it goes.
    ///
    /// # Panics
    /// When the frames never stop on a page with no spinner.
    #[expect(
        clippy::unwrap_used,
        clippy::arithmetic_side_effects,
        reason = "test support: a step is a few milliseconds; millisecond counters are bounded"
    )]
    pub fn add_run_ms(&mut self, ms: i64) {
        self.wait_for_boot();
        let target = self.clock.now().as_millis() + ms;
        while self.clock.now().as_millis() < target {
            let step = (target - self.clock.now().as_millis()).min(STEP_MS);
            self.clock.advance(step);
            let wait = Duration::from_millis(u64::try_from(step).unwrap());
            self.rt.block_on(async move {
                tokio::time::sleep(wait).await;
                for _ in 0..32 {
                    tokio::task::yield_now().await;
                }
            });
            self.harness.state_mut().core_mut().tick();
        }
        self.add_settle();
    }

    /// Draws frames until idle, or, on a page that shows a spinner, until it is clear that the
    /// only thing that keeps asking is the spinner.
    ///
    /// # Panics
    /// When the frames never stop on a page that has no spinner (rule D9).
    pub fn add_settle(&mut self) {
        self.harness.state_mut().core_mut().tick();
        if let Err(error) = self.harness.try_run() {
            let view = add_view(&self.core().add);
            assert!(
                page_spins(&view),
                "the page never settled and shows no spinner (rule D9): {error}"
            );
            assert!(
                self.core().add.is_active(),
                "the page never settled and is not the Add page: {error}"
            );
        }
    }

    /// Clicks the widget with this exact label, then moves on 100 ms so what it asked of the
    /// radio runs.
    ///
    /// # Panics
    /// When no widget, or more than one, has this label.
    pub fn add_click(&mut self, label: &str) {
        let mut named = self
            .harness
            .query_all_by_label(label)
            .filter(|n| n.accesskit_node().role() != egui::accesskit::Role::Label)
            .collect::<Vec<_>>();
        if named.len() == 1 {
            if let Some(node) = named.pop() {
                node.click();
            }
        } else {
            self.harness.get_by_label(label).click();
        }
        self.add_run_ms(100);
    }

    /// Presses Escape and moves on 100 ms.
    pub fn add_escape(&mut self) {
        self.harness.key_press(egui::Key::Escape);
        self.add_run_ms(100);
    }

    /// Types `text` into the code field, then draws.
    pub fn add_type(&mut self, text: &str) {
        let field = self.harness.get_by_label("Code");
        field.click();
        field.type_text(text);
        self.add_settle();
    }

    /// Checks the frame against `tests/snapshots/<id>.png`.
    ///
    /// # Panics
    /// When the frame differs from the stored picture.
    #[cfg(feature = "snapshots")]
    pub fn add_snapshot(&mut self, id: &str) {
        self.harness.remove_cursor();
        dc_app::testing::freeze_spinner(&self.harness.ctx, super::SNAPSHOT_SPINNER_SECONDS);
        self.add_settle();
        self.harness.snapshot(id);
    }

    /// The state `id` of `docs/galaxy-mock-checklist.md`'s `add-` rows, on its radio.
    ///
    /// # Errors
    /// [`UnknownState`] when `id` is not one of [`Rig::all_add_state_ids`].
    pub fn add_state(id: &str) -> Result<(Rig, Arc<FakeRadio>), UnknownState> {
        let unknown = || UnknownState(id.to_owned());
        let rest = id.strip_prefix("add-").ok_or_else(unknown)?;
        let (state, theme) = rest.rsplit_once('.').ok_or_else(unknown)?;
        let theme = match theme {
            "dark" => ThemeMode::Dark,
            "light" => ThemeMode::Light,
            _ => return Err(unknown()),
        };
        let (script, plan) = plan_of(state).ok_or_else(unknown)?;
        let (mut rig, radio) = Rig::with_radio_handle(script, theme);
        rig.open_add();
        for step in plan {
            rig.run_step(step);
        }
        Ok((rig, radio))
    }

    fn run_step(&mut self, step: AddStep) {
        match step {
            AddStep::Click(label) => self.add_click(label),
            AddStep::Wait(ms) => self.add_run_ms(ms),
        }
    }

    /// Every `add-` id the rig builds: each state in dark and light.
    pub fn all_add_state_ids() -> Vec<String> {
        let mut ids = Vec::new();
        for theme in ["dark", "light"] {
            for state in STATES {
                ids.push(format!("add-{state}.{theme}"));
            }
        }
        ids
    }
}

/// One thing a state needs done after the page opened.
#[derive(Clone, Copy)]
enum AddStep {
    Click(&'static str),
    Wait(i64),
}

use AddStep::{Click, Wait};

/// The states of the checklist, in its order.
const STATES: [&str; 28] = [
    "scan",
    "scan-unpaired",
    "confirm-buds2",
    "confirm-xm5",
    "not-on-this-platform",
    "scan-all",
    "scan-le",
    "scan-empty",
    "bt-off",
    "no-adapter",
    "bt-unavailable",
    "confirm-galaxy",
    "confirm-audio",
    "pairing",
    "passkey-compare",
    "passkey-enter",
    "passkey-show",
    "success",
    "success-checking",
    "success-nomatch",
    "success-noinfo",
    "fail-mismatch",
    "fail-timeout",
    "fail-rejected",
    "fail-notmode-galaxy",
    "fail-notmode-xm5",
    "fail-notmode-other",
    "cancelled",
];

/// The script and the steps of a state (mock `ADD_STATES`, :1099, and `DEFAULT_TARGET`).
#[expect(
    clippy::too_many_lines,
    reason = "one table of the checklist's add states, as long as the checklist is"
)]
fn plan_of(state: &str) -> Option<(RadioScript, Vec<AddStep>)> {
    let pair_gbp = Click("Pair Galaxy Buds Pro");
    let pair_xm5 = Click("Pair WH-1000XM5");
    let pair_speaker = Click("Pair as audio Speaker 3C");
    let confirm = Click("Pair");
    let confirm_audio = Click("Pair as Audio");
    let plan = match state {
        "scan" => (script(true, Vec::new()), Vec::new()),
        "scan-unpaired" => (script(false, Vec::new()), Vec::new()),
        "scan-all" => (script(true, Vec::new()), vec![Click("Show all nearby")]),
        "scan-le" => (script_low_energy(), vec![Click("Show all nearby")]),
        "scan-empty" => (empty_script(), Vec::new()),
        "bt-off" => (adapter_script(AdapterState::PoweredOff), Vec::new()),
        "no-adapter" => (adapter_script(AdapterState::NoAdapter), Vec::new()),
        "bt-unavailable" => (
            adapter_script(AdapterState::ServiceUnavailable {
                error: "the Bluetooth service did not answer".to_owned(),
            }),
            Vec::new(),
        ),
        "not-on-this-platform" => (adapter_script(AdapterState::NotOnThisPlatform), Vec::new()),
        "confirm-galaxy" => (script(false, Vec::new()), vec![pair_gbp]),
        "confirm-xm5" => (script(false, Vec::new()), vec![pair_xm5]),
        "confirm-buds2" => (script(false, Vec::new()), vec![Click("Pair Galaxy Buds2")]),
        "confirm-audio" => (script(false, Vec::new()), vec![pair_speaker]),
        "pairing" => (
            script(false, vec![(GBP, pairs_after(30_000))]),
            vec![pair_gbp, confirm, Wait(1000)],
        ),
        "passkey-compare" => (
            script(false, vec![(XM5, compares(sony_pairs(0)))]),
            vec![pair_xm5, confirm, Wait(1000)],
        ),
        "passkey-enter" => (
            script(false, vec![(XM5, asks_for("0000", sony_pairs(0)))]),
            vec![pair_xm5, confirm, Wait(1000)],
        ),
        "passkey-show" => (
            script(false, vec![(SPEAKER, shows_code(pairs_to_no_match()))]),
            vec![pair_speaker, confirm_audio, Wait(1000)],
        ),
        "success" => (
            script(false, vec![(GBP, galaxy_pairs())]),
            vec![pair_gbp, confirm, Wait(1000)],
        ),
        "success-checking" => (
            script(false, vec![(XM5, pairs_unresolved())]),
            vec![pair_xm5, confirm, Wait(1000)],
        ),
        "success-nomatch" => (
            script(false, vec![(XM5, pairs_to_no_match())]),
            vec![pair_xm5, confirm, Wait(1000)],
        ),
        "success-noinfo" => (
            script(false, vec![(XM5, pairs_unresolved())]),
            vec![pair_xm5, confirm, Wait(16_000)],
        ),
        "fail-mismatch" => (
            script(false, vec![(XM5, compares(sony_pairs(0)))]),
            vec![
                pair_xm5,
                confirm,
                Wait(1000),
                Click("They don't match"),
                Wait(1000),
            ],
        ),
        "fail-timeout" => (
            script(false, vec![(GBP, pairs_after(100_000))]),
            vec![pair_gbp, confirm, Wait(61_000)],
        ),
        "fail-rejected" => (
            script(false, vec![(GBP, fails(PairError::Rejected))]),
            vec![pair_gbp, confirm, Wait(1000)],
        ),
        "fail-notmode-galaxy" => (
            script(false, vec![(GBP, fails(PairError::NotReached))]),
            vec![pair_gbp, confirm, Wait(1000)],
        ),
        "fail-notmode-xm5" => (
            script(false, vec![(XM5, fails(PairError::NotReached))]),
            vec![pair_xm5, confirm, Wait(1000)],
        ),
        "fail-notmode-other" => (
            script(false, vec![(SPEAKER, fails(PairError::NotReached))]),
            vec![pair_speaker, confirm_audio, Wait(1000)],
        ),
        "cancelled" => (
            script(false, vec![(GBP, pairs_after(30_000))]),
            vec![pair_gbp, confirm, Wait(1000), Click("Cancel"), Wait(1000)],
        ),
        _ => return None,
    };
    Some(plan)
}

/// What the Add page asks of the app for an intent, for a test that injects one.
pub fn add_intent(intent: AddIntent) -> Intent {
    Intent::Add(intent)
}

impl Rig {
    /// Whether the page shows this text, painted or as a widget label, as a part of a longer one.
    pub fn says(&self, text: &str) -> bool {
        self.has(text)
            || self
                .painted_texts()
                .iter()
                .any(|(t, _, _)| t.contains(text))
    }

    /// How many times the page paints exactly `text`, or labels a widget with exactly it.
    pub fn count_exactly(&self, text: &str) -> usize {
        let painted = self
            .painted_texts()
            .iter()
            .filter(|(t, _, _)| t == text)
            .count();
        let labelled = self
            .harness
            .query_all_by_label(text)
            .filter(|n| n.accesskit_node().role() != egui::accesskit::Role::Label)
            .count();
        painted.saturating_add(labelled)
    }

    /// Whether the page shows exactly `text`: the whole of a painted text, or a widget's label.
    pub fn says_exactly(&self, text: &str) -> bool {
        self.count_exactly(text) > 0
    }
}
