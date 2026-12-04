//! `dcx pair`: the questions the device asks.

use dc_api::CodeKind;
use dc_api::testing::Expect;

use super::*;

#[tokio::test(start_paused = true)]
async fn compare_prompt_and_yes() {
    // mock :1203 (the compare dialog): "Does this code match?" with 482 915.
    let r = buds_radio(prompt_steps(
        Prompt::ConfirmNumber { passkey: 482_915 },
        Expect::Yes,
    ));
    let m = start(r.clone());
    let mut t = Fake::answering(&["y", "y"]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 0, "{}", t.out);
    assert!(
        t.out.contains("Does this code match? 482 915 [y/N] "),
        "{}",
        t.out
    );
    assert_eq!(r.pair_calls(), 1);
}

#[tokio::test(start_paused = true)]
async fn compare_no_stops_pairing() {
    // mock :1182 (fail-mismatch).
    let r = buds_radio(prompt_steps(
        Prompt::ConfirmNumber { passkey: 482_915 },
        Expect::Yes,
    ));
    let m = start(r);
    let mut t = Fake::answering(&["y", "n"]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 1, "{}", t.all());
    assert!(
        t.err.contains(
            "You said the codes did not match. Pairing with Galaxy Buds Pro was stopped on this computer. Nothing was paired."
        ),
        "{}",
        t.err
    );
}

#[tokio::test(start_paused = true)]
async fn enter_prompt_is_visible() {
    // Task 12 copy table, ruling 21: the typed code is shown, and never echoed back.
    let r = buds_radio(prompt_steps(
        Prompt::EnterCode {
            kind: CodeKind::Passkey,
        },
        Expect::Code("739104".to_owned()),
    ));
    let m = start(r);
    let mut t = Fake::answering(&["y", "739104"]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 0, "{}", t.all());
    assert!(
        t.out
            .contains("Enter the code for Galaxy Buds Pro (shown as you type):\n"),
        "{}",
        t.out
    );
    assert!(
        !t.all().contains("739104"),
        "the typed code is never printed"
    );
}

#[tokio::test(start_paused = true)]
async fn an_empty_code_cancels_the_pairing() {
    let r = buds_radio(prompt_steps(
        Prompt::EnterCode {
            kind: CodeKind::Pin,
        },
        Expect::Code("0000".to_owned()),
    ));
    let m = start(r);
    let mut t = Fake::answering(&["y", ""]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 1);
    assert!(
        t.err
            .contains("Pairing cancelled. Galaxy Buds Pro was not paired."),
        "{}",
        t.err
    );
}

#[tokio::test(start_paused = true)]
async fn show_prompt_names_the_code() {
    let r = buds_radio(prompt_steps(
        Prompt::ShowCode {
            code: "519047".to_owned(),
            entered: None,
        },
        Expect::Nothing,
    ));
    let m = start(r);
    let mut t = Fake::answering(&["y"]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 0, "{}", t.all());
    assert_eq!(
        t.out
            .matches("Type this code on Galaxy Buds Pro: 519 047\n")
            .count(),
        1,
        "{}",
        t.out
    );
}

/// M1 (delta review 5/13): the CLI prints a passkey as "482 915", so a user types it that way.
/// The spaces are dropped before the code is sent.
#[tokio::test(start_paused = true)]
async fn a_passkey_typed_with_its_space_is_accepted() {
    let r = buds_radio(prompt_steps(
        Prompt::EnterCode {
            kind: CodeKind::Passkey,
        },
        Expect::Code("482915".to_owned()),
    ));
    let m = start(r);
    let mut t = Fake::answering(&["y", " 482 915 "]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 0, "{}", t.all());
    assert!(!t.all().contains("482"), "the typed code is never printed");
}

/// Input that is still not the right digits after the spaces go is sent as typed and ends the
/// pairing as before (the transport calls it malformed).
#[tokio::test(start_paused = true)]
async fn a_passkey_with_a_letter_is_still_sent_and_rejected() {
    let r = buds_radio(prompt_steps(
        Prompt::EnterCode {
            kind: CodeKind::Passkey,
        },
        Expect::Code("482915".to_owned()),
    ));
    let m = start(r);
    let mut t = Fake::answering(&["y", "48a915"]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 1, "{}", t.all());
    assert!(t.err.contains("Pairing was rejected."), "{}", t.err);
}
