//! The models with Qualcomm's frames, against a small stand-in for the earbuds that answers from a table.

// provenance: derived-doc, the features, operations and values: Omega-Destroyer/PairFree 67877f47 docs/jabra/PROTOCOL.md L139-L153 and
// L222-L226, read 2026-12-29. No recording of a real pair is known; the values here are made up.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use dc_transport::Link;

use super::*;

/// Feature, operation, payload.
type Told = (u8, u8, Vec<u8>);
/// By feature and operation: what the earbuds answer.
type Table = Arc<Mutex<BTreeMap<(u8, u8), Vec<u8>>>>;

fn frame(feature: u8, kind: u8, operation: u8, payload: &[u8]) -> Vec<u8> {
    let command = (u16::from(feature) << 9) | (u16::from(kind) << 7) | u16::from(operation);
    let len = u8::try_from(payload.len()).unwrap();
    let mut out = vec![0xFF, 3, 0, len, 0x00, 0x67];
    out.extend(command.to_be_bytes());
    out.extend(payload);
    out
}

/// In place of an answer: they say nothing.
const SILENT: &[u8] = b"silent";

struct Buds {
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
    answers: Table,
    /// Every command they got: feature, operation, payload.
    got: Arc<Mutex<Vec<Told>>>,
    to_app: mpsc::Sender<Vec<u8>>,
}

/// Earbuds that have these answers. Each setting is changed by the operation after its question; `stubborn` ones only say so.
fn start(answers: &[((u8, u8), &[u8])], stubborn: bool) -> Buds {
    let table = answers.iter().map(|(key, value)| (*key, value.to_vec()));
    let answers: Table = Arc::new(Mutex::new(table.collect()));
    let got = Arc::new(Mutex::new(Vec::new()));
    let (to_app, rx) = mpsc::channel(64);
    let (tx, mut from_app) = mpsc::channel::<Vec<u8>>(64);
    let (table, log, reply) = (Arc::clone(&answers), Arc::clone(&got), to_app.clone());
    tokio::spawn(async move {
        while let Some(bytes) = from_app.recv().await {
            let [0xFF, 3, 0, len, 0x00, 0x67, high, low, payload @ ..] = bytes.as_slice() else {
                panic!("not a frame of these earbuds: {bytes:02x?}");
            };
            assert_eq!(usize::from(*len), payload.len());
            assert_eq!(low & 0x80, 0, "a command");
            assert_eq!(high & 1, 0, "a command");
            let (feature, operation) = (high >> 1, *low);
            log.lock()
                .unwrap()
                .push((feature, operation, payload.to_vec()));
            let answer = {
                let mut table = table.lock().unwrap();
                let question = (feature, operation.saturating_sub(1));
                if feature == 2 {
                    Some(Vec::new())
                } else if let Some(value) = table.get(&(feature, operation)) {
                    Some(value.clone())
                } else if let Some(value) = table.get_mut(&question) {
                    if !stubborn {
                        *value = payload.to_vec();
                    }
                    Some(Vec::new())
                } else {
                    None
                }
            };
            // Earbuds that say nothing at all to a question.
            if answer.as_deref() == Some(SILENT) {
                continue;
            }
            // 2 is an answer, 3 an error.
            let bytes = match answer {
                Some(payload) => frame(feature, 2, operation, &payload),
                None => frame(feature, 3, operation, &[1]),
            };
            let _ = reply.send(bytes).await;
        }
    });
    let model = model_by_name("Jabra Elite 5").unwrap();
    let id = DeviceId::from_bytes([1; 16]);
    let mut snapshot = DeviceSnapshot::not_connected(id, None, Some(model.name), None);
    jabra_unreadable(&mut snapshot, model, &ReadError::NotConnected);
    let (state, watch) = watch::channel(snapshot);
    let (commands, rx_commands) = mpsc::channel(COMMAND_CAPACITY);
    let began = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(began.elapsed().as_millis()).unwrap())
    }));
    tokio::spawn(run_jabra(Link { rx, tx }, clock, model, state, rx_commands));
    Buds {
        state: watch,
        commands,
        answers,
        got,
        to_app,
    }
}

const ALL: &[((u8, u8), &[u8])] = &[
    // no more to come; the sidetone, HearThrough, battery, button, sound modes, leveled noise cancelling and wearing
    (
        (1, 1),
        &[0, 3, 1, 4, 1, 5, 1, 7, 1, 9, 1, 10, 1, 12, 1, 13, 1, 16, 1],
    ),
    ((3, 1), &[1]),
    ((4, 1), &[2]),
    ((4, 3), &[1]),
    ((4, 5), &[1]),
    ((4, 7), &[4]),
    ((5, 1), &[80, 70, 50]),
    ((10, 4), &[1]),
    ((10, 6), &[2, 1, 0]),
    ((16, 1), &[1]),
    ((16, 3), &[2]),
    // they do not have this one
    ((16, 5), &[0]),
    ((16, 7), &[2]),
];

impl Buds {
    fn readings(&self) -> JabraReadings {
        self.state.borrow().jabra.clone().unwrap()
    }

    fn extra(&self, extra: Extra) -> Option<u8> {
        let readings = self.readings();
        readings
            .extras
            .get(&extra)?
            .value()
            .map(|write| *write.shown())
    }

    async fn settled(answers: &[((u8, u8), &[u8])], stubborn: bool) -> Self {
        let buds = start(answers, stubborn);
        sleep(Duration::from_secs(1)).await;
        buds
    }

    async fn set(&self, setting: JabraSetting) -> Outcome {
        let (reply, answer) = oneshot::channel();
        let command = SessionCommand::Set(Setting::Jabra(setting), reply);
        self.commands.send(command).await.unwrap();
        answer.await.unwrap()
    }

    fn took(&self) -> Vec<Told> {
        std::mem::take(&mut *self.got.lock().unwrap())
    }
}

#[tokio::test(start_paused = true)]
async fn what_the_earbuds_list_is_read_and_nothing_else() {
    let buds = Buds::settled(ALL, false).await;
    let state = buds.state.borrow().clone();
    let levels: Vec<_> = state
        .battery
        .iter()
        .map(|part| (part.part, part.reading.value().map(|b| b.percent.get())))
        .collect();
    assert_eq!(
        levels,
        [
            (Part::Left, Some(80)),
            (Part::Right, Some(70)),
            (Part::Case, Some(50))
        ]
    );
    assert_eq!(buds.extra(Extra::NoiseModes), Some(1));
    assert_eq!(buds.extra(Extra::ButtonModes), Some(0));
    assert_eq!(buds.extra(Extra::HearThroughMusic), Some(0));
    assert_eq!(buds.extra(Extra::OwnVoice), Some(1));
    assert_eq!(buds.extra(Extra::AnswerByWearing), Some(0));
    let readings = buds.readings();
    // It has the noise modes, so `HearThrough` is one of them; and it said that it cannot mute.
    assert!(!readings.extras.contains_key(&Extra::HearThroughAlone));
    assert!(!readings.extras.contains_key(&Extra::MuteByTakingOut));
    assert_eq!(
        readings.hear_through_level.value().map(|l| l.shown().get()),
        Some(3)
    );
    assert_eq!(
        readings.in_ear_detection.value().map(|w| *w.shown()),
        Some(true)
    );
    assert_eq!(readings.auto_pause.value().map(|w| *w.shown()), Some(false));
    assert!(matches!(readings.equalizer, Reading::Unsupported { .. }));
    assert!(matches!(state.firmware, Reading::Unsupported { .. }));
    // The features first, and none of those this app does not use: 7, 9, 12, 13.
    let took = buds.took();
    assert_eq!(took[0], (1, 1, vec![]));
    for (feature, operation, payload) in &took {
        assert!(
            [1, 2, 3, 4, 5, 10, 16].contains(feature),
            "{feature} {operation}"
        );
        assert!(*feature != 2 || [3, 4, 5, 10, 16].contains(&payload[0]));
    }
    assert!(!took.contains(&(4, 1, vec![0])), "HearThrough alone");
}

// An Elite 3 has no noise cancelling: what is not listed is not asked, and has no row.
#[tokio::test(start_paused = true)]
async fn a_pair_with_little_shows_little() {
    let buds = Buds::settled(
        &[
            ((1, 1), &[0, 4, 1, 5, 1]),
            ((4, 1), &[1]),
            // steps that this app does not know
            ((4, 7), &[9]),
            ((4, 3), &[7]),
            ((4, 5), &[2]),
            ((5, 1), &[60, 61]),
        ],
        false,
    )
    .await;
    assert_eq!(buds.extra(Extra::HearThroughAlone), Some(1));
    assert_eq!(buds.extra(Extra::HearThroughMusic), Some(1));
    let readings = buds.readings();
    assert_eq!(readings.extras.len(), 2);
    for reading in [&readings.in_ear_detection, &readings.auto_pause] {
        assert!(matches!(reading, Reading::Unsupported { .. }));
    }
    assert!(matches!(
        readings.hear_through_level,
        Reading::Unsupported { .. }
    ));
    let state = buds.state.borrow().clone();
    assert_eq!(
        state.battery[2].reading,
        Reading::Error(ReadError::NotReported)
    );
    let took = buds.took();
    assert!(
        took.iter()
            .all(|(feature, ..)| [1, 2, 4, 5].contains(feature))
    );
    assert!(
        !took.contains(&(4, 3, vec![0])),
        "no level without its steps"
    );
    for refused in [
        JabraSetting::Extra(Extra::NoiseModes, 1),
        JabraSetting::Extra(Extra::OwnVoice, 0),
        JabraSetting::Switch(Switch::AutoPause, true),
        JabraSetting::HearThroughLevel(level(2)),
        JabraSetting::Equalizer(EqPreset::BassBoost),
    ] {
        assert!(buds.set(refused).await.is_err(), "{refused:?}");
    }
    assert_eq!(buds.took(), []);
}

#[tokio::test(start_paused = true)]
async fn a_change_is_sent_once_and_counts_when_it_is_read_back() {
    let buds = Buds::settled(ALL, false).await;
    buds.took();
    for (setting, sent, read) in [
        (
            JabraSetting::Extra(Extra::NoiseModes, 2),
            (10, 5, vec![2]),
            (10, 4, vec![]),
        ),
        (
            JabraSetting::Extra(Extra::ButtonModes, 1),
            (10, 7, vec![2, 0]),
            (10, 6, vec![]),
        ),
        (
            JabraSetting::Extra(Extra::HearThroughMusic, 1),
            (4, 6, vec![2]),
            (4, 5, vec![0]),
        ),
        (
            JabraSetting::HearThroughLevel(level(4)),
            (4, 4, vec![0]),
            (4, 3, vec![0]),
        ),
        (
            JabraSetting::Extra(Extra::OwnVoice, 0),
            (3, 2, vec![2]),
            (3, 1, vec![]),
        ),
        (
            JabraSetting::Switch(Switch::AutoPause, true),
            (16, 8, vec![1]),
            (16, 7, vec![]),
        ),
    ] {
        assert_eq!(buds.set(setting).await, CONFIRMED, "{setting:?}");
        assert_eq!(buds.took(), [sent, read], "{setting:?}");
    }
    assert_eq!(buds.extra(Extra::NoiseModes), Some(2));
}

#[tokio::test(start_paused = true)]
async fn a_change_the_earbuds_did_not_make_stays_unconfirmed() {
    let buds = Buds::settled(ALL, true).await;
    buds.took();
    let setting = JabraSetting::Extra(Extra::NoiseModes, 0);
    assert_eq!(buds.set(setting).await, NOT_CONFIRMED);
    let changes = |(_, operation, _): &&Told| *operation == 5;
    assert_eq!(buds.took().iter().filter(changes).count(), 1, "sent once");
    assert_eq!(
        buds.readings().extras[&Extra::NoiseModes]
            .value()
            .map(|write| matches!(
                write,
                WriteState::NotConfirmed {
                    requested: 0,
                    last_confirmed: 1
                }
            )),
        Some(true)
    );
}

#[tokio::test(start_paused = true)]
async fn a_report_makes_the_app_ask() {
    let buds = Buds::settled(ALL, false).await;
    buds.took();
    buds.answers.lock().unwrap().insert((10, 4), vec![2]);
    buds.to_app.send(frame(10, 1, 1, &[2])).await.unwrap();
    sleep(Duration::from_secs(1)).await;
    assert_eq!(buds.extra(Extra::NoiseModes), Some(2));
    buds.took();
    buds.answers.lock().unwrap().insert((5, 1), vec![79, 69]);
    buds.to_app.send(frame(5, 1, 1, &[79, 69])).await.unwrap();
    sleep(Duration::from_secs(1)).await;
    assert_eq!(buds.took(), [(5, 1, vec![])]);
    let state = buds.state.borrow().clone();
    let left = state.battery[0].reading.value().unwrap();
    assert_eq!(left.percent.get(), 79);
}

// Another device with this name, on a service that many makers' chips have.
#[tokio::test(start_paused = true)]
async fn a_device_that_does_not_know_the_first_question_is_asked_nothing_more() {
    let buds = Buds::settled(&[((5, 1), &[80, 70])], false).await;
    assert_eq!(buds.took(), [(1, 1, vec![])]);
    assert_eq!(buds.state.borrow().model, Some(FAMILY_LABEL));
    let setting = JabraSetting::Extra(Extra::NoiseModes, 0);
    assert!(buds.set(setting).await.is_err());
    assert_eq!(buds.took(), []);
}

/// [`ALL`] with other answers to some questions.
fn all_but(others: &[((u8, u8), &'static [u8])]) -> Vec<((u8, u8), &'static [u8])> {
    let other = |key| others.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    ALL.iter()
        .map(|(key, value)| (*key, other(*key).unwrap_or(value)))
        .collect()
}

// The steps of the level are known for a highest one of 4 only: with another there is no level, and the mode stays as it is.
#[tokio::test(start_paused = true)]
async fn another_highest_level_takes_the_level_away_and_leaves_the_mode() {
    for highest in [&[0][..], &[3], &[5], &[0xFF]] {
        let buds = Buds::settled(&all_but(&[((4, 7), highest)]), false).await;
        assert!(
            matches!(
                buds.readings().hear_through_level,
                Reading::Unsupported { .. }
            ),
            "{highest:?}"
        );
        assert!(!buds.took().contains(&(4, 3, vec![0])), "{highest:?}");
        let to_level = JabraSetting::HearThroughLevel(level(2));
        assert!(buds.set(to_level).await.is_err());
        assert_eq!(buds.took(), [], "{highest:?}");
        assert_eq!(buds.extra(Extra::NoiseModes), Some(1));
        let to_hear_through = JabraSetting::Extra(Extra::NoiseModes, 2);
        assert_eq!(buds.set(to_hear_through).await, CONFIRMED);
    }
}

// They list the feature and then say nothing, or refuse: the reading says which, and no change goes out.
#[tokio::test(start_paused = true)]
async fn a_listed_setting_without_an_answer_says_so_and_takes_no_change() {
    let answers = all_but(&[
        ((3, 1), SILENT),
        ((4, 7), SILENT),
        ((5, 1), SILENT),
        ((16, 7), SILENT),
    ]);
    let buds = start(&answers, false);
    // 5 s for each of the four, one after the other
    sleep(Duration::from_secs(30)).await;
    let readings = buds.readings();
    let silent = Reading::Error(ReadError::NoReply);
    assert_eq!(readings.extras[&Extra::OwnVoice], silent);
    assert_eq!(readings.auto_pause, Reading::Error(ReadError::NoReply));
    assert_eq!(
        readings.hear_through_level,
        Reading::Error(ReadError::NoReply)
    );
    for part in &buds.state.borrow().battery {
        assert_eq!(part.reading, Reading::Error(ReadError::NoReply));
    }
    // The others are there.
    assert_eq!(buds.extra(Extra::NoiseModes), Some(1));
    buds.took();
    for setting in [
        JabraSetting::Extra(Extra::OwnVoice, 0),
        JabraSetting::Switch(Switch::AutoPause, true),
        JabraSetting::HearThroughLevel(level(2)),
    ] {
        assert!(
            matches!(buds.set(setting).await, Err(ApiError::StateUnknown { .. })),
            "{setting:?}"
        );
    }
    assert_eq!(buds.took(), []);
}
