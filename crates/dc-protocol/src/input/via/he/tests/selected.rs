//! derived-upstream: Keychron/MKF 09cef81f, `apps/keychron/analog_matrix/`
//! `analog_matrix.c` L1503-1594, `profile.c` L404-443, `analog_matrix_type.h`
//! L88-148. Synthetic HID reports, including their report number at byte 0.

use super::*;
use crate::input::keys::change_selected_depths;

/// Answer with the MKF payload and let the test alter one reply or device state.
fn run(
    kb: &mut Keyboard,
    mut dialog: Box<dyn KeyDialog>,
    mut alter: impl FnMut(&mut Keyboard, &mut Vec<u8>),
) -> KeyOutcome {
    kb.sent.clear();
    while let Some(next) = dialog.next() {
        let Some(frame) = next.frame else {
            dialog.answer(&[]);
            continue;
        };
        let sent = frame.bytes();
        assert!(guard::allowed(Family::Via, sent));
        kb.sent.push(sent.to_vec());
        assert!(kb.sent.len() < 600);
        let mut answer = if sent[1..3] == [0xa9, 0x14] && sent[11] == 0 {
            let mut reply = sent.to_vec();
            reply[3] = 0;
            reply
        } else {
            kb.respond(sent)
        };
        alter(kb, &mut answer);
        dialog.answer(&answer);
    }
    dialog.outcome()
}

#[test]
fn version_is_a_little_endian_word() {
    let mut kb = fifth();
    let dialog = read(&MODEL, 0, kb.ids).unwrap();
    let outcome = run(&mut kb, dialog, |_, answer| {
        if answer[1..3] == [0xa9, 1] {
            answer[4] = 1;
        }
    });
    assert!(
        matches!(outcome, KeyOutcome::Read(r) if r.profile_depth().is_none() && r.limits.is_none())
    );
    assert!(kb.sent.iter().all(|s| s[1..3] != [0xa9, 0x10]));
}

#[test]
fn a_rejected_set_cannot_reach_flash_even_when_ram_matches() {
    let mut kb = fifth();
    let mut backup = back_up(&kb.read()).unwrap();
    let all: Vec<_> = whole(&kb).into_iter().map(KeyPosition).collect();
    let dialog = change_depths(
        &MODEL,
        &mut backup,
        &all,
        DepthChange::To(PressDepth(120)),
        later(),
    )
    .unwrap();
    let outcome = run(&mut kb, dialog, |_, answer| {
        if answer[1..3] == [0xa9, 0x14] {
            answer[3] = 1;
        }
    });
    assert!(matches!(outcome, KeyOutcome::NotConfirmed(_)));
    assert_eq!(kb.changes(), [0x14]);
}

fn selected(old: &mut KeyBackup, places: &[u16], to: DepthChange) -> Box<dyn KeyDialog> {
    let positions: Vec<_> = places.iter().copied().map(KeyPosition).collect();
    change_selected_depths(&MODEL, old, &positions, to, later()).unwrap()
}

/// A is row 3, column 1. The profile starts with the global record, so
/// A's offset is 7 * (1 + 3*16 + 1) = 350. Its mask starts at byte 11+9.
fn set_a(
    kb: &mut Keyboard,
    dialog: Box<dyn KeyDialog>,
    args: [u8; 7],
    packed: [u8; 7],
) -> KeyReading {
    let mut expected = kb.ram.clone();
    let index = kb.current;
    expected[usize::from(index)][350..357].copy_from_slice(&packed);
    let outcome = run(kb, dialog, |board, answer| {
        if answer[1..3] == [0xa9, 0x14] {
            let mut sent = [0; 33];
            sent[1..4].copy_from_slice(&[0xa9, 0x14, index]);
            sent[4..11].copy_from_slice(&args);
            sent[21] = 2;
            assert_eq!(board.sent.last().unwrap(), &sent);
            board.ram[usize::from(index)][350..357].copy_from_slice(&packed);
        }
    });
    assert_eq!(kb.changes(), [0x14, 0x1f]);
    assert_eq!(kb.flash, expected);
    confirmed(outcome)
}

#[test]
fn edit_one_field_at_a_time_then_restore_inheritance_from_disk() {
    let mut kb = fifth();
    kb.current = 2;
    let before = kb.ram.clone();
    let mut old = back_up(&kb.read()).unwrap();
    assert_eq!(inherited(old.stored(), KeyPosition(A)), Some([true; 4]));
    // 1.23 mm -> 1230 raw -> 0x04ce, shifted two places in the record.
    let dialog = selected(&mut old, &[A], DepthChange::To(PressDepth(123)));
    let reading = set_a(
        &mut kb,
        dialog,
        [0, 0xce, 4, 0, 0, 0, 0],
        [0x38, 0x13, 0, 0, 0, 0, 0],
    );
    assert_eq!(depth(&reading, A).press, PressDepth(123));
    assert_eq!(reading.profile_depth().unwrap().0, PressDepth(170));
    assert_eq!(
        inherited(&reading.stored, KeyPosition(A)),
        Some([false, true, true, true])
    );
    assert_eq!(
        changed_depths(&old, &reading).unwrap(),
        [(KeyPosition(A), Some(PressDepth(170)))]
    );
    // Only the low two bits change. Distances still come from the default.
    let dialog = selected(&mut old, &[A], DepthChange::Rapid(true));
    let reading = set_a(
        &mut kb,
        dialog,
        [2, 0xce, 4, 0, 0, 0, 0],
        [0x3a, 0x13, 0, 0, 0, 0, 0],
    );
    assert!(depth(&reading, A).rapid);
    assert_eq!(
        changed_rapid(&old, &reading).unwrap(),
        [(KeyPosition(A), false)]
    );
    let dialog = selected(
        &mut old,
        &[A],
        DepthChange::Distances(RapidDistances {
            press: Some(PressDepth(47)),
            release: None,
        }),
    );
    let reading = set_a(
        &mut kb,
        dialog,
        [2, 0xce, 4, 0xd6, 1, 0, 0],
        [0x3a, 0x13, 0xd6, 1, 0, 0, 0],
    );
    let moves = depth(&reading, A).moves.unwrap();
    assert_eq!((moves.press.count, moves.release.count), (470, 30));
    let dialog = selected(
        &mut old,
        &[A],
        DepthChange::Distances(RapidDistances {
            press: None,
            release: Some(PressDepth(39)),
        }),
    );
    let reading = set_a(
        &mut kb,
        dialog,
        [2, 0xce, 4, 0xd6, 1, 0x86, 1],
        [0x3a, 0x13, 0xd6, 0x81, 0x61, 0, 0],
    );
    let moves = depth(&reading, A).moves.unwrap();
    assert_eq!((moves.press.count, moves.release.count), (470, 390));
    let mut copy = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
    let dialog = selected(&mut copy, &[A], DepthChange::Original);
    let reading = set_a(&mut kb, dialog, [0; 7], [0; 7]);
    assert_eq!(kb.ram, before);
    assert_eq!(
        original_slots(kb.ids, old.stored(), &reading.stored),
        [] as [KeyPosition; 0]
    );
}

#[test]
fn one_report_per_switch_and_a_single_store_after_all_1191_bytes_match() {
    let mut kb = fifth();
    let mut old = back_up(&kb.read()).unwrap();
    let before = kb.ram.clone();
    let dialog = selected(&mut old, &[D, A], DepthChange::To(PressDepth(123)));
    let mut acked = 0;
    let mut offset = 0;
    let outcome = run(&mut kb, dialog, |board, answer| {
        match answer[1..3] {
            [0xa9, 0x14] => {
                let sent = board.sent.last().unwrap();
                let mut mask = [0; 21];
                if acked == 0 {
                    mask[9] = 2;
                    board.ram[0][350..357].copy_from_slice(&[0x38, 0x13, 0, 0, 0, 0, 0]);
                } else {
                    mask[9] = 8;
                    // D keeps mode 2, 40 raw down, 10 raw up.
                    assert_eq!(sent[4..12], [2, 0xce, 4, 40, 0, 10, 0, 0]);
                    board.ram[0][364..371].copy_from_slice(&[0x3a, 0x13, 40, 0x80, 2, 0, 0]);
                }
                assert_eq!(sent[12..], mask);
                acked += 1;
            }
            [0xa9, 0x12] if acked == 2 => {
                assert_eq!(u16::from_le_bytes([answer[4], answer[5]]), offset);
                offset += u16::from(answer[6]);
            }
            [0xa9, 0x1f] => assert_eq!(offset, 1191),
            _ => {}
        }
    });
    let reading = confirmed(outcome);
    assert_eq!(kb.changes(), [0x14, 0x14, 0x1f]);
    assert_eq!(
        original_slots(kb.ids, old.stored(), &reading.stored),
        [KeyPosition(A), KeyPosition(D)]
    );
    let dialog = restore(&MODEL, 0, &mut old, later()).unwrap();
    let outcome = run(&mut kb, dialog, |board, answer| {
        if answer[1..3] == [0xa9, 0x14] {
            let at = if answer[21] == 2 { 350 } else { 364 };
            board.ram[0][at..at + 7].copy_from_slice(&before[0][at..at + 7]);
        }
    });
    confirmed(outcome);
    assert_eq!(kb.flash, before);
    assert_eq!(kb.changes(), [0x14, 0x14, 0x1f]);
}

#[test]
fn version_five_guard_requires_one_analog_switch_and_exact_padding() {
    // 1.23 mm, press 0.47 mm, release 0.39 mm at row 3 column 1.
    let mut command = [0; 31];
    command[..10].copy_from_slice(&[0x14, 2, 2, 0xce, 4, 0xd6, 1, 0x86, 1, 0]);
    command[19] = 2;
    assert!(allowed(&command));
    for (i, byte) in [
        (1, 3),
        (2, 3),
        (4, 0x20),
        (6, 8),
        (8, 8),
        (9, 1),
        (9, 2),
        (19, 0),
        (19, 3),
        (10, 1),
        (30, 1),
    ] {
        let mut wrong = command;
        wrong[i] = byte;
        assert!(!allowed(&wrong), "{i} = {byte}");
    }
    // The v4 guard also accepts some all-zero fields with a single set
    // bit elsewhere. The pre-encode v5 check must reject those layouts.
    for (at, bit) in [
        (1, 64),
        (1, 128),
        (2, 1),
        (5, 1),
        (17, 1),
        (18, 1),
        (19, 1),
        (20, 1),
    ] {
        for mut args in [[0; 30], command[1..].try_into().unwrap()] {
            args[18] = 0;
            args[9 + at] = bit;
            assert!(fine::Travel::of(&args).is_none());
        }
    }
    for command in [0xa901, 0xa910, 0xa912, 0xa914, 0xa91f] {
        let entry = super::super::super::SENT
            .iter()
            .find(|s| s.command == command)
            .unwrap();
        assert!(
            entry
                .proofs
                .iter()
                .any(|p| p.url.contains("/Keychron/MKF/")
                    && crate::sources::official(p.url).is_some())
        );
    }
}

#[test]
fn only_the_exact_model_switches_are_addressable() {
    // MKF 09cef81f q1_he_8k/*/config.h: KB_ANALOG_MATRIX_MASK differs
    // from the physical VIA map by the knob at row zero, column 14.
    for pid in [0x1010, 0x1011, 0x1012, 0x1013, 0x1016] {
        let mut kb = fifth();
        kb.ids.1 = pid;
        let reading = kb.read();
        let mut old = back_up(&reading).unwrap();
        let physical = whole(&kb);
        let switches: Vec<_> = physical.iter().copied().filter(|&p| p != 14).collect();
        assert_eq!(
            reading
                .depths
                .iter()
                .map(|d| d.position.0)
                .collect::<Vec<_>>(),
            switches
        );
        assert_eq!(switches.contains(&31), pid == 0x1012);
        let ask = |old: &mut KeyBackup, places: &[KeyPosition], how| {
            change_selected_depths(&MODEL, old, places, how, later()).err()
        };
        let act = DepthChange::To(PressDepth(123));
        for p in [14, 15, 96, 255, 256, u16::MAX] {
            assert_eq!(
                ask(&mut old, &[KeyPosition(A), KeyPosition(p)], act),
                Some(NotChanged::NoSuchKey)
            );
        }
        let a = [KeyPosition(A)];
        assert_eq!(ask(&mut old, &[], act), Some(NotChanged::NoSuchKey));
        assert_eq!(ask(&mut old, &[a[0]; 2], act), Some(NotChanged::NoSuchKey));
        assert_eq!(
            ask(&mut old, &a, DepthChange::To(PressDepth(9))),
            Some(NotChanged::Depth)
        );
        assert_eq!(
            ask(&mut old, &a, DepthChange::To(PressDepth(341))),
            Some(NotChanged::Depth)
        );
        assert_eq!(
            ask(
                &mut old,
                &a,
                DepthChange::Distances(RapidDistances::both(PressDepth(201)))
            ),
            Some(NotChanged::Steps)
        );
        assert_eq!(
            ask(&mut old, &a, DepthChange::Bottom(PressDepth(100))),
            Some(NotChanged::NotPossible)
        );
        let too_deep = ask(&mut old, &a, DepthChange::To(PressDepth(340)));
        assert_eq!(too_deep, (pid != 0x1016).then_some(NotChanged::Depth));
    }
}

#[test]
fn jobs_unknown_slots_and_pairs_are_excluded_before_the_first_set() {
    let mut kb = fifth();
    let mut old = back_up(&kb.read()).unwrap();
    let edit = DepthChange::Rapid(true);
    // An advanced mode, its payload alone, reserved mode, an inexact
    // actuation (0.121 mm), out-of-bounds rapid sensitivity and a pair.
    for (at, bytes) in [
        (369, &[0x30][..]),
        (370, &[3]),
        (364, &[3]),
        (364, &[0xe6]),
        (367, &[0x90]),
        (1099, &[11, 27, 3]),
    ] {
        let mut other = kb.clone();
        other.ram[0][at..at + bytes.len()].copy_from_slice(bytes);
        let reading = other.read();
        assert!(!reading.depths.iter().any(|d| d.position == KeyPosition(D)));
        let mut copy = back_up(&reading).unwrap();
        assert!(
            change_selected_depths(&MODEL, &mut copy, &[KeyPosition(D)], edit, later()).is_err()
        );
        let outcome = other.talk(selected(&mut old, &[A, D], edit));
        assert!(matches!(outcome, KeyOutcome::Refused(_)));
        assert_eq!(other.changes(), [] as [u8; 0]);
    }
}

#[test]
fn profile_change_or_unexpected_bytes_before_set_never_write() {
    for test in 0..8 {
        let mut kb = fifth();
        let mut old = back_up(&kb.read()).unwrap();
        let dialog = selected(&mut old, &[A], DepthChange::Rapid(true));
        let mut profiles = 0;
        let result = run(&mut kb, dialog, |board, answer| {
            if answer[1..3] == [0xa9, 0x10] {
                profiles += 1;
                match test {
                    0 => answer[3] = 1,
                    1 => answer[4] = 4,
                    2 => answer[5] -= 1,
                    3 => answer[9] = 2,
                    4 if profiles == 2 => answer[3] = 1,
                    _ => {}
                }
            }
            if answer[1] == 0x11 && test == 5 {
                board.ram[0][350] = 1;
            }
            if answer[1..3] == [0xa9, 0x12] {
                if test == 6 {
                    answer[4] ^= 1;
                }
                if test == 7 {
                    answer.pop();
                }
            }
        });
        assert!(
            matches!(result, KeyOutcome::Refused(_) | KeyOutcome::NotRead(_)),
            "{test}"
        );
        assert_eq!(kb.changes(), [] as [u8; 0]);
    }
}

#[test]
fn stale_ack_or_changed_readback_stops_without_saving() {
    for test in 0..10 {
        let mut kb = fifth();
        let mut old = back_up(&kb.read()).unwrap();
        let dialog = selected(&mut old, &[A], DepthChange::Rapid(true));
        let mut sent = false;
        let result = run(&mut kb, dialog, |board, answer| {
            if answer[1..3] == [0xa9, 0x14] {
                sent = true;
                board.ram[0][350] = 2;
                match test {
                    0 => answer[3] = 1,
                    1 => answer[21] = 8,
                    2 => answer.clear(),
                    3 => board.ram[0][1190] ^= 1,
                    4 => board.ram[0][364] ^= 1,
                    5 => board.ram[0][350] = 0,
                    _ => {}
                }
            } else if sent && answer[1..3] == [0xa9, 0x12] {
                if test == 6 {
                    answer[3] = 2;
                }
                if test == 7 {
                    answer.truncate(32);
                }
            } else if sent && matches!((test, &answer[1..3]), (8, [0xa9, 0x10]) | (9, [0xa9, 0x1f]))
            {
                answer[3] = 1;
            }
        });
        assert!(matches!(result, KeyOutcome::NotConfirmed(_)), "{test}");
        if test == 9 {
            assert_eq!(kb.changes(), [0x14, 0x1f]);
        } else {
            assert_eq!(kb.changes(), [0x14]);
        }
    }
}

#[test]
fn a_restored_remap_counts_as_a_write_even_if_travel_fails_later() {
    for test in 0..4 {
        let mut kb = fifth();
        let mut old = back_up(&kb.read()).unwrap();
        let original = kb.codes.clone();
        kb.codes[usize::from(A)] = 0x1e;
        kb.ram[0][350] = 2;
        if test == 0 {
            // Reserved global mode makes travel planning fail.
            kb.ram[0][0] |= 3;
        }
        let dialog = restore(&MODEL, 0, &mut old, later()).unwrap();
        let mut remapped = false;
        let outcome = run(&mut kb, dialog, |board, reply| {
            remapped |= reply[1] == 5;
            if remapped {
                match (test, &reply[1..3]) {
                    (1, [0xa9, 0x12]) => reply.clear(),
                    (2, [0xa9, 0x10]) => reply[3] = 1,
                    (3, [0xa9, 0x14]) => board.ram[0][350] = 0,
                    _ => {}
                }
            }
        });
        assert_eq!(kb.codes, original);
        if test == 3 {
            confirmed(outcome);
            assert_eq!(kb.changes(), [0x14, 0x1f]);
        } else {
            assert!(matches!(outcome, KeyOutcome::NotConfirmed(_)), "{test}");
            assert_eq!(kb.changes(), [] as [u8; 0]);
        }
    }
}

#[test]
fn unsafe_inheritance_leaves_only_that_key_out_of_a_restore() {
    let mut kb = fifth();
    // A originally overrides the depth at 1.23 mm, D inherits.
    kb.ram[0][350..352].copy_from_slice(&[0x38, 0x13]);
    kb.ram[0][364..371].fill(0);
    let mut old = back_up(&kb.read()).unwrap();
    // Both are now at 1.20 mm. The new default of 1.705 mm cannot
    // be represented in hundredths, so D cannot safely inherit it.
    kb.ram[0][..2].copy_from_slice(&[0xa5, 0x1a]);
    for at in [350, 364] {
        kb.ram[0][at..at + 2].copy_from_slice(&[0xc0, 0x12]);
    }
    let now = kb.read();
    let plan = crate::input::keys::plan(&old, &now).unwrap();
    assert_eq!(plan.left_out, [KeyPosition(D)]);
    assert_eq!(plan.depths.len(), 1);
    assert_eq!(u16::from(plan.depths[0].position), A);
    assert_eq!(
        original_slots(kb.ids, old.stored(), &now.stored),
        [KeyPosition(A)]
    );
    let selected = selected(&mut old.clone(), &[A, D], DepthChange::Original);
    assert!(matches!(
        kb.talk(selected),
        KeyOutcome::Refused(NotChanged::NoWayBack)
    ));
    assert_eq!(kb.changes(), [] as [u8; 0]);
    let dialog = restore(&MODEL, 0, &mut old, later()).unwrap();
    let outcome = run(&mut kb, dialog, |board, reply| {
        if reply[1..3] == [0xa9, 0x14] {
            assert_eq!(reply[21], 2);
            board.ram[0][350..352].copy_from_slice(&[0x38, 0x13]);
        }
    });
    assert!(matches!(outcome, KeyOutcome::Differs(_, left) if left == [KeyPosition(D)]));
    assert_eq!(kb.changes(), [0x14, 0x1f]);
    assert_eq!(kb.flash[0][364..366], [0xc0, 0x12]);
}

#[test]
fn a_valid_ansi_default_above_the_shared_write_limit_keeps_its_map_and_copy() {
    // MKF q1_he_8k/ansi/config.h: SW0, SW1, SW2 support 3100 raw.
    let mut kb = fifth();
    kb.current = 2;
    kb.ram[2][..2].copy_from_slice(&[0x71, 0x30]);
    let reading = kb.read();
    assert_eq!(reading.map.profile, 2);
    assert_eq!(depth(&reading, A).press, PressDepth(310));
    assert!(reading.limits.is_none() && reading.profile_depth().is_none());
    let full = back_up(&reading).unwrap();
    let mut file = serde_json::to_value(&full).unwrap();
    file["profile_bytes"] = serde_json::json!([255, 2, 0x71, 0x30, 20, 0x80, 7, 0, 0]);
    file.as_object_mut().unwrap().remove("depths");
    let mut legacy: KeyBackup = serde_json::from_value(file).unwrap();
    assert_eq!(legacy.profile(), 2);
    assert_eq!(legacy.keys(), full.keys());
    assert!(legacy.has_profile_default());
    assert!(legacy.original_profile_depth().is_none());
    let upgraded = upgrade(kb.ids, legacy.stored(), full.stored()).unwrap();
    assert_eq!(upgraded, full.stored());
    let to = DepthChange::To(PressDepth(120));
    let all: Vec<_> = whole(&kb).into_iter().map(KeyPosition).collect();
    assert!(change_depths(&MODEL, &mut legacy, &all, to, later()).is_err());
    // A safe backup does not make a new, out-of-range global safe to write.
    let mut other = fifth();
    other.current = 2;
    let mut before = back_up(&other.read()).unwrap();
    let dialog = change_depths(&MODEL, &mut before, &all, to, later()).unwrap();
    assert!(matches!(
        kb.talk(dialog),
        KeyOutcome::Refused(NotChanged::NoWayBack)
    ));
    assert_eq!(kb.changes(), [] as [u8; 0]);
    let original = kb.codes.clone();
    kb.codes[usize::from(A)] = 0x1e;
    let dialog = restore(&MODEL, 0, &mut legacy, later()).unwrap();
    confirmed(kb.talk(dialog));
    assert_eq!(kb.codes, original);
    assert_eq!(kb.changes(), [] as [u8; 0]);
}

#[test]
fn even_an_unchanged_key_rechecks_the_bytes_and_active_profile_without_saving() {
    for test in 0..3 {
        let mut kb = fifth();
        let mut old = back_up(&kb.read()).unwrap();
        let dialog = selected(&mut old, &[A], DepthChange::Original);
        let outcome = run(&mut kb, dialog, |board, reply| {
            if reply[1] == 0x11 {
                match test {
                    1 => board.current = 1,
                    2 => board.ram[0][350] = 2,
                    _ => {}
                }
            }
        });
        match test {
            0 => assert!(matches!(outcome, KeyOutcome::Read(_))),
            1 => assert!(matches!(
                outcome,
                KeyOutcome::Refused(NotChanged::OtherProfile)
            )),
            _ => assert!(matches!(outcome, KeyOutcome::NotRead(_))),
        }
        assert_eq!(kb.changes(), [] as [u8; 0]);
    }
}

#[test]
fn a_profile_switch_during_the_via_read_discards_the_snapshot() {
    let mut kb = fifth();
    let dialog = read(&MODEL, 0, kb.ids).unwrap();
    let outcome = run(&mut kb, dialog, |board, reply| {
        if reply[1] == 0x11 {
            board.current = 1;
        }
    });
    assert_eq!(kb.current, 1);
    assert!(matches!(outcome, KeyOutcome::NotRead(_)));
    assert_eq!(kb.changes(), [] as [u8; 0]);
}

#[test]
fn an_echo_without_an_exact_intermediate_profile_stops_before_the_next_key() {
    for byte in [350, 364, 1190] {
        let mut kb = fifth();
        let mut old = back_up(&kb.read()).unwrap();
        let dialog = selected(&mut old, &[A, D], DepthChange::To(PressDepth(123)));
        let outcome = run(&mut kb, dialog, |board, reply| {
            if reply[1..3] == [0xa9, 0x14] {
                // A at 1.23 mm (1230 << 2). Corrupt A itself, a field of D
                // the next setter would overwrite, or the last opaque byte.
                board.ram[0][350..357].copy_from_slice(&[0x38, 0x13, 0, 0, 0, 0, 0]);
                board.ram[0][byte] ^= 1;
            }
        });
        assert!(matches!(outcome, KeyOutcome::NotConfirmed(_)));
        assert_eq!(kb.changes(), [0x14]);
    }
}
