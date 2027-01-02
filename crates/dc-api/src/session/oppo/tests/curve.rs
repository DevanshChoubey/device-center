//! A change of a saved curve (`0418` action 2): the list before, the curve kept on disk, one frame,
//! the list after. Every reply is synthetic, laid out from `docs/oppo-id-audit.md` ("Custom
//! equalizer"); the change's layout is PairFree `docs/oneplus/PROTOCOL.md` L147 (67877f47).

use std::path::Path;

use super::nord3::{AIR7_PRO_BITMAP, nord3_with};
use super::*;
use crate::oppo::{
    CUSTOM_EQ_BANDS_NOT_KNOWN, CUSTOM_EQ_CHANGED, CUSTOM_EQ_NAME_LONG, CUSTOM_EQ_NONE_SAVED,
    CUSTOM_EQ_NOT_SAVED_HERE, CUSTOM_EQ_NOTHING_BACK, CUSTOM_EQ_SAME_NUMBER, CustomCurve,
    OppoSetting,
};
use crate::saved_curves::{Curve, Curves};

const BANDS: [u16; 6] = [62, 250, 1000, 4000, 8000, 16000];
const OLD: [i8; 6] = [-6, -1, 0, 1, 2, 6];
const NEW: [i8; 6] = [0, 1, 2, 3, -2, -3];

/// A preset of a list: id, selected, gains. Range -6 to 6, name "C".
fn preset(id: u8, selected: bool, gains: [i8; 6]) -> Vec<u8> {
    let mut out = vec![u8::from(selected), 0xFA, 0x06, id, 0x01, b'C', 0x06];
    for (hz, gain) in BANDS.iter().zip(gains) {
        out.extend(hz.to_le_bytes());
        out.push(gain.to_ne_bytes()[0]);
    }
    out
}

fn list(presets: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0x00, u8::try_from(presets.len()).unwrap()];
    for p in presets {
        out.extend_from_slice(p);
    }
    out
}

/// The change of preset 4 to [`NEW`], typed out.
const CHANGE: [u8; 25] = [
    0x02, 0xFA, 0x06, 0x04, 0x01, b'C', 0x06, 0x3E, 0x00, 0x00, 0xFA, 0x00, 0x01, 0xE8, 0x03, 0x02,
    0xA0, 0x0F, 0x03, 0x40, 0x1F, 0xFE, 0x80, 0x3E, 0xFD,
];

fn listed(presets: &[Vec<u8>]) -> Script {
    let mut script = nord3_with(&AIR7_PRO_BITMAP);
    script.reply(0x0122, &list(presets));
    script
}

fn before() -> Vec<Vec<u8>> {
    vec![preset(4, false, OLD), preset(5, true, OLD)]
}

fn at(command: u16, payload: &[u8], reply: &[u8], at: u64) -> Step {
    let mut s = step(command, payload, reply);
    s.at = Some(at);
    s
}

/// The script of a change that is sent: the list, the frame, the list again, the preset in use.
fn sent(after: &[Vec<u8>]) -> Script {
    listed(&before())
        .push_step(at(0x0122, &[], &list(&before()), 1000))
        .push_step(step(0x0418, &CHANGE, &[0x00]))
        .push_step(step(0x0122, &[], &list(after)))
}

fn change() -> Setting {
    Setting::Oppo(OppoSetting::CustomEq(CustomCurve::new(4, &NEW).unwrap()))
}

async fn write(
    script: &Script,
    curves: Curves,
) -> (Harness, Result<WriteOutcome, ApiError>, DeviceSnapshot) {
    let mut h = start_keeping(&script.text(), None, curves).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(change()).await.await.unwrap();
    let s = h.state.borrow().clone();
    (h, outcome, s)
}

fn kept_in(dir: &Path) -> Curves {
    let curves = Curves::default();
    curves.keep_in(dir);
    curves
}

/// The old copy kept in `dir` for preset 4, named "C", while the earbuds hold `gains`.
fn kept(dir: &Path, gains: [i8; 6]) -> Option<Vec<i8>> {
    let now = Curve {
        slot: 4,
        name: "C",
        mark: gains.iter().map(|g| g.to_ne_bytes()[0]).collect(),
    };
    let old = kept_in(dir).before(DeviceId::from_bytes(ID), &now)?;
    Some(old.iter().map(|b| i8::from_ne_bytes([*b])).collect())
}

fn gains(s: &DeviceSnapshot, id: u8) -> Vec<i8> {
    let list = s.oppo.as_ref().unwrap().custom_eq.value().unwrap();
    let preset = list.iter().find(|p| p.id == id).unwrap();
    preset.bands.iter().map(|b| b.gain).collect()
}

#[tokio::test(start_paused = true)]
async fn a_curve_is_kept_sent_once_and_confirmed_by_the_list() {
    let dir = tempfile::tempdir().unwrap();
    // The change selects the curve it saves.
    let after = [preset(4, true, NEW), preset(5, false, OLD)];
    // The preset in use changed, so the bass is read again.
    let script = sent(&after)
        .push_step(step(0x010F, &[], &[0x00, 0x04]))
        .push_step(step(0x0124, &[], &BASS_ONE));
    let (h, outcome, s) = write(&script, kept_in(dir.path())).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(gains(&s, 4), NEW);
    let old = CustomCurve::new(4, &OLD).unwrap();
    assert_eq!(s.oppo.as_ref().unwrap().custom_before, [old]);
    assert_eq!(kept(dir.path(), NEW), Some(OLD.to_vec()));
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The wanted curve is there, but another one changed with it: not confirmed, and nothing is sent
// again.
#[tokio::test(start_paused = true)]
async fn a_change_that_touched_another_curve_is_not_confirmed() {
    let dir = tempfile::tempdir().unwrap();
    let after = [preset(4, true, NEW), preset(5, false, NEW)];
    let mut script = sent(&after);
    for time in [2030, 3040, 4050, 5060] {
        script = script.push_step(at(0x0122, &[], &list(&after), time));
    }
    let script = script
        .push_step(at(0x010F, &[], &[0x00, 0x04], 6070))
        .push_step(step(0x0124, &[], &BASS_ONE));
    let (h, outcome, _) = write(&script, kept_in(dir.path())).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    // One change frame in all: a second would not be in the script.
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_while_the_old_curve_cannot_be_saved() {
    let script = listed(&before()).push_step(at(0x0122, &[], &list(&before()), 1000));
    let (h, outcome, _) = write(&script, Curves::default()).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: CUSTOM_EQ_NOT_SAVED_HERE
        })
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn earbuds_with_no_saved_curve_are_sent_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let script = listed(&[]);
    let (h, outcome, _) = write(&script, kept_in(dir.path())).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: CUSTOM_EQ_NONE_SAVED
        })
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The curve was edited in the maker's app since this app last wrote it: what the earbuds hold now is kept before it is
// written over, and that is what can be put back.
#[tokio::test(start_paused = true)]
async fn a_curve_changed_elsewhere_becomes_the_old_copy() {
    let foreign = [4, 4, 4, 4, 4, 4];
    let dir = tempfile::tempdir().unwrap();
    // This app once took [1; 6] to [2; 6]; the earbuds now list OLD, which is neither.
    let now = Curve {
        slot: 4,
        name: "C",
        mark: vec![1; 6],
    };
    kept_in(dir.path())
        .keep(DeviceId::from_bytes(ID), &now, &[1; 6], &[2; 6])
        .unwrap();
    assert_eq!(
        kept(dir.path(), foreign),
        None,
        "a foreign curve gets no offer"
    );
    let after = [preset(4, true, NEW), preset(5, false, OLD)];
    let script = sent(&after)
        .push_step(step(0x010F, &[], &[0x00, 0x04]))
        .push_step(step(0x0124, &[], &BASS_ONE));
    let (_h, outcome, s) = write(&script, kept_in(dir.path())).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    let old = CustomCurve::new(4, &OLD).unwrap();
    assert_eq!(s.oppo.as_ref().unwrap().custom_before, [old]);
    assert_eq!(kept(dir.path(), NEW), Some(OLD.to_vec()));
}

// The list read right before has other gains than the one shown: nothing is sent.
#[tokio::test(start_paused = true)]
async fn a_curve_that_changed_since_it_was_shown_is_not_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let changed = [preset(4, false, NEW), preset(5, true, OLD)];
    let script = listed(&before()).push_step(at(0x0122, &[], &list(&changed), 1000));
    let (h, outcome, _) = write(&script, kept_in(dir.path())).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: CUSTOM_EQ_CHANGED
        })
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A put back asked for after the curve was renamed, or remade, in the maker's app: nothing is kept for it as it is, so
// nothing is sent.
#[tokio::test(start_paused = true)]
async fn a_put_back_goes_only_onto_the_curve_it_was_kept_from() {
    let dir = tempfile::tempdir().unwrap();
    // Kept from a curve named "B" under number 4; the earbuds' curve 4 is named "C".
    let other = Curve {
        slot: 4,
        name: "B",
        mark: vec![1; 6],
    };
    let old: Vec<u8> = NEW.iter().map(|g| g.to_ne_bytes()[0]).collect();
    kept_in(dir.path())
        .keep(DeviceId::from_bytes(ID), &other, &old, &[1; 6])
        .unwrap();
    let script = listed(&before()).push_step(at(0x0122, &[], &list(&before()), 1000));
    let mut h = start_keeping(&script.text(), None, kept_in(dir.path())).await;
    h.init_done().await;
    h.at(1000).await;
    let back = CustomCurve::new(4, &NEW).unwrap().put_back();
    let outcome = h.set(Setting::Oppo(OppoSetting::CustomEq(back))).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: CUSTOM_EQ_NOTHING_BACK
        })
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Two curves under one number: a change could reach the other, so none of the list is changed.
#[tokio::test(start_paused = true)]
async fn two_curves_with_one_number_are_only_shown() {
    let dir = tempfile::tempdir().unwrap();
    for number in [4, 5] {
        let twice = [
            preset(4, false, OLD),
            preset(number, false, NEW),
            preset(5, true, OLD),
        ];
        let (h, outcome, _) = write(&listed(&twice), kept_in(dir.path())).await;
        assert_eq!(
            outcome,
            Err(ApiError::NotSupported {
                reason: CUSTOM_EQ_SAME_NUMBER
            })
        );
        h.at(9000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn a_name_that_leaves_no_room_for_the_curve_says_so() {
    let mut long = vec![0x00, 0xFA, 0x06, 0x04, 230];
    long.extend([b'n'; 230]);
    long.push(6);
    for hz in BANDS {
        long.extend(hz.to_le_bytes());
        long.push(0);
    }
    let dir = tempfile::tempdir().unwrap();
    let (h, outcome, _) = write(&listed(&[long]), kept_in(dir.path())).await;
    assert_eq!(
        outcome,
        Err(ApiError::NotSupported {
            reason: CUSTOM_EQ_NAME_LONG
        })
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The list read right before differs from the one shown: the curve to change is gone.
#[tokio::test(start_paused = true)]
async fn a_curve_that_is_gone_before_the_change_is_not_sent() {
    let dir = tempfile::tempdir().unwrap();
    let script = listed(&before()).push_step(at(0x0122, &[], &list(&[preset(5, true, OLD)]), 1000));
    let (h, outcome, _) = write(&script, kept_in(dir.path())).await;
    assert_eq!(
        outcome,
        Err(ApiError::InvalidValue {
            what: "custom equalizer preset"
        })
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_change_the_earbuds_refuse_says_so() {
    let dir = tempfile::tempdir().unwrap();
    // Refused, and the list is read again: it shows what the earbuds keep now.
    let now = [preset(4, false, NEW), preset(5, true, OLD)];
    let script = listed(&before())
        .push_step(at(0x0122, &[], &list(&before()), 1000))
        .push_step(step(0x0418, &CHANGE, &[0x01]))
        .push_step(step(0x0122, &[], &list(&now)));
    let (h, outcome, s) = write(&script, kept_in(dir.path())).await;
    assert!(
        matches!(outcome, Err(ApiError::Refused { .. })),
        "{outcome:?}"
    );
    assert_eq!(gains(&s, 4), NEW);
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_link_that_drops_after_the_frame_leaves_it_not_confirmed() {
    let dir = tempfile::tempdir().unwrap();
    let mut change_step = step(0x0418, &CHANGE, &[0x00]);
    change_step.reply = None;
    let script = listed(&before())
        .push_step(at(0x0122, &[], &list(&before()), 1000))
        .push_step(change_step);
    let mut h = start_keeping(&script.text(), Some(1500), kept_in(dir.path())).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(change()).await.await.unwrap();
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
}

// Six bands are what this model has: a list with two is only shown.
#[tokio::test(start_paused = true)]
async fn other_bands_than_the_model_s_are_not_sent() {
    let script = nord3_with(&AIR7_PRO_BITMAP);
    let curve = CustomCurve::new(4, &[0, 0]).unwrap();
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(OppoSetting::CustomEq(curve))).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: CUSTOM_EQ_BANDS_NOT_KNOWN
        })
    );
    h.at(9000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
