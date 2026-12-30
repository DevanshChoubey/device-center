//! derived-doc: see `fixtures/gamebuds_buttons_derived.txt`, GG 123 packets 84, 527 and
//! 535 (the reverse). The extra, incomplete and conflicting replies below are synthetic.

use super::more::extra;
use super::*;

const FIXTURE: &str = include_str!("fixtures/gamebuds_buttons_derived.txt");
const LEFT: Extra = Extra::GameBudsLeftSingle;
const DONGLE: &str = "dongle 1038 2317\n";

fn old() -> String {
    let report = FIXTURE.lines().find(|s| s.starts_with("in b0")).unwrap();
    format!("out 00 b0\n{report}\n")
}

fn new() -> String {
    old().replace("49 49", "51 51")
}

fn write() -> String {
    let frame = FIXTURE
        .lines()
        .find(|s| s.starts_with("out 00 c9"))
        .unwrap();
    format!("{frame}\n")
}

fn remap(rig: &Rig, steps: &str, value: u8) -> Result<WriteOutcome, ApiError> {
    rig.recorded.then(&format!("{DONGLE}{steps}")).unwrap();
    let result = rig.headsets.set_button(&rig.one(), LEFT, value).wait();
    assert!(rig.recorded.finished());
    assert!(!rig.one().waits());
    result
}

#[test]
fn one_assignment_two_fresh_reads_each_way_and_no_save() {
    for product in ["230a", "2317"] {
        let rig = Rig::new(&FIXTURE.replace("2317", product));
        let shown = rig.one();
        for (what, value) in [
            (LEFT, 0x49),
            (Extra::GameBudsLeftDouble, 0xb6),
            (Extra::GameBudsRightSingle, 0xcd),
            (Extra::GameBudsRightDouble, 0xb5),
        ] {
            assert_eq!(
                extra(&shown, what).reading,
                read(WriteState::Confirmed(value), 0)
            );
            assert!(shown.button_takes(what, 0));
        }
        assert_eq!(
            rig.headsets.set_button(&shown, LEFT, 0x51).wait(),
            Ok(WriteOutcome::Confirmed)
        );
        assert_eq!(
            extra(&rig.one(), LEFT).reading,
            read(WriteState::Confirmed(0x51), 0)
        );
        assert!(rig.recorded.finished());
        let undo = [
            new(),
            new(),
            write().replace("51 51", "49 49"),
            old(),
            old(),
        ]
        .concat();
        assert_eq!(remap(&rig, &undo, 0x49), Ok(WriteOutcome::Confirmed));
        assert_eq!(
            extra(&rig.one(), LEFT).reading,
            read(WriteState::Confirmed(0x49), 0)
        );
        // Even though the same value is back, a queued edit from the old snapshot is invalid.
        assert!(matches!(
            rig.headsets.set_button(&shown, LEFT, 0x51).wait(),
            Err(ApiError::Refused { .. })
        ));
    }
}

#[test]
fn the_ordinary_set_send_and_scene_paths_cannot_remap() {
    use crate::scenes::{Item, places};

    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    let s = rig.one();
    let id = &s.peripheral.id;
    let setting = HeadsetSetting::Extra(LEFT, 0x51);
    assert!(!Item::Headset(setting).allowed());
    let list = places(&[], std::slice::from_ref(&s), &[]);
    assert!(!list[0].found.iter().any(|row| matches!(
        row.now,
        Ok(Item::Headset(HeadsetSetting::Extra(what, _))) if what.game_buds_button()
    )));
    assert!(rig.headsets.set(id, setting).wait().is_err());
    assert!(
        rig.headsets
            .send_unread(id, HeadsetUnread::Extra(LEFT, 0x51))
            .wait()
            .is_err()
    );
    assert!(
        rig.headsets
            .set_button(&s, Extra::NoiseControl, 1)
            .wait()
            .is_err()
    );
    assert!(rig.headsets.set_button(&s, LEFT, 0xff).wait().is_err());
    assert_eq!(rig.one(), s);
}

#[test]
fn unknown_or_split_actions_lock_their_own_slot_only() {
    for pair in ["ff ff", "49 51"] {
        let rig = Rig::new(&format!("{DONGLE}{}", old().replace("49 49", pair)));
        let s = rig.one();
        assert!(s.button_lock(LEFT).is_some());
        assert!(extra(&s, LEFT).reading.value().is_none());
        assert_eq!(s.button_lock(Extra::GameBudsRightDouble), None);
        assert!(rig.headsets.set_button(&s, LEFT, 0x51).wait().is_err());
        assert_eq!(rig.one(), s);
    }
}

#[test]
fn no_missing_reports_no_partial_table_and_both_buds_required() {
    for report in [
        old().replace("03 03 3d", "03 02 3d"),
        old().replace("03 03 3d", "02 02 3d"),
        old().replace("cd cd 50 b5 b5 52", "00 00 00 00 00 00"),
        "out 00 b0\nin b0 01 01 03 03 50 50 0a 02 00 00 1e 01 03 cd cd\n".to_owned(),
        "out 00 b0\n".to_owned(),
    ] {
        let rig = Rig::new(&format!("{DONGLE}{report}"));
        assert!(rig.one().button_lock(LEFT).is_some());
        assert!(
            rig.headsets
                .set_button(&rig.one(), LEFT, 0x51)
                .wait()
                .is_err()
        );
        let rig = Rig::new(&format!("{DONGLE}{}", old()));
        assert!(remap(&rig, &report, 0x51).is_err());
        assert!(rig.one().button_lock(LEFT).is_some());
    }
}

#[test]
fn stale_hidden_bytes_and_unstable_preflight_refuse_before_c9() {
    let changed = old().replace("cd cd 50", "cd cd 55");
    let queued = new().replace("out 00 b0\n", "");
    for steps in [
        [changed.clone(), changed.clone()].concat(),
        [old(), changed].concat(),
        [old(), queued.clone()].concat(),
        queued.repeat(64),
    ] {
        let rig = Rig::new(&format!("{DONGLE}{}", old()));
        assert!(matches!(
            remap(&rig, &steps, 0x51),
            Err(ApiError::Refused { .. })
        ));
        let s = rig.one();
        assert!(s.button_lock(LEFT).is_some());
        assert!(matches!(
            extra(&s, LEFT).reading,
            Reading::Value {
                value: WriteState::Confirmed(0x49),
                freshness: Freshness::Stale { .. }
            }
        ));
    }
    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    let steps = [queued, old(), old()].concat();
    assert_eq!(remap(&rig, &steps, 0x49), Ok(WriteOutcome::Confirmed));
}

#[test]
fn echoes_old_or_late_replies_never_confirm_or_retry() {
    let queued = new().replace("out 00 b0\n", "");
    for after in [
        "in c9 00\nout 00 b0\nin c9 00\n".to_owned(),
        format!("{queued}out 00 b0\n"),
        old().repeat(2),
        [new(), old()].concat(),
        [new(), "out 00 b0\n".to_owned()].concat(),
        "out 00 b0\nin b0 01 01 03 03 50 50\n".to_owned(),
        "out 00 b0\nunplug\n".to_owned(),
        old().replace("03 03 3d", "02 02 3d"),
    ] {
        let rig = Rig::new(&format!("{DONGLE}{}", old()));
        let steps = [old(), old(), write(), after].concat();
        assert_eq!(remap(&rig, &steps, 0x51), Ok(WriteOutcome::NotConfirmed));
        let s = rig.one();
        assert!(s.button_lock(LEFT).is_some());
        assert!(matches!(
            extra(&s, LEFT).reading,
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: 0x51,
                    last_confirmed: 0x49
                },
                freshness: Freshness::Stale { .. }
            }
        ));
    }
}

#[test]
fn a_matching_target_with_a_changed_call_assignment_is_not_confirmation() {
    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    let after = new().replace("51 51 50", "51 51 55");
    let steps = [old(), old(), write(), after.repeat(2)].concat();
    assert!(
        matches!(remap(&rig, &steps, 0x51), Err(ApiError::Refused { reason }) if reason.contains("unexpected changes"))
    );
    assert!(rig.one().button_lock(Extra::GameBudsRightSingle).is_some());
    let id = rig.one().peripheral.id;
    rig.recorded.then(&format!("{DONGLE}{}", old())).unwrap();
    rig.headsets.look(&id);
    rig.headsets.listed().wait().unwrap();
    assert!(rig.recorded.finished());
    assert!(rig.one().button_lock(LEFT).is_none());
    // A page with usable assignments needs no further query.
    rig.headsets.look(&id);
    rig.headsets.listed().wait().unwrap();
    assert!(rig.one().button_lock(LEFT).is_none());
}

#[test]
fn independent_handles_cannot_interleave_unsequenced_replies_or_writes() {
    use crate::headsets::game_buds::Access;
    use dc_transport::hid::HidBus;
    let dir = tempfile::tempdir().unwrap();
    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    let dongle = rig.recorded.dongles().unwrap().remove(0);
    let id = rig.one().peripheral.id;
    let access = || Access::Shared(dir.path().to_path_buf());
    let hold = access().lock(&dongle, id, true).unwrap().unwrap();
    for button in [true, false] {
        assert!(matches!(
            access().lock(&dongle, id, button),
            Err(ApiError::ControlChannelBusy)
        ));
    }
    drop(hold);
    assert!(access().lock(&dongle, id, true).is_ok());
    assert!(Access::ReadOnly.lock(&dongle, id, true).is_err());
}

#[test]
fn one_bud_going_away_clears_its_battery_and_blocks_writes() {
    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    assert!(remap(&rig, &old().replace("03 03 3d", "03 02 3d"), 0x51).is_err());
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(
        s.peripheral.batteries[1].reading,
        Reading::Error(ReadError::NotReported)
    );
    assert!(s.button_lock(LEFT).is_some());
}

#[test]
fn the_empty_table_marker_is_never_offered_as_an_edit() {
    let report = old().replace("cd cd 50 b5 b5 52", "cd cd 00 00 00 00");
    let rig = Rig::new(&format!("{DONGLE}{report}"));
    let s = rig.one();
    let what = Extra::GameBudsRightSingle;
    assert!(!s.button_takes(what, 0));
    assert!(s.button_takes(what, 0x51));
    assert!(rig.headsets.set_button(&s, what, 0).wait().is_err());
    assert_eq!(rig.one(), s);
}

#[test]
fn an_open_error_and_a_mid_transaction_disconnect_cannot_confirm() {
    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    assert!(matches!(
        remap(&rig, "denied\n", 0x51),
        Err(ApiError::Refused { .. })
    ));
    assert_eq!(rig.one().state, HeadsetState::NoAccess);
    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    let steps = [old(), old(), write(), "unplug\n".to_string()].concat();
    assert_eq!(remap(&rig, &steps, 0x51), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rig.one().state, HeadsetState::Unplugged);
}

#[test]
fn a_different_interface_cannot_supply_a_button_table() {
    let rig = Rig::new(&format!("{DONGLE}interface 0\n{}", old()));
    let s = rig.one();
    assert!(s.button_lock(LEFT).is_some());
    assert!(rig.headsets.set_button(&s, LEFT, 0x51).wait().is_err());
    assert_eq!(rig.one(), s);
}

#[test]
fn an_unsolicited_disconnect_invalidates_the_missing_buds_during_a_remap() {
    let extra = old().replace("out 00 b0\n", "");
    let right_off = extra.replace("03 03 3d", "03 02 3d");
    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    let steps = [old(), right_off].concat();
    assert!(remap(&rig, &steps, 0x51).is_err());
    let s = rig.one();
    assert_eq!(s.state, HeadsetState::On);
    assert_eq!(
        s.peripheral.batteries[1].reading,
        Reading::Error(ReadError::NotReported)
    );
    assert!(s.button_lock(LEFT).is_some());

    let both_off = extra.replace("03 03 3d", "02 02 3d");
    let rig = Rig::new(&format!("{DONGLE}{}", old()));
    let steps = [old(), old(), write(), new(), new(), both_off].concat();
    assert_eq!(remap(&rig, &steps, 0x51), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(rig.one().state, HeadsetState::Off);
    assert!(rig.one().button_lock(LEFT).is_some());
}
