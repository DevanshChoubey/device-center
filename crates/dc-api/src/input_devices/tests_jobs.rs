//! Second jobs of magnetic keys, with the made-up keyboard of [`super::tests_depth`].

use super::tests_depth::{Rig, WASD, rig, rig_with};
use super::trials::Because;
use super::*;

const A: KeyPosition = WASD[1];
const D: KeyPosition = WASD[3];
/// The firmware of another set than the one on which the second jobs of this model are known.
const NOT_NAMED: u16 = 0x0401;

const PAIR: JobChange = JobChange::Use(KeyJob::LastWins { with: D });
const STAYS: JobChange = JobChange::Use(KeyJob::Stays { repeats: false });

impl Rig {
    fn job(&self, key: KeyPosition, change: JobChange) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set_job(self.id, key, change).wait()
    }

    fn has(&self, key: KeyPosition) -> KeyJob {
        let keys = self.keys();
        let depth = keys.depths.iter().find(|d| d.position == key);
        depth.unwrap().job.unwrap()
    }
}

fn why(result: Result<WriteOutcome, ApiError>) -> &'static str {
    match result {
        Err(ApiError::Refused { reason }) => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_pair_is_set_after_one_copy_told_and_put_back() {
    let r = rig();
    assert_eq!(r.job(A, PAIR), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.has(A), KeyJob::LastWins { with: D });
    assert_eq!(r.has(D), KeyJob::LastWins { with: A });
    assert!(r.keys().has_backup && !r.keys().cut_off);
    assert_eq!(
        r.keys().changed_jobs,
        [(A, KeyJob::None), (D, KeyJob::None)]
    );
    let snapshot = r.service.snapshots().remove(0);
    let told = snapshot.jobs_not_tried().unwrap();
    assert!(told.contains("second jobs"), "{told}");
    let json: serde_json::Value = serde_json::from_str(&json_device(&snapshot)).unwrap();
    let keys = &json["device"]["keys"];
    assert_eq!(
        keys["jobs"],
        serde_json::json!(["last-wins", "tap-hold", "stays", "repeats"])
    );
    let depths = keys["depths"].as_array().unwrap();
    let a = depths.iter().find(|d| d["position"] == A.0).unwrap();
    assert_eq!(
        a["job"],
        serde_json::json!({ "kind": "last-wins", "with": D.0 })
    );

    r.clock.advance(2_000);
    let back = r.service.restore_keys(r.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert_eq!((r.has(A), r.has(D)), (KeyJob::None, KeyJob::None));
    assert!(r.keys().changed_jobs.is_empty());
    r.keyboard
        .with(|k| assert_eq!((k.partners, k.modes), ([255; 128], [0; 128])));
}

#[test]
fn what_cannot_be_is_refused_with_the_name_of_the_key_and_nothing_is_sent() {
    let r = rig();
    r.keyboard.with(|k| k.modes[usize::from(D.0)] = 4);
    r.service.read_keys(r.id).wait().unwrap();
    assert!(why(r.job(A, PAIR)).starts_with("D: this key has a second job already"));
    assert!(why(r.job(D, STAYS)).starts_with("this key has a second job already"));
    let itself = JobChange::Use(KeyJob::LastWins { with: A });
    assert!(why(r.job(A, itself)).contains("with itself"));
    let fn_key = r
        .keys()
        .offers
        .into_iter()
        .find(|o| o.name == "Fn")
        .unwrap();
    let with_fn = JobChange::Use(KeyJob::LastWins {
        with: fn_key.position,
    });
    assert!(why(r.job(A, with_fn)).contains("Fn"));
    assert!(why(r.job(fn_key.position, STAYS)).contains("Fn"));
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
    // A key that does something else: the keyboard says so when it is read again before the change.
    r.keyboard
        .with(|k| (k.modes[usize::from(D.0)], k.keys[usize::from(D.0)]) = (0, [0; 4]));
    r.service.read_keys(r.id).wait().unwrap();
    assert!(why(r.job(A, PAIR)).contains("what is printed on it"));
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
}

#[test]
fn a_job_that_was_there_before_is_taken_off_and_comes_back() {
    let r = rig();
    r.keyboard.with(|k| k.modes[usize::from(D.0)] = 4);
    assert_eq!(r.job(D, JobChange::Off), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.has(D), KeyJob::None);
    r.clock.advance(2_000);
    let back = r.service.restore_keys(r.id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert_eq!(r.has(D), KeyJob::Stays { repeats: false });
}

#[test]
fn on_a_model_no_source_names_it_is_tried_first_and_then_open() {
    let r = rig_with(|k| k.firmware = NOT_NAMED);
    r.service.read_keys(r.id).wait().unwrap();
    r.service.read_settings(r.id).wait().unwrap();
    assert!(!r.keys().jobs.any());
    assert!(why(r.job(A, PAIR)).contains("not known"));
    let can = r.service.trials(r.id).can;
    assert!(
        can.contains(&Trial::LastWins) && can.contains(&Trial::TapHold),
        "{can:?}"
    );

    r.service.try_it(r.id, Trial::LastWins, 1).wait().unwrap();
    assert!(matches!(
        r.service.trial().unwrap().stage,
        TrialStage::Asking { .. }
    ));
    assert_eq!(r.keyboard.with(|k| k.modes[usize::from(A.0)]), 7);
    r.service.answer_trial(true).wait().unwrap();
    // The two keys of the trial are ordinary again, and the setting is open.
    let end = r.service.trial().unwrap();
    assert_eq!(end.stage, TrialStage::Kept);
    let report = end.report.unwrap();
    for line in [
        "The person said: yes",
        "Put back: yes",
        "Before: 09 00 FF 00 00 00 00 00 15 00 FF",
    ] {
        assert!(report.contains(line), "{line}\n{report}");
    }
    r.keyboard
        .with(|k| assert_eq!((k.partners, k.modes), ([255; 128], [0; 128])));
    let jobs = r.keys().jobs;
    assert!(jobs.last_wins && !jobs.tap_hold && !jobs.stays && !jobs.not_tried);
    assert_eq!(r.job(A, PAIR), Ok(WriteOutcome::Confirmed));
    // Closed again: it can be put back all the same.
    let opened = r.service.trials(r.id).opened.remove(0);
    r.service.close_opened(opened).wait().unwrap();
    assert!(!r.keys().jobs.any());
    r.clock.advance(2_000);
    assert_eq!(
        r.service.restore_keys(r.id).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    r.keyboard
        .with(|k| assert_eq!((k.partners, k.modes), ([255; 128], [0; 128])));
}

#[test]
fn a_no_puts_the_keys_of_the_trial_back_and_opens_nothing() {
    let r = rig_with(|k| k.firmware = NOT_NAMED);
    r.service.try_it(r.id, Trial::TapHold, 1).wait().unwrap();
    r.service.answer_trial(false).wait().unwrap();
    let end = r.service.trial().unwrap();
    assert_eq!(end.stage, TrialStage::Back(Because::No));
    r.keyboard.with(|k| {
        assert_eq!(
            (k.holds, k.modes, k.taps),
            ([0; 128], [0; 128], [[0; 4]; 128])
        );
    });
    assert!(r.service.trials(r.id).opened.is_empty());
}

#[test]
fn a_yes_with_the_cable_pulled_keeps_the_old_value_on_disk() {
    let r = rig_with(|k| k.firmware = NOT_NAMED);
    r.service.try_it(r.id, Trial::LastWins, 1).wait().unwrap();
    r.keyboard.with(|k| k.leaves_after = Some(0));
    r.service.answer_trial(true).wait().unwrap();
    assert!(matches!(
        r.service.trial().unwrap().stage,
        TrialStage::Stuck(_)
    ));
    r.keyboard.with(|k| k.leaves_after = None);
    r.service.listed().wait().unwrap();
    r.service.put_trial_back().wait().unwrap();
    assert!(matches!(
        r.service.trial().unwrap().stage,
        TrialStage::Back(_)
    ));
    r.keyboard
        .with(|k| assert_eq!((k.partners, k.modes), ([255; 128], [0; 128])));
}
