//! `dcx pair`: finding the device, and the confirmation.

use std::time::Duration;

use dc_api::ApiError;
use dc_api::testing::{AdapterState, ScanEvent};
use tokio::time::Instant;

use super::*;
use crate::pair::NEEDS_TERMINAL;

#[tokio::test(start_paused = true)]
async fn pair_facts_match_the_dialog() {
    let r = buds_radio(bond(galaxy_uuids(), Some(0)));
    let m = start(r);
    let mut t = Fake::answering(&["n"]);
    pair(&m, "Galaxy Buds Pro", &mut t).await;
    assert!(t.out.contains(FACTS), "{:?}", t.out);
}

#[tokio::test(start_paused = true)]
async fn answer_no_pairs_nothing() {
    let r = buds_radio(bond(galaxy_uuids(), Some(0)));
    let m = start(r.clone());
    for answer in ["n", "", "no", "maybe"] {
        let mut t = Fake::answering(&[answer]);
        assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 2, "{answer:?}");
        assert!(t.err.contains("Nothing was paired."), "{}", t.err);
    }
    assert_eq!(r.pair_calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn end_of_input_at_the_confirmation_pairs_nothing() {
    let r = buds_radio(bond(galaxy_uuids(), Some(0)));
    let m = start(r.clone());
    let mut t = Fake::with(vec![Step::Eof]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 2);
    assert_eq!(r.pair_calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn no_terminal_refuses_before_any_scan() {
    let r = buds_radio(bond(galaxy_uuids(), Some(0)));
    let m = start(r.clone());
    let mut t = Fake::answering(&[]);
    t.tty = false;
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 2);
    assert!(t.err.contains(NEEDS_TERMINAL), "{}", t.err);
    assert_eq!(t.out, "");
    assert_eq!(r.pair_calls(), 0);
    assert!(!r.scanning());
}

#[tokio::test(start_paused = true)]
async fn xm5_facts_name_the_cli() {
    // Task 12 copy table, `CliOnly` row (G52, ruling 16).
    let m = start(radio(
        vec![found(1, "WH-1000XM5", AUDIO_VIDEO, false)],
        Vec::new(),
    ));
    let mut t = Fake::answering(&["n"]);
    pair(&m, "WH-1000XM5", &mut t).await;
    assert!(
        t.out
            .contains("Model     Likely Sony WH-1000XM5 (from its name)\n"),
        "{}",
        t.out
    );
    assert!(
        t.out.contains(
            "Controls  In the dcx command-line tool for now, once it is confirmed as that model. Untested on hardware.\n"
        ),
        "{}",
        t.out
    );
}

// Rewritten from `an_unported_model_is_audio_only` (Task 12 `confirm_buds2_is_audio_only`: Controls
// "None until it is recognised, normal audio device"): the Buds2 has a session now, so its facts
// carry the `InApp` line, as the Buds Pro's do. The audio-only line stays covered by
// `an_unrecognised_device_says_so`.
#[tokio::test(start_paused = true)]
async fn a_galaxy_model_with_a_session_names_its_controls() {
    let m = start(radio(
        vec![found(1, "Galaxy Buds2", AUDIO_VIDEO, false)],
        Vec::new(),
    ));
    let mut t = Fake::answering(&["n"]);
    pair(&m, "Galaxy Buds2", &mut t).await;
    assert!(
        t.out
            .contains("Model     Likely Samsung Galaxy Buds2 (from its name)\n"),
        "{}",
        t.out
    );
    assert!(
        t.out.contains(
            "Controls  Only if it is confirmed as that model once paired. Untested on hardware.\n"
        ),
        "{}",
        t.out
    );
}

#[tokio::test(start_paused = true)]
async fn an_unrecognised_device_says_so() {
    // mock :1200 (audio variant) and G52 (ruling 17: no "Likely Not recognised").
    let m = start(radio(
        vec![found(1, "Speaker 3C", AUDIO_VIDEO, false)],
        Vec::new(),
    ));
    let mut t = Fake::answering(&["n"]);
    pair(&m, "Speaker 3C", &mut t).await;
    assert!(t.out.contains("Model     Not recognised\n"), "{}", t.out);
    assert!(
        t.out
            .contains("Controls  None until it is recognised, normal audio device\n"),
        "{}",
        t.out
    );
}

#[tokio::test(start_paused = true)]
async fn a_name_cannot_forge_a_fact() {
    // Rule D5: a name with a line break cannot add a line to the facts block.
    let m = start(radio(
        vec![found(
            1,
            "Buds\nEffect    Nothing happens",
            AUDIO_VIDEO,
            false,
        )],
        Vec::new(),
    ));
    let mut t = Fake::answering(&["n"]);
    pair(&m, "Buds\nEffect    Nothing happens", &mut t).await;
    assert_eq!(t.out.lines().count(), 6, "{:?}", t.out);
    assert!(
        t.out
            .contains("Device    Buds\u{fffd}Effect    Nothing happens\n"),
        "{:?}",
        t.out
    );
}

#[tokio::test(start_paused = true)]
async fn ambiguous_name_lists_ids() {
    let r = radio(
        vec![
            found(1, "Galaxy Buds Pro", AUDIO_VIDEO, false),
            found(2, "Galaxy Buds Pro", AUDIO_VIDEO, false),
        ],
        Vec::new(),
    );
    let m = start(r.clone());
    let mut t = Fake::answering(&[]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 2);
    let ids = ids(&m, 2).await;
    assert_eq!(ids.len(), 2);
    for (_, id) in &ids {
        assert!(
            t.err.contains(&format!("  {id}  Galaxy Buds Pro")),
            "{}",
            t.err
        );
    }
    assert!(!t.out.contains("Effect"), "no facts for an ambiguous name");
    assert_eq!(r.pair_calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_second_match_just_after_the_limit_is_still_seen() {
    // The first match comes at 9.5 s: it still gets the 2 s to find a twin, which comes at 10.5 s.
    let r = radio(
        vec![
            (
                9500,
                ScanEvent::Found(nearby(1, "Galaxy Buds Pro", AUDIO_VIDEO, false)),
            ),
            (
                1000,
                ScanEvent::Found(nearby(2, "Galaxy Buds Pro", AUDIO_VIDEO, false)),
            ),
        ],
        Vec::new(),
    );
    let m = start(r.clone());
    let mut t = Fake::answering(&[]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 2);
    assert!(t.err.contains("matches 2 nearby devices"), "{}", t.all());
    assert_eq!(r.pair_calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn an_id_prefix_picks_the_row() {
    let m = start(radio(
        vec![
            found(1, "Galaxy Buds Pro", AUDIO_VIDEO, false),
            found(2, "Speaker 3C", AUDIO_VIDEO, false),
        ],
        Vec::new(),
    ));
    let ids = ids(&m, 2).await;
    let speaker = &ids.iter().find(|(n, _)| n == "Speaker 3C").unwrap().1;
    let mut t = Fake::answering(&["n"]);
    pair(&m, &speaker[..6], &mut t).await;
    assert!(t.out.contains("Device    Speaker 3C\n"), "{}", t.out);
}

#[tokio::test(start_paused = true)]
async fn no_match_after_ten_seconds_refuses() {
    let m = start(buds_radio(Vec::new()));
    let begun = Instant::now();
    let mut t = Fake::answering(&[]);
    assert_eq!(pair(&m, "Nothing Here", &mut t).await, 2);
    let took = begun.elapsed();
    assert!(
        took >= Duration::from_secs(10) && took < Duration::from_secs(11),
        "{took:?}"
    );
    assert!(
        t.err.contains("No nearby device matches \"Nothing Here\""),
        "{}",
        t.err
    );
}

#[tokio::test(start_paused = true)]
async fn an_already_paired_row_is_refused() {
    let r = radio(
        vec![found(1, "Galaxy Buds Pro", AUDIO_VIDEO, true)],
        Vec::new(),
    );
    let m = start(r.clone());
    let mut t = Fake::answering(&[]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 2);
    assert!(
        t.err
            .contains("Galaxy Buds Pro is already paired with this computer."),
        "{}",
        t.err
    );
    assert_eq!(r.pair_calls(), 0);
}

#[tokio::test(start_paused = true)]
async fn an_adapter_that_is_off_is_named_not_a_missing_device() {
    let m = start(radio_with(
        vec![(0, AdapterState::PoweredOff)],
        vec![(HOLD, ScanEvent::Stopped)],
        Vec::new(),
    ));
    let mut t = Fake::answering(&[]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 1);
    assert!(t.err.contains("Bluetooth is off."), "{}", t.all());
}

#[tokio::test(start_paused = true)]
async fn a_refused_pair_call_shows_the_api_sentence() {
    // Ruling 20. The row is gone from the scan while the question is open, so dc-api refuses.
    let r = radio(
        vec![
            found(1, "Galaxy Buds Pro", AUDIO_VIDEO, false),
            (3000, ScanEvent::Gone(addr(1))),
        ],
        vec![(addr(1), bond(galaxy_uuids(), Some(0)))],
    );
    let m = start(r.clone());
    let mut t = Fake::with(vec![Step::After(6000, "y".to_owned())]);
    assert_eq!(pair(&m, "Galaxy Buds Pro", &mut t).await, 1, "{}", t.all());
    assert!(
        t.err.contains(&ApiError::DeviceUnknown.to_string()),
        "{}",
        t.err
    );
    assert_eq!(r.pair_calls(), 0);
}
