//! The number for letting go of a magnetic key, tried on F and then opened, with the made-up keyboard of [`super::tests_depth`].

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
    r.keyboard.with(|k| k.keeps_let_go = true);
    r.service.answer_trial(true).wait().unwrap();
    assert_eq!(r.stage(), TrialStage::Stuck(StuckBy::NotTaken));
    r.keyboard.with(|k| k.keeps_let_go = false);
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
