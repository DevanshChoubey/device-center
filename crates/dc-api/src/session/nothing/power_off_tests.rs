//! The timed power off of the CMF Headphone Pro against a fake device: read first, kept on disk, set, read back.
//!
//! derived-upstream: PairFree 67877f47 `docs/nothing/PROTOCOL.md` L313-L314 (`C011` reads and `F00B` sets `[mode, minutes, low
//! byte first]`) and `NothingSession.kt` L211, L606-L611. The values are ours. Opened by the owner on 2027-01-02.

use std::sync::{Arc, Mutex};

use dc_core::{DeviceClass, DeviceId, Timestamp, WriteState};
use dc_protocol::nothing::frame::{Decoder, crc16};
use dc_protocol::nothing::models::model_by_id;
use tokio::sync::oneshot;
use tokio::time::{Duration, sleep};

use super::*;
use crate::nothing::NothingSetting;
use crate::saved_curves::Curves;
use crate::session::COMMAND_CAPACITY;
use crate::{Setting, WriteOutcome};

/// A frame as the device sends it, with a CRC.
fn answer(kind: u16, seq: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x55, 0x60, 0x01];
    out.extend(kind.to_le_bytes());
    out.extend(u16::try_from(payload.len()).unwrap().to_le_bytes());
    out.push(seq);
    out.extend(payload);
    let crc = crc16(&out);
    out.extend(crc.to_le_bytes());
    out
}

/// The headphones: what `C011` says, and whether they take a change.
#[derive(Default)]
struct Held {
    says: Option<Vec<u8>>,
    takes: bool,
    /// The link drops at the next `C011`.
    hangs_up: bool,
    /// The payload of every change that arrived.
    sets: Vec<Vec<u8>>,
}

struct Device {
    held: Arc<Mutex<Held>>,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

async fn connect(says: &[u8], takes: bool, kept: Curves) -> Device {
    let model = model_by_id(0xB175).unwrap();
    let held = Arc::new(Mutex::new(Held {
        says: Some(says.to_vec()),
        takes,
        hangs_up: false,
        sets: Vec::new(),
    }));
    let (to_device, mut sent) = mpsc::channel::<Vec<u8>>(64);
    let (answers, from_device) = mpsc::channel::<Vec<u8>>(64);
    let device = Arc::clone(&held);
    tokio::spawn(async move {
        let mut decoder = Decoder::new();
        while let Some(bytes) = sent.recv().await {
            for frame in decoder.push(&bytes).into_iter().flatten() {
                if frame.kind == 0xC011 && device.lock().unwrap().hangs_up {
                    return;
                }
                let reply = {
                    let mut held = device.lock().unwrap();
                    match frame.kind {
                        0xC011 => held
                            .says
                            .clone()
                            .map(|says| answer(0x4011, frame.seq, &says)),
                        0xF00B => {
                            held.sets.push(frame.payload.clone());
                            if held.takes {
                                held.says = Some(frame.payload.clone());
                            }
                            None
                        }
                        _ => None,
                    }
                };
                if let Some(reply) = reply {
                    answers.send(reply).await.unwrap();
                }
            }
        }
    });
    let start = tokio::time::Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        None,
        Some(model.name),
        Some(DeviceClass::Headphones),
    );
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let link = Link {
        rx: from_device,
        tx: to_device,
    };
    tokio::spawn(run_nothing(link, Some(model), clock, state_tx, rx, kept));
    sleep(Duration::from_secs(60)).await;
    Device {
        held,
        state,
        commands,
    }
}

impl Device {
    async fn set(&self, setting: NothingSetting) -> Result<WriteOutcome, ApiError> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(Setting::Nothing(setting), tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn timer(&self) -> (Option<WriteState<u16>>, Option<u16>) {
        let state = self.state.borrow();
        let n = state.nothing.as_ref().unwrap();
        (n.power_off.value().cloned(), n.power_off_before)
    }

    fn sets(&self) -> Vec<Vec<u8>> {
        self.held.lock().unwrap().sets.clone()
    }
}

fn store() -> (tempfile::TempDir, Curves) {
    let dir = tempfile::tempdir().unwrap();
    let kept = Curves::default();
    kept.keep_in(dir.path());
    (dir, kept)
}

const SET_120: NothingSetting = NothingSetting::PowerOffTime(120);
const PUT_BACK: NothingSetting = NothingSetting::PutBackPowerOffTime;

#[tokio::test(start_paused = true)]
async fn the_timed_power_off_is_read_first_set_in_the_devices_mode_and_put_back() {
    let (_dir, kept) = store();
    // Standby, after 60 minutes.
    let e = connect(&[1, 60, 0], true, kept).await;
    assert_eq!(e.timer(), (Some(WriteState::Confirmed(60)), None));
    let note = e.state.borrow().settings_not_tried();
    assert!(note.is_some_and(|text| text.contains("power-off timer")));
    assert_eq!(e.set(SET_120).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.timer(), (Some(WriteState::Confirmed(120)), Some(60)));
    assert_eq!(e.set(PUT_BACK).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.timer(), (Some(WriteState::Confirmed(60)), None));
    assert_eq!(e.sets(), [vec![1, 120, 0], vec![1, 60, 0]]);
}

#[tokio::test(start_paused = true)]
async fn a_number_outside_the_five_is_not_shown_as_a_value_and_not_written_over() {
    for says in [[0, 45, 0], [0, 0, 0], [2, 60, 0]] {
        let (_dir, kept) = store();
        let e = connect(&says, true, kept).await;
        assert_eq!(e.timer(), (None, None), "{says:?}");
        assert!(e.set(SET_120).await.is_err());
        assert_eq!(e.sets().len(), 0, "{says:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_without_a_fresh_read_or_the_old_value_on_the_disk() {
    let (_dir, kept) = store();
    let e = connect(&[0, 60, 0], true, kept).await;
    e.held.lock().unwrap().says = None;
    assert!(matches!(
        e.set(SET_120).await,
        Err(ApiError::StateUnknown { .. })
    ));
    assert_eq!(e.sets().len(), 0);
    // No folder to keep the old value in.
    let e = connect(&[0, 60, 0], true, Curves::default()).await;
    assert!(matches!(
        e.set(SET_120).await,
        Err(ApiError::Refused { .. })
    ));
    assert_eq!(e.sets().len(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_timed_power_off_that_reads_back_as_before_is_not_confirmed() {
    let (_dir, kept) = store();
    let e = connect(&[0, 60, 0], false, kept).await;
    assert_eq!(e.set(SET_120).await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(e.sets(), [vec![0, 120, 0]]);
}

#[tokio::test(start_paused = true)]
async fn a_link_that_drops_during_the_read_before_a_change_is_said() {
    let (_dir, kept) = store();
    let e = connect(&[0, 60, 0], true, kept).await;
    e.held.lock().unwrap().hangs_up = true;
    assert_eq!(e.set(SET_120).await, Err(ApiError::NotConnected));
}
