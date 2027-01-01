//! The scan and pairing types of the radio seam: privacy of `Debug` (rule D7) and the trait
//! defaults on platforms with no radio backend.
//!
//! Provenance: the inputs are constructed test values and make no provenance claim (no device
//! output is involved); the expected values are the rule's (D7, spec §5.5), applied to them.

use dc_transport::{
    AdapterState, Answer, BtAddr, Nearby, PairError, PairEvent, PairedDevice, Prompt,
    RecordedTransport, ScanEvent, Transport, parse,
};

fn nearby() -> Nearby {
    Nearby {
        addr: BtAddr([0xDE, 0xAD, 0xBE, 0xEF, 0x12, 0x34]),
        name: Some("Quincy's Secret Buds".into()),
        class: Some(0x0024_0404),
        uuids: Vec::new(),
        modalias: None,
        appearance: None,
        paired: false,
    }
}

#[test]
fn debug_redacts_names_and_addresses() {
    let n = nearby();
    let text = format!("{n:?}");
    assert!(!text.contains("Quincy"), "{text}");
    assert!(!text.to_uppercase().contains("DE:AD"), "{text}");
    assert!(!text.to_uppercase().contains("DEADBEEF"), "{text}");
    assert!(!text.contains("1234"), "{text}");
    let event = format!("{:?}", ScanEvent::Found(n));
    assert!(!event.contains("Quincy"), "{event}");
    let prompt = format!("{:?}", Prompt::ConfirmNumber { passkey: 482_915 });
    assert!(!prompt.contains("482915"), "{prompt}");
}

#[test]
fn debug_redacts_codes_in_answers_and_events() {
    assert!(!format!("{:?}", Answer::Code("1234".into())).contains("1234"));
    let event = PairEvent::Prompt(Prompt::ShowCode {
        code: "519047".into(),
        entered: Some(2),
    });
    assert!(!format!("{event:?}").contains("519047"));
}

#[tokio::test]
async fn default_transport_reports_not_on_this_platform() {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: None,
        modalias: None,
        uuids: Vec::new(),
        connected: true,
        identity_known: true,
    };
    let fixture = parse("").unwrap();
    let transport = RecordedTransport::new(device, fixture);
    let mut scan = transport.scan().await;
    assert!(matches!(
        scan.events.recv().await,
        Some(ScanEvent::Adapter(AdapterState::NotOnThisPlatform))
    ));
    assert!(matches!(
        transport.pair(BtAddr([2, 0, 0, 0, 0, 1])).await,
        Err(PairError::NotOnThisPlatform)
    ));
}
