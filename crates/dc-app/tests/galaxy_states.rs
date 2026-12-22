//! The Galaxy test rig (Galaxy Task 16): its fixtures, its state ids, and the one test of the
//! sidebar dot that needs two devices.
//!
//! Provenance: the fixtures are `derived-upstream` (BudsLink `galaxyBudsSocket.js`, commit
//! c7d169b) with the values of the approved mock (`design/mock/index.html:515-522`, commit
//! ad7aa27); `fixtures/gen_galaxy.py` writes them. Expectations here are the byte layouts of the
//! upstream setters and the state names of `docs/galaxy-mock-checklist.md`, never output of the
//! app.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a missing fixture or reading must stop the test"
)]

use std::sync::Arc;
use std::time::Duration;

use dc_api::testing::{self, ReplayOptions};
use dc_api::{
    AmbientCustom, ConversationTimeout, CycleSet, DeviceManager, DeviceSnapshot, GalaxyEq,
    GalaxyReadings, GalaxySetting, ManagerConfig, NoiseControl, NoiseCycle, Repaint, Setting,
    TouchAction, WriteOutcome,
};
use dc_app::boot::REPLAY_ID_KEY;
use dc_core::{Clock, LinkState, Reading, Timestamp, WriteState};
use tokio::runtime::{Builder, Runtime};

/// The text of a fixture of `tests/fixtures`.
fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// A manager on a paused clock over one fixture, with no UI: a write is made by calling the
/// manager, as the pages will.
struct Session {
    rt: Runtime,
    clock: Clock,
    manager: DeviceManager,
}

impl Session {
    fn start(name: &str) -> Session {
        let rt = Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .expect("runtime");
        let clock = Clock::fixed(Timestamp::from_millis(1_000_000));
        let transport =
            testing::recorded(&fixture(name), ReplayOptions::default()).expect("fixture");
        let repaint: Repaint = Arc::new(|| {});
        let manager = testing::start_on(
            rt.handle(),
            transport,
            clock.clone(),
            repaint,
            ManagerConfig::new(REPLAY_ID_KEY),
        );
        Session { rt, clock, manager }
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 100 {
            self.clock.advance(100);
            self.rt.block_on(async {
                tokio::time::sleep(Duration::from_millis(100)).await;
                for _ in 0..32 {
                    tokio::task::yield_now().await;
                }
            });
        }
    }

    fn device(&self) -> DeviceSnapshot {
        self.manager.devices().into_iter().next().expect("a device")
    }
}

/// How a write shows after a time: the reading's state and the link.
#[derive(Debug, PartialEq, Eq)]
enum Shown {
    Confirmed,
    Pending,
    NotConfirmed,
}

fn shown<T>(r: &Reading<WriteState<T>>) -> Option<Shown> {
    match r.value()? {
        WriteState::Confirmed(_) => Some(Shown::Confirmed),
        WriteState::Pending { .. } => Some(Shown::Pending),
        WriteState::NotConfirmed { .. } => Some(Shown::NotConfirmed),
    }
}

/// Every reading that is not `Confirmed`, as (name, state): the one write in flight or given up.
fn written(g: &GalaxyReadings) -> Vec<(&'static str, Shown)> {
    let all = [
        ("mode", shown(&g.noise_control)),
        ("amb", shown(&g.ambient_level)),
        ("anc", shown(&g.anc_level)),
        ("cycle", shown(&g.noise_cycle)),
        ("detect", shown(&g.detect_conversations)),
        ("tmo", shown(&g.conversation_timeout)),
        ("eq", shown(&g.eq)),
        ("bal", shown(&g.stereo_balance)),
        ("lock", shown(&g.touch_lock)),
        ("touch", shown(&g.touch_and_hold)),
        ("sidetone", shown(&g.sidetone)),
        ("custom", shown(&g.ambient_custom)),
        ("latency", shown(&g.low_latency)),
    ];
    all.into_iter()
        .filter_map(|(n, s)| s.filter(|s| *s != Shown::Confirmed).map(|s| (n, s)))
        .collect()
}

fn side(off: bool, ambient: bool, anc: bool) -> CycleSet {
    CycleSet {
        off,
        ambient,
        anc,
        adaptive: false,
    }
}

/// The setting each write fixture settles, the field it is on, and the byte layout it was derived
/// from (`galaxyBudsSocket.js` setters, `gen_galaxy.py`'s table).
fn write_cases() -> Vec<(&'static str, GalaxySetting)> {
    vec![
        ("mode", GalaxySetting::NoiseControl(NoiseControl::Ambient)),
        ("anc", GalaxySetting::AncLevel(0)),
        ("amb", GalaxySetting::AmbientLevel(3)),
        ("detect", GalaxySetting::DetectConversations(true)),
        (
            "tmo",
            GalaxySetting::ConversationTimeout(ConversationTimeout::Seconds15),
        ),
        (
            "custom",
            GalaxySetting::AmbientCustom(AmbientCustom {
                enabled: true,
                left: 2,
                right: 2,
                tone: 2,
            }),
        ),
        ("sidetone", GalaxySetting::Sidetone(true)),
        // The Buds Pro's equalizer writes stay turned off (galaxy-rf-hotfix): these three are on
        // the models dc-api lets write them (gen_galaxy.py's table; docs/galaxy-id-audit.md "0x86"
        // and "0x85").
        ("eq", GalaxySetting::Eq(GalaxyEq::BassBoost)),
        ("latency", GalaxySetting::LowLatency(true)),
        ("bal", GalaxySetting::StereoBalance(32)),
        (
            "touch",
            GalaxySetting::TouchAndHold {
                left: Some(TouchAction::OtherLeft),
                right: None,
            },
        ),
        (
            "cycle",
            GalaxySetting::NoiseCycle(NoiseCycle {
                left: side(true, true, true),
                // Two modes here are refused: the sources give their bytes in another order
                // (docs/galaxy-id-audit.md, "Byte order of 0x79"), so the fixture has all three.
                right: side(true, true, true),
            }),
        ),
        ("lock", GalaxySetting::TouchLock(true)),
    ]
}

#[test]
fn a_never_confirmed_write_is_pending_then_given_up_on_a_live_link() {
    // The SET bytes and the 0x61 after them are the next `out` lines of the lockstep replay: a
    // fixture whose bytes differ from what the session writes closes the link, and the link line
    // below fails.
    for (field, setting) in write_cases() {
        let mut s = Session::start(&format!("galaxy_mock_write_{field}_never_derived.txt"));
        s.run(1_000);
        let ticket = s.manager.set(&s.device().id, Setting::Galaxy(setting));
        s.run(1_000);
        let g = s.device().galaxy.expect("galaxy readings");
        assert_eq!(
            written(&g),
            vec![(field, Shown::Pending)],
            "{field} after 1 s"
        );
        s.run(5_000);
        let device = s.device();
        let g = device.galaxy.expect("galaxy readings");
        assert_eq!(
            written(&g),
            vec![(field, Shown::NotConfirmed)],
            "{field} after the 5 s wait"
        );
        assert!(
            matches!(device.link, LinkState::Connected { .. }),
            "{field}: the write matched the fixture's bytes, so the link is still up: {:?}",
            device.link
        );
        let _ = ticket;
    }
}

// The mode byte 3 of 0x78 is Adaptive (gen_galaxy.py's table; send_gate.rs: GalaxyBudsClient
// 9896f5e and BudsLink a7fce99 both write it to the Buds4 Pro). The reading's name in `written` is
// the mode's, so it is not a row of `write_cases`.
#[test]
fn a_never_confirmed_adaptive_write_is_pending_then_given_up() {
    let mut s = Session::start("galaxy_mock_write_adaptive_never_derived.txt");
    s.run(1_000);
    let _ticket = s.manager.set(
        &s.device().id,
        Setting::Galaxy(GalaxySetting::NoiseControl(NoiseControl::Adaptive)),
    );
    s.run(1_000);
    let g = s.device().galaxy.expect("galaxy readings");
    assert_eq!(written(&g), vec![("mode", Shown::Pending)]);
    s.run(5_000);
    let device = s.device();
    let g = device.galaxy.expect("galaxy readings");
    assert_eq!(written(&g), vec![("mode", Shown::NotConfirmed)]);
    assert!(matches!(device.link, LinkState::Connected { .. }));
}

#[test]
fn a_confirmed_mode_write_settles_on_the_reported_mode() {
    for (name, mode) in [
        ("ambient", NoiseControl::Ambient),
        ("off", NoiseControl::Off),
    ] {
        let mut s = Session::start(&format!("galaxy_mock_{name}_derived.txt"));
        s.run(1_000);
        let _ = s.manager.set(
            &s.device().id,
            Setting::Galaxy(GalaxySetting::NoiseControl(mode)),
        );
        s.run(1_000);
        let device = s.device();
        let g = device.galaxy.expect("galaxy readings");
        assert_eq!(written(&g), vec![], "{name}: nothing waits");
        assert_eq!(
            g.noise_control.value().map(|w| *w.shown()),
            Some(mode),
            "{name}"
        );
        assert!(matches!(device.link, LinkState::Connected { .. }), "{name}");
    }
}

#[test]
fn a_report_of_another_balance_ends_the_write_not_confirmed_and_shows_that_balance() {
    let mut s = Session::start("galaxy_mock_write_bal_other_derived.txt");
    s.run(1_000);
    let ticket = s.manager.set(
        &s.device().id,
        Setting::Galaxy(GalaxySetting::StereoBalance(32)),
    );
    s.run(1_000);
    // The write ended as not confirmed (the device holds 18, not the 32 asked for); the reading
    // says so beside the value the device reported, so nothing waits and the page shows 18.
    assert_eq!(ticket.poll(), Some(Ok(WriteOutcome::NotConfirmed)));
    let g = s.device().galaxy.expect("galaxy readings");
    assert_eq!(written(&g), vec![("bal", Shown::NotConfirmed)]);
    assert_eq!(g.stereo_balance.value().map(|w| *w.shown()), Some(18));
}

// ---- the rig ----

mod rig;
use rig::Rig;

/// The `galaxy-` ids of the checklist, in its order.
fn checklist_ids() -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("galaxy-mock-checklist.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    text.lines()
        .filter_map(|l| l.strip_prefix("| `galaxy-"))
        .filter_map(|l| l.split_once('`').map(|(id, _)| format!("galaxy-{id}")))
        .collect()
}

#[test]
fn the_rig_knows_exactly_the_galaxy_checklists_states() {
    let mut checklist = checklist_ids();
    let mut rig = Rig::all_galaxy_state_ids();
    assert!(!checklist.is_empty(), "the checklist has Galaxy rows");
    checklist.sort();
    rig.sort();
    assert_eq!(rig, checklist);
}

/// Builds every state of part `part`, one of `PARTS.len()` equal shares of all the states.
///
/// The M2 convention: the session is at the state's time and on its page, with no widget used
/// yet. The clicks that make a `-pending`, `-failed` or `forget` state need controls the page
/// tasks draw; each page task asserts `Rig::state(id)` for its own ids.
fn build_before_ui(part: usize) {
    for id in part_ids(part) {
        let rig = Rig::state_before_ui(&id);
        assert_eq!(
            rig.device().name.as_deref(),
            Some(Rig::galaxy_name_of(&id)),
            "{id}"
        );
    }
}

fn part_ids(part: usize) -> impl Iterator<Item = String> {
    Rig::all_galaxy_state_ids()
        .into_iter()
        .skip(part)
        .step_by(PARTS.len())
}

/// One test for each part, so none takes long and they run at the same time.
macro_rules! galaxy_states_build_before_ui {
    ($($name:ident: $part:literal),+ $(,)?) => {
        const PARTS: &[usize] = &[$($part),+];
        $(
            #[test]
            fn $name() {
                build_before_ui($part);
            }
        )+
    };
}

galaxy_states_build_before_ui! {
    galaxy_states_build_before_ui_0: 0,
    galaxy_states_build_before_ui_1: 1,
    galaxy_states_build_before_ui_2: 2,
    galaxy_states_build_before_ui_3: 3,
    galaxy_states_build_before_ui_4: 4,
    galaxy_states_build_before_ui_5: 5,
}

#[test]
fn the_parts_build_every_galaxy_state_once() {
    let mut built: Vec<String> = PARTS.iter().flat_map(|p| part_ids(*p)).collect();
    let mut all = Rig::all_galaxy_state_ids();
    // 72 per theme, the 19 states of G127, G128 and G130, and 7 `find` states in 2 themes (G129,
    // approved 2026-12-21 by the coordinator, under the owner's delegation).
    assert_eq!(built.len(), 196);
    built.sort();
    all.sort();
    assert_eq!(built, all);
}

// The ids that need a device that was never connected are not built from another session under
// their own name: `Rig::state` fails and names the pending interface request
// (docs/interface-requests.md, Galaxy Task 16).  The `unported` states are gone: every Galaxy
// model has a session.
#[test]
fn the_states_that_wait_for_an_interface_request_are_not_built_by_state() {
    let ids = Rig::unbuildable_galaxy_state_ids();
    assert_eq!(ids.len(), 4, "unread on two pages, in two themes");
    let known = Rig::all_galaxy_state_ids();
    for id in &ids {
        assert!(known.contains(id), "{id} is a checklist id");
        let message = std::panic::catch_unwind(|| Rig::state(id))
            .err()
            .and_then(|e| {
                e.downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            })
            .unwrap_or_default();
        assert!(
            message.contains("interface request"),
            "{id}: Rig::state must fail naming the request, got: {message}"
        );
        // The nearest session is still built before the UI.
        let _ = Rig::state_before_ui(id);
    }
}

// derived-doc: design/mock/index.html:1042, :1076 (`if (d.gs) return pageGalaxy(d).match(About)`):
// on a state that replaces the settings every Galaxy sub page draws only the device page's About
// group.
#[test]
fn a_busy_devices_sub_page_draws_only_the_about_group() {
    use dc_api::testing::ReplayOptions;
    use dc_app::route::SubPage;
    for page in [
        SubPage::GalaxyNoise,
        SubPage::GalaxySound,
        SubPage::GalaxyAmbient,
        SubPage::GalaxyControls,
    ] {
        let mut rig = Rig::new(
            "galaxy_mock_busy_derived.txt",
            ReplayOptions::default(),
            rig::ThemeMode::Dark,
        );
        rig.at("14:28:02");
        rig.show(rig::Screen::Sub(page));
        let texts: Vec<String> = rig.painted_texts().into_iter().map(|t| t.0).collect();
        let drawn = |t: &str| texts.iter().any(|x| x == t);
        assert!(drawn("About"), "{page:?}");
        assert!(drawn("Another app has the control channel"), "{page:?}");
        assert!(drawn("Samsung Galaxy Buds Pro"), "{page:?}: the Model row");
        assert!(!drawn("Voice detection"), "{page:?}: no settings");
    }
}

#[test]
fn every_other_galaxy_state_is_not_on_the_pending_list() {
    let pending = Rig::unbuildable_galaxy_state_ids();
    let others = Rig::all_galaxy_state_ids()
        .into_iter()
        .filter(|id| !pending.contains(id))
        .count();
    assert_eq!(others, 196 - 4);
}

#[test]
fn galaxy_fixtures_match_the_generator() {
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("gen_galaxy.py");
    match std::process::Command::new("python3")
        .arg(&script)
        .arg("--check")
        .output()
    {
        Ok(out) => assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
        Err(e) => eprintln!("skipped: python3 is not available ({e})"),
    }
}
