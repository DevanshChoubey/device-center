//! "Send" and keeping, on a made-up `SteelSeries` mouse: synthetic, in the layout of the sources (`docs/input-id-audit.md`).

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

#[derive(Default)]
struct State {
    product: u16,
    /// The receiver answers for a mouse that sleeps, once it was asked for its battery.
    sleeps: bool,
    /// It takes a change and says nothing.
    mute: bool,
    mute_at: Option<usize>,
    unplugged: bool,
    changes: Vec<Vec<u8>>,
    rate: u8,
}

#[derive(Clone, Default)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn changes(&self) -> Vec<Vec<u8>> {
        let end = |c: &Vec<u8>| c[1..8].to_vec();
        self.with(|m| m.changes.iter().map(end).collect())
    }
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let mut answer = match frame[1] {
            question @ (0xD2 | 0x92) => vec![0, question, 0x14],
            // A Rival 3 Gen 2 has settings that can be read.
            0xAB => vec![0, 0xAB, self.rate],
            0xB4 => vec![0, 0xB4, 1, 0, 9, 9],
            0xA3 => vec![0, 0xA3, 50],
            command => {
                self.changes.push(frame.to_vec());
                if command == 0x2B && self.product == 0x1870 {
                    self.rate = frame[2];
                }
                match (
                    self.sleeps,
                    self.mute || self.mute_at == Some(self.changes.len()),
                ) {
                    (true, _) => vec![0, 0x40, 0xFF],
                    (_, true) => return Vec::new(),
                    _ => vec![0, command, 0],
                }
            }
        };
        answer.resize(65, 0);
        answer
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let (product, unplugged) = self.with(|m| (m.product, m.unplugged));
        let one = Interface {
            model: find(0x1038, product).unwrap(),
            ids: (0x1038, product),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        };
        Ok(if unplugged { vec![] } else { vec![one] })
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.with(|m| m.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

struct Rig(Mouse, InputDevices, DeviceId);

fn rig(product: u16) -> Rig {
    talk::QUICK.set(true);
    let mouse = Mouse::default();
    mouse.with(|m| (m.product, m.rate) = (product, 1));
    let clock = Clock::fixed(Timestamp::from_millis(7000));
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    Rig(mouse, service, id)
}

const RATE: Sending = Sending::Value(Unread::PollingRate, 500);

#[test]
fn what_was_sent_is_told_with_its_time_and_never_as_what_the_mouse_has() {
    let Rig(mouse, service, id) = rig(0x1838);
    let snapshot = service.snapshots().remove(0);
    assert_eq!(unread_offers(&snapshot).len(), 4);
    assert_eq!((service.last_sent(id), service.can_keep(id)), (None, false));
    let at = Timestamp::from_millis(7000);
    let note = SentNote { what: RATE, at };
    assert_eq!(service.send_unread(id, RATE).wait(), Ok(note));
    assert_eq!(mouse.changes(), [[0x6B, 1, 0, 0, 0, 0, 0]]);
    assert_eq!(service.last_sent(id), Some(note));
    // The snapshot is as before: no setting, no value.
    assert_eq!(service.snapshots().remove(0).settings, snapshot.settings);
    // It can now be kept, and stays so: nobody said that it was.
    assert!(service.can_keep(id));
    assert!(service.send_unread(id, Sending::Keep).wait().is_ok());
    assert_eq!(mouse.changes()[1][..2], [0x51, 0]);
    assert!(service.can_keep(id));
}

#[test]
fn a_mouse_that_sleeps_or_says_nothing_is_not_called_changed() {
    let Rig(mouse, service, id) = rig(0x1838);
    mouse.with(|m| m.sleeps = true);
    let end = service.send_unread(id, RATE).wait().unwrap_err();
    assert!(end.to_string().contains("did not get this"), "{end}");
    assert_eq!((service.last_sent(id), service.can_keep(id)), (None, false));
    mouse.with(|m| (m.sleeps, m.mute) = (false, true));
    let end = service.send_unread(id, RATE).wait().unwrap_err();
    assert!(end.to_string().contains("Nobody can say"), "{end}");
    assert_eq!(mouse.changes().len(), 2, "each click sends once");
    // It may have come.
    assert!(service.last_sent(id).is_some());
}

#[test]
fn nothing_is_kept_before_something_was_changed_here() {
    let Rig(mouse, service, id) = rig(0x1870);
    assert!(service.send_unread(id, Sending::Keep).wait().is_err());
    assert!(service.send_unread(id, RATE).wait().is_err());
    assert_eq!(mouse.changes().len(), 0);
    service.read_settings(id).wait().unwrap();
    let change = service.set(id, InputSetting::PollingRate(250)).wait();
    assert_eq!(change, Ok(WriteOutcome::Confirmed));
    assert!(service.can_keep(id));
    assert!(service.send_unread(id, Sending::Keep).wait().is_ok());
    assert_eq!(mouse.changes().last().unwrap()[..2], [0x11, 0]);
    // Once it was unplugged there is nothing left to keep.
    mouse.with(|m| m.unplugged = true);
    // It looks at once.
    service.open_devices(false);
    service.open_devices(true);
    service.listed().wait().unwrap();
    assert!(!service.can_keep(id));
}

#[test]
fn a_value_that_is_not_offered_is_not_sent() {
    let Rig(mouse, service, id) = rig(0x1842);
    for what in [
        Sending::Value(Unread::PollingRate, 2000),
        Sending::Value(Unread::SleepAfter, 3),
        Sending::Value(Unread::Dpi, 50),
    ] {
        assert!(service.send_unread(id, what).wait().is_err());
    }
    assert_eq!(mouse.changes().len(), 0);
}

// provenance: derived-upstream, flozz/rivalcfg 77200c92, aerox3_wireless_gen2_{wired,wireless}.py.
// ovurrsl/webGG 13441a9a, aerox3-gen2-driver.ts L402-424 sends each of the three zones in order.
const BLUE: Sending = Sending::Lights(LiveLights::Colour {
    zone: LiveZone::All,
    colour: Colour {
        r: 0,
        g: 12,
        b: 255,
    },
});

#[test]
fn live_lights_do_not_change_the_snapshot_or_enable_keeping() {
    for (product, rgb, rainbow) in [(0x1890, 0x61, 0x62), (0x1892, 0x21, 0x22)] {
        let Rig(mouse, service, id) = rig(product);
        let before = service.snapshots().remove(0);
        assert!(has_live_lights(&before));
        assert_eq!(unread_offers(&before), []);
        assert_eq!(mouse.changes().len(), 0);
        let note = service.send_unread(id, BLUE).wait().unwrap();
        assert_eq!(note.what, BLUE);
        assert_eq!(service.last_sent(id), Some(note));
        let reset = Sending::Lights(LiveLights::Rainbow);
        assert_eq!(service.send_unread(id, reset).wait().unwrap().what, reset);
        assert!(!service.can_keep(id));
        assert!(service.send_unread(id, Sending::Keep).wait().is_err());
        assert_eq!(service.snapshots()[0].settings, before.settings);
        assert_eq!(
            mouse.changes(),
            [
                [rgb, 1, 0, 0, 12, 255, 0],
                [rgb, 1, 1, 0, 12, 255, 0],
                [rgb, 1, 2, 0, 12, 255, 0],
                [rainbow, 255, 0, 0, 0, 0, 0],
            ]
        );
    }
}

#[test]
fn live_lights_stop_when_the_mouse_sleeps_and_never_go_to_gen1() {
    let Rig(mouse, service, id) = rig(0x1890);
    mouse.with(|m| m.sleeps = true);
    assert!(service.send_unread(id, BLUE).wait().is_err());
    assert_eq!(mouse.changes().len(), 1);
    assert_eq!(service.last_sent(id), None);
    let Rig(mouse, service, id) = rig(0x1838);
    assert!(!has_live_lights(&service.snapshots()[0]));
    assert!(service.send_unread(id, BLUE).wait().is_err());
    assert_eq!(mouse.changes().len(), 0);
}

// provenance: synthetic loss of a receipt during the three-report sequence above.
#[test]
fn a_missing_receipt_stops_the_batch_without_claiming_all_zones_were_sent() {
    for lost in 1..=3 {
        let Rig(mouse, service, id) = rig(0x1892);
        mouse.with(|m| m.mute_at = Some(lost));
        let error = service.send_unread(id, BLUE).wait().unwrap_err();
        assert!(
            error.to_string().contains("Some zones may have changed"),
            "{error}"
        );
        assert_eq!(mouse.changes().len(), lost);
        assert_eq!(service.last_sent(id), None);
        assert!(!service.can_keep(id));
    }
}
