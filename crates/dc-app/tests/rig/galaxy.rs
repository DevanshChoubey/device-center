//! The Galaxy state ids of the rig (Galaxy Task 16). This file is the only place that knows how a
//! `galaxy-<page>.<theme>[.<variant>]` id of `docs/galaxy-mock-checklist.md` is built.
//!
//! Every plan loads a fixture of `tests/fixtures/galaxy_mock_*_derived.txt`
//! (`gen_galaxy.py`), at the mock's 14:32:00 unless the state is about a moment (a write waiting
//! is captured at 14:28:02, a given-up one at 14:28:07, a first read at 14:28:02).
//!
//! The clicks name controls the page tasks (4 to 8) draw. A click's label is a constant below so
//! that task can set it to the accessible name of its control; until then `Rig::state_before_ui`
//! builds the state up to the click. A slider cannot be dragged by a [`Step`]: the plans of
//! `amb-*` and `bal-*` stop at the page, and the page test drags the slider to its end (the
//! fixture's write is the one that drag makes: ambient level 3, balance 32).

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;

use super::{Plan, Rig, Screen, Step, ThemeMode, Variant};

/// The mock's "now".
const NOW: &str = "14:32:00";
/// The link drops, and the device goes away, one minute after the link opened: 14:29:00.
const DROP_MS: u64 = 60_000;
/// Long enough that the link does not come back during a test.
const BACKOFF_MS: u64 = 600_000;

/// Labels of the controls a write plan clicks. Tasks 4 to 8 set each to the accessible name of
/// the control they draw.
mod label {
    /// The Ambient Sound button of the Listening mode (mock `modesBlock`, :672-677).
    pub const AMBIENT: &str = "Ambient Sound";
    /// The Off button of the Listening mode.
    pub const OFF: &str = "Off";
    /// The Level 0 segment of the noise-cancelling level (mock :1050).
    pub const ANC_LEVEL_0: &str = "Level 0";
    /// The Voice detection switch (mock :1079).
    pub const DETECT: &str = "Voice detection";
    /// The 15 s segment of the voice detection wait.
    pub const TMO_15: &str = "15 s";
    /// The Custom ambient sound switch.
    pub const CUSTOM: &str = "Custom ambient sound";
    /// The Sidetone switch.
    pub const SIDETONE: &str = "Sidetone";
    /// The "Other (left action)" option of the left earbud's touch and hold.
    pub const TOUCH_LEFT_OTHER: &str = "Other (left action)";
    /// The Off chip of the left earbud's noise control cycle.
    pub const CYCLE_LEFT_OFF: &str = "Left earbud: Off";
    /// The Noise Cancelling chip of the right earbud's noise control cycle: the only mode that
    /// earbud has in the `cycle-refused` fixture.
    pub const CYCLE_RIGHT_ANC: &str = "Right earbud: Noise Cancelling";
    /// The touchpad lock switch.
    pub const LOCK: &str = "Lock the touchpad";
    /// The Adaptive button of the Listening mode (mock `gxView`, G127).
    pub const ADAPTIVE: &str = "Adaptive";
    /// The Bass boost preset (mock `gxEq`, G130).
    pub const EQ_BASS: &str = "Bass boost";
    /// The low latency switch (mock `gxLatency`, G128).
    pub const LATENCY: &str = "Low latency";
    /// The forget row.
    pub const FORGET: &str = "Forget This Device\u{2026}";
    /// The find my earbuds row (mock `gxFindRow`, G129), its dialog's button and its Stop.
    pub const FIND: &str = "Find My Buds\u{2026}";
    pub const PLAY: &str = "Play Sound";
    pub const STOP: &str = "Stop the sound on Galaxy Buds Pro";
}

/// The ids that cannot be built from a replay yet, as (page, variant): `unread` is a device that
/// was never connected on this run, and a replayed device is always connected (the Galaxy Task 16
/// row of `docs/interface-requests.md`, pending). Remove this list when that request lands.
/// `Rig::state` fails for these ids; `Rig::state_before_ui` builds the nearest session.
const PENDING_REQUEST: [(&str, &str); 2] = [("device", "unread"), ("home", "unread")];

/// The label of the step that stops `Rig::state` for an id of [`PENDING_REQUEST`]: a click on
/// it fails, and the failure names the request.
const PENDING_REQUEST_STEP: &str = "interface request pending: this state needs a replayed device that was never connected (docs/interface-requests.md, Galaxy Task 16)";

/// The pages of the checklist, with the variants each draws (the checklist's rows, one per theme).
const IDS: [(&str, &[&str]); 7] = [
    (
        "device",
        &[
            "",
            "snapshot",
            "stale",
            "reconnecting",
            "unread",
            "connecting",
            "busy",
            "one-case",
            "both-closed",
            "bud-off",
            "case-nr",
            "low-bud",
            "firmware",
            "noreply",
            "noreply2",
            "unrec",
            "invalid",
            "ambient",
            "off",
            "mode-pending",
            "mode-failed",
            "anc-pending",
            "anc-failed",
            "amb-pending",
            "amb-failed",
            "nofw",
            "forget",
            "idle",
            "first-read",
            "find",
            "find-confirm",
            "find-sent",
            "find-stopping",
            "find-unconfirmed",
            "find-put-in",
            "find-lost",
            "adaptive",
            "adaptive-on",
            "adaptive-pending",
            "adaptive-failed",
            "adaptive-stale",
            "adaptive-model",
            "adaptive-unconf",
            "adaptive-unconf-on",
        ],
    ),
    (
        "home",
        &[
            "",
            "busy",
            "stale",
            "low-bud",
            "failed",
            "unrec",
            "noreply2",
            "connecting",
            "unread",
        ],
    ),
    (
        "noise",
        &[
            "",
            "firmware",
            "noreply",
            "unrec",
            "stale",
            "detect-pending",
            "tmo-failed",
        ],
    ),
    (
        "ambient",
        &[
            "",
            "firmware",
            "custom-pending",
            "custom-failed",
            "sidetone-failed",
        ],
    ),
    (
        "sound",
        &[
            "",
            "noreply",
            "unrec",
            "invalid",
            "stale",
            "bal-pending",
            "bal-failed",
            "eq",
            "eq-pending",
            "eq-failed",
            "eq-stale",
            "eq-unrec",
            "latency",
            "latency-on",
            "latency-pending",
            "latency-failed",
            "latency-stale",
            "latency-noanswer",
        ],
    ),
    (
        "controls",
        &[
            "",
            "noreply",
            "noreply2",
            "unrec",
            "stale",
            "touch-pending",
            "touch-failed",
            "cycle-pending",
            "cycle-failed",
            "cycle-refused",
            "lock-pending",
            "lock-failed",
        ],
    ),
    ("about", &["", "nofw", "busy"]),
];

impl Rig {
    /// The name of the device a Galaxy state id draws: the mock's Buds Pro, or the model of the
    /// Adaptive, equalizer and low latency states (the mock's `GX_MODELS`).
    pub fn galaxy_name_of(id: &str) -> &'static str {
        match id.splitn(3, '.').nth(2).unwrap_or("") {
            "adaptive" | "adaptive-on" | "adaptive-pending" | "adaptive-failed"
            | "adaptive-stale" => "Galaxy Buds4 Pro",
            "adaptive-unconf" | "adaptive-unconf-on" => "Galaxy Buds3 FE",
            "adaptive-model" | "eq" | "eq-pending" | "eq-failed" | "eq-stale" | "eq-unrec"
            | "latency" | "latency-on" | "latency-pending" | "latency-failed" | "latency-stale"
            | "latency-noanswer" => "Galaxy Buds2 Pro",
            _ => "Galaxy Buds Pro",
        }
    }

    /// The Galaxy state ids that `Rig::state` cannot build yet because an interface request is
    /// pending (see `PENDING_REQUEST`), in both themes.
    pub fn unbuildable_galaxy_state_ids() -> Vec<String> {
        let mut ids = Vec::new();
        for theme in ["dark", "light"] {
            for (page, variant) in PENDING_REQUEST {
                ids.push(format!("galaxy-{page}.{theme}.{variant}"));
            }
        }
        ids
    }

    /// Every Galaxy state id the rig builds, as `docs/galaxy-mock-checklist.md` lists them: each
    /// page in dark and light with each of its variants.
    pub fn all_galaxy_state_ids() -> Vec<String> {
        let mut ids = Vec::new();
        for theme in ["dark", "light"] {
            for (page, variants) in IDS {
                for variant in variants {
                    ids.push(if variant.is_empty() {
                        format!("galaxy-{page}.{theme}")
                    } else {
                        format!("galaxy-{page}.{theme}.{variant}")
                    });
                }
            }
        }
        ids
    }
}

/// The page an id is on.
fn screen_of(page: &str) -> Option<Screen> {
    Some(match page {
        "device" => Screen::Device,
        "home" => Screen::Home,
        "noise" => Screen::Sub(SubPage::GalaxyNoise),
        "ambient" => Screen::Sub(SubPage::GalaxyAmbient),
        "sound" => Screen::Sub(SubPage::GalaxySound),
        "controls" => Screen::Sub(SubPage::GalaxyControls),
        "about" => Screen::Sub(SubPage::About),
        _ => return None,
    })
}

/// How a write of one field is made: the fixture that never confirms it, the page it is made on
/// and the control that makes it (`None` for a slider, which a page test drags).
struct Write {
    fixture: &'static str,
    page: Screen,
    click: Option<&'static str>,
}

fn write_of(field: &str) -> Option<Write> {
    let device = Screen::Device;
    let (fixture, page, click) = match field {
        "mode" => ("mode", device, Some(label::AMBIENT)),
        "anc" => ("anc", device, Some(label::ANC_LEVEL_0)),
        "amb" => ("amb", device, None),
        "detect" => (
            "detect",
            Screen::Sub(SubPage::GalaxyNoise),
            Some(label::DETECT),
        ),
        "tmo" => (
            "tmo",
            Screen::Sub(SubPage::GalaxyNoise),
            Some(label::TMO_15),
        ),
        "custom" => (
            "custom",
            Screen::Sub(SubPage::GalaxyAmbient),
            Some(label::CUSTOM),
        ),
        "sidetone" => (
            "sidetone",
            Screen::Sub(SubPage::GalaxyAmbient),
            Some(label::SIDETONE),
        ),
        "bal" => ("bal", Screen::Sub(SubPage::GalaxySound), None),
        "adaptive" => ("adaptive", device, Some(label::ADAPTIVE)),
        "eq" => (
            "eq",
            Screen::Sub(SubPage::GalaxySound),
            Some(label::EQ_BASS),
        ),
        "latency" => (
            "latency",
            Screen::Sub(SubPage::GalaxySound),
            Some(label::LATENCY),
        ),
        "touch" => (
            "touch",
            Screen::Sub(SubPage::GalaxyControls),
            Some(label::TOUCH_LEFT_OTHER),
        ),
        "cycle" => (
            "cycle",
            Screen::Sub(SubPage::GalaxyControls),
            Some(label::CYCLE_LEFT_OFF),
        ),
        "lock" => (
            "lock",
            Screen::Sub(SubPage::GalaxyControls),
            Some(label::LOCK),
        ),
        _ => return None,
    };
    Some(Write {
        fixture: match fixture {
            "mode" => "galaxy_mock_write_mode_never_derived.txt",
            "anc" => "galaxy_mock_write_anc_never_derived.txt",
            "amb" => "galaxy_mock_write_amb_never_derived.txt",
            "detect" => "galaxy_mock_write_detect_never_derived.txt",
            "tmo" => "galaxy_mock_write_tmo_never_derived.txt",
            "custom" => "galaxy_mock_write_custom_never_derived.txt",
            "sidetone" => "galaxy_mock_write_sidetone_never_derived.txt",
            "bal" => "galaxy_mock_write_bal_never_derived.txt",
            "adaptive" => "galaxy_mock_write_adaptive_never_derived.txt",
            "eq" => "galaxy_mock_write_eq_never_derived.txt",
            "latency" => "galaxy_mock_write_latency_never_derived.txt",
            "touch" => "galaxy_mock_write_touch_never_derived.txt",
            "cycle" => "galaxy_mock_write_cycle_never_derived.txt",
            "lock" => "galaxy_mock_write_lock_never_derived.txt",
            _ => return None,
        },
        page,
        click,
    })
}

/// The data fixture of a variant that only changes what the earbuds report.
fn data_fixture(variant: &str) -> Option<&'static str> {
    Some(match variant {
        "" | "stale" | "reconnecting" | "forget" => "galaxy_mock_base_derived.txt",
        "snapshot" => "galaxy_mock_snapshot_derived.txt",
        "idle" => "galaxy_mock_idle_derived.txt",
        "one-case" => "galaxy_mock_one_case_derived.txt",
        "both-closed" => "galaxy_mock_both_closed_derived.txt",
        "bud-off" => "galaxy_mock_bud_off_derived.txt",
        "case-nr" => "galaxy_mock_case_nr_derived.txt",
        "low-bud" => "galaxy_mock_low_bud_derived.txt",
        "firmware" => "galaxy_mock_firmware_derived.txt",
        "noreply" => "galaxy_mock_noreply_derived.txt",
        "noreply2" => "galaxy_mock_noreply2_derived.txt",
        "unrec" => "galaxy_mock_unrec_derived.txt",
        "invalid" => "galaxy_mock_invalid_derived.txt",
        "nofw" => "galaxy_mock_nofw_derived.txt",
        "busy" => "galaxy_mock_busy_derived.txt",
        // `unread` is in `PENDING_REQUEST`: `state_before_ui` builds the nearest session (the
        // first read waiting), and `Rig::state` fails for it.
        "first-read" | "connecting" | "unread" => "galaxy_mock_first_read_derived.txt",
        "cycle-refused" => "galaxy_mock_cycle_one_derived.txt",
        "adaptive" => "galaxy_mock_buds4pro_derived.txt",
        "adaptive-on" | "adaptive-stale" => "galaxy_mock_buds4pro_adaptive_derived.txt",
        "adaptive-unconf" => "galaxy_mock_buds3fe_derived.txt",
        "adaptive-unconf-on" => "galaxy_mock_buds3fe_adaptive_derived.txt",
        "adaptive-model" | "eq" | "eq-stale" | "latency" => "galaxy_mock_buds2pro_derived.txt",
        "eq-unrec" => "galaxy_mock_buds2pro_eq_unrec_derived.txt",
        "latency-on" | "latency-stale" => "galaxy_mock_buds2pro_latency_derived.txt",
        "latency-noanswer" => "galaxy_mock_buds2pro_noreply_derived.txt",
        _ => return None,
    })
}

/// `home.failed`: a mode write that never confirms, then back to the list.
fn failed_home(plan: &mut Plan) -> Option<()> {
    let write = write_of("mode")?;
    plan.fixture = write.fixture;
    plan.steps = vec![
        Step::At("14:28:01"),
        Step::Show(Screen::Device),
        Step::Click(label::AMBIENT),
        Step::At("14:28:07"),
    ];
    Some(())
}

/// `ambient` and `off`: the mode button clicked and the device's report taken in.
fn confirmed_mode(plan: &mut Plan, variant: &str) {
    let ambient = variant == "ambient";
    plan.fixture = if ambient {
        "galaxy_mock_ambient_derived.txt"
    } else {
        "galaxy_mock_off_derived.txt"
    };
    plan.steps = vec![
        Step::At("14:28:01"),
        Step::Show(Screen::Device),
        Step::Click(if ambient { label::AMBIENT } else { label::OFF }),
        Step::At("14:28:02"),
    ];
}

/// The `find…` variants of the device page (G129): the row, the dialog, and what follows a start.
fn find_plan(plan: &mut Plan, variant: &str) -> Option<()> {
    let (fixture, steps): (_, &[Step]) = match variant {
        "find" => ("galaxy_mock_find_derived.txt", &[]),
        "find-confirm" => ("galaxy_mock_find_derived.txt", &[Step::Click(label::FIND)]),
        "find-sent" | "find-lost" => (
            "galaxy_mock_find_derived.txt",
            &[
                Step::Click(label::FIND),
                Step::Click(label::PLAY),
                // Back to the banner, at the top.
                Step::Scroll(-3_000.0),
                Step::At("14:28:02"),
            ],
        ),
        "find-stopping" | "find-unconfirmed" => (
            "galaxy_mock_find_silent_derived.txt",
            &[
                Step::Click(label::FIND),
                Step::Click(label::PLAY),
                // Back to the banner, at the top.
                Step::Scroll(-3_000.0),
                Step::At("14:28:02"),
                Step::ClickFirst(label::STOP),
                Step::At("14:28:03"),
            ],
        ),
        // The left earbud goes in at 14:28:03, under the open dialog.
        "find-put-in" => (
            "galaxy_mock_find_put_in_derived.txt",
            &[
                Step::Click(label::FIND),
                Step::At("14:28:04"),
                Step::Click(label::PLAY),
                Step::At("14:28:05"),
            ],
        ),
        _ => return None,
    };
    plan.fixture = fixture;
    plan.steps = vec![
        Step::At("14:28:01"),
        Step::Show(Screen::Device),
        // To the end of the page, where the row is: below the fold at the window's size.
        Step::Scroll(3_000.0),
    ];
    plan.steps.extend_from_slice(steps);
    if variant == "find-unconfirmed" {
        plan.steps.push(Step::At("14:28:10"));
    }
    if variant == "find-lost" {
        plan.opts.disconnect_at_ms = Some(DROP_MS);
        plan.opts.gone_at_ms = Some(DROP_MS);
        plan.steps.push(Step::At(NOW));
    }
    Some(())
}

/// The plan of a Galaxy state id, or `None` when the id is not a Galaxy one.
pub fn plan_of(id: &str) -> Option<Plan> {
    let mut parts = id.split('.');
    let page = parts.next()?.strip_prefix("galaxy-")?;
    let theme = match parts.next()? {
        "dark" => ThemeMode::Dark,
        "light" => ThemeMode::Light,
        _ => return None,
    };
    let variant = parts.next().unwrap_or("");
    if parts.next().is_some() {
        return None;
    }
    let screen = screen_of(page)?;
    let mut plan = Plan {
        variant: Variant::Default,
        fixture: "galaxy_mock_base_derived.txt",
        opts: ReplayOptions::default(),
        backoff_ms: None,
        theme,
        steps: vec![Step::At(NOW)],
    };
    // `<field>-pending` and `<field>-failed`: the write that never confirms, then the capture.
    if let Some((field, outcome)) = variant.rsplit_once('-')
        && matches!(outcome, "pending" | "failed")
    {
        let write = write_of(field)?;
        plan.fixture = write.fixture;
        // The write is made at 14:28:01 (the fixtures' writes are at t = 1000 ms). The session
        // gives it up after its 5 s wait, so a failed one is captured at 14:28:07.
        let last = if outcome == "pending" {
            "14:28:02"
        } else {
            "14:28:07"
        };
        plan.steps = vec![Step::At("14:28:01"), Step::Show(write.page)];
        plan.steps.extend(write.click.map(Step::Click));
        plan.steps.push(Step::At(last));
        return Some(finish(plan, screen, variant));
    }
    if page == "device" && variant.starts_with("find") {
        find_plan(&mut plan, variant)?;
        return Some(plan);
    }
    match variant {
        "failed" => failed_home(&mut plan)?,
        "ambient" | "off" => confirmed_mode(&mut plan, variant),
        "snapshot" => {
            plan.fixture = "galaxy_mock_snapshot_derived.txt";
            // The replay delivers the 0x61 reply on its first 100 ms tick, so the settings are
            // read at 14:28:00.1 whatever the fixture's time. One second on, the capsule's
            // floored minutes read 2, as the mock's snapshot state does (design/mock/index.html:972).
            plan.steps = vec![Step::At("14:30:01")];
        }
        "stale" | "adaptive-stale" | "eq-stale" | "latency-stale" => {
            plan.fixture = data_fixture(variant)?;
            plan.opts.disconnect_at_ms = Some(DROP_MS);
            plan.opts.gone_at_ms = Some(DROP_MS);
        }
        "reconnecting" => {
            plan.opts.disconnect_at_ms = Some(DROP_MS);
            plan.backoff_ms = Some(vec![BACKOFF_MS]);
        }
        "first-read" | "connecting" => {
            plan.fixture = data_fixture(variant)?;
            plan.steps = vec![Step::At("14:28:02")];
        }
        "forget" => {
            plan.steps.extend([
                Step::Show(Screen::Device),
                Step::Scroll(500.0),
                Step::Click(label::FORGET),
            ]);
            return Some(plan);
        }
        "cycle-refused" => {
            // Unticking the right earbud's only mode: the page refuses it and sends nothing.
            plan.fixture = data_fixture(variant)?;
            plan.steps.extend([
                Step::Show(Screen::Sub(SubPage::GalaxyControls)),
                Step::Click(label::CYCLE_RIGHT_ANC),
            ]);
            return Some(plan);
        }
        other => plan.fixture = data_fixture(other)?,
    }
    Some(finish(plan, screen, variant))
}

/// The last step: the page the id is on (unless the plan is already there).
fn finish(mut plan: Plan, screen: Screen, variant: &str) -> Plan {
    plan.steps.push(Step::Show(screen));
    if PENDING_REQUEST
        .iter()
        .any(|(page, v)| *v == variant && screen_of(page) == Some(screen))
    {
        plan.steps.push(Step::Click(PENDING_REQUEST_STEP));
    }
    plan
}

impl Rig {
    /// The Studio Cans (the XM4 at sidebar position 0) beside the Galaxy Buds Pro (position 1, at
    /// the address 02:00:00:00:00:02), both connected.
    pub fn xm4_and_galaxy(theme: ThemeMode) -> Rig {
        let galaxy = super::fixture_text("galaxy_mock_base_derived.txt").replace(
            "# address: 02:00:00:00:00:01",
            "# address: 02:00:00:00:00:02",
        );
        let mut rig = Rig::probed(
            "xm4_mock_base_derived.txt",
            ReplayOptions::default(),
            None,
            theme,
            false,
            Some(galaxy),
            true,
        );
        rig.at("14:28:02");
        rig
    }
}
