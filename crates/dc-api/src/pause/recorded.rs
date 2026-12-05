//! The rules on a recorded Galaxy Buds Pro session, through the device manager, on a paused
//! clock.

use std::sync::Arc;
use std::time::Duration;

use dc_core::{Clock, Timestamp};
use dc_protocol::galaxy::frame::{Frame, Framing, encode};
use tokio::time::Instant;

use super::*;
use crate::testing::{self, ReplayOptions};
use crate::{DeviceManager, ManagerConfig};

// derived-upstream: galaxyBudsSocket.js :142-232, :507-690, c7d169b (the fixture's header).
const INIT: &str = include_str!("../../tests/fixtures/buds_pro_init_derived.txt");

/// A battery and wear push (0x60) whose wear byte is `wear`.
// derived-upstream: galaxyBudsSocket.js:_parseStatusUpdate :507-524, c7d169b: the payload of the
// fixture's push at 900 (L 71, R 65, case 40), byte 5 the wear, left in the high nibble and right
// in the low one (galaxyBudsConfig.js GalaxyBudsEarDetectionState :134-140: 1 in the ear, 2 out).
fn wear_push(at_ms: u64, wear: u8) -> String {
    let frame = Frame {
        id: 0x60,
        payload: vec![0x00, 0x47, 0x41, 0x00, 0x00, wear, 0x28, 0x00],
    };
    let bytes = encode(Framing::Standard, &frame).unwrap();
    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{at_ms} in {}\n", hex.join(" "))
}

/// The fixture, then the left earbud out at 1500 and back in at 2100.
fn session(header: &str) -> String {
    let mut text = INIT.replacen("# provenance", &format!("{header}# provenance"), 1);
    text.push_str(&wear_push(1500, 0x21));
    text.push_str(&wear_push(2100, 0x11));
    text
}

/// What the rules ask for, on every change, until `until` ms after the start. Each pause is
/// answered as if one player had been playing.
async fn decide(text: &str, until: u64) -> Vec<PauseAction> {
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let transport = testing::recorded(text, ReplayOptions::default()).unwrap();
    let config = ManagerConfig::new([0; 32]);
    let manager: DeviceManager = testing::start_on(
        &tokio::runtime::Handle::current(),
        transport,
        clock,
        Arc::new(|| {}),
        config,
    );
    let mut changes = manager.subscribe();
    let mut ears = EarPause::default();
    let mut actions = Vec::new();
    let end = start.checked_add(Duration::from_millis(until)).unwrap();
    while tokio::time::timeout_at(end, changes.recv())
        .await
        .is_ok_and(|c| c.is_some())
    {
        for action in ears.check(&manager.devices()) {
            if let PauseAction::Pause { device } = &action {
                ears.paused(*device, vec![PlayerId("music".to_owned())]);
            }
            actions.push(action);
        }
    }
    actions
}

#[tokio::test(start_paused = true)]
async fn an_earbud_out_and_back_pauses_then_resumes() {
    let actions = decide(&session(""), 3000).await;
    let device = match actions.first() {
        Some(PauseAction::Pause { device }) => *device,
        other => panic!("{other:?}"),
    };
    let music = vec![PlayerId("music".to_owned())];
    assert_eq!(
        actions,
        [
            PauseAction::Pause { device },
            PauseAction::Resume {
                device,
                players: music
            }
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_link_lost_while_out_resumes_nothing_and_its_return_pauses_nothing() {
    // The link drops at 1800, while the left earbud is out, and comes back after the first
    // reconnect delay (1 s). The new link's first reading has the right earbud out (the extended
    // status at 40), and the observation ends before that link's own 1500.
    let header = "# disconnect-at-ms: 1800\n";
    let actions = decide(&session(header), 1800 + 1000 + 1400).await;
    assert!(
        matches!(actions.as_slice(), [PauseAction::Pause { .. }]),
        "{actions:?}"
    );
}
