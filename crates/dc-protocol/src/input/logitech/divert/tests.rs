//! Every report here is made up, laid out as Logitech's paper `x1b04_specialkeysmsebuttons_v6.pdf` says (derived-doc,
//! mevdschee/logirgb 210216ec `research/drive-download.zip`, read 2027-01-01). None was captured from a device.

use std::collections::BTreeMap;

use dc_core::buttons::ButtonMove;

use super::*;
use crate::input::guard::{Frame, Purpose};
use crate::input::{Family, find, guard};

/// The made-up mouse: its buttons (number, flags of `getCidInfo`, more flags) and how each reports now.
struct Mouse {
    buttons: Vec<(u16, u8, u8)>,
    reporting: BTreeMap<u16, u8>,
    sent: Vec<Vec<u8>>,
    /// A button whose change is not taken.
    stubborn: Option<u16>,
}

impl Mouse {
    fn new() -> Self {
        Self {
            buttons: vec![
                (0x0050, 0x01 | 0x20, 0),
                (0x0051, 0x01 | 0x20, 0),
                (0x0052, 0x01 | 0x20, 0),
                (0x0053, 0x01 | 0x20, 0),
                (0x00C3, 0x01 | 0x20, 0x01),
                (0x00C4, 0x01 | 0x20 | 0x10, 0),
                // It cannot be diverted; it is virtual.
                (0x005B, 0x01, 0),
                (0x00D7, 0x20 | 0x80, 0x01),
            ],
            reporting: BTreeMap::new(),
            sent: Vec::new(),
            stubborn: None,
        }
    }

    fn reply(&mut self, question: &[u8]) -> Vec<u8> {
        self.sent.push(question.to_vec());
        let (device, index, byte) = (question[1], question[2], question[3]);
        let p = &question[4..];
        let mut params = [0_u8; 16];
        let put = |params: &mut [u8; 16], from: &[u8]| params[..from.len()].copy_from_slice(from);
        match (index, byte >> 4) {
            (0, 1) => put(&mut params, &[4, 5, p[2]]),
            (0, 0) => {
                let at = match u16::from_be_bytes([p[0], p[1]]) {
                    0x1B04 => 9,
                    0x1D4B => 5,
                    _ => 0,
                };
                put(&mut params, &[at, 0, 4]);
            }
            (9, 0) => put(&mut params, &[u8::try_from(self.buttons.len()).unwrap()]),
            (9, 1) => {
                let (cid, flags, more) = self.buttons[usize::from(p[0])];
                let [h, l] = cid.to_be_bytes();
                put(&mut params, &[h, l, 0, 0, flags, 0, 0, 0, more]);
            }
            (9, 2) => {
                let cid = u16::from_be_bytes([p[0], p[1]]);
                let now = self.reporting.get(&cid).copied().unwrap_or(0);
                put(&mut params, &[p[0], p[1], now]);
            }
            (9, 3) => {
                let cid = u16::from_be_bytes([p[0], p[1]]);
                let flags = p[2];
                if self.stubborn != Some(cid) {
                    let mut now = self.reporting.get(&cid).copied().unwrap_or(0);
                    for (bit, meant) in [(0x01, 0x02), (0x10, 0x20)] {
                        if flags & meant != 0 {
                            now = (now & !bit) | (flags & bit);
                        }
                    }
                    self.reporting.insert(cid, now);
                }
                // The change is echoed.
                put(&mut params, &p[..5]);
            }
            other => panic!("a question nobody may ask: {other:?}"),
        }
        let mut answer = vec![0x11, device, index, byte];
        answer.extend(params);
        answer
    }
}

fn model() -> &'static Model {
    find(0x046D, 0xC548).expect("Bolt")
}

fn run(mouse: &mut Mouse, job: Job) -> Report {
    let mut talk = Talk::new(model(), 1, job).expect("slot");
    for _ in 0..200 {
        let Some(next) = talk.next() else {
            return talk.report().clone();
        };
        if let Some(frame) = next.frame {
            let answer = mouse.reply(frame.bytes());
            talk.answer(&answer);
        }
    }
    panic!("it never ended");
}

#[test]
fn only_buttons_that_can_be_diverted_are_named_and_never_the_left_or_right_one() {
    let mut mouse = Mouse::new();
    let report = run(&mut mouse, Job::List);
    let cids: Vec<u16> = report.controls.iter().map(|c| c.cid).collect();
    assert_eq!(cids, [0x0052, 0x0053, 0x00C3, 0x00C4]);
    let movement: Vec<bool> = report.controls.iter().map(|c| c.movement).collect();
    assert_eq!(movement, [false, false, true, false]);
    assert_eq!((report.index, report.back), (Some(9), Some(5)));
    // Nothing was changed.
    assert!(mouse.reporting.is_empty());
}

#[test]
fn a_button_is_taken_for_a_time_and_counts_only_when_the_mouse_says_so() {
    let mut mouse = Mouse::new();
    mouse.stubborn = Some(0x0053);
    let wanted = vec![(0x0052, false), (0x0053, false), (0x00C3, true)];
    let report = run(&mut mouse, Job::Take(wanted));
    assert_eq!(report.taken, [0x0052, 0x00C3]);
    assert_eq!(mouse.reporting.get(&0x0052), Some(&0x01));
    assert_eq!(mouse.reporting.get(&0x00C3), Some(&0x11));
    // Never kept in the mouse, never another function, never the left or right button.
    for report in &mouse.sent {
        if report[2] == 9 && report[3] >> 4 == 3 {
            assert_eq!(report[6] & 0x0C, 0, "{report:?}");
            assert_eq!([report[7], report[8]], [0, 0], "{report:?}");
            assert!(![[0, 0x50], [0, 0x51]].contains(&[report[4], report[5]]));
        }
    }
}

#[test]
fn what_the_mouse_cannot_do_is_not_asked_of_it() {
    let mut mouse = Mouse::new();
    let wanted = vec![
        (0x0052, true),
        (0x0050, false),
        (0x005B, false),
        (0x0099, false),
    ];
    let report = run(&mut mouse, Job::Take(wanted));
    assert_eq!(report.taken, Vec::<u16>::new());
    assert!(mouse.sent.iter().all(|r| !(r[2] == 9 && r[3] >> 4 == 3)));
}

#[test]
fn buttons_are_given_back_and_the_mouse_confirms_it() {
    let mut mouse = Mouse::new();
    run(&mut mouse, Job::Take(vec![(0x0052, false), (0x00C3, true)]));
    let report = run(
        &mut mouse,
        Job::GiveBack(vec![(0x0052, false), (0x00C3, true)]),
    );
    assert_eq!(report.given_back, [0x0052, 0x00C3]);
    assert!(mouse.reporting.values().all(|f| *f == 0));
    // A look says which are still taken.
    run(&mut mouse, Job::Take(vec![(0x0052, false)]));
    let report = run(&mut mouse, Job::Look(vec![(0x0052, false), (0x00C3, true)]));
    assert_eq!(report.taken, [0x0052]);
}

#[test]
fn a_mouse_without_the_feature_is_left_alone() {
    let mut mouse = Mouse::new();
    let mut talk = Talk::new(model(), 1, Job::Take(vec![(0x0052, false)])).expect("slot");
    while let Some(next) = talk.next() {
        let Some(frame) = next.frame else { continue };
        let q = frame.bytes();
        let mut answer = vec![0x11, q[1], q[2], q[3]];
        if q[3] >> 4 == 1 && q[2] == 0 {
            answer.extend([4, 5, q[6]]);
        }
        answer.resize(20, 0);
        talk.answer(&answer);
        mouse.sent.push(q.to_vec());
    }
    assert_eq!(talk.report().failed, Some(ReadError::NotReported));
    // The ping and one look-up: nothing after it.
    assert_eq!(mouse.sent.len(), 2);
}

#[test]
fn a_sleeping_mouse_ends_it_as_not_connected() {
    let mut talk = Talk::new(model(), 1, Job::List).expect("slot");
    let next = talk.next().expect("ping").frame.expect("frame");
    let q = next.bytes();
    talk.answer(&[0x10, 1, 0x8F, q[2], q[3], 0x04, 0]);
    assert!(talk.next().is_none());
    assert_eq!(talk.report().failed, Some(ReadError::NotConnected));
}

#[test]
fn the_ordinary_gate_refuses_every_report_about_the_buttons() {
    let look_up = vec![0x10, 1, 0, 0x0C, 0x1B, 0x04, 0];
    assert!(Frame::logitech(0x0000, look_up.clone()).is_err());
    assert!(Frame::new(Family::Logitech, look_up.clone()).is_err());
    assert!(Frame::logitech_buttons(0x0000, look_up).is_ok());
    let mut set = vec![0x11, 1, 9, 0x3C, 0, 0x52, 0x03];
    set.resize(20, 0);
    assert!(Frame::logitech(0x1B04, set.clone()).is_err());
    assert!(Frame::new(Family::Logitech, set.clone()).is_err());
    let frame = Frame::logitech_buttons(0x1B04, set).expect("a temporary diversion");
    assert!(matches!(frame.command().purpose, Purpose::Change { .. }));
    assert!(frame.keeps_nothing());
}

#[test]
fn no_other_change_of_a_button_can_be_built() {
    let set = |cid: u16, flags: u8, remap: u16, more: u8| {
        let [h, l] = cid.to_be_bytes();
        let [rh, rl] = remap.to_be_bytes();
        let mut report = vec![0x11, 1, 9, 0x3C, h, l, flags, rh, rl, more];
        report.resize(20, 0);
        Frame::logitech_buttons(0x1B04, report)
    };
    for flags in 0..=u8::MAX {
        let known = [0x02, 0x03, 0x22, 0x33].contains(&flags);
        assert_eq!(set(0x0052, flags, 0, 0).is_ok(), known, "{flags:#04x}");
    }
    for cid in [0x0050, 0x0051, 0] {
        assert!(set(cid, 0x03, 0, 0).is_err(), "{cid:#06x}");
    }
    assert!(set(0x0052, 0x03, 0x0053, 0).is_err());
    assert!(set(0x0052, 0x03, 0, 1).is_err());
    // No reset of all of them, and no other function of the feature.
    for function in 4..16_u8 {
        let mut report = vec![0x11, 1, 9, (function << 4) | 0x0C];
        report.resize(20, 0);
        assert!(
            Frame::logitech_buttons(0x1B04, report).is_err(),
            "{function}"
        );
    }
    // Bluetooth: the same in a long report without a receiver.
    let mut count = vec![0x11, 0xFF, 9, 0x0C];
    count.resize(20, 0);
    assert!(Frame::logitech_buttons(0x1B04, count).is_ok());
}

#[test]
fn every_command_about_the_buttons_has_logitechs_paper() {
    let mut count = 0;
    for sent in guard::sent(Family::Logitech) {
        if sent.command & 0xFFF0 == 0xF120 {
            count += 1;
            assert!(
                sent.proofs[0]
                    .url
                    .ends_with("x1b04_specialkeysmsebuttons_v6.pdf"),
                "{}",
                sent.name
            );
            assert!(crate::sources::official(sent.proofs[0].url).is_some());
        }
    }
    assert_eq!(count, 4);
}

fn held(cids: &[u16]) -> Event {
    Event::Held(cids.to_vec())
}

#[test]
fn a_press_counts_when_it_goes_down_and_a_move_when_the_button_is_let_go() {
    let moves = |cid| cid == 0x00C3;
    let mut presses = Presses::default();
    assert_eq!(
        presses.take(&held(&[0x0052]), moves),
        [(0x0052, ButtonMove::Press)]
    );
    assert_eq!(presses.take(&held(&[0x0052]), moves), []);
    assert_eq!(presses.take(&held(&[]), moves), []);
    for (dx, dy, want) in [
        (0, 0, ButtonMove::Press),
        (30, -20, ButtonMove::Press),
        (80, 20, ButtonMove::Right),
        (-80, 20, ButtonMove::Left),
        (10, -90, ButtonMove::Up),
        (-10, 90, ButtonMove::Down),
    ] {
        assert_eq!(presses.take(&held(&[0x00C3]), moves), [], "{dx} {dy}");
        // In two parts, as the mouse tells it.
        for _ in 0..2 {
            presses.take(
                &Event::Moved {
                    dx: dx / 2,
                    dy: dy / 2,
                },
                moves,
            );
        }
        assert_eq!(
            presses.take(&held(&[]), moves),
            [(0x00C3, want)],
            "{dx} {dy}"
        );
    }
}

#[test]
fn a_mouse_that_came_back_holds_nothing() {
    let moves = |_| true;
    let mut presses = Presses::default();
    presses.take(&held(&[0x00C3]), moves);
    presses.take(&Event::Back, moves);
    assert_eq!(presses.take(&held(&[]), moves), []);
}

#[test]
fn only_what_the_mouse_says_by_itself_is_an_event() {
    let model = model();
    let report = |at: u8, function: u8, params: &[u8]| {
        let mut r = vec![0x11, 1, at, function];
        r.extend(params);
        r.resize(20, 0);
        r
    };
    let of = |r: &[u8]| event(model, 1, r, 9, Some(5));
    assert_eq!(
        of(&report(9, 0x00, &[0, 0x52, 0, 0xC3])),
        Some(held(&[0x52, 0xC3]))
    );
    assert_eq!(of(&report(9, 0x00, &[])), Some(held(&[])));
    let moved = Some(Event::Moved { dx: -2, dy: 3 });
    assert_eq!(of(&report(9, 0x10, &[0xFF, 0xFE, 0, 3])), moved);
    assert_eq!(of(&report(5, 0x00, &[1])), Some(Event::Back));
    assert_eq!(of(&report(5, 0x00, &[0])), None);
    // An answer to a question, another slot, another feature, another function and short junk say nothing.
    assert_eq!(of(&report(9, 0x0C, &[0, 0x52])), None);
    assert_eq!(event(model, 2, &report(9, 0x00, &[]), 9, None), None);
    assert_eq!(of(&report(8, 0x00, &[0, 0x52])), None);
    assert_eq!(of(&report(9, 0x40, &[0, 0x52])), None);
    assert_eq!(of(&[0x11, 1, 9]), None);
    assert_eq!(of(&[]), None);
}
