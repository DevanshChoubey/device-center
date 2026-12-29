//! Synthetic GAIA responses exercising Connect's confirmation and model boundaries.

use dc_core::{Clock, DeviceClass, DeviceId, ReadError, Timestamp};
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};

use super::run_cambridge_connect;
use crate::cambridge::{CambridgeSetting, cambridge_unreadable};
use crate::session::{COMMAND_CAPACITY, SessionCommand};
use crate::{DeviceSnapshot, Setting, WriteOutcome};

struct Harness {
    outbound: mpsc::Receiver<Vec<u8>>,
    inbound: mpsc::Sender<Vec<u8>>,
    commands: mpsc::Sender<SessionCommand>,
}

fn harness(model: &'static str) -> Harness {
    let (inbound, rx) = mpsc::channel(32);
    let (tx, outbound) = mpsc::channel(32);
    let (commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([9; 16]),
        None,
        Some(model),
        Some(DeviceClass::Earbuds),
    );
    cambridge_unreadable(&mut seed, &ReadError::NotConnected);
    let (state, _) = watch::channel(seed);
    tokio::spawn(run_cambridge_connect(
        Link { rx, tx },
        Clock::fixed(Timestamp::from_millis(0)),
        state,
        command_rx,
        model,
    ));
    Harness {
        outbound,
        inbound,
        commands,
    }
}

fn id(frame: &[u8]) -> u16 {
    u16::from_be_bytes([frame[6], frame[7]])
}
fn reply(id: u16, value: &[u8]) -> Vec<u8> {
    let [hi, lo] = (id | 0x0100).to_be_bytes();
    let mut bytes = vec![
        0xff,
        3,
        0,
        u8::try_from(value.len()).unwrap(),
        0x0b,
        0x9e,
        hi,
        lo,
    ];
    bytes.extend_from_slice(value);
    bytes
}

impl Harness {
    async fn ready(&mut self, count: usize, api: [u8; 2]) {
        for _ in 0..count {
            let packet = self.outbound.recv().await.unwrap();
            let command = id(&packet);
            let value: &[u8] = match command {
                0x0002 => &api,
                0x0003 => &[1, 0, 0, 0, 80, 81, 82, 0, 0],
                0x0004 => &[1, 0, 0, 1, 0, 0],
                0x0009 => &[0, 30, 0],
                _ => &[0],
            };
            self.inbound.send(reply(command, value)).await.unwrap();
        }
        tokio::task::yield_now().await;
    }

    async fn set(
        &self,
        setting: CambridgeSetting,
    ) -> oneshot::Receiver<Result<WriteOutcome, crate::ApiError>> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(Setting::Cambridge(setting), tx))
            .await
            .unwrap();
        rx
    }
}

#[tokio::test(start_paused = true)]
async fn mismatched_ambient_readback_and_set_ack_never_confirm() {
    let mut h = harness("Melomania X100");
    h.ready(7, [1, 17]).await;
    let result = h.set(CambridgeSetting::AmbientMode(3)).await;
    assert_eq!(id(&h.outbound.recv().await.unwrap()), 0x000f);
    h.inbound.send(reply(0x000f, &[3])).await.unwrap();
    assert_eq!(id(&h.outbound.recv().await.unwrap()), 0x0010);
    h.inbound.send(reply(0x0010, &[1])).await.unwrap();
    assert_eq!(result.await.unwrap().unwrap(), WriteOutcome::NotConfirmed);
}

#[tokio::test(start_paused = true)]
async fn unavailable_optional_controls_are_rejected() {
    let mut h = harness("Melomania X100");
    h.ready(7, [1, 17]).await;
    for setting in [
        CambridgeSetting::Mono(true),
        CambridgeSetting::SleepMode(true),
        CambridgeSetting::Loudness(true),
        CambridgeSetting::SideTone(true),
    ] {
        assert!(h.set(setting).await.await.unwrap().is_err());
    }
    assert!(h.outbound.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn model_capability_alone_does_not_override_api_version() {
    let mut h = harness("Melomania P100 SE");
    h.ready(7, [1, 13]).await;
    assert!(
        h.set(CambridgeSetting::Loudness(true))
            .await
            .await
            .unwrap()
            .is_err()
    );
    assert!(
        h.set(CambridgeSetting::SideTone(true))
            .await
            .await
            .unwrap()
            .is_err()
    );
    assert!(h.outbound.try_recv().is_err());
}

#[test]
fn legacy_a100_cannot_access_new_anc_command() {
    use dc_protocol::cambridge::guard::{encode, encode_connect};
    assert!(encode(0x000f, &[1]).is_err());
    assert!(encode_connect("Melomania A100", 0x000f, &[1]).is_err());
}

#[tokio::test(start_paused = true)]
async fn delayed_previous_read_after_new_read_cannot_confirm_write() {
    let mut h = harness("Melomania X100");
    h.ready(7, [1, 17]).await;
    let mut result = h.set(CambridgeSetting::AmbientMode(3)).await;
    assert_eq!(id(&h.outbound.recv().await.unwrap()), 0x000f);
    assert_eq!(id(&h.outbound.recv().await.unwrap()), 0x0010);
    // A duplicate response from the startup read arrives after the post-write read was sent.
    // Without correlation, the matching value is not proof it answers the newer request.
    h.inbound.send(reply(0x0010, &[3])).await.unwrap();
    tokio::task::yield_now().await;
    assert!(matches!(
        result.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    assert_eq!(result.await.unwrap().unwrap(), WriteOutcome::NotConfirmed);
}

#[tokio::test(start_paused = true)]
async fn timeout_quarantines_late_replies_until_explicit_refresh() {
    use super::LATE_REPLY_QUARANTINE;
    use std::time::Duration;
    async fn next(h: &mut Harness) -> Vec<u8> {
        tokio::time::timeout(Duration::from_secs(2), h.outbound.recv())
            .await
            .expect("request should arrive")
            .expect("session should remain open")
    }
    let mut h = harness("Melomania X100");
    h.ready(7, [1, 17]).await;
    let result = h.set(CambridgeSetting::AmbientMode(3)).await;
    assert_eq!(id(&next(&mut h).await), 0x000f);
    assert_eq!(id(&next(&mut h).await), 0x0010);
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(10), result)
            .await
            .expect("write should finish")
            .unwrap()
            .unwrap(),
        WriteOutcome::NotConfirmed
    );

    // The late answer cannot make a new change safe, even if its value matches.
    h.inbound.send(reply(0x0010, &[3])).await.unwrap();
    tokio::task::yield_now().await;
    assert!(
        h.set(CambridgeSetting::AmbientMode(1))
            .await
            .await
            .unwrap()
            .is_err()
    );
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    for _ in 0..6 {
        let packet = next(&mut h).await;
        let command = id(&packet);
        assert_ne!(command, 0x0010);
        let value: &[u8] = match command {
            0x0002 => &[1, 17],
            0x0003 => &[1, 0, 0, 0, 80, 81, 82, 0, 0],
            0x0004 => &[1, 0, 0, 1, 0, 0],
            0x0009 => &[0, 30, 0],
            _ => &[0],
        };
        h.inbound.send(reply(command, value)).await.unwrap();
        tokio::task::yield_now().await;
    }
    tokio::time::advance(
        LATE_REPLY_QUARANTINE
            .checked_add(Duration::from_secs(1))
            .unwrap(),
    )
    .await;
    tokio::task::yield_now().await;
    assert!(
        h.outbound.try_recv().is_err(),
        "no automatic read or write retry"
    );
    assert!(
        h.set(CambridgeSetting::AmbientMode(1))
            .await
            .await
            .unwrap()
            .is_err()
    );

    h.commands.send(SessionCommand::Refresh).await.unwrap();
    for _ in 0..7 {
        let packet = next(&mut h).await;
        let command = id(&packet);
        let value: &[u8] = match command {
            0x0002 => &[1, 17],
            0x0003 => &[1, 0, 0, 0, 80, 81, 82, 0, 0],
            0x0004 => &[1, 0, 0, 1, 0, 0],
            0x0009 => &[0, 30, 0],
            _ => &[0],
        };
        h.inbound.send(reply(command, value)).await.unwrap();
        tokio::task::yield_now().await;
    }
    tokio::task::yield_now().await;
    let result = h.set(CambridgeSetting::AmbientMode(1)).await;
    assert_eq!(id(&next(&mut h).await), 0x000f);
    for _ in 0..2 {
        assert_eq!(id(&next(&mut h).await), 0x0010);
        h.inbound.send(reply(0x0010, &[1])).await.unwrap();
    }
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(10), result)
            .await
            .expect("write should finish")
            .unwrap()
            .unwrap(),
        WriteOutcome::Confirmed
    );
}
