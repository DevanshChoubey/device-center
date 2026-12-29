use dc_core::Timestamp;
use dc_core::input_keys::{
    DepthChange, KeyAction, KeyChange, KeyPosition, KeyStroke, MediaKey, PressDepth, RapidDistances,
};

use super::values::STEPS;
use super::*;
use crate::input::keys::{
    back_up, change, change_depths, change_job, changed, changed_depths, changed_moves,
    changed_rapid, plan as plan_of, read, restore,
};
use crate::input::{ask, find, guard, has_battery, opened_only_for_settings, tells_how_deep};
use crate::sources;

/// A keyboard that does what the source says of the handlers. Synthetic: no bytes of a real one.
struct Board {
    firmware: Option<u16>,
    does: Vec<[u8; 6]>,
    /// What the second presses do.
    second: Vec<[u8; 6]>,
    keys: Vec<Key>,
    lasts: u32,
    /// The command it does not know, if any.
    without: Option<u8>,
    /// Each command it got.
    asked: Vec<u8>,
    /// Loses this many answers, and sends each of them late.
    slow: usize,
    waiting: Vec<Vec<u8>>,
    forgetful: bool,
}

const W: u8 = 0x1A;
const A: u8 = 0x04;
const CAPS: u8 = 0x39;
const LEFT_WIN: u8 = 0xE3;
const FN: u8 = 0xF0;

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn model(product: u16) -> &'static Model {
    find(0x1038, product).unwrap()
}

fn key(usage: u8) -> KeyPosition {
    KeyPosition::from(usage)
}

impl Board {
    fn new() -> Self {
        Self {
            firmware: Some(0x0416),
            does: (0..=0xF5).map(|k| [k, 0x51, k, 0, 0, 0]).collect(),
            second: (0..=0xF5).map(|k| [k, 0, 0, 0, 0, 0]).collect(),
            lasts: 500,
            without: None,
            // As the source has them of a real one: 1.9 mm, no rapid trigger, 0.2 mm.
            keys: (0..=0xF5)
                .map(|number| Key {
                    number,
                    press: 50,
                    release: 46,
                    mode: 0,
                    moves: 2,
                    by: 20,
                    ..Key::numbered(number)
                })
                .collect(),
            asked: Vec::new(),
            slow: 0,
            waiting: Vec::new(),
            forgetful: false,
        }
    }

    fn key(&mut self, number: u8) -> &mut Key {
        &mut self.keys[usize::from(number)]
    }

    fn respond(&mut self, frame: &[u8]) -> Option<Vec<u8>> {
        assert_eq!((frame.len(), frame[0]), (65, 0));
        self.asked.push(frame[1]);
        if self.without == Some(frame[1]) {
            return None;
        }
        if frame[1] & 0x7F == 0x37 {
            if frame[1] == 0x37 {
                self.lasts = u32::from_le_bytes(frame[2..6].try_into().unwrap());
                return None;
            }
            let mut answer = vec![0];
            answer.extend(self.lasts.to_le_bytes());
            answer.resize(65, 0);
            return Some(answer);
        }
        let layered = matches!(frame[1], 0xE3 | 0x63 | 0xB3 | 0x33);
        let deep = layered && frame[2] == 2;
        if layered {
            assert!([0, 2].contains(&frame[2]), "never the layer of Fn");
            assert_eq!(deep, frame[1] & 0x7F == 0x33 || frame[2] == 2);
        }
        let rest = &frame[if layered { 3 } else { 2 }..];
        let (count, data) = (usize::from(rest[0]), &rest[1..]);
        let each = match frame[1] {
            0xE3 | 0x63 => 6,
            0xB1 | 0x31 | 0xB3 | 0x33 => 3,
            0xB2 | 0x32 | 0xB4 | 0x34 | 0xB5 | 0x35 | 0xB6 | 0x36 => 2,
            other => panic!("{other:02x} was sent"),
        };
        let mut answer = vec![0];
        for field in data.chunks(each).take(count) {
            let number = field[0];
            if frame[1] & 0x80 == 0 && self.forgetful {
                continue;
            }
            let at = usize::from(number);
            match frame[1] {
                0xE3 if deep => answer.extend(self.second[at]),
                0x63 if deep => self.second[at].copy_from_slice(field),
                0xB3 => answer.extend([number, self.keys[at].second.0, self.keys[at].second.1]),
                // It ignores a second press that is not below the first.
                0x33 if field[1] <= self.keys[at].press => {}
                0x33 => self.keys[at].second = (field[1], field[2]),
                0xB5 => answer.extend([number, self.keys[at].guarded]),
                0x35 => self.keys[at].guarded = field[1],
                0xB6 => answer.extend([number, self.keys[at].by]),
                0x36 => self.keys[at].by = field[1],
                0xE3 => answer.extend(self.does[at]),
                0x63 => self.does[at].copy_from_slice(field),
                0xB1 => answer.extend([number, self.keys[at].press, self.keys[at].release]),
                0x31 => (self.keys[at].press, self.keys[at].release) = (field[1], field[2]),
                0xB2 => answer.extend([number, self.keys[at].mode]),
                0x32 => self.keys[at].mode = field[1],
                0xB4 => answer.extend([number, self.keys[at].moves]),
                _ => self.keys[at].moves = field[1],
            }
        }
        (frame[1] & 0x80 != 0).then(|| {
            answer.resize(65, 0);
            answer
        })
    }

    fn run(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        dialog.hear_firmware(self.firmware);
        for _ in 0..300 {
            let Some(next) = dialog.next() else {
                return dialog.outcome();
            };
            if let Some(answer) = next.frame.and_then(|f| self.respond(f.bytes())) {
                self.waiting.push(answer);
                if self.slow > 0 {
                    self.slow = self.slow.saturating_sub(1);
                    dialog.answer(&[]);
                    continue;
                }
            }
            if next.read {
                let first = (!self.waiting.is_empty()).then(|| self.waiting.remove(0));
                dialog.answer(&first.unwrap_or_default());
            }
        }
        panic!("it does not end");
    }

    fn read(&mut self, product: u16) -> KeyReading {
        let outcome = self.run(read(model(product), 0, (0x1038, product)).unwrap());
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    fn depths(&mut self, product: u16, keys: &[u8], to: DepthChange) -> KeyOutcome {
        let mut backup = back_up(&self.read(product)).unwrap();
        let keys: Vec<KeyPosition> = keys.iter().map(|k| key(*k)).collect();
        let dialog = change_depths(model(product), &mut backup, &keys, to, at(0)).unwrap();
        self.asked.clear();
        self.run(dialog)
    }
}

fn confirmed(outcome: KeyOutcome) -> KeyReading {
    let KeyOutcome::Confirmed(reading) = outcome else {
        panic!("{outcome:?}");
    };
    reading
}

fn mm(tenths: u16) -> DepthChange {
    DepthChange::To(PressDepth(tenths.saturating_mul(10)))
}

/// What of a report is not 0 at the end.
fn sent(ask: &Ask) -> Vec<u8> {
    let report = ask.report();
    assert_eq!(report.len(), 65);
    assert_eq!(command_of(&report), Some(listed(report[1])));
    let end = report.iter().rposition(|b| *b != 0).unwrap();
    report[1..=end].to_vec()
}

// derived-upstream: milescoviello/steelmc c3555bcf, `apex-analog/tests/keyboard.json`, "set-actuation", "modes", "rapid-distance" and "set-bindings".
#[test]
fn the_reports_are_those_of_the_source() {
    let keys = |k: &[u8]| k.to_vec();
    assert_eq!(
        sent(&Ask::Depths(keys(&[0x1A, 0x04, 0x16, 0x07]))),
        [0xB1, 4, 0x1A, 0, 0, 0x04, 0, 0, 0x16, 0, 0, 0x07]
    );
    assert_eq!(
        sent(&Ask::Modes(keys(&[0x1A, 0x04]))),
        [0xB2, 2, 0x1A, 0, 0x04]
    );
    assert_eq!(
        sent(&Ask::Moves(keys(&[0x1A, 0x04]))),
        [0xB4, 2, 0x1A, 0, 0x04]
    );
    assert_eq!(
        sent(&Ask::Keys(LAYER, keys(&[0x39, 0x3A]))),
        [0xE3, 0, 2, 0x39, 0, 0, 0, 0, 0, 0x3A]
    );
    let new = Key {
        press: 0x22,
        release: 0x1F,
        mode: 2,
        moves: 4,
        ..Key::numbered(0x1A)
    };
    let set = |w| sent(&Ask::Set(w));
    assert_eq!(set(Write::Depths(vec![new])), [0x31, 1, 0x1A, 0x22, 0x1F]);
    assert_eq!(set(Write::Modes(vec![new])), [0x32, 1, 0x1A, 2]);
    assert_eq!(set(Write::Moves(vec![new])), [0x34, 1, 0x1A, 4]);
    let does = |position, block| RawKey {
        layer: 0,
        position,
        block,
    };
    assert_eq!(
        set(Write::Keys(vec![
            does(0x39, [0x51, 0x29, 0, 0, 0, 0, 0]),
            does(0x3A, [0x51, 0xE0, 0x06, 0, 0, 0, 0]),
        ])),
        [
            0x63, 0, 2, 0x39, 0x51, 0x29, 0, 0, 0, 0x3A, 0x51, 0xE0, 0x06
        ]
    );
}

#[test]
fn a_keyboard_says_what_its_keys_do_and_how_they_react() {
    let mut board = Board::new();
    *board.key(W) = Key {
        number: W,
        press: 21,
        release: 18,
        mode: 2,
        moves: 5,
        ..Key::numbered(W)
    };
    // Set in the keyboard's own menu: its places are none of the maker's app.
    board.key(A).release = 45;
    for product in [0x1640, 0x1610, 0x1614] {
        let now = board.read(product);
        let of = |k| now.depths.iter().find(|d| d.position == key(k)).copied();
        let w = of(W).unwrap();
        assert_eq!((w.press, w.rapid), (PressDepth(100), true));
        let moves = w.moves.unwrap();
        assert_eq!(moves.press, moves.release);
        assert_eq!(moves.press.thousandths(), 500);
        assert_eq!(of(CAPS).unwrap().press, PressDepth(190));
        assert_eq!(
            of(A),
            None,
            "a depth that is no whole number is not rounded"
        );
        // Neither the left Windows key nor Fn has a depth here.
        assert_eq!((of(LEFT_WIN), of(FN)), (None, None));
        assert_eq!(
            now.map.action(key(CAPS)),
            KeyStroke::new(0, CAPS).map(KeyAction::Key)
        );
        assert!(!now.kept && now.one_move && now.jobs == dc_core::input_keys::KeyJobs::default());
        assert_eq!(now.not_tried, product != 0x1640);
        assert_eq!(now.depths_not_tried, product == 0x1614);
        let numbers = now.offers.iter().any(|o| o.name == "Num 5");
        assert_eq!(numbers, product != 0x1614);
        let fixed = now.offers.iter().filter(|o| o.read_only.is_some());
        assert_eq!(fixed.map(|o| o.position).collect::<Vec<_>>(), [key(FN)]);
        // A copy in a file comes back whole.
        let backup = back_up(&now).unwrap();
        let text = serde_json::to_string(&backup).unwrap();
        assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), backup);
        let short = text.replacen(",\"depths\":[{", ",\"depths\":[],\"x\":[{", 1);
        assert_ne!(short, text);
        assert!(serde_json::from_str::<KeyBackup>(&short).is_err());
    }
}

#[test]
fn another_firmware_is_asked_nothing() {
    for firmware in [None, Some(0x0417), Some(0x0400)] {
        let mut board = Board::new();
        board.firmware = firmware;
        let outcome = board.run(read(model(0x1640), 0, (0x1038, 0x1640)).unwrap());
        assert!(
            matches!(outcome, KeyOutcome::Refused(NotChanged::ReadOnly(_))),
            "{outcome:?}"
        );
        assert_eq!(board.asked, Vec::<u8>::new());
    }
}

#[test]
fn a_depth_goes_to_several_keys_and_is_read_back() {
    let mut board = Board::new();
    let all = values::sensors();
    let now = confirmed(board.depths(0x1640, &all, mm(8)));
    assert!(now.depths.iter().all(|d| d.press == PressDepth(80)));
    assert_eq!((board.key(W).press, board.key(W).release), (16, 14));
    let writes: Vec<u8> = board
        .asked
        .iter()
        .copied()
        .filter(|c| c & 0x80 == 0)
        .collect();
    assert_eq!(writes, [0x31; 5], "59 keys, 12 in each report");
    // The left Windows key was not touched.
    assert_eq!(board.key(LEFT_WIN).press, 50);
    for (tenths, step) in (1..=40).zip(STEPS) {
        confirmed(board.depths(0x1640, &[W], mm(tenths)));
        assert_eq!((board.key(W).press, board.key(W).release), step);
        // Away again, so that the next one is a change.
        confirmed(board.depths(0x1640, &[W], mm(if tenths < 20 { 40 } else { 1 })));
    }
}

#[test]
fn rapid_trigger_and_its_one_distance_are_changed() {
    let mut board = Board::new();
    let now = confirmed(board.depths(0x1610, &[W, A], DepthChange::Rapid(true)));
    assert_eq!(now.depths.iter().filter(|d| d.rapid).count(), 2);
    assert_eq!((board.key(W).mode, board.key(CAPS).mode), (2, 0));
    let one = |press, release| {
        let mm = |t: Option<u16>| t.map(|t| PressDepth(t * 10));
        DepthChange::Distances(RapidDistances {
            press: mm(press),
            release: mm(release),
        })
    };
    for (n, change) in [
        (3, one(Some(3), None)),
        (4, one(None, Some(4))),
        (5, one(Some(5), Some(5))),
    ] {
        confirmed(board.depths(0x1610, &[W], change));
        assert_eq!((board.key(W).moves, board.key(W).mode), (n, 2));
    }
    let mut backup = back_up(&board.read(0x1610)).unwrap();
    for bad in [
        one(Some(3), Some(4)),
        one(None, None),
        one(Some(0), None),
        one(Some(21), None),
        mm(0),
        mm(41),
        DepthChange::To(PressDepth(15)),
    ] {
        assert!(
            change_depths(model(0x1610), &mut backup, &[key(W)], bad, at(0)).is_err(),
            "{bad:?}"
        );
    }
    for number in [LEFT_WIN, FN, 0x29] {
        assert!(
            change_depths(model(0x1610), &mut backup, &[key(number)], mm(5), at(0)).is_err(),
            "{number:02x}"
        );
    }
    let job = dc_core::input_keys::JobChange::Off;
    assert_eq!(
        change_job(model(0x1610), &mut backup, key(W), job, at(0)).err(),
        Some(NotChanged::Model)
    );
}

#[test]
fn a_key_that_reacts_in_an_unknown_way_keeps_that() {
    let mut board = Board::new();
    board.key(W).mode = 3;
    let mut backup = back_up(&board.read(0x1640)).unwrap();
    let rapid = |on, backup: &mut KeyBackup| {
        change_depths(
            model(0x1640),
            backup,
            &[key(W)],
            DepthChange::Rapid(on),
            at(0),
        )
    };
    assert!(rapid(true, &mut backup).is_err() && rapid(false, &mut backup).is_err());
    // Its depth can be changed, and only that is written.
    let now = confirmed(board.depths(0x1640, &[W], mm(10)));
    assert!(now.depths.iter().any(|d| d.position == key(W) && !d.rapid));
    assert_eq!(board.key(W).mode, 3);
}

#[test]
fn a_key_is_changed_and_everything_goes_back() {
    let mut board = Board::new();
    board.key(A).release = 45;
    let first = board.read(0x1640);
    let mut backup = back_up(&first).unwrap();
    let new = [
        (CAPS, KeyChange::Key(KeyStroke::new(1, 0x06).unwrap())),
        (0x3A, KeyChange::Media(MediaKey::Mute)),
        (LEFT_WIN, KeyChange::Off),
    ];
    // A minute apart: the copy counts the changes.
    let mut minute = 0;
    let mut later = || {
        minute += 60_000;
        at(minute)
    };
    for (number, change_to) in new {
        let dialog = change(
            model(0x1640),
            0,
            &mut backup,
            key(number),
            change_to,
            later(),
        );
        confirmed(board.run(dialog.unwrap()));
    }
    assert_eq!(
        board.does[usize::from(CAPS)],
        [CAPS, 0x51, 0xE0, 0x06, 0, 0]
    );
    assert_eq!(board.does[0x3A], [0x3A, 0x61, 0xE2, 0, 0, 0]);
    assert_eq!(board.does[usize::from(LEFT_WIN)], [LEFT_WIN, 0, 0, 0, 0, 0]);
    for change in [mm(5), DepthChange::Rapid(true)] {
        let dialog = change_depths(
            model(0x1640),
            &mut backup,
            &[key(A), key(W)],
            change,
            later(),
        );
        confirmed(board.run(dialog.unwrap()));
    }
    let now = board.read(0x1640);
    assert_eq!(changed(&backup, &now).unwrap().len(), 3);
    let depths = changed_depths(&backup, &now).unwrap();
    assert_eq!(depths, [(key(W), Some(PressDepth(190))), (key(A), None)]);
    assert_eq!(changed_rapid(&backup, &now).unwrap().len(), 2);
    assert_eq!(changed_moves(&backup, &now).unwrap(), []);
    let plan = plan_of(&backup, &now).unwrap();
    assert_eq!((plan.writes.len(), plan.depths.len()), (3, 2));
    assert_eq!(plan.left_out, []);

    let back = restore(model(0x1640), 0, &mut backup, at(0)).unwrap();
    assert_eq!(confirmed(board.run(back)), first);
    assert_eq!((board.key(A).press, board.key(A).release), (50, 45));
    // Nothing is left to do.
    board.asked.clear();
    let back = restore(model(0x1640), 0, &mut backup, at(0)).unwrap();
    assert!(matches!(board.run(back), KeyOutcome::Read(_)));
    assert!(board.asked.iter().all(|c| c & 0x80 != 0));
}

#[test]
fn fn_and_mouse_buttons_are_no_change_of_a_key() {
    let mut board = Board::new();
    let mut backup = back_up(&board.read(0x1640)).unwrap();
    let mut ask = |k, c| change(model(0x1640), 0, &mut backup, key(k), c, at(0)).err();
    assert!(matches!(
        ask(FN, KeyChange::Off),
        Some(NotChanged::ReadOnly(_))
    ));
    assert_eq!(ask(0x32, KeyChange::Off), Some(NotChanged::NoSuchKey));
    let click = KeyChange::Mouse(dc_core::input_keys::MouseButton::Left);
    assert_eq!(ask(CAPS, click), Some(NotChanged::NotPossible));
    // What it does now could not go back, so it is not written over.
    let mut board = Board::new();
    board.does[usize::from(CAPS)] = [CAPS, 0x71, 1, 0, 0, 0];
    let mut backup = back_up(&board.read(0x1640)).unwrap();
    let off = change(
        model(0x1640),
        0,
        &mut backup,
        key(CAPS),
        KeyChange::Off,
        at(0),
    );
    assert_eq!(off.err(), Some(NotChanged::NoWayBack));
}

#[test]
fn a_late_answer_is_never_taken_for_another_one() {
    let mut board = Board::new();
    let first = board.read(0x1640);
    for slow in 1..5 {
        board.slow = slow;
        assert_eq!(board.read(0x1640), first);
        assert_eq!(board.waiting, Vec::<Vec<u8>>::new());
    }
}

#[test]
fn a_change_that_did_not_stick_is_said() {
    let mut board = Board::new();
    board.forgetful = true;
    let outcome = board.depths(0x1640, &[W], mm(5));
    let KeyOutcome::Differs(now, wrong) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(wrong, [key(W)]);
    assert!(now.depths.iter().all(|d| d.press == PressDepth(190)));
}

#[test]
fn a_silent_keyboard_is_not_read_and_not_said_to_be_changed() {
    let mut dialog = read(model(0x1640), 0, (0x1038, 0x1640)).unwrap();
    dialog.hear_firmware(Some(0x0416));
    let mut count = 0;
    while let Some(next) = dialog.next() {
        count += 1;
        assert!(count < 60);
        if next.read {
            dialog.answer(&[]);
        }
    }
    assert_eq!(dialog.outcome(), KeyOutcome::NotRead(ReadError::NoReply));
}

#[test]
fn only_these_commands_are_sent_and_each_has_its_source() {
    for product in [0x1640, 0x1610, 0x1614] {
        let model = model(product);
        assert!(!has_battery(model) && opened_only_for_settings(model) && tells_how_deep(model));
        assert!(ask(model).next().is_none(), "nothing is asked to see it");
    }
    let ours: Vec<_> = guard::sent(Family::SteelSeries)
        .iter()
        .filter(|s| s.command & OWN != 0)
        .collect();
    assert_eq!(ours.len(), 16);
    for s in ours {
        let basis = sources::basis(s.command, s.name, s.proofs.map(|p| p.url));
        assert!(
            matches!(basis, crate::wire::Basis::Official { .. }),
            "{}",
            s.name
        );
        assert_eq!(basis.lacks(s.command), None, "{}", s.name);
    }
    // Live depth, calibration, saving, Rapid Tap's pairs, the other layers, every command there is: none is let through as another.
    let own = |bytes: &[u8]| Frame::steelseries_own(0x1640, packet(bytes));
    for command in 0..=u8::MAX {
        for start in [vec![command], vec![command, 1], vec![command, 1, 1, W, 1]] {
            // A question without anything else, and a guard of 1 ms.
            if [&[GET_LASTS][..], &[SET_LASTS, 1]].contains(&&*start) {
                assert!(own(&start).is_ok());
                continue;
            }
            assert!(own(&start).is_err(), "{start:02x?}");
        }
    }
    let good = [0x31, 1, W, 50, 46];
    assert!(own(&good).is_ok());
    // Not on a mouse, and not in general.
    assert!(Frame::steelseries_own(0x1870, packet(&good)).is_err());
    assert!(Frame::new(Family::SteelSeries, packet(&good)).is_err());
    for bad in [
        vec![0x31, 1, W, 46, 50],
        vec![0x31, 1, W, 50, 0],
        vec![0x31, 1, LEFT_WIN, 50, 46],
        vec![0x31, 2, W, 50, 46],
        vec![0x32, 1, W, 3],
        vec![0x34, 1, W, 41],
        vec![0x34, 1, W, 0],
        vec![0x63, 1, 1, CAPS, 0x51, 0x29],
        vec![0x63, 0, 1, FN, 0x51, 0x29],
        vec![0x63, 0, 1, CAPS, 0x71, 0x29],
        vec![0x31, 1, W, 50, 46, 1],
        // The layer of Fn, a key without a sensor, Fn, the left Windows key, and a macro on a second press.
        vec![0xE3, 1, 1, W],
        vec![0x63, 2, 1, 0x29, 0x51, 0x29],
        vec![0x63, 2, 1, FN, 0x51, 0x29],
        vec![0x63, 2, 1, LEFT_WIN, 0x51, 0x29],
        vec![0x63, 2, 1, W, 0x71, 1],
        vec![0x33, 0, 1, W, 84, 77],
        vec![0x33, 1, 1, W, 84, 77],
        vec![0x33, 2, 1, LEFT_WIN, 84, 77],
        vec![0x33, 2, 1, W, 77, 84],
        vec![0x33, 2, 1, W, 255, 77],
        vec![0x35, 1, W, 2],
        // Sooner instead of later, more than 4 mm, and no time or more than a second.
        vec![0x36, 1, W, 0xFF],
        vec![0x36, 1, W, 41],
        vec![0x37, 0, 0, 0, 0],
        vec![0x37, 0xE9, 3],
        vec![0x37, 100, 0, 1],
        vec![0x37, 100, 0, 0, 0, 1],
    ] {
        assert!(own(&bad).is_err(), "{bad:02x?}");
    }
}

mod deeper;
