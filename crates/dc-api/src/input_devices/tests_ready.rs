//! Ready sets for games on made-up keyboards of each family with magnetic keys: every key gets back what it had, byte for byte.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use super::tests_depth::{Rig, rig, rig_with};
use super::*;

const DONE: Result<WriteOutcome, ApiError> = Ok(WriteOutcome::Confirmed);
const HALF: Result<WriteOutcome, ApiError> = Ok(WriteOutcome::NotConfirmed);
/// W, A, S and D of the FUN60 Ultra, and F.
const W: usize = 14;
const A: usize = 9;
const S: usize = 15;
const D: usize = 21;
const F: usize = 27;

/// Lets the time of a made-up clock pass, as it does while the memory of a keyboard rests.
pub(super) struct Ticking(Arc<AtomicBool>, Option<JoinHandle<()>>);

impl Ticking {
    pub(super) fn with(clock: &Clock) -> Self {
        let on = Arc::new(AtomicBool::new(true));
        let (clock, goes_on) = (clock.clone(), Arc::clone(&on));
        let thread = std::thread::spawn(move || {
            while goes_on.load(Ordering::Relaxed) {
                clock.advance(100);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        });
        Self(on, Some(thread))
    }
}

impl Drop for Ticking {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
        if let Some(thread) = self.1.take() {
            thread.join().unwrap();
        }
    }
}

fn position(place: usize) -> KeyPosition {
    KeyPosition(u16::try_from(place).unwrap())
}

fn used(r: &Rig, set: ReadySet) -> Result<WriteOutcome, ApiError> {
    let _time = Ticking::with(&r.clock);
    r.service.use_ready_set(r.id, set).wait()
}

fn left(r: &Rig) -> Result<WriteOutcome, ApiError> {
    let _time = Ticking::with(&r.clock);
    r.service.leave_ready_set(r.id).wait()
}

/// Everything about how the keys react.
fn reacts(r: &Rig) -> impl PartialEq + std::fmt::Debug + use<> {
    r.keyboard.with(|k| (k.depths, k.modes, k.steps))
}

/// Each key with something else.
fn mixed() -> Rig {
    rig_with(|k| {
        k.depths[W] = 150_u16.to_le_bytes();
        k.depths[D] = 333_u16.to_le_bytes();
        k.modes[A] = 128;
        // It never had rapid trigger.
        k.steps[0][S] = [0, 0];
        k.steps[1][S] = [0, 0];
        k.steps[1][D] = [70, 0];
    })
}

#[test]
fn four_keys_get_the_set_and_then_what_each_of_them_had() {
    let r = mixed();
    let before = reacts(&r);
    r.service.read_keys(r.id).wait().unwrap();
    assert_eq!(r.keys().ready, None);
    let plan = r.keys().ready_plan(ReadySet::QuickSteps).unwrap();
    assert_eq!((plan.keys.len(), plan.depth), (4, PressDepth(80)));
    assert_eq!(plan.rapid, Ok(RapidGoal::On(PressDepth(30))));
    assert_eq!(plan.left_out, []);

    assert_eq!(used(&r, ReadySet::QuickSteps), DONE);
    r.keyboard.with(|k| {
        for key in [W, A, S, D] {
            assert_eq!((k.depths[key], k.modes[key]), ([80, 0], 128), "{key}");
            assert_eq!([k.steps[0][key], k.steps[1][key]], [[30, 0]; 2]);
        }
        assert_eq!((k.depths[F], k.modes[F]), ([200, 0], 0));
    });
    let state = r.keys().ready.unwrap();
    assert_eq!(state.set, ReadySet::QuickSteps);
    assert!(state.whole && state.missing.is_empty() && state.keys.len() == 4);
    let was = |key| {
        let mut all = state.before.iter();
        all.find(|k| k.position == position(key)).unwrap().press
    };
    assert_eq!((was(W), was(D)), (PressDepth(150), PressDepth(333)));

    // It is asked for once more: nothing has to be written.
    let writes = r.keyboard.with(|k| k.writes);
    assert_eq!(used(&r, ReadySet::QuickSteps), DONE);
    assert_eq!(r.keyboard.with(|k| k.writes), writes);

    assert_eq!(left(&r), DONE);
    assert_eq!(reacts(&r), before);
    assert_eq!(r.keys().ready, None);
    // Not once more.
    assert!(matches!(left(&r), Err(ApiError::Refused { .. })));
}

#[test]
fn every_key_but_fn_goes_deeper_and_back() {
    let r = mixed();
    let before = reacts(&r);
    r.service.read_keys(r.id).wait().unwrap();
    let plan = r.keys().ready_plan(ReadySet::NoSlips).unwrap();
    assert_eq!(plan.rapid, Ok(RapidGoal::Off));
    assert!(plan.keys.len() > 30, "{}", plan.keys.len());
    assert_eq!(used(&r, ReadySet::NoSlips), DONE);
    let keys = r.keys();
    let of_it = keys
        .depths
        .iter()
        .filter(|d| plan.keys.contains(d.position));
    assert_eq!(of_it.clone().count(), plan.keys.len());
    assert!(
        of_it
            .clone()
            .all(|d| d.press == PressDepth(260) && !d.rapid)
    );
    assert_eq!(left(&r), DONE);
    assert_eq!(reacts(&r), before);
}

#[test]
fn a_second_set_keeps_what_was_saved_for_the_first() {
    let r = mixed();
    let before = reacts(&r);
    assert_eq!(used(&r, ReadySet::QuickSteps), DONE);
    // Changed by hand between the two: that is what F had before it was in a set.
    let by_hand = DepthChange::To(PressDepth(190));
    r.clock.advance(2_000);
    assert_eq!(r.service.set_depth(r.id, position(F), by_hand).wait(), DONE);
    assert_eq!(used(&r, ReadySet::OnTheBeat), DONE);
    let state = r.keys().ready.unwrap();
    assert_eq!((state.set, state.keys.len()), (ReadySet::OnTheBeat, 4));
    assert_eq!(state.before.len(), 7, "D is in both");
    assert_eq!(left(&r), DONE);
    r.keyboard.with(|k| {
        assert_eq!(k.depths[F], [190, 0]);
        k.depths[F] = [200, 0];
    });
    assert_eq!(reacts(&r), before);
}

#[test]
fn a_key_that_was_changed_after_it_is_named_and_goes_back_too() {
    let r = mixed();
    let before = reacts(&r);
    assert_eq!(used(&r, ReadySet::QuickSteps), DONE);
    r.clock.advance(2_000);
    let by_hand = DepthChange::To(PressDepth(120));
    assert_eq!(r.service.set_depth(r.id, position(W), by_hand).wait(), DONE);
    let state = r.keys().ready.unwrap();
    assert!(state.whole);
    assert_eq!(state.missing.iter().collect::<Vec<_>>(), [position(W)]);
    assert_eq!(left(&r), DONE);
    assert_eq!(reacts(&r), before);
}

#[test]
fn a_key_that_does_not_take_it_is_named_and_the_rest_can_go_back() {
    let r = mixed();
    let before = reacts(&r);
    r.keyboard.with(|k| k.deaf_key = Some(position(D)));
    assert_eq!(used(&r, ReadySet::QuickSteps), HALF);
    let keys = r.keys();
    let state = keys.ready.unwrap();
    assert!(!state.whole);
    assert!(state.missing.contains(position(D)));
    let Some(KeyWrite::NotConfirmed { requested, .. }) = keys.change else {
        panic!("{:?}", keys.change);
    };
    assert_eq!(requested, KeyRequest::Ready(ReadySet::QuickSteps));
    // It goes on once the key does what it is told, or everything goes back.
    r.keyboard.with(|k| k.deaf_key = None);
    assert_eq!(used(&r, ReadySet::QuickSteps), DONE);
    assert!(r.keys().ready.unwrap().whole);
    assert_eq!(left(&r), DONE);
    assert_eq!(reacts(&r), before);
}

#[test]
fn after_the_cable_was_pulled_in_the_middle_it_goes_on_or_back() {
    for on in [true, false] {
        let r = mixed();
        let before = reacts(&r);
        r.keyboard.with(|k| k.leaves_after = Some(20));
        assert_ne!(used(&r, ReadySet::NoSlips), DONE);
        r.keyboard.with(|k| k.leaves_after = None);
        r.service.refresh();
        r.service.listed().wait().unwrap();
        r.service.read_keys(r.id).wait().unwrap();
        // How many have it is what the keyboard says now.
        let state = r.keys().ready.unwrap();
        assert!(!state.whole);
        let have = state.keys.len() - state.missing.len();
        assert!((1..state.keys.len()).contains(&have), "{have}");
        if on {
            assert_eq!(used(&r, ReadySet::NoSlips), DONE);
            assert!(r.keys().ready.unwrap().whole);
        }
        assert_eq!(left(&r), DONE);
        assert_eq!(reacts(&r), before, "{on}");
    }
}

#[test]
fn nothing_is_sent_when_what_the_keys_have_cannot_be_saved() {
    let r = rig();
    r.service.read_keys(r.id).wait().unwrap();
    // A file where the folder is to be.
    std::fs::write(r.dir.path().join("ready-sets"), b"").unwrap();
    assert!(matches!(
        used(&r, ReadySet::QuickSteps),
        Err(ApiError::Refused { .. })
    ));
    assert_eq!(r.keyboard.with(|k| k.writes), 0);
}

#[test]
fn a_note_that_cannot_be_read_is_never_written_over() {
    let r = mixed();
    assert_eq!(used(&r, ReadySet::QuickSteps), DONE);
    let folder = r.dir.path().join("ready-sets");
    let files = std::fs::read_dir(&folder).unwrap().flatten();
    let note = files.map(|f| f.path()).find(|p| p.extension().is_some());
    let note = note.unwrap();
    std::fs::write(&note, b"{").unwrap();
    let writes = r.keyboard.with(|k| k.writes);
    for end in [used(&r, ReadySet::NoSlips), left(&r)] {
        assert!(matches!(end, Err(ApiError::Refused { .. })), "{end:?}");
    }
    assert_eq!(r.keyboard.with(|k| k.writes), writes);
    assert_eq!(std::fs::read(note).unwrap(), b"{");
}

#[test]
fn the_sets_have_the_numbers_of_the_drawing() {
    let of = |s: ReadySet| (s.depth().0, s.moves().map(|m| m.0));
    let all = ReadySet::ALL.map(of);
    assert_eq!(all, [(80, Some(30)), (100, Some(50)), (260, None)]);
}
