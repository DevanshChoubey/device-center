//! The state ids of `docs/m2-mock-checklist.md` and the rig that builds them.

mod rig;

use dc_api::testing::ReplayOptions;
use dc_core::{Freshness, LinkState, ReadError, Reading, Timestamp};
use rig::{Plan, Rig, ThemeMode, Variant, all_state_ids};

/// The checklist the state ids come from (written in Task 1).
const CHECKLIST: &str = include_str!("../../../docs/m2-mock-checklist.md");

/// The first column of the checklist's matrix: every row whose first cell is a code span.
fn checklist_ids() -> Vec<String> {
    CHECKLIST
        .lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|rest| rest.split_once('`').map(|(id, _)| id.to_owned()))
        .collect()
}

#[expect(
    clippy::unwrap_used,
    reason = "test support: a literal timestamp that does not parse must stop the test"
)]
fn ms(rfc3339: &str) -> Timestamp {
    let t: jiff::Timestamp = rfc3339.parse().unwrap();
    Timestamp::from_millis(t.as_millisecond())
}

#[test]
fn the_rig_knows_exactly_the_checklists_states() {
    // 52 states (50 without Task 20): the ledger's ruling plus the earlier-link pair of Task 18,
    // and the checklist's own count.
    let mut from_checklist = checklist_ids();
    assert_eq!(from_checklist.len(), 52, "{from_checklist:?}");
    let mut from_rig = all_state_ids();
    from_checklist.sort();
    from_rig.sort();
    assert_eq!(from_checklist, from_rig);
}

#[test]
fn every_state_id_has_a_plan() {
    for id in checklist_ids() {
        let plan = Plan::of(&id).unwrap_or_else(|e| panic!("{e:?}"));
        let dark = id.contains(".dark");
        assert_eq!(plan.theme == ThemeMode::Dark, dark, "{id}");
    }
    assert!(Plan::of("home.dark.nope").is_err());
    assert!(Plan::of("nowhere.dark").is_err());
    assert!(Plan::of("home").is_err());
    assert!(Plan::of("home.dark.stale.extra").is_err());
}

/// What a state's session shows of the link and the battery. Until the screens exist (Task 12
/// on) a state with a click or a scroll is built up to that step: the session is at the time it
/// needs and the XM4's page is open.
///
/// The states are split over several tests, so each one stays well inside the time limit.
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "the body of the tests below: a state that cannot be built must fail them"
)]
fn states_build_before_ui(part: usize) {
    for id in part_ids(part) {
        let plan = Plan::of(&id).unwrap();
        let rig = Rig::state_before_ui(&id);
        let device = rig.device();
        let battery = &device.battery.first().unwrap().reading;
        match plan.variant {
            // derived-doc: design/mock/index.html:446-447, commit 2428585 (link live, battery 72), :529 (low),
            // :542-543 (stale and reconnecting at 14:29); the freshness rules are dc-core's.
            Variant::Default
            | Variant::Pending
            | Variant::Failed
            | Variant::Ambient
            | Variant::Off
            | Variant::VoicePending => {
                assert!(
                    matches!(device.link, LinkState::Connected { .. }),
                    "{id}: {:?}",
                    device.link
                );
                assert_live(battery, 72, &id);
            }
            Variant::Snapshot => {
                assert!(matches!(device.link, LinkState::Connected { .. }), "{id}");
                match battery {
                    Reading::Value { value, freshness } => {
                        assert_eq!(value.percent.get(), 72, "{id}");
                        assert!(matches!(freshness, Freshness::Snapshot { .. }), "{id}");
                    }
                    other @ (Reading::Unsupported { .. } | Reading::Error(_)) => {
                        panic!("{id}: {other:?}")
                    }
                }
            }
            Variant::Stale => {
                // The link was lost at 14:29:00 and the device is gone.
                assert_eq!(
                    device.link,
                    LinkState::Lost {
                        at: ms("2026-11-25T14:29:00Z")
                    },
                    "{id}"
                );
                assert_stale(battery, &id);
            }
            Variant::Earlier => {
                // Connected again, every value still from the link that dropped at 14:29:00.
                assert!(matches!(device.link, LinkState::Connected { .. }), "{id}");
                assert_stale(battery, &id);
            }
            Variant::Reconnecting => {
                assert_eq!(
                    device.link,
                    LinkState::Reconnecting {
                        lost_at: ms("2026-11-25T14:29:00Z")
                    },
                    "{id}"
                );
                assert_stale(battery, &id);
            }
            Variant::BattUnknown => {
                assert!(matches!(device.link, LinkState::Connected { .. }), "{id}");
                // The reply is due at 600 s; the session gives up on it after its 5 s reply wait
                // (dc-api `REPLY_WAIT`), so at 14:32:00 the reading is "no reply", not a value.
                assert!(
                    matches!(battery, Reading::Error(ReadError::NoReply)),
                    "{id}: {battery:?}"
                );
            }
            Variant::BattCharging => {
                assert!(matches!(device.link, LinkState::Connected { .. }), "{id}");
                assert_live(battery, 72, &id);
                match battery {
                    Reading::Value { value, .. } => assert_eq!(value.charging, Some(true), "{id}"),
                    other @ (Reading::Unsupported { .. } | Reading::Error(_)) => {
                        panic!("{id}: {other:?}")
                    }
                }
            }
            Variant::BattLow => {
                assert!(matches!(device.link, LinkState::Connected { .. }), "{id}");
                assert_live(battery, 12, &id);
            }
        }
    }
}

/// Every `PARTS.len()`th state of the checklist, starting at `part`.
fn part_ids(part: usize) -> impl Iterator<Item = String> {
    checklist_ids().into_iter().skip(part).step_by(PARTS.len())
}

macro_rules! every_state_id_builds {
    ($($name:ident: $part:literal),+ $(,)?) => {
        /// The parts that have a test.
        const PARTS: &[usize] = &[$($part),+];
        $(
            #[test]
            fn $name() {
                states_build_before_ui($part);
            }
        )+
    };
}

every_state_id_builds! {
    every_state_id_builds_0: 0,
    every_state_id_builds_1: 1,
    every_state_id_builds_2: 2,
    every_state_id_builds_3: 3,
    every_state_id_builds_4: 4,
    every_state_id_builds_5: 5,
}

#[test]
fn the_parts_are_every_state_of_the_checklist_once() {
    let mut parts: Vec<String> = PARTS.iter().flat_map(|part| part_ids(*part)).collect();
    let mut all = checklist_ids();
    assert_eq!(all.len(), 52);
    parts.sort();
    all.sort();
    assert_eq!(parts, all);
}

#[expect(
    clippy::panic,
    reason = "an assertion helper: a reading that is not a value must fail the test"
)]
fn assert_live(battery: &Reading<dc_core::Battery>, percent: u8, id: &str) {
    match battery {
        Reading::Value { value, freshness } => {
            assert_eq!(value.percent.get(), percent, "{id}");
            assert!(
                matches!(freshness, Freshness::Live { .. }),
                "{id}: {freshness:?}"
            );
        }
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => panic!("{id}: {other:?}"),
    }
}

#[expect(
    clippy::panic,
    reason = "an assertion helper: a reading that is not a value must fail the test"
)]
fn assert_stale(battery: &Reading<dc_core::Battery>, id: &str) {
    match battery {
        Reading::Value { value, freshness } => {
            // The value is the last one known, marked stale as of the drop.
            assert_eq!(value.percent.get(), 72, "{id}");
            assert_eq!(
                *freshness,
                Freshness::Stale {
                    since: ms("2026-11-25T14:29:00Z")
                },
                "{id}"
            );
        }
        other @ (Reading::Unsupported { .. } | Reading::Error(_)) => panic!("{id}: {other:?}"),
    }
}

#[test]
fn time_moves_the_runtime_and_the_clock_together() {
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    assert_eq!(rig.now(), ms("2026-11-25T14:28:00Z"));
    rig.at("14:28:02");
    assert_eq!(rig.now(), ms("2026-11-25T14:28:02Z"));
    // The init exchange and the NTFY at t = 360 ms ran in those two seconds.
    assert!(matches!(rig.device().link, LinkState::Connected { .. }));
    assert!(matches!(
        rig.device().battery[0].reading,
        Reading::Value {
            freshness: Freshness::Live { .. },
            ..
        }
    ));
    rig.at("14:32:00");
    assert_eq!(rig.now(), ms("2026-11-25T14:32:00Z"));
}

#[test]
#[should_panic(expected = "in the past")]
fn time_does_not_go_back() {
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Light,
    );
    rig.at("14:28:05");
    rig.at("14:28:04");
}

#[test]
fn has_finds_only_what_is_drawn() {
    // Since the shell (Task 14) the sidebar lists the device, so its label is on the screen;
    // a label nothing draws is not found.
    let rig = Rig::state("home.dark");
    assert!(rig.has("Studio Cans"));
    assert!(!rig.has("Back to"));
}
