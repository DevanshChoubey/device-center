//! The settings the device lists itself, against a small stand-in for the headphones that answers from a table.

// provenance: observed, the list and the answers of a real WF-1000XM5 (firmware 6.1.0) and a real LinkBuds Clip
// (firmware 2.0.3), mos9527/SonyHeadphonesClient 04fedecb, tests/WF-1000XM5-6.1.0 and tests/WF-LC900-2.0.3-listening, read
// 2026-12-28; derived-doc, the other messages: its ProtocolV2T1.hpp. Which functions stand together in a list is synthetic.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use dc_protocol::sony::frame::Decoder;
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};

use super::*;
use crate::Listed;
use crate::session::SessionCommand;
use crate::session::sony_v1::SessionEnd;

type Table = Arc<Mutex<BTreeMap<Vec<u8>, Vec<u8>>>>;

/// One frame, by hand from the framing algorithm of sonySocketBase.js, not by our encoder.
fn frame(kind: u8, seq: u8, payload: &[u8]) -> Vec<u8> {
    let mut body = vec![kind, seq, 0, 0, 0, u8::try_from(payload.len()).unwrap()];
    body.extend(payload);
    body.push(body.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b)));
    let mut out = vec![0x3E];
    for byte in body {
        match byte {
            0x3C..=0x3E => out.extend([0x3D, byte & 0xEF]),
            _ => out.push(byte),
        }
    }
    out.push(0x3C);
    out
}

struct Own {
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
    /// What the headphones answer to which question.
    answers: Table,
    /// Every command they got.
    got: Arc<Mutex<Vec<Vec<u8>>>>,
    /// The state as the device manager keeps it, from one connection to the next.
    kept: watch::Sender<DeviceSnapshot>,
    headphones: tokio::task::JoinHandle<()>,
    session: tokio::task::JoinHandle<SessionEnd>,
}

fn named(slot: u8, kind: u8, name: &str) -> Vec<u8> {
    let mut out = vec![0xD1, slot, kind, 0x01];
    for text in [name.to_owned(), format!("{name}_SUMMARY")] {
        out.push(u8::try_from(text.len()).unwrap());
        out.extend(text.as_bytes());
    }
    out
}

/// Headphones that list `t1` and give `answers`. A change (`x8`) of a value is kept, unless `stubborn`.
fn start(t1: &[u8], answers: &[(&[u8], Vec<u8>)], stubborn: bool) -> Own {
    let id = dc_core::DeviceId::from_bytes([1; 16]);
    let model = model("LinkBuds S");
    let snapshot = DeviceSnapshot::not_connected(id, None, Some(model.name), Some(model.class));
    let (state, _) = watch::channel(snapshot);
    connect(state, t1, answers, stubborn)
}

/// The same with the `state` of an earlier connection.
fn connect(
    state: watch::Sender<DeviceSnapshot>,
    t1: &[u8],
    answers: &[(&[u8], Vec<u8>)],
    stubborn: bool,
) -> Own {
    let mut table = BTreeMap::from([
        (
            vec![0x00, 0x00],
            vec![0x01, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            vec![0x04, 0x02],
            vec![0x05, 0x02, 0x05, 0x36, 0x2E, 0x31, 0x2E, 0x30],
        ),
    ]);
    let mut list = vec![0x07, 0x00, u8::try_from(t1.len()).unwrap()];
    list.extend(t1.iter().flat_map(|id| [*id, 0xFF]));
    table.insert(vec![0x06, 0x00], list);
    for (question, answer) in answers {
        table.insert(question.to_vec(), answer.clone());
    }
    let answers = Arc::new(Mutex::new(table));
    let got = Arc::new(Mutex::new(Vec::new()));
    let (to_session, rx) = mpsc::channel(64);
    let (tx, mut from_session) = mpsc::channel::<Vec<u8>>(64);
    let (table, log) = (Arc::clone(&answers), Arc::clone(&got));
    let headphones = tokio::spawn(async move {
        let mut decoder = Decoder::new();
        let mut seq = 0_u8;
        while let Some(bytes) = from_session.recv().await {
            for sent in decoder.push(&bytes) {
                let Ok(sent) = sent else { continue };
                let kind = match sent.kind {
                    MessageType::Command1 => 0x0C,
                    MessageType::Command2 => 0x0E,
                    MessageType::Ack | MessageType::Unknown(_) => continue,
                };
                let _ = to_session.send(frame(0x01, 1 ^ sent.seq, &[])).await;
                log.lock().unwrap().push(sent.payload.clone());
                let answer = {
                    let mut table = table.lock().unwrap();
                    let mut question = sent.payload.clone();
                    // A change is `x8`; the question for it is `x6` and the answer `x7`.
                    if question[0] & 0x0F == 0x08 && !stubborn {
                        let ask = vec![question[0] ^ 0x0E, question[1]];
                        question[0] ^= 0x0F;
                        table.insert(ask, question.clone());
                    }
                    // The second list is asked with the same bytes, as Command 2.
                    if kind == 0x0E && sent.payload == [0x06, 0x00] {
                        Some(vec![0x07, 0x00, 0x00])
                    } else {
                        table.get(&sent.payload).cloned()
                    }
                };
                if let Some(answer) = answer {
                    let _ = to_session.send(frame(kind, seq, &answer)).await;
                    seq ^= 1;
                }
            }
        }
    });
    let (kept, watch) = (state.clone(), state.subscribe());
    let (commands, rx_commands) = mpsc::channel(8);
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let session = tokio::spawn(run_sony_v2(
        Link { rx, tx },
        model("LinkBuds S"),
        clock,
        state,
        rx_commands,
    ));
    Own {
        state: watch,
        commands,
        answers,
        got,
        kept,
        headphones,
        session,
    }
}

impl Own {
    /// Long enough for every question without an answer (5 s each time).
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_secs(60)).await;
        self.got.lock().unwrap().clear();
    }

    fn value(&self, setting: Listed) -> Option<u8> {
        match self.state.borrow().listed.get(&setting) {
            Some(Reading::Value {
                value: WriteState::Confirmed(value),
                ..
            }) => Some(*value),
            _ => None,
        }
    }

    async fn set(&self, setting: Listed, value: u8) -> Result<WriteOutcome, ApiError> {
        let (reply, answer) = oneshot::channel();
        let command = SessionCommand::Set(Setting::Listed(setting, value), reply);
        self.commands.send(command).await.unwrap();
        answer.await.unwrap()
    }

    fn got(&self) -> Vec<Vec<u8>> {
        self.got.lock().unwrap().clone()
    }
}

fn earbuds(stubborn: bool) -> Own {
    start(
        &[0x12, 0x2C, 0xD1, 0xD2, 0xFF],
        &[
            (&[0xD0, 0xD1, 0x01], named(0xD1, 0, "SIDETONE_SETTING")),
            (&[0xD0, 0xD2, 0x01], named(0xD2, 0, "MULTIPOINT_SETTING")),
            (&[0xD6, 0xD1], vec![0xD7, 0xD1, 0x00, 0x01]),
            (&[0xD6, 0xD2], vec![0xD7, 0xD2, 0x00, 0x00]),
            (&[0x12, 0x02], vec![0x13, 0x02, 0x02]),
            (&[0xF6, 0x0F], vec![0xF7, 0x0F, 0x01]),
        ],
        stubborn,
    )
}

// `dcx` waits for this: without it a status could be printed before the names came.
#[tokio::test(start_paused = true)]
async fn the_state_says_while_a_setting_has_no_name_yet() {
    let own = earbuds(false);
    let mut watch = own.state.clone();
    let mut seen = Vec::new();
    while seen.len() < 2 {
        let state = tokio::time::timeout(Duration::from_secs(60), watch.changed());
        state.await.unwrap().unwrap();
        let s = watch.borrow_and_update();
        if s.listed_unnamed && seen.is_empty() {
            assert!(!s.listed.contains_key(&Listed::VoiceInCalls));
            seen.push(true);
        } else if !s.listed_unnamed && !seen.is_empty() {
            assert!(s.listed.contains_key(&Listed::VoiceInCalls));
            seen.push(false);
        }
    }
    assert_eq!(seen, [true, false]);
}

#[tokio::test(start_paused = true)]
async fn what_the_device_lists_is_read_and_only_that() {
    let own = earbuds(false);
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(own.value(Listed::Codec), Some(2));
    assert_eq!(own.value(Listed::VoiceInCalls), Some(0));
    assert_eq!(own.value(Listed::HeadGestures), Some(0));
    let state = own.state.borrow().clone();
    assert_eq!(
        state.listed.keys().copied().collect::<Vec<_>>(),
        [
            Listed::Codec,
            Listed::VoiceInCalls,
            Listed::HeadGestures,
            Listed::BatteryCare
        ]
    );
    // Listed, and never answered: no value is made up.
    assert_eq!(
        state.listed[&Listed::BatteryCare],
        Reading::Error(ReadError::NoReply)
    );
    // Which devices are connected is not ours to change, so its value is not even asked for.
    assert!(!own.got().contains(&vec![0xD6, 0xD2]));
    assert_eq!(
        own.set(Listed::Vibration, 1).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "This setting",
            model: "LinkBuds S"
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_change_is_sent_once_and_counts_when_it_is_read_back() {
    let own = earbuds(false);
    own.settle().await;
    let outcome = own.set(Listed::HeadGestures, 1).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(own.value(Listed::HeadGestures), Some(1));
    assert_eq!(own.got(), [vec![0xF8, 0x0F, 0x00], vec![0xF6, 0x0F]]);
    let outcome = own.set(Listed::VoiceInCalls, 1).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(own.got()[2], [0xD8, 0xD1, 0x00, 0x00]);
    // Without a value from the device there is nothing to go back to.
    assert!(matches!(
        own.set(Listed::BatteryCare, 1).await,
        Err(ApiError::StateUnknown { .. })
    ));
    assert_eq!(own.got().len(), 4);
}

#[tokio::test(start_paused = true)]
async fn a_change_the_device_did_not_make_stays_unconfirmed() {
    let own = earbuds(true);
    own.settle().await;
    let outcome = own.set(Listed::HeadGestures, 1).await;
    assert_eq!(outcome, Ok(WriteOutcome::NotConfirmed));
    assert!(matches!(
        own.state.borrow().listed[&Listed::HeadGestures],
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: 1,
                last_confirmed: 0
            },
            ..
        }
    ));
}

fn clip() -> Own {
    start(
        &[0xE4, 0xE5, 0xE6, 0xE9],
        &[
            (&[0xE6, 0x03], vec![0xE7, 0x03, 0x01, 0x02]),
            (&[0xE6, 0x04], vec![0xE7, 0x04, 0x01]),
            (&[0xE6, 0x07], vec![0xE7, 0x07, 0x01]),
            (&[0xE2, 0x03], vec![0xE3, 0x03, 0x00]),
            (&[0xE2, 0x04], vec![0xE3, 0x04, 0x01]),
        ],
        false,
    )
}

#[tokio::test(start_paused = true)]
async fn a_way_of_listening_is_turned_on_only_when_the_device_would_take_it() {
    let own = clip();
    own.settle().await;
    assert_eq!(own.value(Listed::RoomSize), Some(2));
    // It says no (01), and to the third it says nothing: neither is sent.
    for setting in [Listed::Cinema, Listed::LessLeakage] {
        let refused = own.set(setting, 1).await;
        assert!(
            matches!(refused, Err(ApiError::NotSupported { .. })),
            "{setting:?} {refused:?}"
        );
    }
    assert_eq!(own.got(), [vec![0xE2, 0x04], vec![0xE2, 0x07]]);
    // It says yes, and the room goes with it as it was.
    let outcome = own.set(Listed::BackgroundMusic, 1).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        own.got()[2..],
        [
            vec![0xE2, 0x03],
            vec![0xE8, 0x03, 0x00, 0x02],
            vec![0xE6, 0x03]
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn only_one_way_of_listening_is_on_and_turning_off_is_never_asked_first() {
    let own = clip();
    own.settle().await;
    let on = own.set(Listed::BackgroundMusic, 1).await;
    assert_eq!(on, Ok(WriteOutcome::Confirmed));
    let table = [(vec![0xE2, 0x04], vec![0xE3, 0x04, 0x00])];
    own.answers.lock().unwrap().extend(table);
    own.got.lock().unwrap().clear();
    assert!(matches!(
        own.set(Listed::Cinema, 1).await,
        Err(ApiError::NotSupported { reason }) if reason.contains("Turn the other one off first")
    ));
    assert_eq!(own.got(), Vec::<Vec<u8>>::new());
    let room = own.set(Listed::RoomSize, 0).await;
    assert_eq!(room, Ok(WriteOutcome::Confirmed));
    assert_eq!(own.value(Listed::RoomSize), Some(0));
    let off = own.set(Listed::BackgroundMusic, 0).await;
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    assert_eq!(
        own.got(),
        [
            vec![0xE8, 0x03, 0x00, 0x00],
            vec![0xE6, 0x03],
            vec![0xE8, 0x03, 0x01, 0x00],
            vec![0xE6, 0x03]
        ]
    );
    assert_eq!(
        own.set(Listed::Cinema, 1).await,
        Ok(WriteOutcome::Confirmed)
    );
}

// The same slot has another name on another firmware, so a name counts for one connection only.
#[tokio::test(start_paused = true)]
async fn after_a_reconnect_every_slot_is_named_anew() {
    const LIST: &[u8] = &[0xD1, 0xD2];
    let voice = [0xD0, 0xD1, 0x01];
    let first = start(
        LIST,
        &[
            (&voice, named(0xD1, 0, "SIDETONE_SETTING")),
            (&[0xD0, 0xD2, 0x01], named(0xD2, 0, "MULTIPOINT_SETTING")),
            (&[0xD6, 0xD1], vec![0xD7, 0xD1, 0x00, 0x01]),
        ],
        false,
    );
    first.settle().await;
    let on = first.set(Listed::VoiceInCalls, 1).await;
    assert_eq!(on, Ok(WriteOutcome::Confirmed));
    assert_eq!(first.got()[0], [0xD8, 0xD1, 0x00, 0x00]);

    first.headphones.abort();
    first.session.await.unwrap();
    let second = connect(
        first.kept,
        LIST,
        &[
            (&voice, named(0xD1, 0, "MULTIPOINT_SETTING")),
            (&[0xD0, 0xD2, 0x01], named(0xD2, 0, "SIDETONE_SETTING")),
            (&[0xD6, 0xD1], vec![0xD7, 0xD1, 0x00, 0x00]),
            (&[0xD6, 0xD2], vec![0xD7, 0xD2, 0x00, 0x01]),
        ],
        false,
    );
    // Asked for at once, before the first name can have come: it waits for the names of this connection.
    let on = second.set(Listed::VoiceInCalls, 1).await;
    assert_eq!(on, Ok(WriteOutcome::Confirmed));
    assert_eq!(second.value(Listed::VoiceInCalls), Some(1));
    let general: Vec<_> = second
        .got()
        .into_iter()
        .filter(|sent| sent[0] & 0xF0 == 0xD0)
        .collect();
    assert_eq!(
        general,
        [
            voice.to_vec(),
            vec![0xD0, 0xD2, 0x01],
            vec![0xD6, 0xD2],
            vec![0xD8, 0xD2, 0x00, 0x00],
            vec![0xD6, 0xD2],
        ]
    );
}

// The same in a session, for a name the app does not know: no question for its value, and no change of anything beside.
#[tokio::test(start_paused = true)]
async fn a_slot_with_a_name_the_app_does_not_know_is_left_alone() {
    let own = start(
        &[0xD1, 0xD2, 0xD3],
        &[
            (&[0xD0, 0xD1, 0x01], named(0xD1, 0, "MULTIPOINT_SETTING")),
            (&[0xD0, 0xD2, 0x01], named(0xD2, 0, "A_NEW_SETTING")),
            (&[0xD6, 0xD1], vec![0xD7, 0xD1, 0x00, 0x00]),
            (&[0xD6, 0xD2], vec![0xD7, 0xD2, 0x00, 0x00]),
        ],
        false,
    );
    tokio::time::sleep(Duration::from_secs(60)).await;
    for setting in Listed::ALL {
        for value in 0..=2 {
            let refused = own.set(setting, value).await;
            assert!(refused.is_err(), "{setting:?} {value} {refused:?}");
        }
    }
    let got = own.got();
    let ours = |sent: &&Vec<u8>| matches!(sent[0], 0xD6 | 0xD8);
    assert_eq!(got.iter().find(ours), None);
}
