//! Earbuds that behave as the trace in device-center issue 207 shows, and worse.
//!
//! provenance: `derived-doc`: the frames of the trace in issue 207 of this repository (`OnePlus` Nord Buds 4,
//! macOS, Device Center 0.1.13; read 2026-12-23), byte for byte in [`PUSHED_BATTERY`],
//! [`TIME_REQUEST`], [`SUBSCRIBED`] and [`VERSION`]. The reporter removed one frame of the earbuds from it,
//! and nothing here says what that was. In the trace the handshake (`0100`) has no answer that is
//! shown, and the product id (`0103`) is asked twice and never answered. 0.1.13 asked for nothing
//! else, so what the earbuds say to the other reads is not in it: [`Buds::trace_only`] answers
//! none of them, and [`Buds::trace`] answers each when it is asked alone, as a client whose author has these
//! earbuds asks (akashlr92/NordBudsWidget `a40d341`; facts only). Those answers are the synthetic
//! ones of the parent module. The hostile variants are ours.

use dc_core::ReadError;
use dc_protocol::oppo::models::Feature;

use super::*;
use crate::Silence;
use crate::oppo::{model, recognised_by_name};

mod changes;

/// `0204 01`: left and right 0x46 (70%), case 0, "not reported".
const PUSHED_BATTERY: [u8; 17] = [
    0xaa, 0x0f, 0, 0, 0x04, 0x02, 0, 0x08, 0, 0x01, 0x03, 0x01, 0x46, 0x02, 0x46, 0x03, 0,
];
/// `0500`: the earbuds ask for the time.
const TIME_REQUEST: [u8; 14] = [0xaa, 0x0c, 0, 0, 0, 0x05, 0x02, 0x05, 0, 0, 0, 0, 0, 0];
/// The payload of `8205`.
const SUBSCRIBED: [u8; 8] = [0, 0x03, 0, 0, 0, 0, 0, 0];
/// The payload of `8105`: `00 03`, then `1,2,116,2,2,116,3,2,101`.
const VERSION: [u8; 25] = [
    0, 0x03, 0x31, 0x2c, 0x32, 0x2c, 0x31, 0x31, 0x36, 0x2c, 0x32, 0x2c, 0x32, 0x2c, 0x31, 0x31,
    0x36, 0x2c, 0x33, 0x2c, 0x32, 0x2c, 0x31, 0x30, 0x31,
];
/// The version as the phone's app joins it (`docs/oppo-id-audit.md`, "Owners' recordings").
const VERSION_TEXT: &str = "116.116.101";
const NAME_READS: [u16; 6] = [0x010D, 0x010C, 0x0106, 0x0105, 0x010F, 0x0108];

impl Buds {
    /// The trace, and an answer to every read that is asked alone.
    fn trace() -> Self {
        let mut buds = Self::nord4(&BITMAP_ALONE);
        buds.bitmap = None;
        buds.offered = None;
        buds.subscribed = SUBSCRIBED.to_vec();
        buds.reads.retain(|(c, _)| *c != 0x0105);
        buds.reads.push((0x0105, VERSION.to_vec()));
        buds.unanswered = vec![0x0103, 0x012F];
        buds.pushes = vec![(20, PUSHED_BATTERY.to_vec()), (30, TIME_REQUEST.to_vec())];
        buds
    }

    /// The trace and no other answer: the version and the subscription.
    fn trace_only() -> Self {
        let mut buds = Self::trace();
        buds.reads.retain(|(c, _)| *c == 0x0105);
        buds.hearing = false;
        buds
    }
}

fn count(h: &Paced, command: u16) -> usize {
    h.requests().iter().filter(|w| w.command == command).count()
}

/// The page by name: the readings are what the earbuds reported, the model is not named.
fn read_by_name(s: &DeviceSnapshot) {
    let o = s.oppo.as_ref().unwrap();
    assert_eq!(model(s), None, "the earbuds have not named a model");
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(recognised_by_name(s).map(|m| m.product_id), Some(0x06_7014));
    values_read(o);
    for part in [Part::Left, Part::Right] {
        assert!(matches!(part_battery(s, part), Reading::Value { .. }));
    }
    assert!(
        matches!(&s.firmware, Reading::Value { value, .. } if value == VERSION_TEXT),
        "{:?}",
        s.firmware
    );
}

fn values_read(o: &crate::oppo::OppoReadings) {
    assert!(
        matches!(&o.noise_control, Reading::Value { value, .. } if *value.shown() == NoiseMode::Off),
        "{:?}",
        o.noise_control
    );
    assert!(
        matches!(&o.eq_preset, Reading::Value { value, .. } if *value.shown() == OppoEqPreset::Vocal),
        "{:?}",
        o.eq_preset
    );
    for f in [
        Feature::InEarDetection,
        Feature::DualConnection,
        Feature::SpatialAudio,
        Feature::DynamicBass,
        Feature::HearingProfile,
    ] {
        let reading = o.switch(f);
        assert!(
            matches!(reading, Reading::Value { .. }),
            "{f:?}: {reading:?}"
        );
    }
}

async fn set(h: &Paced) -> Result<WriteOutcome, ApiError> {
    let (tx, rx) = oneshot::channel();
    let setting = Setting::Oppo(OppoSetting::NoiseControl(NoiseMode::Transparency));
    h.commands
        .send(SessionCommand::Set(setting, tx))
        .await
        .unwrap();
    rx.await.unwrap()
}

/// The model came: the page is that of any Nord Buds 4, with values, and a change goes through.
async fn becomes_normal(h: &Paced, at: u64) {
    h.at(at).await;
    let s = h.snapshot();
    assert_eq!(s.model, Some("Nord Buds 4"));
    assert_eq!(brand_of(&s), Some(Brand::OnePlus));
    assert_eq!(model(&s).map(|m| m.product_id), Some(0x06_7014));
    assert_eq!(recognised_by_name(&s), None);
    assert_eq!(s.oppo.as_ref().unwrap().by_name, None);
    values_read(s.oppo.as_ref().unwrap());
    assert_eq!(set(h).await, Ok(WriteOutcome::Confirmed));
}

#[tokio::test(start_paused = true)]
async fn the_earbuds_of_the_trace_end_in_a_page_by_name_that_changes_what_was_read() {
    let mut buds = Buds::trace();
    buds.after_write = Some((0x010C, vec![0x00, 1, 1, 0x00, 0x01]));
    let h = paced(buds, NORD4, None);
    h.at(10_000).await;
    let s = h.snapshot();
    read_by_name(&s);
    assert!(!s.awaiting_first_read);
    assert_eq!(count(&h, 0x012F), 0, "no list said that they take a batch");
    assert_eq!(set(&h).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(model(&h.snapshot()), None, "a change names no model");
    // their request for the time has its answer
    assert!(h.all_writes().iter().any(|w| w.command == 0x8500));
}

// Nothing but what the trace shows: battery and version. The rest says that nobody answered, and
// the questions end.
#[tokio::test(start_paused = true)]
async fn earbuds_that_answer_no_more_than_the_trace_shows_still_end() {
    let h = paced(Buds::trace_only(), NORD4, None);
    h.at(10_000).await;
    let s = h.snapshot();
    assert!(!s.awaiting_first_read);
    assert_eq!(recognised_by_name(&s).map(|m| m.name), Some("Nord Buds 4"));
    assert!(matches!(s.link, LinkState::Connected { .. }));
    for part in [Part::Left, Part::Right] {
        let Reading::Value { value, .. } = part_battery(&s, part) else {
            panic!("{part:?}: {s:?}");
        };
        assert_eq!(value.percent.get(), 70);
    }
    assert_eq!(
        part_battery(&s, Part::Case),
        &Reading::Error(ReadError::NotReported)
    );
    assert!(matches!(&s.firmware, Reading::Value { value, .. } if value == VERSION_TEXT));
    let o = s.oppo.as_ref().unwrap();
    assert_eq!(o.noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(o.eq_preset, Reading::Error(ReadError::NoReply));
    for f in [Feature::InEarDetection, Feature::HearingProfile] {
        assert_eq!(*o.switch(f), Reading::Error(ReadError::NoReply), "{f:?}");
    }
    // The model is asked for a few times, then no more.
    h.at(200_000).await;
    let asked = count(&h, 0x0103);
    assert!((3..=4).contains(&asked), "{asked}");
    h.at(1_000_000).await;
    assert_eq!(count(&h, 0x0103), asked);
}

// The list says that they take a batch and they do not answer it.
#[tokio::test(start_paused = true)]
async fn a_batch_nobody_answers_is_asked_again_one_by_one() {
    for named in [true, false] {
        let mut buds = Buds::trace();
        buds.bitmap = Some(BITMAP_BATCH.to_vec());
        if named {
            buds.unanswered = vec![0x012F];
        }
        let h = paced(buds, NORD4, None);
        h.at(10_000).await;
        assert_eq!(count(&h, 0x012F), 1);
        let s = h.snapshot();
        if named {
            values_read(s.oppo.as_ref().unwrap());
            assert_eq!(s.model, Some("Nord Buds 4"));
        } else {
            read_by_name(&s);
        }
        // with a pause between them
        let single: Vec<Written> = h
            .requests()
            .into_iter()
            .filter(|w| NAME_READS[..5].contains(&w.command) && w.payload != HEARING_QUERY)
            .collect();
        assert_eq!(single.len(), 5, "{single:?}");
        for pair in single.windows(2) {
            assert!(pair[1].at >= pair[0].at + 200, "{pair:?}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_model_answered_on_a_later_ask_makes_the_page_normal() {
    for unheard in 1..=3 {
        let mut buds = Buds::trace();
        buds.unanswered = vec![0x012F];
        buds.product_unheard = unheard;
        buds.after_write = Some((0x010C, vec![0x00, 1, 1, 0x00, 0x01]));
        let h = paced(buds, NORD4, None);
        becomes_normal(&h, 100_000).await;
    }
}

// Longer than any request is waited for.
#[tokio::test(start_paused = true)]
async fn a_model_answered_late_makes_the_page_normal() {
    for delay in [700, 3600, 7000, 12_000] {
        let mut buds = Buds::trace();
        buds.unanswered = vec![0x012F];
        buds.product_delay = delay;
        buds.after_write = Some((0x010C, vec![0x00, 1, 1, 0x00, 0x01]));
        let h = paced(buds, NORD4, None);
        becomes_normal(&h, 30_000).await;
    }
}

// The name said one model and the late answer another: nothing read as the first one's stays.
#[tokio::test(start_paused = true)]
async fn a_late_answer_that_is_another_model_reads_that_model() {
    let mut buds = Buds::trace();
    buds.unanswered = vec![0x012F];
    buds.product = AIR7_PID;
    buds.product_delay = 7000;
    let h = paced(buds, NORD4, None);
    h.at(6000).await;
    assert!(recognised_by_name(&h.snapshot()).is_some());
    h.at(40_000).await;
    let s = h.snapshot();
    assert_eq!(s.model, Some("Buds Air 7"));
    assert_eq!(recognised_by_name(&s), None);
    // 1 is Deep bass on the Air 7 and Vocal on the Nord Buds 4
    assert_ne!(
        s.oppo
            .as_ref()
            .unwrap()
            .eq_preset
            .value()
            .map(|v| *v.shown()),
        Some(OppoEqPreset::Vocal)
    );
    assert!(s.oppo.as_ref().unwrap().eq_preset.value().is_some());
}

#[tokio::test(start_paused = true)]
async fn answers_cut_over_packets_or_sharing_one_are_all_taken() {
    let mut cut = Buds::trace();
    cut.cut = Some(3);
    let mut glued = Buds::trace();
    // a noise report (Off, as the reads answer) and the battery in front of every reply
    glued.glued = [
        raw(0x0204, 0x07, &[0x03, 0x01, 0x01, 0x08]),
        PUSHED_BATTERY.to_vec(),
    ]
    .concat();
    for buds in [cut, glued] {
        let h = paced(buds, NORD4, None);
        h.at(10_000).await;
        read_by_name(&h.snapshot());
    }
}

// The link closes in the middle: what was read is dated, never current, and the next link reads all.
#[tokio::test(start_paused = true)]
async fn a_link_that_drops_in_the_middle_dates_its_values_and_the_next_reads_again() {
    let mut buds = Buds::trace();
    buds.drop_at = Some(1450);
    let h = paced(buds, NORD4, None);
    let end = timeout(Duration::from_secs(60), h.task)
        .await
        .unwrap()
        .unwrap();
    let s = h.state.borrow().clone();
    assert_eq!(s.link, LinkState::Lost { at: ms(1450) });
    let o = s.oppo.as_ref().unwrap();
    assert!(
        matches!(
            o.in_ear_detection,
            Reading::Value {
                freshness: Freshness::Stale { .. },
                ..
            }
        ),
        "{:?}",
        o.in_ear_detection
    );
    // the link worked: the schedule of the reconnects may start over
    assert!(end.initialised);
    let next = paced(Buds::trace(), NORD4, Some(s));
    next.at(10_000).await;
    read_by_name(&next.snapshot());
}

// A phone changes the noise mode while they are read, and later.
#[tokio::test(start_paused = true)]
async fn a_change_from_the_phone_shows_while_the_model_is_only_a_name() {
    let mut buds = Buds::trace();
    buds.pushes.extend([
        (1800, raw(0x0204, 0x05, &[0x03, 0x01, 0x01, 0x00, 0x01])),
        (12_000, raw(0x0204, 0x06, &[0x03, 0x01, 0x01, 0x10])),
    ]);
    let h = paced(buds, NORD4, None);
    h.at(2000).await;
    let noise = |h: &Paced| h.snapshot().oppo.unwrap().noise_control;
    assert_eq!(noise(&h), confirmed(NoiseMode::Transparency, live_at(1800)));
    h.at(12_001).await;
    let Reading::Value { value, freshness } = noise(&h) else {
        panic!("{:?}", noise(&h));
    };
    assert!(matches!(value.shown(), NoiseMode::NoiseCancelling { .. }));
    assert_eq!(freshness, live_at(12_000));
}

// The other report, on 0.1.14 (commit 55593ec7): the model and the version are answered, and no read.
#[tokio::test(start_paused = true)]
async fn a_named_model_that_answers_no_read_ends_with_no_reply_on_its_own_page() {
    let mut buds = Buds::trace_only();
    buds.unanswered = vec![0x012F];
    let h = paced(buds, NORD4, None);
    h.at(10_000).await;
    let s = h.snapshot();
    assert_eq!(s.model, Some("Nord Buds 4"));
    assert!(!s.awaiting_first_read);
    assert!(matches!(&s.firmware, Reading::Value { value, .. } if value == VERSION_TEXT));
    let o = s.oppo.as_ref().unwrap();
    assert_eq!(o.noise_control, Reading::Error(ReadError::NoReply));
    assert_eq!(o.eq_preset, Reading::Error(ReadError::NoReply));
    h.at(300_000).await;
    assert_eq!(count(&h, 0x0103), 1, "a named model is not asked for again");
}

// The owner gave them a name of their own: nothing says which model they are.
#[tokio::test(start_paused = true)]
async fn renamed_earbuds_that_never_name_their_model_say_so() {
    let h = paced(Buds::trace(), "Studio Cans", None);
    h.at(30_000).await;
    let s = h.snapshot();
    assert!(!s.awaiting_first_read);
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!((model(&s), recognised_by_name(&s)), (None, None));
    assert_eq!(
        s.oppo.as_ref().unwrap().noise_control,
        Reading::Error(ReadError::NoReply)
    );
    assert!(matches!(
        part_battery(&s, Part::Left),
        Reading::Value { .. }
    ));
    assert!(matches!(&s.firmware, Reading::Value { value, .. } if value == VERSION_TEXT));
}

// And one that names it on a later ask has its page.
#[tokio::test(start_paused = true)]
async fn renamed_earbuds_that_name_their_model_later_have_its_page() {
    let mut buds = Buds::trace();
    buds.unanswered = vec![0x012F];
    buds.product_unheard = 2;
    buds.after_write = Some((0x010C, vec![0x00, 1, 1, 0x00, 0x01]));
    let h = paced(buds, "Studio Cans", None);
    becomes_normal(&h, 100_000).await;
}

// A name two models have opens no page.
#[tokio::test(start_paused = true)]
async fn a_name_of_two_models_is_not_guessed() {
    let h = paced(Buds::trace(), "Realme Buds Wireless 3", None);
    h.at(30_000).await;
    let s = h.snapshot();
    assert_eq!((model(&s), recognised_by_name(&s)), (None, None));
}

// Another model of the table by its name: the same page, read by the lockstep session.
#[tokio::test(start_paused = true)]
async fn another_model_of_the_family_has_the_page_by_name_too() {
    let mut buds = Buds::trace();
    buds.reads.retain(|(c, _)| *c != 0x010C);
    // `10 00`, a level of the Buds 4 (derived-upstream: OnePlusBuds4.js, c7d169b)
    buds.reads.push((0x010C, vec![0x00, 1, 1, 0x10, 0x00]));
    // `00 01`, its Transparency (the same source)
    buds.after_write = Some((0x010C, vec![0x00, 1, 1, 0x00, 0x01]));
    let h = paced(buds, "OnePlus Buds 4", None);
    h.at(60_000).await;
    let s = h.snapshot();
    assert_eq!(model(&s), None);
    assert_eq!(recognised_by_name(&s).map(|m| m.name), Some("Buds 4"));
    let o = s.oppo.as_ref().unwrap();
    assert!(o.noise_control.value().is_some(), "{:?}", o.noise_control);
    assert!(o.in_ear_detection.value().is_some());
    assert_eq!(set(&h).await, Ok(WriteOutcome::Confirmed));
}

// A link that delivers nothing is ended, whatever the earbuds are called, and the next one says that
// they are not responding until a byte comes.
#[tokio::test(start_paused = true)]
async fn a_silent_link_is_ended_and_the_next_says_so_until_a_byte_comes() {
    for (name, ended_by) in [(NORD4, 8000), ("Studio Cans", 30_000)] {
        let mut mute = Buds::trace();
        mute.mute = true;
        mute.pushes = Vec::new();
        let h = paced(mute, name, None);
        timeout(Duration::from_millis(ended_by + 1), h.task)
            .await
            .expect(name)
            .unwrap();
        let s = h.state.borrow().clone();
        assert!(matches!(s.link, LinkState::Lost { .. }), "{name}");
        let mut alive = Buds::trace();
        alive.pushes = vec![(400, PUSHED_BATTERY.to_vec())];
        let h = paced(alive, name, Some(s));
        h.at(390).await;
        assert!(
            matches!(h.snapshot().silence, Silence::Silent { .. }),
            "{name}"
        );
        h.at(30_000).await;
        let s = h.snapshot();
        assert_eq!(s.silence, Silence::Answering, "{name}");
        assert!(matches!(s.link, LinkState::Connected { .. }), "{name}");
        if name == NORD4 {
            read_by_name(&s);
        }
    }
}

// The silence check of an idle link works for a model that is only a name.
#[tokio::test(start_paused = true)]
async fn earbuds_known_by_name_that_stop_answering_are_shown_so() {
    let mut buds = Buds::trace();
    // a frame now and then would hold the check off; there is none
    buds.deaf_from = Some(150_000);
    let h = paced(buds, NORD4, None);
    h.at(120_000).await;
    assert_eq!(h.snapshot().silence, Silence::Answering);
    h.at(290_000).await;
    assert!(matches!(h.snapshot().silence, Silence::Silent { .. }));
}
