//! Connect protocol tests use synthetic responses derived from the vendor app, not hardware traces.

use std::time::Duration;

use dc_core::{Clock, DeviceClass, DeviceId, ReadError, Timestamp};
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use super::run_cambridge_connect;
use crate::DeviceSnapshot;
use crate::session::{COMMAND_CAPACITY, SessionCommand};

struct Device {
    requests: mpsc::Receiver<Vec<u8>>,
    responses: mpsc::Sender<Vec<u8>>,
    commands: mpsc::Sender<SessionCommand>,
}

fn connect(model: &'static str) -> Device {
    let (responses, rx) = mpsc::channel(32);
    let (tx, requests) = mpsc::channel(32);
    let (commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        None,
        Some(model),
        Some(DeviceClass::Earbuds),
    );
    crate::cambridge::cambridge_unreadable(&mut seed, &ReadError::NotConnected);
    let (state, _) = watch::channel(seed);
    let clock = Clock::fixed(Timestamp::from_millis(0));
    tokio::spawn(run_cambridge_connect(
        Link { rx, tx },
        clock,
        state,
        command_rx,
        model,
    ));
    Device {
        requests,
        responses,
        commands,
    }
}

fn command(frame: &[u8]) -> u16 {
    assert_eq!(&frame[..3], &[0xff, 3, 0]);
    assert_eq!(&frame[4..6], &[0x0b, 0x9e]);
    u16::from_be_bytes([frame[6], frame[7]])
}

fn response(command: u16, payload: &[u8]) -> Vec<u8> {
    let [hi, lo] = (command | 0x0100).to_be_bytes();
    let mut frame = vec![
        0xff,
        3,
        0,
        u8::try_from(payload.len()).unwrap(),
        0x0b,
        0x9e,
        hi,
        lo,
    ];
    frame.extend_from_slice(payload);
    frame
}

fn payload(command: u16) -> &'static [u8] {
    match command {
        0x0002 => &[1, 17],
        0x0003 => &[1, 0, 0, 0, 80, 81, 82, 0, 0],
        0x0004 => &[1, 0, 0, 1, 0, 0],
        0x0009 => &[0, 30, 0],
        _ => &[0],
    }
}

#[tokio::test(start_paused = true)]
async fn startup_reads_are_paced_and_respect_model_capabilities() {
    for (model, expected) in [
        (
            "Melomania X100",
            vec![0x0002, 0x0003, 0x0004, 0x0009, 0x0010, 0x0201, 0x0207],
        ),
        (
            "Melomania M100",
            vec![
                0x0002, 0x0003, 0x0004, 0x0009, 0x0010, 0x0201, 0x0207, 0x0209, 0x020b,
            ],
        ),
        (
            "Melomania P100 SE",
            vec![
                0x0002, 0x0003, 0x0004, 0x0009, 0x0010, 0x0201, 0x0207, 0x0015, 0x001a,
            ],
        ),
    ] {
        let mut device = connect(model);
        let mut previous = None;
        for wanted in expected {
            let request = device.requests.recv().await.expect("startup request");
            let now = Instant::now();
            if let Some(previous) = previous {
                assert!(now.duration_since(previous) >= Duration::from_millis(100));
            }
            previous = Some(now);
            let actual = command(&request);
            assert_eq!(actual, wanted, "{model}");
            device
                .responses
                .send(response(actual, payload(actual)))
                .await
                .unwrap();
        }
    }
}

/// Set acknowledgements do not establish that a device changed its ambient level.
#[tokio::test(start_paused = true)]
async fn ambient_change_requires_matching_readback() {
    use crate::cambridge::CambridgeSetting;
    use crate::{Setting, WriteOutcome};

    let mut device = connect("Melomania X100");
    for _ in 0..7 {
        let request = device.requests.recv().await.unwrap();
        let cmd = command(&request);
        device
            .responses
            .send(response(cmd, payload(cmd)))
            .await
            .unwrap();
    }
    tokio::task::yield_now().await;
    let (reply, mut result) = oneshot::channel();
    device
        .commands
        .send(SessionCommand::Set(
            Setting::Cambridge(CambridgeSetting::AmbientMode(3)),
            reply,
        ))
        .await
        .unwrap();
    let write = device.requests.recv().await.unwrap();
    assert_eq!(command(&write), 0x000f);
    assert_eq!(&write[8..], &[3]);
    device.responses.send(response(0x000f, &[3])).await.unwrap();
    tokio::task::yield_now().await;
    assert!(matches!(
        result.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    let read = device.requests.recv().await.unwrap();
    assert_eq!(command(&read), 0x0010);
    device.responses.send(response(0x0010, &[3])).await.unwrap();
    let read = device.requests.recv().await.unwrap();
    assert_eq!(command(&read), 0x0010);
    device.responses.send(response(0x0010, &[3])).await.unwrap();
    assert_eq!(result.await.unwrap().unwrap(), WriteOutcome::Confirmed);
}

#[tokio::test(start_paused = true)]
async fn ambient_change_with_only_ack_is_not_confirmed() {
    use crate::cambridge::CambridgeSetting;
    use crate::{Setting, WriteOutcome};

    let mut device = connect("Melomania X100");
    for _ in 0..7 {
        let request = device.requests.recv().await.unwrap();
        let cmd = command(&request);
        device
            .responses
            .send(response(cmd, payload(cmd)))
            .await
            .unwrap();
    }
    tokio::task::yield_now().await;
    let (reply, result) = oneshot::channel();
    device
        .commands
        .send(SessionCommand::Set(
            Setting::Cambridge(CambridgeSetting::AmbientMode(1)),
            reply,
        ))
        .await
        .unwrap();
    let write = device.requests.recv().await.unwrap();
    assert_eq!(command(&write), 0x000f);
    device.responses.send(response(0x000f, &[1])).await.unwrap();
    let read = device.requests.recv().await.unwrap();
    assert_eq!(command(&read), 0x0010);
    assert_eq!(result.await.unwrap().unwrap(), WriteOutcome::NotConfirmed);
}

#[tokio::test(start_paused = true)]
async fn ambient_value_before_readback_request_does_not_confirm_change() {
    use crate::cambridge::CambridgeSetting;
    use crate::{Setting, WriteOutcome};

    let mut device = connect("Melomania X100");
    for _ in 0..7 {
        let request = device.requests.recv().await.unwrap();
        let cmd = command(&request);
        device
            .responses
            .send(response(cmd, payload(cmd)))
            .await
            .unwrap();
    }
    tokio::task::yield_now().await;
    let (reply, mut result) = oneshot::channel();
    device
        .commands
        .send(SessionCommand::Set(
            Setting::Cambridge(CambridgeSetting::AmbientMode(5)),
            reply,
        ))
        .await
        .unwrap();
    let write = device.requests.recv().await.unwrap();
    assert_eq!(command(&write), 0x000f);
    // A delayed reply to an earlier read is not evidence about this write.
    device.responses.send(response(0x0010, &[5])).await.unwrap();
    tokio::task::yield_now().await;
    assert!(matches!(
        result.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    let read = device.requests.recv().await.unwrap();
    assert_eq!(command(&read), 0x0010);
    device.responses.send(response(0x0010, &[5])).await.unwrap();
    let read = device.requests.recv().await.unwrap();
    assert_eq!(command(&read), 0x0010);
    device.responses.send(response(0x0010, &[5])).await.unwrap();
    assert_eq!(result.await.unwrap().unwrap(), WriteOutcome::Confirmed);
}

#[tokio::test(start_paused = true)]
async fn optional_setting_is_rejected_on_x100() {
    use crate::cambridge::CambridgeSetting;
    use crate::{ApiError, Setting};

    let device = connect("Melomania X100");
    let (reply, result) = oneshot::channel();
    device
        .commands
        .send(SessionCommand::Set(
            Setting::Cambridge(CambridgeSetting::SleepMode(true)),
            reply,
        ))
        .await
        .unwrap();
    assert!(matches!(
        result.await.unwrap(),
        Err(ApiError::FeatureNotOnModel { .. })
    ));
}
