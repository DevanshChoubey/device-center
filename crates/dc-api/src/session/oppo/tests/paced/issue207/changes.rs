//! Changes of earbuds that are only known by name (docs/oppo-id-audit.md, "Earbuds that never name their
//! model", the row "By name").
//!
//! provenance: the frames are those of the parent module; the values the reads have after a change are ours,
//! laid out as its answers are. What goes out is compared with what earbuds that named the model are
//! sent for the same change, never with a copy of our own output.

use dc_protocol::oppo::gestures::{Gesture, GestureAction, Side};
use dc_protocol::oppo::guard::CAPS_NOT_READ;

use super::*;
use crate::oppo::{FindAction, recognised_by_name, switch_refusal};

const TRANSPARENCY: OppoSetting = OppoSetting::NoiseControl(NoiseMode::Transparency);

async fn change(h: &Paced, setting: OppoSetting) -> Result<WriteOutcome, ApiError> {
    let (tx, rx) = oneshot::channel();
    h.commands
        .send(SessionCommand::Set(Setting::Oppo(setting), tx))
        .await
        .unwrap();
    rx.await.unwrap()
}

/// The changes (`04xx`) that went out.
fn changes_sent(h: &Paced) -> Vec<Written> {
    h.requests()
        .into_iter()
        .filter(|w| w.command & 0xFF00 == 0x0400)
        .collect()
}

/// Earbuds that never name their model, with an answer to the handshake that lists every change.
fn listed() -> Buds {
    let mut buds = Buds::trace();
    buds.bitmap = Some(BITMAP_ALONE.to_vec());
    buds
}

/// The same earbuds, with the product id answered.
fn naming(buds: &Buds) -> Buds {
    let mut buds = buds.clone();
    buds.unanswered.retain(|c| *c != 0x0103);
    buds
}

/// The switches as [`switches`] has them, but `id` off.
fn switched_off(id: u8) -> Vec<u8> {
    let pairs: Vec<(u8, u8)> = NORD4_IDS.iter().map(|i| (*i, u8::from(*i != id))).collect();
    feature_reply(&pairs)
}

#[tokio::test(start_paused = true)]
async fn what_the_earbuds_reported_is_changed_as_on_earbuds_that_named_the_model() {
    let mut table = SYNTHETIC_TABLE;
    for entry in &mut table {
        if entry[..3] == [0x01, 0x01, 0x02] {
            entry[3] = 0x01;
        }
    }
    let cases = [
        (TRANSPARENCY, 0x010C, vec![0x00, 1, 1, 0x00, 0x01]),
        // Bass is 2 on the Nord Buds 4 (docs/oppo-id-audit.md)
        (
            OppoSetting::EqPreset(OppoEqPreset::Bass),
            0x010F,
            vec![0x00, 0x02],
        ),
        (
            OppoSetting::Switch(Feature::InEarDetection, false),
            0x010D,
            switched_off(0x04),
        ),
        (
            OppoSetting::Switch(Feature::SpatialAudio, false),
            0x010D,
            switched_off(0x1B),
        ),
        (
            OppoSetting::Switch(Feature::DualConnection, false),
            0x010D,
            switched_off(0x11),
        ),
        (
            OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, GestureAction::PlayPause),
            0x0108,
            gesture_reply(&table),
        ),
    ];
    for (setting, read, after) in cases {
        let mut buds = listed();
        buds.after_write = Some((read, after));
        let mut sent = Vec::new();
        for named in [false, true] {
            let h = paced(
                if named { naming(&buds) } else { buds.clone() },
                NORD4,
                None,
            );
            h.at(10_000).await;
            assert_eq!(recognised_by_name(&h.snapshot()).is_some(), !named);
            assert_eq!(
                change(&h, setting).await,
                Ok(WriteOutcome::Confirmed),
                "{setting:?}, named: {named}"
            );
            let writes: Vec<(u16, Vec<u8>)> = changes_sent(&h)
                .into_iter()
                .map(|w| (w.command, w.payload))
                .collect();
            assert_eq!(writes.len(), 1, "{setting:?}: sent once: {writes:?}");
            sent.push(writes);
        }
        assert_eq!(sent[0], sent[1], "{setting:?}");
    }
}

// Not confirmed is said so, and nothing is sent twice: no rule of a write is softer by name.
#[tokio::test(start_paused = true)]
async fn a_change_nobody_confirms_is_not_shown_as_done() {
    let h = paced(Buds::trace(), NORD4, None);
    h.at(10_000).await;
    assert_eq!(
        change(&h, TRANSPARENCY).await,
        Ok(WriteOutcome::NotConfirmed)
    );
    assert_eq!(changes_sent(&h).len(), 1);
    values_read(h.snapshot().oppo.as_ref().unwrap());
}

// What the earbuds did not report, or reported as something the model does not have, stays off.
#[tokio::test(start_paused = true)]
async fn what_was_not_read_is_not_changed() {
    let mut buds = listed();
    buds.reads.retain(|(c, _)| !matches!(c, 0x010C | 0x010F));
    // `01`: no mode of the Nord Buds 4 is reported so (docs/oppo-id-audit.md)
    buds.reads.push((0x010C, vec![0x00, 1, 1, 0x01]));
    buds.unanswered.push(0x010D);
    let h = paced(buds, NORD4, None);
    h.at(20_000).await;
    let unread = |feature| Err(ApiError::StateUnknown { feature });
    for (setting, feature) in [
        (TRANSPARENCY, "noise control"),
        (OppoSetting::EqPreset(OppoEqPreset::Bass), "equalizer"),
        (
            OppoSetting::Switch(Feature::InEarDetection, false),
            Feature::InEarDetection.name(),
        ),
    ] {
        assert_eq!(change(&h, setting).await, unread(feature), "{setting:?}");
    }
    assert_eq!(changes_sent(&h), []);
}

// What a person has to send us: the report as it came, until one can be read.
#[tokio::test(start_paused = true)]
async fn a_noise_report_that_cannot_be_read_is_kept_as_bytes() {
    let unread = |h: &Paced| h.snapshot().oppo.unwrap().noise_unread;
    for payload in [
        vec![0x00, 1, 1, 0x01],
        // two bytes, which a number alone would not tell from one
        vec![0x00, 1, 1, 0x00, 0x02],
        // another action, and a report with nothing in it
        vec![0x00, 1, 2, 0x08],
        vec![0x00, 1],
    ] {
        let mut buds = listed();
        buds.reads.retain(|(c, _)| *c != 0x010C);
        buds.reads.push((0x010C, payload.clone()));
        buds.pushes.extend([
            (12_000, raw(0x0204, 0x05, &[0x03, 0x01, 0x01, 0x04])),
            (14_000, raw(0x0204, 0x06, &[0x03, 0x01, 0x01, 0x10])),
        ]);
        let h = paced(buds, NORD4, None);
        h.at(10_000).await;
        assert!(h.snapshot().oppo.unwrap().noise_control.value().is_none());
        assert_eq!(unread(&h), payload);
        h.at(12_100).await;
        assert_eq!(unread(&h), [0x03, 0x01, 0x01, 0x04]);
        h.at(14_100).await;
        assert!(h.snapshot().oppo.unwrap().noise_control.value().is_some());
        assert_eq!(unread(&h), Vec::<u8>::new());
    }
}

// The guard is that of the model: what it only reads, and what waits for a bitmap that never came.
#[tokio::test(start_paused = true)]
async fn what_the_model_or_the_link_does_not_allow_stays_off() {
    let h = paced(Buds::trace(), NORD4, None);
    h.at(10_000).await;
    let refused = |r: Result<WriteOutcome, ApiError>| match r {
        Err(ApiError::NotSupported { reason }) => reason,
        other => panic!("{other:?}"),
    };
    let bass = change(&h, OppoSetting::Switch(Feature::DynamicBass, false)).await;
    assert_ne!(refused(bass), CAPS_NOT_READ, "read only on this model");
    let dual = change(&h, OppoSetting::Switch(Feature::DualConnection, false)).await;
    assert_eq!(refused(dual), CAPS_NOT_READ);
    // It has no reading, so nothing shows that these earbuds have it.
    for action in [FindAction::Start, FindAction::Stop] {
        let find = change(&h, OppoSetting::Find(action)).await;
        assert!(refused(find).contains("which model they are"), "{action:?}");
    }
    assert_eq!(changes_sent(&h), []);
}

// The switches that wait for the bitmap say what this link's says, by name too.
#[tokio::test(start_paused = true)]
async fn the_link_says_which_switches_can_be_changed() {
    for (buds, open) in [(listed(), true), (Buds::trace(), false)] {
        let h = paced(buds, NORD4, None);
        h.at(10_000).await;
        let s = h.snapshot();
        let model = recognised_by_name(&s).unwrap();
        let refusal = switch_refusal(&s, model, Feature::DualConnection);
        assert_eq!(refusal.is_none(), open, "{refusal:?}");
    }
}

// Models no owner has confirmed are read by name and never changed, as before.
#[tokio::test(start_paused = true)]
async fn a_model_no_owner_has_confirmed_is_only_read() {
    let h = paced(listed(), "OnePlus Buds Ace 3", None);
    h.at(60_000).await;
    let s = h.snapshot();
    assert!(recognised_by_name(&s).unwrap().is_unconfirmed());
    assert!(s.oppo.as_ref().unwrap().noise_control.value().is_some());
    assert_eq!(
        change(&h, TRANSPARENCY).await,
        Err(ApiError::StateUnknown { feature: "model" })
    );
    assert_eq!(changes_sent(&h), []);
}

// An action the model does not offer says that the table may not be the one we know.
#[tokio::test(start_paused = true)]
async fn a_gesture_with_an_action_of_no_known_kind_is_not_changed_by_name() {
    let mut table = SYNTHETIC_TABLE;
    for entry in &mut table {
        if entry[..3] == [0x01, 0x01, 0x02] {
            entry[3] = 0x0D;
        }
    }
    let mut buds = listed();
    buds.reads.retain(|(c, _)| *c != 0x0108);
    buds.reads.push((0x0108, gesture_reply(&table)));
    let h = paced(buds, NORD4, None);
    h.at(10_000).await;
    let left = OppoSetting::Gesture(Side::Left, Gesture::DoubleTap, GestureAction::PlayPause);
    assert!(matches!(
        change(&h, left).await,
        Err(ApiError::NotSupported { .. })
    ));
    assert_eq!(changes_sent(&h), []);
}

/// Earbuds whose sound preset is never answered, so the first read goes on for 5 s and a change
/// asked for meanwhile waits; their product id comes 3 s after it was asked for.
fn slow(product: [u8; 3]) -> Buds {
    let mut buds = listed();
    buds.unanswered = vec![0x012F, 0x010F];
    buds.product = product;
    buds.product_delay = 3000;
    buds.after_write = Some((0x010C, vec![0x00, 1, 1, 0x00, 0x01]));
    buds
}

#[tokio::test(start_paused = true)]
async fn a_change_that_waited_is_not_sent_to_another_model() {
    for (product, same) in [
        (AIR7_PID, false),
        ([0x14, 0x99, 0x99], false),
        (NORD4_PID, true),
    ] {
        let h = paced(slow(product), NORD4, None);
        h.at(2900).await;
        assert!(recognised_by_name(&h.snapshot()).is_some());
        let outcome = change(&h, TRANSPARENCY).await;
        assert_eq!(recognised_by_name(&h.snapshot()), None);
        if same {
            assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
        } else {
            assert!(
                matches!(outcome, Err(ApiError::NotSupported { .. })),
                "{outcome:?}"
            );
            h.at(60_000).await;
            assert_eq!(changes_sent(&h), []);
        }
    }
}

// The change is out and the earbuds say that they are another model: it is not confirmed by that model's
// readings, and not sent again.
#[tokio::test(start_paused = true)]
async fn a_change_on_its_way_is_not_confirmed_by_another_model() {
    let mut buds = listed();
    buds.unanswered = vec![0x012F, 0x0404];
    buds.product = AIR7_PID;
    buds.product_delay = 10_500;
    let h = paced(buds, NORD4, None);
    h.at(10_000).await;
    assert!(recognised_by_name(&h.snapshot()).is_some());
    let outcome = change(&h, TRANSPARENCY).await;
    assert_eq!(model(&h.snapshot()).map(|m| m.name), Some("Buds Air 7"));
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    h.at(60_000).await;
    assert_eq!(changes_sent(&h).len(), 1);
}

// Values of an earlier link are no answer of this one.
#[tokio::test(start_paused = true)]
async fn a_value_of_an_earlier_link_lets_nothing_out() {
    let mut buds = Buds::trace();
    buds.drop_at = Some(12_000);
    let h = paced(buds, NORD4, None);
    h.at(11_000).await;
    read_by_name(&h.snapshot());
    h.at(12_100).await;
    let mut next = Buds::trace();
    next.unanswered.push(0x010C);
    let h = paced(next, NORD4, Some(h.snapshot()));
    h.at(20_000).await;
    assert_eq!(
        change(&h, TRANSPARENCY).await,
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    assert_eq!(changes_sent(&h), []);
}

// Both arrive in the same moment, in either order: what goes out is a change of the model it was asked
// for, never the other model's bytes for the same words.
#[tokio::test(start_paused = true)]
async fn a_change_asked_for_as_the_other_model_is_named_never_takes_its_bytes() {
    let transparency = |id| {
        let model = dc_protocol::oppo::models::model_by_product_id(id).unwrap();
        model.noise_of(NoiseMode::Transparency).unwrap().set
    };
    let (ours, other) = (transparency(0x06_7014), transparency(0x06_4812));
    assert_ne!(ours, other);
    let mut refused = 0;
    for _ in 0..40 {
        let mut buds = listed();
        buds.unanswered = vec![0x012F];
        buds.product = AIR7_PID;
        buds.product_delay = 10_000;
        let h = paced(buds, NORD4, None);
        h.at(5000).await;
        let asked = h
            .requests()
            .iter()
            .find(|w| w.command == 0x0103)
            .unwrap()
            .at;
        h.at(asked + 10_000).await;
        let outcome = change(&h, TRANSPARENCY).await;
        refused += usize::from(outcome.is_err());
        for write in changes_sent(&h) {
            assert!(write.payload.ends_with(ours), "{write:?}");
        }
    }
    assert!(refused > 0, "no run had the model first");
}
