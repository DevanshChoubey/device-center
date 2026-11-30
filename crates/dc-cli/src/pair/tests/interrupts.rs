//! Ctrl-C and the closing of questions: every wait can be left, and nothing is answered for the
//! person.

use dc_api::testing::{Expect, PairStep};
use dc_api::{PAIR_TIMEOUT, Prompt};

use super::*;

fn compare() -> Vec<(u64, PairStep)> {
    prompt_steps(Prompt::ConfirmNumber { passkey: 482_915 }, Expect::Yes)
}

#[tokio::test(start_paused = true)]
async fn ctrl_c_during_the_search_pairs_nothing() {
    let r = buds_radio(bond(galaxy_uuids(), Some(0)));
    let m = start(r.clone());
    let mut t = Fake::answering(&[]);
    assert_eq!(
        run_pair_with(&m, "Nothing Here", &mut t, ctrl_c_in(1000)).await,
        2
    );
    assert!(t.err.contains("Nothing was paired."), "{}", t.err);
    assert_eq!(r.pair_calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn ctrl_c_at_the_confirmation_pairs_nothing() {
    // The confirmation question is open and unanswered when Ctrl-C comes.
    let r = buds_radio(bond(galaxy_uuids(), Some(0)));
    let m = start(r.clone());
    let mut t = Fake::with(vec![Step::Hang]);
    assert_eq!(
        run_pair_with(&m, "Galaxy Buds Pro", &mut t, ctrl_c_in(5000)).await,
        2
    );
    assert!(t.err.contains("Nothing was paired."), "{}", t.err);
    assert_eq!(r.pair_calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn ctrl_c_during_the_compare_read_never_sends_an_answer() {
    // If an answer were sent, the result would read "You said the codes did not match."
    let r = buds_radio(compare());
    let m = start(r.clone());
    let mut t = Fake::with(vec![Step::Line("y".to_owned()), Step::Hang]);
    assert_eq!(
        run_pair_with(&m, "Galaxy Buds Pro", &mut t, ctrl_c_in(5000)).await,
        1
    );
    let all = t.all();
    assert!(
        all.contains("Pairing cancelled. Galaxy Buds Pro was not paired."),
        "{all}"
    );
    assert!(!all.contains("You said the codes"), "{all}");
    assert_eq!(r.cancels(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_stale_prompt_is_not_asked_again_after_ctrl_c() {
    // The compare was answered "y"; Ctrl-C comes while the device is bonding. The question stays in
    // the view until the cancel settles, and is not asked a second time (the fake panics if read).
    let mut steps = compare();
    // Bond after 20 s, so Ctrl-C at 5 s is well before it.
    if let Some((delay, _)) = steps.get_mut(2) {
        *delay = 20_000;
    }
    let m = start(buds_radio(steps));
    let mut t = Fake::answering(&["y", "y"]);
    assert_eq!(
        run_pair_with(&m, "Galaxy Buds Pro", &mut t, ctrl_c_in(5000)).await,
        1
    );
    assert_eq!(
        t.out.matches("Does this code match?").count(),
        1,
        "{}",
        t.out
    );
    assert!(t.all().contains("Pairing cancelled."), "{}", t.all());
}

#[tokio::test(start_paused = true)]
async fn a_prompt_that_closes_during_the_read_is_left_without_input() {
    // The device never bonds: dc-api times the attempt out at 60 s while the question waits.
    let steps = vec![(
        0,
        PairStep::Prompt {
            prompt: Prompt::ConfirmNumber { passkey: 482_915 },
            expect: Expect::Yes,
        },
    )];
    let m = start(buds_radio(steps));
    let mut t = Fake::with(vec![Step::Line("y".to_owned()), Step::Hang]);
    let code = pair(&m, "Galaxy Buds Pro", &mut t).await;
    assert_eq!(code, 1, "{}", t.all());
    assert!(t.out.contains("The code prompt closed."), "{}", t.out);
    let all = t.all();
    assert!(all.contains("Pairing timed out."), "{all}");
    assert!(!all.contains("You said the codes"), "{all}");
    assert_eq!(PAIR_TIMEOUT.as_secs(), 60);
}

#[tokio::test(start_paused = true)]
async fn end_of_input_at_the_compare_cancels_without_a_made_up_no() {
    let m = start(buds_radio(compare()));
    let mut t = Fake::with(vec![Step::Line("y".to_owned()), Step::Eof]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 1);
    let all = t.all();
    assert!(all.contains("Pairing cancelled."), "{all}");
    assert!(!all.contains("You said the codes"), "{all}");
}

#[tokio::test(start_paused = true)]
async fn ctrl_c_after_bonded_still_ends_in_paired() {
    // Carry-over: after Bonded an explicit cancel is ignored, trust and connect still run and
    // Done arrives. The connect takes 5 s; Ctrl-C comes at 4 s (the search takes 2 s).
    let steps = vec![
        (0, PairStep::Uuids(galaxy_uuids())),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (5000, PairStep::Connect(Some(0))),
        (0, PairStep::ServicesResolved),
    ];
    let m = start(buds_radio(steps));
    let mut t = Fake::answering(&["y"]);
    assert_eq!(
        run_pair_with(&m, "Galaxy Buds Pro", &mut t, ctrl_c_in(4000)).await,
        0
    );
    assert!(t.out.contains("Already paired; finishing up."), "{}", t.out);
    assert!(t.out.contains("Paired with this computer."), "{}", t.out);
}
