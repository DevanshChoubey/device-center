//! Synthetic Aerox 3 Wireless Gen 2 conversations. The scripts describe every report sent,
//! independently of the production encoders.

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

// provenance: derived-doc, GG 1.1.5 mouse and Nordic receiver reports and layout, 2026-12-28.
// https://github.com/DevanshChoubey/device-center/blob/b8c9cb86f8dbf6b68cd39ffab9094dc3f50441c2/docs/research/input/aerox-gen2-lighting.md#reports
const CABLE: u16 = 0x1892;
const RECEIVER: u16 = 0x1890;
const BLUE: Sending = Sending::Onboard(LiveLights::Colour {
    zone: LiveZone::All,
    colour: Colour {
        r: 1,
        g: 12,
        b: 255,
    },
});
const LAYOUT: [u8; 32] = [
    3, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 255, 0, 0, 0, 0, 2, 0, 0, 255, 0, 0, 0, 0, 3, 0,
    0, 0,
];

fn program(rgb: [u8; 3], animation: u8) -> [u8; 56] {
    let mut bytes = [0; 56];
    for (index, zone) in (0_u8..3).zip(bytes.as_chunks_mut::<16>().0) {
        zone[..8].fill(255);
        zone[8..11].copy_from_slice(&rgb);
        zone[11] = index;
    }
    bytes[48] = animation;
    bytes
}

struct Step {
    sent: Vec<u8>,
    reply: Vec<u8>,
}

fn step(request: &[u8], data: &[u8]) -> Step {
    let mut sent = vec![0];
    sent.extend_from_slice(request);
    sent.resize(65, 0);
    let mut reply = vec![0, request[0]];
    reply.extend_from_slice(data);
    reply.resize(65, 0);
    Step { sent, reply }
}

fn check(product: u16) -> Vec<Step> {
    let read = if product == RECEIVER { 0xE0 } else { 0xA0 };
    let mut steps = vec![
        step(&[read, 32, 0x74, 0], &LAYOUT),
        step(&[read, 56, 0x94, 0], &program([0; 3], 1)),
    ];
    if product == RECEIVER {
        steps.push(step(&[0xA0, 32, 0x74, 0], &LAYOUT));
        steps.push(step(&[0xA0, 56, 0x94, 0], &program([0; 3], 1)));
    }
    steps
}

fn save(product: u16) -> Vec<Step> {
    let mut steps = check(product);
    let (read, stage, commit, release) = if product == RECEIVER {
        (0xE0, 0x60, 0x51, 0x62)
    } else {
        (0xA0, 0x20, 0x11, 0x22)
    };
    let blue = program([1, 12, 255], 0);
    let mut write = vec![stage, 56, 0x94, 0];
    write.extend_from_slice(&blue);
    for request in [&write[..], &[commit, 2]] {
        steps.push(step(request, &[0]));
        steps.push(step(&[read, 56, 0x94, 0], &blue));
        if product == RECEIVER {
            steps.push(step(&[0xA0, 56, 0x94, 0], &blue));
        }
    }
    steps.push(step(&[release, 0xFF], &[0]));
    steps
}

#[derive(Clone)]
struct Mouse {
    product: u16,
    replies: Vec<Vec<u8>>,
    sent: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        Ok(vec![Interface {
            model: find(0x1038, self.product).unwrap(),
            ids: (0x1038, self.product),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let command = frame.bytes()[1];
        self.1 = if matches!(command, 0xD2 | 0x92) {
            // The service asks for the battery when it first sees the mouse.
            step(&[command], &[0x14]).reply
        } else {
            let mut sent = self.0.sent.lock().unwrap();
            let reply = self.0.replies.get(sent.len()).cloned().unwrap_or_default();
            sent.push(frame.bytes().to_vec());
            reply
        };
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.1))
    }
}

fn run(product: u16, what: Sending, steps: Vec<Step>) -> Result<SentNote, ApiError> {
    talk::QUICK.set(true);
    let sent = Arc::new(Mutex::new(Vec::new()));
    let (expected, replies): (Vec<_>, Vec<_>) =
        steps.into_iter().map(|s| (s.sent, s.reply)).unzip();
    let bus = Box::new(Mouse {
        product,
        replies,
        sent: Arc::clone(&sent),
    });
    let clock = Clock::fixed(Timestamp::from_millis(7000));
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    let result = service.send_unread(id, what).wait();
    assert_eq!(*sent.lock().unwrap(), expected);
    assert_eq!(service.last_sent(id), result.as_ref().ok().copied());
    assert!(!service.can_keep(id));
    result
}

#[test]
fn sending_lighting_checks_each_copy_before_and_after_commit() {
    for product in [CABLE, RECEIVER] {
        assert_eq!(run(product, BLUE, save(product)).unwrap().what, BLUE);
    }
}

#[test]
fn sending_lighting_never_touches_the_first_generation() {
    assert!(run(0x1838, BLUE, vec![]).is_err());
}

#[test]
fn an_unknown_layout_or_program_on_either_side_prevents_staging() {
    for end in 1..=4 {
        let mut steps = check(RECEIVER);
        steps.truncate(end);
        steps.last_mut().unwrap().reply[2] = 0;
        assert!(run(RECEIVER, BLUE, steps).is_err());
    }
}

#[test]
fn one_zone_cannot_replace_an_animation_or_overwrite_another_zone_in_the_mirror() {
    let one = Sending::Onboard(LiveLights::Colour {
        zone: LiveZone::Top,
        colour: Colour { r: 1, g: 2, b: 3 },
    });
    assert!(run(CABLE, one, check(CABLE)).is_err());
    let mut steps = check(RECEIVER);
    steps[1] = step(&[0xE0, 56, 0x94, 0], &program([1, 2, 3], 0));
    steps[3] = step(&[0xA0, 56, 0x94, 0], &program([4, 5, 6], 0));
    assert!(run(RECEIVER, one, steps).is_err());
}

#[test]
fn changing_all_zones_can_reconcile_different_colours_and_modes() {
    let mut steps = save(RECEIVER);
    steps[3] = step(&[0xA0, 56, 0x94, 0], &program([4, 5, 6], 0));
    assert_eq!(run(RECEIVER, BLUE, steps).unwrap().what, BLUE);
}

#[test]
fn a_different_staged_colour_on_either_side_prevents_commit() {
    for end in [6, 7] {
        let mut steps = save(RECEIVER);
        steps.truncate(end);
        // A valid but different RGB value in the mouse or receiver readback.
        steps.last_mut().unwrap().reply[10] = 99;
        assert!(run(RECEIVER, BLUE, steps).is_err());
    }
}

#[test]
fn a_bad_read_after_commit_does_not_claim_success_or_release_the_preview() {
    for end in [9, 10] {
        let mut steps = save(RECEIVER);
        steps.truncate(end);
        steps.last_mut().unwrap().reply[10] = 99;
        assert!(run(RECEIVER, BLUE, steps).is_err());
    }
}

#[test]
fn a_missing_stage_commit_or_release_receipt_stops_without_retrying() {
    for (product, end) in [
        (CABLE, 3),
        (CABLE, 5),
        (CABLE, 7),
        (RECEIVER, 5),
        (RECEIVER, 8),
        (RECEIVER, 11),
    ] {
        let mut steps = save(product);
        steps.truncate(end);
        steps.last_mut().unwrap().reply.clear();
        assert!(run(product, BLUE, steps).is_err());
    }
}
