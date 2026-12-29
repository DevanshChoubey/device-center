//! The number for letting go of a magnetic key and its dead zone at the top, tried on F and then opened, with the made-up keyboard of [`super::tests_depth`].

use std::time::Duration;

use super::tests_depth::{Rig, WASD, rig_with};
use super::trials::{Because, StuckBy};
use super::*;

const F: KeyPosition = KeyPosition(27);

/// With a firmware with which the made-up keyboard also says its settings.
fn rig() -> Rig {
    rig_with(|k| k.firmware = 0x0401)
}

fn to(depth: u16) -> DepthChange {
    DepthChange::LetGo(PressDepth(depth))
}

impl Rig {
    fn change(&self, key: KeyPosition, change: DepthChange) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set_depth(self.id, key, change).wait()
    }

    fn stage(&self) -> TrialStage {
        self.service.trial().unwrap().stage
    }

    fn f_has(&self) -> u16 {
        self.keyboard
            .with(|k| u16::from_le_bytes(k.ends[0][usize::from(F.0)]))
    }

    /// The trial runs, and F has the new number.
    fn trying() -> Self {
        let r = rig();
        r.service.try_it(r.id, Trial::LetGo, 1).wait().unwrap();
        assert!(matches!(r.stage(), TrialStage::Asking { .. }));
        assert_eq!(r.f_has(), 100);
        r
    }
}

// F may be held or go on typing while the person says yes: the old number is on its way before anything is called open.
#[test]
fn a_yes_puts_the_old_number_back_first() {
    let r = Rig::trying();
    let old = r.service.trial().unwrap().old;
    assert_eq!(old, "2.8 mm for F");
    r.service.answer_trial(true).wait().unwrap();
    assert_eq!((r.stage(), r.f_has()), (TrialStage::Kept, 280));
    let (f, sent) = (27, r.keyboard.with(|k| k.let_go.clone()));
    assert_eq!(
        sent,
        [(f, 100), (f, 280)],
        "no other key, and nothing twice"
    );
    let report = r.service.trial().unwrap().report.unwrap();
    assert!(report.contains("Put back: yes"), "{report}");
}

#[test]
fn a_yes_with_an_old_number_that_is_not_back_is_not_called_done() {
    let r = Rig::trying();
    r.keyboard.with(|k| k.keeps = Some(1));
    r.service.answer_trial(true).wait().unwrap();
    assert_eq!(r.stage(), TrialStage::Stuck(StuckBy::NotTaken));
    r.keyboard.with(|k| k.keeps = None);
    r.service.put_trial_back().wait().unwrap();
    assert_eq!(r.stage(), TrialStage::Back(Because::CutOff));
    assert_eq!(r.f_has(), 280);
}

#[test]
fn a_no_or_no_answer_puts_it_back_without_a_key() {
    let r = Rig::trying();
    r.service.answer_trial(false).wait().unwrap();
    assert_eq!((r.stage(), r.f_has()), (TrialStage::Back(Because::No), 280));
    r.service.read_keys(r.id).wait().unwrap();
    assert!(!r.keys().let_go);

    let r = rig();
    r.service.shared.trials().limit = Duration::from_millis(50);
    r.service.try_it(r.id, Trial::LetGo, 1).wait().unwrap();
    for _ in 0..200 {
        if r.stage() == TrialStage::Back(Because::Late) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        (r.stage(), r.f_has()),
        (TrialStage::Back(Because::Late), 280)
    );
    assert_eq!(r.service.trials(r.id).opened, []);
}

#[test]
fn it_is_closed_before_and_open_for_one_key_at_a_time_after_a_yes() {
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    let Err(ApiError::Refused { reason }) = r.change(WASD[0], to(150)) else {
        panic!("it was changed");
    };
    assert!(reason.contains("Try it"), "{reason}");
    assert_eq!(r.keyboard.with(|k| k.writes), 0);

    r.service.try_it(r.id, Trial::LetGo, 1).wait().unwrap();
    r.service.answer_trial(true).wait().unwrap();
    assert!(r.keys().let_go);
    assert_eq!(r.change(WASD[0], to(150)), Ok(WriteOutcome::Confirmed));
    let changed = r.keys().changed_let_go;
    assert_eq!((changed.len(), changed[0].0), (1, WASD[0]));
    r.clock.advance(2_000);
    let all = KeySet::of(WASD).unwrap();
    let several = r.service.set_depths(r.id, all, to(150)).wait();
    assert!(
        matches!(several, Err(ApiError::Refused { .. })),
        "{several:?}"
    );
    let what = "number for letting go";
    assert_eq!(
        r.change(WASD[1], to(301)),
        Err(ApiError::InvalidValue { what })
    );
    // With rapid trigger the key does not use it.
    assert_eq!(
        r.change(WASD[1], DepthChange::Rapid(true)),
        Ok(WriteOutcome::Confirmed)
    );
    assert!(matches!(
        r.change(WASD[1], to(150)),
        Err(ApiError::Refused { .. })
    ));

    // Closed again, the original still goes back.
    let opened = r.service.trials(r.id).opened.remove(0);
    r.service.close_opened(opened).wait().unwrap();
    assert!(!r.keys().let_go && r.change(WASD[2], to(150)).is_err());
    r.clock.advance(2_000);
    let back = r.service.restore_keys(r.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    r.keyboard
        .with(|k| assert!(k.ends[0].iter().all(|n| *n == 280_u16.to_le_bytes())));
    assert_eq!(r.keys().changed_let_go, []);
}

impl Rig {
    /// The depth of F and its dead zone at the top.
    fn both_of_f(&self) -> (u16, u8) {
        let f = usize::from(F.0);
        self.keyboard
            .with(|k| (u16::from_le_bytes(k.depths[f]), k.tops[f]))
    }
}

#[test]
fn a_dead_zone_at_the_top_is_tried_with_a_light_touch_and_both_go_back() {
    let r = rig();
    r.service.try_it(r.id, Trial::Top, 1).wait().unwrap();
    assert!(matches!(r.stage(), TrialStage::Asking { .. }));
    assert_eq!(r.both_of_f(), (30, 100));
    let old = r.service.trial().unwrap().old;
    assert_eq!(old, "2.0 mm and a dead zone of 0 mm for F");
    r.service.answer_trial(true).wait().unwrap();
    assert_eq!((r.stage(), r.both_of_f()), (TrialStage::Kept, (200, 0)));
    // Open for one key at a time.
    r.service.read_keys(r.id).wait().unwrap();
    assert!(r.keys().top);
    let to = |depth| DepthChange::Top(PressDepth(depth));
    assert_eq!(r.change(WASD[0], to(40)), Ok(WriteOutcome::Confirmed));
    let changed = r.keys().changed_tops;
    assert_eq!((changed.len(), changed[0].0), (1, WASD[0]));
    r.clock.advance(2_000);
    let all = KeySet::of(WASD).unwrap();
    let several = r.service.set_depths(r.id, all, to(40)).wait();
    assert!(
        matches!(several, Err(ApiError::Refused { .. })),
        "{several:?}"
    );
    let what = "dead zone";
    assert_eq!(
        r.change(WASD[1], to(101)),
        Err(ApiError::InvalidValue { what })
    );
    let opened = r.service.trials(r.id).opened.remove(0);
    r.service.close_opened(opened).wait().unwrap();
    assert!(!r.keys().top && r.change(WASD[1], to(40)).is_err());
    r.clock.advance(2_000);
    let back = r.service.restore_keys(r.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keyboard.with(|k| k.tops), [0; 128]);
}

#[test]
fn it_is_not_called_back_while_one_of_the_two_is_missing() {
    let r = rig();
    r.service.try_it(r.id, Trial::Top, 1).wait().unwrap();
    r.keyboard.with(|k| k.keeps = Some(0xFB));
    r.service.answer_trial(false).wait().unwrap();
    assert_eq!(r.both_of_f(), (200, 100));
    assert_eq!(r.stage(), TrialStage::Stuck(StuckBy::NotTaken));
    r.keyboard.with(|k| k.keeps = None);
    r.service.put_trial_back().wait().unwrap();
    assert_eq!(
        (r.stage(), r.both_of_f()),
        (TrialStage::Back(Because::CutOff), (200, 0))
    );
}

// Before 4.00 the firmware does not have it: neither the question nor the trial is there.
#[test]
fn older_firmware_is_not_asked_for_it() {
    let r = rig_with(|k| k.firmware = 0x0307);
    r.service.read_settings(r.id).wait().unwrap();
    let can = r.service.trials(r.id).can;
    assert!(
        can.contains(&Trial::LetGo) && !can.contains(&Trial::Top),
        "{can:?}"
    );
    assert!(r.service.try_it(r.id, Trial::Top, 1).wait().is_err());
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
}
