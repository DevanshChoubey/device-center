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
                match (self.sleeps, self.mute) {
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

// The bytes: `the_older_mice_with_a_cable_have_words_of_their_own` in `dc-protocol`, `input/unread/tests.rs`.
#[test]
fn an_older_mouse_with_a_cable_is_not_asked_and_takes_what_is_sent() {
    let Rig(mouse, service, id) = rig(0x184C);
    let snapshot = service.snapshots().remove(0);
    assert_eq!(snapshot.state, InputState::On);
    assert_eq!(unread_offers(&snapshot).len(), 2);
    assert!(service.send_unread(id, RATE).wait().is_ok());
    assert!(service.can_keep(id));
    assert!(service.send_unread(id, Sending::Keep).wait().is_ok());
    let sent = [[4, 0, 2, 0, 0, 0, 0], [9, 0, 0, 0, 0, 0, 0]];
    assert_eq!(mouse.changes(), sent);
}

#[test]
fn a_rival_5_tells_its_rate_and_its_dpi_can_only_be_sent() {
    let Rig(mouse, service, id) = rig(0x183C);
    service.read_settings(id).wait().unwrap();
    let snapshot = service.snapshots().remove(0);
    assert_eq!(snapshot.settings.as_ref().unwrap().offers.len(), 1);
    assert_eq!(unread_offers(&snapshot).len(), 1);
    assert!(
        service
            .send_unread(id, Sending::Value(Unread::Dpi, 800))
            .wait()
            .is_ok()
    );
    assert_eq!(mouse.changes(), [[0x2D, 1, 0, 9, 9, 9, 9]]);
}

#[test]
fn what_was_sent_is_told_with_its_time_and_never_as_what_the_mouse_has() {
    let Rig(mouse, service, id) = rig(0x1838);
    let snapshot = service.snapshots().remove(0);
    // Rate, DPI, sleep, dimming, and since 2027-01-01 its three lights.
    assert_eq!(unread_offers(&snapshot).len(), 7);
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
