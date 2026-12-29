use dc_core::input_keys::KeyDepth;

use super::*;
use crate::input::keys::changed_bottoms;

const F: KeyPosition = KeyPosition(27);

fn zone(depth: u16) -> DepthChange {
    DepthChange::Bottom(PressDepth(depth))
}

fn zone_of(board: &Board, place: usize) -> u16 {
    u16::from_le_bytes(board.ends[1].as_chunks::<2>().0[place])
}

fn set_ends(board: &mut Board, place: usize, of: usize, count: u16) {
    board.ends[of].as_chunks_mut::<2>().0[place] = count.to_le_bytes();
}

fn ask(
    board: &mut Board,
    backup: &mut KeyBackup,
    change: DepthChange,
    ms: i64,
) -> Result<KeyOutcome, NotChanged> {
    let talk = change_depth(&CABLE, backup, F, change, at(ms))?;
    Ok(board.talk(talk))
}

// derived-upstream: OpenFun60 fb385b9 src/Core/Keyboard.cs L214 (65, table, 0, key, store) with mcp/Tools.cs L219 (table 6, 0 to 1 mm);
// hallboard e44694eb hallboard/magnet.py L51 and L71.
#[test]
fn only_a_dead_zone_of_one_key_passes() {
    let passes = |report: Vec<u8>| Frame::new(Family::RongYuan, report).is_ok();
    let report = magnetic::set_bottom(27, true, 50).unwrap();
    assert_eq!(report[..10], [0x65, 6, 0, 27, 1, 0, 0, 0x78, 50, 0]);
    assert!(passes(report) && passes(magnetic::set_bottom(27, false, 0).unwrap()));
    assert!(magnetic::set_bottom(27, true, 200).is_some());
    assert_eq!(magnetic::set_bottom(27, true, 201), None);
    // No key there on any keyboard; all keys at once; a value behind the first; the number for letting go; the dead zone at the top.
    assert!(!passes(magnetic::set_bottom(125, true, 50).unwrap()));
    for (at, value) in [(2, 1), (10, 1), (1, 1), (1, 0xFB)] {
        let mut report = magnetic::set_bottom(27, true, 50).unwrap();
        report[at] = value;
        let sum = report[..7].iter().fold(0_u8, |s, b| s.wrapping_add(*b));
        report[7] = 0xFF - sum;
        assert!(!passes(report), "{at} {value}");
    }
    // 1 mm in the unit of this keyboard, and only where it is read in this unit.
    let may = |firmware, count, per_mm| {
        may_send(
            2307,
            firmware,
            Write::Bottom(27, RapidMove { count, per_mm }),
        )
    };
    assert!(may(0x0306, 100, 100) && !may(0x0306, 101, 100) && !may(0x0306, 50, 200));
    assert!(may(0x0501, 200, 200) && !may(0x0501, 201, 200));
}

#[test]
fn a_dead_zone_is_changed_and_put_back_and_nothing_else_is_touched() {
    for (id, firmware, per_mm) in [(FUN60_ULTRA, 0x0306, 100_u16), (4211, 0x0501, 200)] {
        let mut board = Board::of(id, firmware);
        let of = |hundredths: u16| hundredths * per_mm / 100;
        for place in 0..128 {
            set_ends(&mut board, place, 0, of(280));
            set_ends(&mut board, place, 1, of(30));
            board.depths.as_chunks_mut::<2>().0[place] = of(200).to_le_bytes();
        }
        let everything = |b: &Board| {
            let bytes = (b.keys.clone(), b.depths.clone(), b.modes.clone());
            (bytes, b.steps.clone(), b.ends[0].clone())
        };
        let before = everything(&board);
        let zones = board.ends[1].clone();
        let mut backup = back_up_of(&mut board);
        let outcome = ask(&mut board, &mut backup, zone(50), 0);
        let Ok(KeyOutcome::Confirmed(reading)) = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!((zone_of(&board, 27), zone_of(&board, 21)), (of(50), of(30)));
        assert_eq!((&board.sets[..], &board.stores[..]), (&[6][..], &[6][..]));
        let key = |d: &&KeyDepth| d.position == F;
        let ends = reading.depths.iter().find(key).unwrap().ends.unwrap();
        assert_eq!(ends.bottom.thousandths(), 500);
        let was = RapidMove {
            count: of(30),
            per_mm,
        };
        assert_eq!(changed_bottoms(&backup, &reading), Ok(vec![(F, was)]));
        assert_eq!(plan_of(&backup, &reading).unwrap().ends.len(), 1);
        // None at all, then what it was, by itself and with every other key.
        let none = ask(&mut board, &mut backup, zone(0), 5000);
        assert!(matches!(none, Ok(KeyOutcome::Confirmed(_))), "{none:?}");
        assert_eq!(zone_of(&board, 27), 0);
        let back = ask(&mut board, &mut backup, DepthChange::Original, 10_000);
        assert!(matches!(back, Ok(KeyOutcome::Confirmed(_))), "{back:?}");
        assert_eq!(board.ends[1], zones);
        ask(&mut board, &mut backup, zone(40), 15_000).unwrap();
        let talk = restore(&CABLE, 0, &mut backup, at(20_000)).unwrap();
        let KeyOutcome::Confirmed(reading) = board.talk(talk) else {
            panic!("not restored");
        };
        let plan = plan_of(&backup, &reading).unwrap();
        assert_eq!((plan.ends.len(), plan.left_out.len()), (0, 0));
        assert_eq!((everything(&board), &board.ends[1]), (before, &zones));
    }
}

// derived-upstream: hallboard e44694eb hallboard/magnet.py L70 and L174-L175: with the number for letting go never more than 3.3 mm.
#[test]
fn a_dead_zone_never_reaches_the_number_for_letting_go() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    let refused = Ok(KeyOutcome::Refused(NotChanged::Depth));
    assert_eq!(ask(&mut board, &mut backup, zone(51), 0), refused);
    let far = ask(&mut board, &mut backup, zone(101), 0);
    assert_eq!(far, Err(NotChanged::Depth));
    // Somebody lowered it since with another program.
    set_ends(&mut board, 27, 0, 300);
    assert_eq!(ask(&mut board, &mut backup, zone(50), 5000), refused);
    assert_eq!(board.sets, [0_u8; 0]);
    let deep = ask(&mut board, &mut backup, zone(20), 10_000);
    assert!(matches!(deep, Ok(KeyOutcome::Confirmed(_))), "{deep:?}");
    // And what is there now does not decide what the copy says: 0.3 mm still fits.
    let back = ask(&mut board, &mut backup, DepthChange::Original, 15_000);
    assert!(matches!(back, Ok(KeyOutcome::Confirmed(_))), "{back:?}");
    assert_eq!(zone_of(&board, 27), 30);

    // A number that is none, or a dead zone that could not go back.
    for (release, bottom) in [(0, 30), (340, 30), (280, 60), (200, 340)] {
        let mut board = Board::new();
        set_ends(&mut board, 27, 0, release);
        set_ends(&mut board, 27, 1, bottom);
        let mut backup = back_up_of(&mut board);
        let refused = ask(&mut board, &mut backup, zone(10), 0);
        assert_eq!(refused, Err(NotChanged::NoWayBack), "{release} {bottom}");
        assert_eq!(board.sets, [0_u8; 0]);
    }
}

#[test]
fn a_restore_leaves_the_number_for_letting_go_and_says_what_it_cannot_put_back() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    ask(&mut board, &mut backup, zone(10), 0).unwrap();
    set_ends(&mut board, 27, 0, 250);
    let talk = restore(&CABLE, 0, &mut backup, at(5000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!((zone_of(&board, 27), board.ends[0][54]), (30, 250));
    // With this one 0.3 mm would be too much.
    ask(&mut board, &mut backup, zone(10), 10_000).unwrap();
    set_ends(&mut board, 27, 0, 310);
    let talk = restore(&CABLE, 0, &mut backup, at(15_000)).unwrap();
    let KeyOutcome::Differs(_, left) = board.talk(talk) else {
        panic!("it is not back");
    };
    assert_eq!((left, zone_of(&board, 27)), (vec![F], 10));
}

#[test]
fn a_keyboard_that_does_not_keep_a_dead_zone_is_not_called_done() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    board.deaf_ends = true;
    let outcome = ask(&mut board, &mut backup, zone(50), 0);
    assert!(
        matches!(outcome, Ok(KeyOutcome::Differs(..))),
        "{outcome:?}"
    );
}

#[test]
fn several_keys_get_a_dead_zone_and_only_the_last_stores() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    let keys = [KeyPosition(9), KeyPosition(21), F];
    let talk = change_depths(&CABLE, &mut backup, &keys, zone(50), at(0)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(
        (&board.sets[..], &board.stores[..]),
        (&[6, 6, 6][..], &[6][..])
    );
    assert_eq!(
        [9, 21, 27, 15].map(|p| zone_of(&board, p)),
        [50, 50, 50, 30]
    );
    // One of them takes less: none is changed.
    set_ends(&mut board, 21, 0, 330);
    let talk = change_depths(&CABLE, &mut backup, &keys, zone(20), at(5000)).unwrap();
    assert_eq!(board.talk(talk), KeyOutcome::Refused(NotChanged::Depth));
    assert_eq!(board.sets.len(), 3);
}

#[test]
fn a_key_with_a_second_job_or_several_steps_keeps_its_dead_zone() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    for (mode, ms) in [(2, 0), (3, 5000), (7, 10_000)] {
        board.modes[27] = mode;
        let outcome = ask(&mut board, &mut backup, zone(50), ms);
        let refused = KeyOutcome::Refused(NotChanged::ReadOnly(BY_PRESS));
        assert_eq!(outcome, Ok(refused));
    }
    assert_eq!(board.sets, [0_u8; 0]);
}

#[test]
fn a_keyboard_that_says_nothing_of_the_bottom_does_the_rest_as_before() {
    let mut board = Board::new();
    board.no_ends = true;
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("its keys and depths were read");
    };
    assert!(reading.depths.iter().all(|d| d.ends.is_none()));
    assert!(reading.jobs.any() && reading.depths.iter().all(|d| d.job.is_some()));
    let mut backup = back_up(&reading).unwrap();
    let refused = ask(&mut board, &mut backup, zone(50), 0);
    assert_eq!(refused, Err(NotChanged::NoWayBack));
    let to = DepthChange::To(PressDepth(80));
    for (change, ms) in [(to, 5000), (DepthChange::Original, 10_000)] {
        let outcome = ask(&mut board, &mut backup, change, ms);
        assert!(
            matches!(outcome, Ok(KeyOutcome::Confirmed(_))),
            "{outcome:?}"
        );
    }

    // One that said it before: what can be put back is not called back without being read.
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    ask(&mut board, &mut backup, zone(50), 0).unwrap();
    board.no_ends = true;
    let silent = KeyOutcome::NotRead(ReadError::NoReply);
    let talk = restore(&CABLE, 0, &mut backup, at(5000)).unwrap();
    assert_eq!(board.talk(talk), silent);
    for (change, ms) in [(zone(40), 10_000), (DepthChange::Original, 15_000)] {
        assert_eq!(ask(&mut board, &mut backup, change, ms), Ok(silent.clone()));
    }
    assert_eq!(board.sets, [6]);
}

#[test]
fn an_older_copy_gets_the_ends_it_lacks() {
    let mut board = Board::new();
    let new = back_up_of(&mut board);
    let text = serde_json::to_string(&new).unwrap();
    let old = text.replace(",\"ends\":[280,30]", "");
    assert!(text != old && !old.contains("ends"));
    let mut old: KeyBackup = serde_json::from_str(&old).unwrap();
    assert_eq!(
        ask(&mut board, &mut old, zone(50), 0),
        Err(NotChanged::NoWayBack)
    );
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    assert_eq!(plan_of(&old, &reading).unwrap().ends, []);
    assert!(old.lacks(&reading) && old.complete(&reading, &[]));
    assert_eq!(old.depths(), new.depths());
    // A copy of the same keyboard at another port shows a change of ours: what it was is not known here.
    let mut there: KeyBackup =
        serde_json::from_str(&text.replace(",\"ends\":[280,30]", "")).unwrap();
    let mut here = new;
    let Ok(KeyOutcome::Confirmed(reading)) = ask(&mut board, &mut here, zone(50), 0) else {
        panic!("not changed");
    };
    assert!(there.complete(&reading, &[&here]));
    let of = |p: u8| {
        there
            .depths()
            .iter()
            .find(|d| d.position == p)
            .unwrap()
            .ends
    };
    assert_eq!((of(27), of(15)), (None, Some([280, 30])));
}
