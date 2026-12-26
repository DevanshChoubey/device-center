//! "Try it" on the page of earbuds, and what stands on Home after a trial was cut off.
//!
//! derived-doc: the texts are the mock's (design/mock/try-it.js `budsPage` and `bpages`, approved 2026-12-26 by the coordinator, under
//! the owner's delegation), with "headphones" for "earbuds": the app counts this model to those. The device is a replayed one (`fixtures/edifier_w200bt_plus_derived.txt`); the trials are a fake that
//! keeps what it was asked. The real ones are tested in `crates/dc-api/tests/buds_trials`. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dc_api::buds_trials::{BudsOpened, BudsTrial, BudsTrialView, BudsTrials, BudsValue};
use dc_api::edifier::EqPreset;
use dc_api::input_devices::{Because, StuckBy, TrialStage};
use dc_api::testing::ReplayOptions;
use dc_api::{ApiError, WriteOutcome};
use dc_app::buds_trials::{BudsHub, BudsService, BudsStep};
use dc_app::input_devices::Answer;
use dc_app::route::{Route, SubPage};
use dc_core::DeviceId;
use rig::inputs::{hides, painted, shows};
use rig::{Rig, Screen, ThemeMode};

const OLD: BudsValue = BudsValue::Edifier(EqPreset::Classic);
const NEW: BudsValue = BudsValue::Edifier(EqPreset::Classical);
const ROCK: BudsValue = BudsValue::Edifier(EqPreset::Rock);

#[derive(Default)]
struct State {
    trials: BudsTrials,
    trial: Option<BudsTrialView>,
    steps: Vec<BudsStep>,
    step_ends: Option<Result<(), ApiError>>,
    closed: Vec<BudsOpened>,
    sets: Vec<BudsValue>,
    set_ends: Option<Result<WriteOutcome, ApiError>>,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<State>>);

impl BudsService for Fake {
    fn trials(&self, _: DeviceId) -> BudsTrials {
        self.0.lock().unwrap().trials.clone()
    }

    fn trial(&self) -> Option<BudsTrialView> {
        self.0.lock().unwrap().trial.clone()
    }

    fn ask(&self, step: BudsStep) -> Answer<()> {
        self.0.lock().unwrap().steps.push(step);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().step_ends.clone())
    }

    fn close(&self, opened: &BudsOpened) -> Answer<()> {
        let mut state = self.0.lock().unwrap();
        state.closed.push(opened.clone());
        state.trials = can();
        Box::new(|| Some(Ok(())))
    }

    fn set(&self, _: DeviceId, value: BudsValue) -> Answer<WriteOutcome> {
        self.0.lock().unwrap().sets.push(value);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().set_ends.clone())
    }
}

fn can() -> BudsTrials {
    BudsTrials {
        can: Some(BudsTrial::Equalizer),
        now: Some(OLD),
        ..BudsTrials::default()
    }
}

fn what() -> BudsOpened {
    BudsOpened {
        trial: BudsTrial::Equalizer,
        model: "W200BT Plus".to_owned(),
        firmware: "3.0.2".to_owned(),
    }
}

fn open() -> BudsTrials {
    BudsTrials {
        can: None,
        opened: Some(what()),
        values: vec![(OLD, false), (NEW, true), (ROCK, false)],
        now: Some(NEW),
    }
}

fn view(device: DeviceId, stage: TrialStage) -> BudsTrialView {
    let over = matches!(stage, TrialStage::Kept | TrialStage::Back(_));
    BudsTrialView {
        device,
        model: "W200BT Plus".to_owned(),
        trial: BudsTrial::Equalizer,
        value: NEW,
        old: OLD,
        stage,
        report: over.then(|| "Equalizer: a report.".to_owned()),
    }
}

/// The page of the earbuds, with these trials.
fn page(trials: BudsTrials) -> (Rig, Fake, DeviceId) {
    let options = ReplayOptions::default();
    let fixture = "edifier_w200bt_plus_derived.txt";
    let mut rig = Rig::new(fixture, options, ThemeMode::Dark);
    rig.at("14:28:02");
    rig.advance_ms(3_000);
    rig.show(Screen::Device);
    rig.resize(1140.0, 1800.0, 1.0);
    let fake = Fake::default();
    fake.0.lock().unwrap().trials = trials;
    rig.core_mut().buds_trials = BudsHub::with(Box::new(fake.clone()));
    rig.advance_ms(100);
    let id = rig.core().devices().first().unwrap().id;
    (rig, fake, id)
}

fn says(rig: &mut Rig, fake: &Fake, id: DeviceId, stage: TrialStage) {
    fake.0.lock().unwrap().trial = Some(view(id, stage));
    rig.advance_ms(100);
}

fn at_stage(stage: TrialStage) -> (Rig, Fake, DeviceId) {
    let (mut rig, fake, id) = page(can());
    rig.go(Route::Sub(id, SubPage::TryIt));
    says(&mut rig, &fake, id, stage);
    (rig, fake, id)
}

fn steps(fake: &Fake) -> Vec<BudsStep> {
    fake.0.lock().unwrap().steps.clone()
}

fn all(rig: &Rig) -> String {
    painted(rig).join("\n").replace('\n', " ")
}

fn asking() -> TrialStage {
    let until = Instant::now() + Duration::from_secs(25);
    TrialStage::Asking { until }
}

#[test]
fn the_row_leads_to_a_page_that_says_what_will_happen_and_sends_nothing_yet() {
    let (mut rig, fake, id) = page(can());
    shows("row", &rig, &["Not certain on this model"]);
    // Its place in the mock: after "More", before the group that disconnects and forgets.
    let boxes = rig.painted_text_boxes();
    let top = |text: &str| {
        let found = boxes.iter().find(|(t, ..)| t == text).unwrap();
        found.1.top()
    };
    let row = top("Not certain on this model");
    assert!(top("More") < row && row < top("Forget This Device\u{2026}"));
    rig.click("Try it\u{2026}");
    assert_eq!(rig.route(), Route::Sub(id, SubPage::TryIt));
    shows(
        "start",
        &rig,
        &[
            "Try it: equalizer",
            "What is not certain",
            "What will happen",
            "The old value is saved",
            "One change is sent",
            "You say whether it worked",
        ],
    );
    let text = all(&rig);
    assert!(
        text.contains("these headphones or ones like them")
            && text.contains("Turn the volume down first"),
        "{text}"
    );
    assert_eq!(steps(&fake), []);
    rig.click("Try it");
    assert_eq!(steps(&fake), [BudsStep::Start(id)]);
}

#[test]
fn nothing_to_try_means_no_row_and_no_page() {
    let (mut rig, _, id) = page(BudsTrials::default());
    hides(
        "none",
        &rig,
        &["Not certain on this model", "Opened by you"],
    );
    rig.go(Route::Sub(id, SubPage::TryIt));
    rig.advance_ms(100);
    assert_eq!(rig.route(), Route::Device(id));
}

#[test]
fn a_start_that_sent_nothing_says_why() {
    let (mut rig, fake, id) = page(can());
    rig.go(Route::Sub(id, SubPage::TryIt));
    let reason = "noise cancelling is on already";
    fake.0.lock().unwrap().step_ends = Some(Err(ApiError::Refused { reason }));
    rig.click("Try it");
    rig.advance_ms(100);
    let text = all(&rig);
    assert!(
        text.contains("It can't be tried now.") && text.contains("Noise cancelling is on already."),
        "{text}"
    );
}

#[test]
fn no_key_alone_keeps_a_value() {
    let (mut rig, fake, _) = at_stage(asking());
    shows(
        "ask",
        &rig,
        &[
            "Did it work?",
            "Does your music sound different now?",
            "Yes, keep it",
            "No, put it back",
        ],
    );
    assert!(all(&rig).contains("Only you can hear"), "{}", all(&rig));
    for key in [egui::Key::Enter, egui::Key::Space, egui::Key::Y] {
        rig.press_keys(egui::Modifiers::NONE, key);
        rig.advance_ms(50);
    }
    assert_eq!(steps(&fake), []);
    rig.click("Yes, keep it");
    assert_eq!(steps(&fake), [BudsStep::Answer(true)]);
}

#[test]
fn leaving_the_page_is_a_no() {
    let (mut rig, fake, id) = at_stage(asking());
    rig.go(Route::Device(id));
    rig.advance_ms(100);
    assert_eq!(steps(&fake), [BudsStep::Answer(false)]);
    // Also when it is left before the device has answered.
    let (mut rig, fake, id) = at_stage(TrialStage::Sending);
    rig.go(Route::Home);
    rig.advance_ms(100);
    assert_eq!(steps(&fake), []);
    says(&mut rig, &fake, id, asking());
    assert_eq!(steps(&fake), [BudsStep::Answer(false)]);
}

#[test]
fn a_yes_and_a_no_each_say_what_the_report_is_good_for() {
    let (rig, ..) = at_stage(TrialStage::Kept);
    let text = all(&rig);
    assert!(
        text.contains(
            "This counts for all headphones of this model with this firmware on this computer"
        ) && text.contains("it helps to open this setting for everybody with this model."),
        "{text}"
    );
    let (mut rig, _, id) = at_stage(TrialStage::Back(Because::No));
    let text = all(&rig);
    assert!(
        text.contains("The headphones say: classic.")
            && text.contains("If you send it to us, it helps to find out how this model is set.")
            && !text.contains("open this setting for everybody"),
        "{text}"
    );
    rig.click("Back to the device");
    assert_eq!(rig.route(), Route::Device(id));
    // It was looked at: the page starts anew.
    rig.go(Route::Sub(id, SubPage::TryIt));
    shows("anew", &rig, &["What will happen"]);
}

#[test]
fn an_opened_setting_marks_only_what_the_device_said() {
    let (mut rig, fake, _) = page(open());
    shows(
        "open",
        &rig,
        &[
            "Opened by you",
            "Equalizer",
            "The one that is marked is what the device last said it has.",
        ],
    );
    assert!(all(&rig).contains("with firmware 3.0.2."), "{}", all(&rig));
    // A line without a title stands in the middle of its row, level with the button.
    let boxes = rig.painted_text_boxes();
    let middle = |text: &str| {
        let found = boxes.iter().find(|(t, ..)| t == text).unwrap();
        found.1.center().y
    };
    let line = middle("The one that is marked is what the device last said it has.");
    assert!((line - middle("Close it again")).abs() < 2.0);
    rig.click("Equalizer: Rock");
    assert_eq!(fake.0.lock().unwrap().sets, [ROCK]);
    // While it waits, no other is sent.
    rig.click("Equalizer: Classic");
    assert_eq!(fake.0.lock().unwrap().sets, [ROCK]);
    fake.0.lock().unwrap().set_ends = Some(Ok(WriteOutcome::NotConfirmed));
    rig.advance_ms(100);
    let text = all(&rig);
    assert!(text.contains("did not confirm the change"), "{text}");
    fake.0.lock().unwrap().set_ends = None;
    rig.click("Try again");
    assert_eq!(fake.0.lock().unwrap().sets, [ROCK, ROCK]);
}

/// The page never shows two values of one setting, and does not say that nothing can be set.
#[test]
fn an_opened_setting_is_on_the_page_once_with_the_value_of_the_device() {
    let not_yet = "Settings for this model aren't supported yet; what it reports is shown.";
    let equalizers = |rig: &Rig| painted(rig).iter().filter(|t| *t == "Equalizer").count();
    let (rig, ..) = page(can());
    // The row that only shows it, and the row that leads to the trial.
    assert!(all(&rig).contains(not_yet) && equalizers(&rig) == 2);
    // The service says classical, and the device, as the page shows it, classic.
    let (mut rig, fake, _) = page(open());
    assert!(!all(&rig).contains("supported yet"), "{}", all(&rig));
    assert_eq!(equalizers(&rig), 1, "{}", all(&rig));
    rig.click("Equalizer: Classic");
    assert_eq!(fake.0.lock().unwrap().sets, [], "it has that one already");
    rig.click("Equalizer: Classical");
    assert_eq!(fake.0.lock().unwrap().sets, [NEW]);
}

#[test]
fn closing_it_again_brings_the_row_back() {
    let (mut rig, fake, _) = page(open());
    rig.click("Close it again");
    rig.advance_ms(100);
    assert_eq!(fake.0.lock().unwrap().closed, [what()]);
    shows(
        "closed",
        &rig,
        &[
            "Not certain on this model",
            "Closed again. The device keeps the value it has.",
        ],
    );
}

#[test]
fn an_old_value_that_is_not_back_is_never_called_back() {
    let (mut rig, fake, _) = at_stage(TrialStage::Stuck(StuckBy::Away));
    let text = all(&rig);
    assert!(
        text.contains("The old value is not back yet.")
            && text.contains("It was: classic.")
            && !text.contains("is back.")
            && !text.contains("It works"),
        "{text}"
    );
    rig.click("Put it back");
    assert_eq!(steps(&fake), [BudsStep::PutBack]);
}

#[test]
fn after_a_crash_home_and_the_page_offer_the_old_value() {
    for on_home in [true, false] {
        let (mut rig, fake, id) = page(can());
        if on_home {
            rig.show(Screen::Home);
        }
        says(&mut rig, &fake, id, TrialStage::Unfinished);
        let text = all(&rig);
        assert!(text.contains("was not finished."), "{text}");
        rig.click("Put it back");
        fake.0.lock().unwrap().step_ends = Some(Ok(()));
        rig.advance_ms(100);
        rig.click("Leave it as it is");
        assert_eq!(steps(&fake), [BudsStep::PutBack, BudsStep::Leave]);
        says(&mut rig, &fake, id, TrialStage::Back(Because::CutOff));
        hides("settled", &rig, &["Put it back"]);
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_of_a_trial_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let (mut start, _, id) = page(can());
    start.go(Route::Sub(id, SubPage::TryIt));
    let rigs = [
        ("row", page(can()).0),
        ("start", start),
        ("no", at_stage(TrialStage::Back(Because::No)).0),
        ("yes", at_stage(TrialStage::Kept).0),
        ("open", page(open()).0),
    ];
    for (name, mut rig) in rigs {
        rig.advance_ms(100);
        rig.resize(1140.0, 760.0, 1.0);
        rig.snapshot(&format!("buds_trial_{name}_dark"));
        results.extend(rig.take_snapshot_results());
    }
}
