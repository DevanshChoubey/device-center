//! Synthetic Q1 HE 8K ANSI. Derived-upstream from `Keychron/MKF` at `09cef81f`,
//! `apps/keychron/analog_matrix/{analog_matrix.c,analog_matrix_type.h,profile.c}`
//! and `apps/keychron/keyboard/keymap/q1_he_8k/ansi/config.h`. VIA messages as in
//! `docs/research/input/via.md`. No hardware was used.

use super::*;

pub(super) const IDS: (u16, u16) = (0x3434, 0x1010);
const A: KeyPosition = KeyPosition(49);
const D: KeyPosition = KeyPosition(51);
const KNOB: KeyPosition = KeyPosition(14);
const SIZE: usize = 97 * 7 + 20 * 21 + 20 * 3 + 32;

pub(super) struct Profile {
    index: u8,
    ram: [u8; SIZE],
    writes: usize,
    stores: usize,
    lose_store_reply: bool,
    d_usage: u8,
}

fn slot(mode: u8, act: u16, down: u16, up: u16) -> [u8; 7] {
    let word =
        u64::from(mode) | (u64::from(act) << 2) | (u64::from(down) << 16) | (u64::from(up) << 30);
    word.to_le_bytes()[..7].try_into().unwrap()
}

impl Profile {
    pub(super) fn new() -> Self {
        let mut ram = [0; SIZE];
        ram[..7].copy_from_slice(&slot(1, 1700, 400, 300));
        Self {
            index: 0,
            ram,
            writes: 0,
            stores: 0,
            lose_store_reply: false,
            d_usage: 4,
        }
    }

    pub(super) fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let mut answer = sent.to_vec();
        match sent[1] {
            1 => answer[3] = 12,
            0x11 => answer[2] = 4,
            // Initially all keys type A on layer 1 and are transparent above it.
            0x12 => {
                let from = usize::from(u16::from_be_bytes([sent[2], sent[3]])) / 2;
                for i in 0..usize::from(sent[4]) / 2 {
                    answer[6 + i * 2] = match from + i {
                        51 => self.d_usage,
                        0..51 | 52..96 => 4,
                        _ => 1,
                    };
                }
            }
            4 if sent[2..5] == [0, 3, 3] => answer[6] = self.d_usage,
            4 if sent[3] < 6 && sent[4] < 16 => answer[6] = if sent[2] == 0 { 4 } else { 1 },
            4 => {}
            5 if sent[2..6] == [0, 3, 3, 0] => self.d_usage = sent[6],
            0xa9 => match sent[2] {
                1 => answer[3] = 5,
                0x10 => {
                    let [lo, hi] = u16::try_from(SIZE).unwrap().to_le_bytes();
                    answer[3..10].copy_from_slice(&[self.index, 3, lo, hi, 20, 20, 3]);
                }
                0x12 => {
                    let from = usize::from(u16::from_le_bytes([sent[4], sent[5]]));
                    let count = usize::from(sent[6]);
                    answer[7..7 + count].copy_from_slice(&self.ram[from..from + count]);
                }
                0x14 => {
                    self.writes += 1;
                    let word = |i: usize| u16::from_le_bytes([sent[i], sent[i + 1]]);
                    let value = slot(sent[4], word(5), word(7), word(9));
                    if sent[11] == 1 {
                        self.ram[..7].copy_from_slice(&value);
                    } else {
                        for p in 0..96 {
                            if sent[12 + p / 16 * 3 + p % 16 / 8] & (1 << (p % 8)) != 0 {
                                self.ram[7 * (p + 1)..7 * (p + 2)].copy_from_slice(&value);
                            }
                        }
                    }
                    answer[3] = 0;
                }
                0x1f => {
                    self.stores += 1;
                    if std::mem::take(&mut self.lose_store_reply) {
                        return Vec::new();
                    }
                    answer[3] = 0;
                }
                _ => panic!("{sent:?}"),
            },
            _ => answer[1] = 0xff,
        }
        answer
    }
}

impl Rig {
    fn profile<T>(&self, f: impl FnOnce(&mut Profile) -> T) -> T {
        self.keyboard.with(|k| f(k.q1.as_mut().unwrap()))
    }

    fn keys(&self) -> InputKeys {
        self.service.snapshots().remove(0).keys.unwrap()
    }

    fn copy_file(&self) -> std::path::PathBuf {
        self.dir
            .path()
            .join("key-backups")
            .join(format!("{}-0.json", self.id))
    }
}

#[test]
fn selected_keys_and_profile_default_are_independent() {
    let r = rig(IDS);
    r.service.read_keys(r.id).wait().unwrap();
    let all = r.keys().profile_depth_keys().unwrap();
    let pair = KeySet::of([A, D]).unwrap();
    let confirmed = Ok(WriteOutcome::Confirmed);
    let act = DepthChange::To(PressDepth(121));
    let change = |set, how| {
        r.clock.advance(2000);
        r.service.set_depths(r.id, set, how).wait()
    };
    assert!(all.contains(KNOB));
    assert!(change(pair.toggled(KNOB), act).is_err());
    assert!(change(all, DepthChange::Rapid(true)).is_err());
    assert_eq!(r.profile(|p| p.writes), 0);
    assert_eq!(change(pair, act), confirmed);
    assert_eq!(r.profile(|p| p.stores), 1);
    assert_eq!(
        r.keys().changed_depths,
        [(A, Some(PressDepth(170))), (D, Some(PressDepth(170)))]
    );
    assert_eq!(change(all, DepthChange::To(PressDepth(201))), confirmed);
    assert_eq!(r.keys().profile_depth.unwrap().0, PressDepth(201));
    assert_eq!(
        r.keys().changed_depths,
        [(A, Some(PressDepth(201))), (D, Some(PressDepth(201)))]
    );
    r.clock.advance(2000);
    assert_eq!(
        r.service.set_depth(r.id, A, DepthChange::Original).wait(),
        confirmed
    );
    assert_eq!(r.profile(|p| p.ram[350..357].to_vec()), [0; 7]);
    assert_eq!(r.keys().changed_depths, [(D, Some(PressDepth(201)))]);
    assert_eq!(change(pair, DepthChange::Original), confirmed);
    assert_eq!(r.keys().changed_depths, []);
    assert_eq!(r.keys().profile_depth.unwrap().0, PressDepth(201));
    assert_eq!(change(all, DepthChange::Original), confirmed);
    assert_eq!(r.profile(|p| p.ram), Profile::new().ram);
}

#[test]
fn a_profile_switch_before_the_first_backup_cancels_the_request() {
    let r = rig(IDS);
    r.service.read_keys(r.id).wait().unwrap();
    r.profile(|p| p.index = 1);
    let result = r
        .service
        .set_depth(r.id, A, DepthChange::Rapid(true))
        .wait();
    assert!(matches!(result, Err(ApiError::Refused { .. })));
    assert_eq!(r.profile(|p| p.writes), 0);
}

#[test]
fn a_legacy_copy_keeps_the_original_default_and_gains_the_untouched_slots() {
    let r = rig(IDS);
    r.service.read_keys(r.id).wait().unwrap();
    let all = r.keys().profile_depth_keys().unwrap();
    let confirmed = Ok(WriteOutcome::Confirmed);
    let act = DepthChange::To(PressDepth(121));
    assert_eq!(r.service.set_depths(r.id, all, act).wait(), confirmed);
    // Original v5 format: 255, profile number, then only the global record.
    let file = r.copy_file();
    let mut legacy: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    legacy["profile_bytes"] = serde_json::json!([255, 0, 0x91, 0x1a, 0x90, 1, 75, 0, 0]);
    legacy.as_object_mut().unwrap().remove("depths");
    std::fs::write(&file, serde_json::to_vec(&legacy).unwrap()).unwrap();
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!(r.keys().original_profile_depth, Some(PressDepth(170)));
    assert_eq!(r.keys().original_inherited(A), Some([true; 4]));
    assert!(!r.keys().slot_changed(A));
    let change = |how| {
        r.clock.advance(2000);
        r.service.set_depth(r.id, A, how).wait()
    };
    assert_eq!(change(DepthChange::Rapid(true)), confirmed);
    let distances = RapidDistances {
        press: Some(PressDepth(29)),
        release: None,
    };
    assert_eq!(change(DepthChange::Distances(distances)), confirmed);
    assert_eq!(r.profile(|p| p.ram[350..357].to_vec()), slot(2, 0, 290, 0));
    let snapshot = r.service.snapshots().remove(0);
    assert!(snapshot.depth_page_not_tried().is_some());
    let output = json_outcome(&snapshot, WriteOutcome::Confirmed);
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    let keys = &json["device"]["keys"];
    assert_eq!(keys["rapid_not_tried"], true);
    assert_eq!(keys["depths_not_tried"], true);
    let a = keys["depths"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["position"] == 49)
        .unwrap();
    assert_eq!(a["inherited"]["press"], true);
    assert_eq!(a["inherited"]["down"], false);
    assert_eq!(a["original_inherited"]["down"], true);
    assert_eq!(a["override_changed"], true);
    assert_eq!(r.keys().changed_depths, []);
    assert_eq!(r.keys().changed_rapid, [(A, false)]);
    assert_eq!(r.keys().changed_moves[0].1.press.count, 400);
    assert_eq!(change(DepthChange::Original), confirmed);
    r.clock.advance(2000);
    assert_eq!(
        r.service
            .set_depths(r.id, all, DepthChange::Original)
            .wait(),
        confirmed
    );
    assert_eq!(r.profile(|p| p.ram), Profile::new().ram);
}

#[test]
fn an_override_equal_to_the_default_still_has_an_original() {
    let r = rig(IDS);
    let set = DepthChange::To(PressDepth(120));
    assert_eq!(
        r.service.set_depth(r.id, A, set).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    // Simulate a later change to the profile in another application.
    r.profile(|p| p.ram[..7].copy_from_slice(&slot(1, 1200, 400, 300)));
    r.service.read_keys(r.id).wait().unwrap();
    let keys = r.keys();
    assert_eq!(keys.changed_depths, []);
    assert!(keys.slot_changed(A));
    assert_eq!(keys.inherited(A), Some([false, true, true, true]));
    assert_eq!(keys.original_inherited(A), Some([true; 4]));
    assert_eq!(
        r.service.restore_keys(r.id).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(r.profile(|p| p.ram[350..357].to_vec()), [0; 7]);
    assert_eq!(r.keys().profile_depth.unwrap().0, PressDepth(120));
}

// The keys can follow the depth of the profile. A ready set would end that for every key it changes.
#[test]
fn no_ready_set_is_offered_where_keys_follow_the_profile() {
    let r = rig(IDS);
    r.service.read_keys(r.id).wait().unwrap();
    for set in super::super::ReadySet::ALL {
        assert!(r.keys().ready_plan(set).is_err(), "{set:?}");
        let end = r.service.use_ready_set(r.id, set).wait();
        assert!(matches!(end, Err(ApiError::Refused { .. })), "{end:?}");
    }
    assert_eq!(r.profile(|p| p.writes), 0);
}

#[test]
fn a_valid_backup_for_another_q1_variant_cannot_drive_this_one() {
    let r = rig(IDS);
    let set = DepthChange::To(PressDepth(120));
    assert_eq!(
        r.service.set_depth(r.id, A, set).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    let file = r.copy_file();
    let mut other: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    // ANSI v2 has the same key mask. A copy of it can be valid in its own right.
    other["layout"]["Via"]["product"] = serde_json::json!(0x1016);
    assert!(serde_json::from_value::<dc_protocol::input::keys::KeyBackup>(other.clone()).is_err());
    other["profile_bytes"][2] = serde_json::json!(0x16);
    let backup: dc_protocol::input::keys::KeyBackup =
        serde_json::from_value(other.clone()).unwrap();
    assert_eq!(backup.via_ids(), Some((0x3434, 0x1016)));
    std::fs::write(&file, serde_json::to_vec(&other).unwrap()).unwrap();
    r.clock.advance(2000);
    assert!(matches!(
        r.service.set_depth(r.id, A, DepthChange::Original).wait(),
        Err(ApiError::Refused { .. })
    ));
    assert_eq!(r.profile(|p| p.writes), 1);
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!(r.keys().original_inherited(A), None);
    assert_eq!(r.keys().original_profile_depth, None);
}

#[test]
fn another_slot_copy_prevents_guessing_at_missing_legacy_overrides() {
    let r = rig(IDS);
    let set = DepthChange::To(PressDepth(120));
    assert_eq!(
        r.service.set_depth(r.id, A, set).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    let file = r.copy_file();
    let another = file.with_file_name("02000000000000000000000000000001-0.json");
    std::fs::copy(&file, another).unwrap();
    let mut legacy: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    legacy["profile_bytes"] = serde_json::json!([255, 0, 0x91, 0x1a, 0x90, 1, 75, 0, 0]);
    legacy.as_object_mut().unwrap().remove("depths");
    std::fs::write(&file, serde_json::to_vec(&legacy).unwrap()).unwrap();
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!(r.keys().original_profile_depth, Some(PressDepth(170)));
    assert_eq!(r.keys().original_inherited(A), None);
    assert!(r.keys().can_react(A, DepthChange::Original).is_err());
    assert!(r.keys().can_react(A, set).is_err());
    assert_eq!(r.profile(|p| p.writes), 1);
}

#[test]
fn a_moved_copy_can_differ_only_in_which_fields_follow_the_default() {
    let r = rig(IDS);
    r.profile(|p| p.ram[350..357].copy_from_slice(&slot(0, 1700, 0, 0)));
    r.service
        .choose_key_copy(r.id, KeyCopyChoice::New)
        .wait()
        .unwrap();
    assert_eq!(
        r.keys().original_inherited(A),
        Some([false, true, true, true])
    );
    let file = r.copy_file();
    let old = DeviceId::from_bytes([3; 16]);
    std::fs::rename(&file, file.with_file_name(format!("{old}-0.json"))).unwrap();
    r.profile(|p| p.ram[350..357].fill(0));
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!(r.keys().older[0].differing, [A]);
    r.service
        .choose_key_copy(r.id, KeyCopyChoice::Older(old))
        .wait()
        .unwrap();
    assert_eq!(
        r.keys().original_inherited(A),
        Some([false, true, true, true])
    );
    assert!(r.keys().slot_changed(A));
    assert_eq!(
        r.service.set_depth(r.id, A, DepthChange::Original).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(r.profile(|p| p.ram[350..357].to_vec()), slot(0, 1700, 0, 0));
}

#[test]
fn an_unrepresentable_default_leaves_explicit_overrides_independent() {
    let r = rig(IDS);
    r.profile(|p| {
        // 1.705 mm is not a whole number of hundredths. Only A can be shown.
        p.ram[..7].copy_from_slice(&slot(1, 1705, 400, 300));
        p.ram[350..357].copy_from_slice(&slot(0, 1710, 0, 0));
    });
    r.service.read_keys(r.id).wait().unwrap();
    let keys = r.keys();
    assert!(keys.uses_profile_defaults());
    assert!(keys.profile_depth_keys().is_none());
    let act = DepthChange::To(PressDepth(121));
    assert!(keys.can_react(D, act).is_err());
    assert!(keys.can_react(A, act).is_ok());
    let one = KeySet::of([A]).unwrap();
    assert_eq!(
        r.service.set_depths(r.id, one, act).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(r.profile(|p| p.ram[..7].to_vec()), slot(1, 1705, 400, 300));
    assert_eq!(r.profile(|p| p.ram[350..357].to_vec()), slot(0, 1210, 0, 0));
}

#[test]
fn a_via_remap_does_not_confirm_an_interrupted_profile_store() {
    let r = rig(IDS);
    r.profile(|p| p.lose_store_reply = true);
    let change = || {
        r.clock.advance(2000);
        r.service
            .set_depth(r.id, A, DepthChange::To(PressDepth(123)))
            .wait()
    };
    assert_eq!(change(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(r.profile(|p| (p.writes, p.stores)), (1, 1));
    r.service.read_keys(r.id).wait().unwrap();
    assert!(r.keys().cut_off);
    r.clock.advance(2000);
    assert_eq!(
        r.service.set_key(r.id, D, KeyChange::Off).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(r.profile(|p| (p.d_usage, p.stores)), (0, 1));
    assert!(r.keys().cut_off);
    // The requested value is already in RAM. Store it without a second setter.
    assert_eq!(change(), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.profile(|p| (p.writes, p.stores)), (1, 2));
    assert!(!r.keys().cut_off);
    assert_eq!(change(), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.profile(|p| (p.writes, p.stores)), (1, 2));
    assert!(!r.keys().cut_off);
}

#[test]
fn an_inherited_original_is_not_offered_under_an_imprecise_new_default() {
    let r = rig(IDS);
    let act = DepthChange::To(PressDepth(123));
    assert_eq!(
        r.service.set_depth(r.id, A, act).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    r.profile(|p| p.ram[..7].copy_from_slice(&slot(1, 1705, 400, 300)));
    r.service.read_keys(r.id).wait().unwrap();
    let keys = r.keys();
    assert_eq!(keys.inherited(A), Some([false, true, true, true]));
    assert_eq!(keys.original_inherited(A), None);
    assert!(keys.can_react(A, DepthChange::Original).is_err());
    assert!(keys.can_react(A, act).is_err());
    assert_eq!(keys.changed_depths, []);
    assert_eq!(r.profile(|p| p.writes), 1);
}
