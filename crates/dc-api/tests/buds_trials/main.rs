//! "Try it" on earbuds and headphones, through the manager and each brand's own session, against devices that answer. On tokio's
//! paused clock.

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

mod fakes;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use dc_api::buds_trials::{BudsTrial, BudsTrialView, BudsTrials, BudsValue};
use dc_api::input_devices::{ANSWER_WITHIN, Because, StuckBy, TrialStage};
use dc_api::testing;
use dc_api::{ApiError, DeviceManager, ManagerConfig, Ticket, WriteOutcome};
use dc_core::{Clock, DeviceId, Timestamp};
use fakes::{Brand, Fake};
use tokio::runtime::Handle;
use tokio::time::{Instant, sleep};

/// What each device has at first, what a trial sends it, and the data of that change.
const ALL: [(Brand, u8, u8, &[u8]); 4] = [
    (Brand::Cmf, 5, 2, &[1, 2, 0]),
    (Brand::Soundcore, 2, 0, &[]),
    (Brand::Huawei, 1, 9, &[1, 1, 9]),
    (Brand::Edifier, 0, 2, &[2]),
];

struct Rig {
    manager: DeviceManager,
    id: DeviceId,
}

/// A manager with this device on a link, its settings read.
async fn rig(fake: &Fake, dir: &Path) -> Rig {
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let transport = Arc::new(fake.clone());
    let config = ManagerConfig::new([7; 32]);
    let manager = testing::start_on(
        &Handle::current(),
        transport,
        clock,
        Arc::new(|| {}),
        config,
    );
    manager.keep_trials_in(dir);
    // Some leave questions unanswered.
    sleep(Duration::from_secs(40)).await;
    let id = manager.devices()[0].id;
    Rig { manager, id }
}

async fn answered<T: Clone>(ticket: Ticket<T>) -> Result<T, ApiError> {
    for _ in 0..200_000 {
        if let Some(answer) = ticket.poll() {
            return answer;
        }
        sleep(Duration::from_millis(1)).await;
    }
    panic!("not answered");
}

impl Rig {
    async fn try_it(&self) -> Result<(), ApiError> {
        answered(self.manager.try_on_buds(&self.id)).await
    }

    fn view(&self) -> BudsTrialView {
        self.manager.buds_trial().unwrap()
    }

    fn trials(&self) -> BudsTrials {
        self.manager.buds_trials(&self.id)
    }

    /// Waits until a trial is over.
    async fn over(&self) -> TrialStage {
        for _ in 0..200_000 {
            match self.view().stage {
                TrialStage::Sending | TrialStage::Asking { .. } | TrialStage::PuttingBack => {}
                over @ (TrialStage::Kept
                | TrialStage::Back(_)
                | TrialStage::Stuck(_)
                | TrialStage::Unfinished) => return over,
            }
            sleep(Duration::from_millis(1)).await;
        }
        panic!("not over");
    }

    async fn set(&self, value: BudsValue) -> Result<WriteOutcome, ApiError> {
        answered(self.manager.set(&self.id, value.setting())).await
    }

    async fn end(self) {
        answered(self.manager.shutdown()).await.unwrap();
    }
}

fn dir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn on_disk(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("buds-trials.json")).unwrap_or_default()
}

fn asking(view: &BudsTrialView) -> bool {
    matches!(view.stage, TrialStage::Asking { .. })
}

#[tokio::test(start_paused = true)]
async fn a_yes_opens_the_setting_and_a_new_link_keeps_it_open() {
    for (brand, old, new, data) in ALL {
        let (dir, fake) = (dir(), Fake::new(brand, old));
        let rig1 = rig(&fake, dir.path()).await;
        let before = rig1.trials();
        assert!(
            before.can.is_some() && before.opened.is_none(),
            "{brand:?}: {before:?}"
        );
        assert_eq!(fake.it().sent, Vec::<Vec<u8>>::new(), "{brand:?}");
        rig1.try_it().await.unwrap();
        let view = rig1.view();
        assert!(asking(&view), "{brand:?}: {view:?}");
        assert_eq!(fake.it().has, new, "{brand:?}");
        if !data.is_empty() {
            assert_eq!(fake.it().sent, [data], "{brand:?}");
        }
        assert!(on_disk(dir.path()).contains("\"running\":{"), "{brand:?}");
        rig1.manager.answer_buds_trial(true).unwrap();
        assert_eq!(rig1.over().await, TrialStage::Kept, "{brand:?}");
        let report = rig1.view().report.unwrap();
        assert!(
            report.contains("It works.") && report.contains("kept"),
            "{report}"
        );
        assert!(on_disk(dir.path()).contains("\"running\":null"));
        rig1.end().await;
        assert_eq!(fake.it().has, new, "{brand:?}: it stays");
        // The next start: open without a trial.
        let rig2 = rig(&fake, dir.path()).await;
        let opened = rig2.trials();
        assert!(opened.can.is_none() && opened.opened.is_some(), "{brand:?}");
        let now: Vec<_> = opened.values.iter().filter(|(_, has)| *has).collect();
        assert_eq!(now.len(), 1, "{brand:?}: {opened:?}");
        for (value, _) in &opened.values {
            let outcome = rig2.set(*value).await;
            assert_eq!(
                outcome,
                Ok(WriteOutcome::Confirmed),
                "{brand:?} {value:?} {:?}",
                rig2.trials()
            );
        }
        // A new firmware closes it.
        rig2.end().await;
        fake.it().firmware = 2;
        let rig3 = rig(&fake, dir.path()).await;
        assert!(rig3.trials().can.is_some(), "{brand:?}");
        // The strongest cancelling of the CMF Buds is open to everybody; what a trial sends is not.
        let tried = opened.values[usize::from(brand == Brand::Cmf)].0;
        assert!(rig3.set(tried).await.is_err(), "{brand:?}");
        rig3.end().await;
    }
}

#[tokio::test(start_paused = true)]
async fn without_a_yes_the_old_value_goes_back() {
    for (brand, old, new, _) in ALL {
        let (dir, fake) = (dir(), Fake::new(brand, old));
        let rig = rig(&fake, dir.path()).await;
        rig.try_it().await.unwrap();
        // Nobody else changes it meanwhile.
        let other = rig.trials().now.unwrap_or(rig.view().old);
        assert_eq!(rig.set(other).await, Err(ApiError::WritePending));
        rig.manager.answer_buds_trial(false).unwrap();
        assert_eq!(rig.over().await, TrialStage::Back(Because::No), "{brand:?}");
        assert_eq!(fake.it().has, old, "{brand:?}");
        assert!(rig.view().report.unwrap().contains("Put back: yes"));
        // Closed as before: the same value is refused.
        let outcome = rig.set(rig.view().value).await;
        assert!(
            outcome.is_err() && fake.it().has == old,
            "{brand:?}: {outcome:?}"
        );
        // Nobody answers.
        rig.try_it().await.unwrap();
        assert_eq!(fake.it().has, new);
        sleep(ANSWER_WITHIN).await;
        assert_eq!(
            rig.over().await,
            TrialStage::Back(Because::Late),
            "{brand:?}"
        );
        assert_eq!(fake.it().has, old, "{brand:?}");
        // Device Center is closed while it asks: the old value first.
        rig.try_it().await.unwrap();
        rig.end().await;
        assert_eq!(fake.it().has, old, "{brand:?}");
        assert!(
            on_disk(dir.path()).contains("\"running\":null"),
            "{brand:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_change_the_device_does_not_take_is_not_asked_about() {
    for (brand, old, ..) in ALL {
        let (dir, fake) = (dir(), Fake::new(brand, old));
        let rig = rig(&fake, dir.path()).await;
        fake.it().takes = false;
        rig.try_it().await.unwrap();
        assert_eq!(
            rig.over().await,
            TrialStage::Back(Because::NotTaken),
            "{brand:?}"
        );
        assert!(rig.manager.answer_buds_trial(true).is_err());
        assert!(
            rig.view()
                .report
                .unwrap()
                .contains("The device did not take it.")
        );
        assert!(rig.trials().opened.is_none());
        rig.end().await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_device_that_goes_away_keeps_its_old_value_on_the_disk_until_it_is_back() {
    for (brand, old, new, _) in ALL {
        let (dir, fake) = (dir(), Fake::new(brand, old));
        let rig1 = rig(&fake, dir.path()).await;
        rig1.try_it().await.unwrap();
        fake.go_away();
        assert_eq!(
            rig1.over().await,
            TrialStage::Stuck(StuckBy::Away),
            "{brand:?}"
        );
        assert_eq!(fake.it().has, new);
        // No other trial meanwhile.
        assert!(rig1.try_it().await.is_err());
        rig1.end().await;
        fake.come_back();
        // The next start says so, and changes nothing by itself.
        let rig2 = rig(&fake, dir.path()).await;
        assert_eq!(rig2.view().stage, TrialStage::Unfinished, "{brand:?}");
        assert_eq!(fake.it().has, new, "{brand:?}");
        answered(rig2.manager.put_buds_trial_back()).await.unwrap();
        assert_eq!(
            rig2.view().stage,
            TrialStage::Back(Because::CutOff),
            "{brand:?}"
        );
        assert_eq!(fake.it().has, old, "{brand:?}");
        rig2.end().await;
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_without_an_old_value_that_can_go_back() {
    for (brand, old, ..) in ALL {
        let (dir, fake) = (dir(), Fake::new(brand, old));
        let rig = rig(&fake, dir.path()).await;
        fake.it().silent = true;
        let refused = rig.try_it().await;
        assert!(
            matches!(refused, Err(ApiError::Refused { .. })),
            "{brand:?}: {refused:?}"
        );
        assert_eq!(fake.it().sent, Vec::<Vec<u8>>::new(), "{brand:?}");
        assert!(rig.manager.buds_trial().is_none());
        assert!(!on_disk(dir.path()).contains("\"running\":{"));
    }
    // A value of the person's own, which the app could not set again.
    let (dir, fake) = (dir(), Fake::new(Brand::Huawei, 101));
    let rig = rig(&fake, dir.path()).await;
    assert!(rig.try_it().await.is_err());
    assert_eq!(fake.it().sent, Vec::<Vec<u8>>::new());
}

// The owner's rule for trials: never louder than before. With noise cancelling on already, a weaker one would let more in.
#[tokio::test(start_paused = true)]
async fn a_trial_of_noise_control_only_ever_makes_it_quieter() {
    for (brand, on) in [(Brand::Cmf, 1), (Brand::Soundcore, 0)] {
        let (dir, fake) = (dir(), Fake::new(brand, on));
        let rig = rig(&fake, dir.path()).await;
        let Err(ApiError::Refused { reason }) = rig.try_it().await else {
            panic!("{brand:?}");
        };
        assert!(reason.contains("only ever makes it quieter"), "{reason}");
        assert_eq!(fake.it().sent, Vec::<Vec<u8>>::new(), "{brand:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_yes_can_be_taken_back_and_a_cut_off_trial_forgotten() {
    let (dir, fake) = (dir(), Fake::new(Brand::Edifier, 0));
    let rig1 = rig(&fake, dir.path()).await;
    rig1.try_it().await.unwrap();
    rig1.manager.answer_buds_trial(true).unwrap();
    assert_eq!(rig1.over().await, TrialStage::Kept);
    let trials = rig1.trials();
    let opened = trials.opened.unwrap();
    assert_eq!(opened.trial, BudsTrial::Equalizer);
    rig1.manager.close_on_buds(&opened).unwrap();
    sleep(Duration::from_secs(3)).await;
    assert!(rig1.trials().can.is_some());
    assert!(rig1.set(trials.values[0].0).await.is_err());
    assert_eq!(fake.it().has, 2, "the device keeps what it has");
    rig1.try_it().await.unwrap();
    fake.go_away();
    assert_eq!(rig1.over().await, TrialStage::Stuck(StuckBy::Away));
    rig1.manager.leave_buds_trial().unwrap();
    assert!(rig1.manager.buds_trial().is_none());
    assert!(on_disk(dir.path()).contains("\"running\":null"));
}

/// The next start with a file that holds both: a trial that was cut off, and a setting opened with the firmware of now.
#[tokio::test(start_paused = true)]
async fn a_start_takes_up_a_cut_off_trial_and_tells_the_session_what_is_open() {
    let (dir, fake) = (dir(), Fake::new(Brand::Edifier, 0));
    let rig1 = rig(&fake, dir.path()).await;
    rig1.try_it().await.unwrap();
    rig1.manager.answer_buds_trial(true).unwrap();
    assert_eq!(rig1.over().await, TrialStage::Kept);
    rig1.end().await;
    // With other firmware it is closed, and tried again; the band goes away in the middle.
    fake.it().firmware = 2;
    let rig2 = rig(&fake, dir.path()).await;
    let old = rig2.trials().now.unwrap();
    rig2.try_it().await.unwrap();
    fake.go_away();
    assert_eq!(rig2.over().await, TrialStage::Stuck(StuckBy::Away));
    rig2.end().await;
    let kept = on_disk(dir.path());
    assert!(
        kept.contains("\"running\":{") && kept.contains("\"opened\":[{"),
        "{kept}"
    );

    fake.come_back();
    fake.it().firmware = 1;
    fake.it().sent.clear();
    let rig3 = rig(&fake, dir.path()).await;
    let view = rig3.view();
    assert_eq!((view.stage, view.old), (TrialStage::Unfinished, old));
    assert_eq!(
        fake.it().sent,
        Vec::<Vec<u8>>::new(),
        "nothing goes out by itself"
    );
    let trials = rig3.trials();
    assert!(trials.opened.is_some(), "{trials:?}");
    // The session takes the change without a question of ours before it: it was told at connect.
    let other = trials.values.iter().find(|(_, has)| !has).unwrap().0;
    assert_eq!(rig3.set(other).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(rig3.trials().now, Some(other));
    assert_eq!(on_disk(dir.path()), kept);
    rig3.end().await;
}

/// It can hold an old value, so it stays as it is, and nothing is tried.
#[tokio::test(start_paused = true)]
async fn a_file_that_cannot_be_read_is_left_as_it_is() {
    for text in ["{\"running\":{\"device\"", "", "[1, 2]"] {
        let (dir, fake) = (dir(), Fake::new(Brand::Edifier, 0));
        let file = dir.path().join("buds-trials.json");
        std::fs::write(&file, text).unwrap();
        let rig = rig(&fake, dir.path()).await;
        assert!(rig.trials().opened.is_none() && rig.manager.buds_trial().is_none());
        let tried = rig.try_it().await;
        assert!(
            matches!(tried, Err(ApiError::Refused { .. })),
            "{text:?}: {tried:?}"
        );
        assert!(answered(rig.manager.put_buds_trial_back()).await.is_err());
        assert!(rig.manager.leave_buds_trial().is_err());
        assert_eq!(fake.it().sent, Vec::<Vec<u8>>::new(), "{text:?}");
        rig.end().await;
        assert_eq!(std::fs::read(&file).unwrap(), text.as_bytes(), "{text:?}");
    }
}

/// An older version tried noise control on the P31i, which needs no trial now. A trial of it that was cut off still has its old
/// value on the disk, and it is still put back.
#[tokio::test(start_paused = true)]
async fn a_cut_off_trial_of_a_model_that_needs_none_now_is_still_put_back() {
    let (dir, p40i) = (dir(), Fake::new(Brand::Soundcore, 2));
    let rig1 = rig(&p40i, dir.path()).await;
    rig1.try_it().await.unwrap();
    p40i.go_away();
    assert_eq!(rig1.over().await, TrialStage::Stuck(StuckBy::Away));
    let new = p40i.it().has;
    assert_ne!(new, 2);
    rig1.end().await;
    // The record of the older version, for a P31i, on the device with the same address.
    let file = dir.path().join("buds-trials.json");
    let kept = std::fs::read_to_string(&file).unwrap();
    // The firmware as the recorded P31i says it.
    let kept = kept.replace("P40i", "P31i").replace("01.61", "01.81");
    std::fs::write(&file, kept).unwrap();
    let p31i = Fake::new(Brand::P31i, new);
    let rig2 = rig(&p31i, dir.path()).await;
    let view = rig2.view();
    assert_eq!(view.stage, TrialStage::Unfinished);
    assert!(rig2.trials().can.is_none());
    answered(rig2.manager.put_buds_trial_back()).await.unwrap();
    assert_eq!(rig2.view().stage, TrialStage::Back(Because::CutOff));
    assert_eq!(p31i.it().has, 2);
    rig2.end().await;
}
