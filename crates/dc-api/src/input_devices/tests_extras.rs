//! The knobs, layout options and times of a made-up Vial keyboard: synthetic, in the layout `docs/input-id-audit.md` describes. These
//! tests are about what the service keeps and says; the messages have their own in `dc-protocol`.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "small numbers of a made-up keyboard"
)]

use dc_core::Timestamp;
use dc_protocol::input::{Frame, via};
use dc_transport::input::{HidError, InputLink};

use super::*;

/// Two keys, one knob and "Split Backspace", packed with the xz of Python 3.
#[rustfmt::skip]
const PACKED: &[u8] = &[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00, 0x00, 0x04, 0xE6, 0xD6, 0xB4, 0x46, 0x02, 0x00, 0x21, 0x01, 0x16, 0x00, 0x00, 0x00, 0x74, 0x2F, 0xE5, 0xA3, 0xE0, 0x00, 0x93, 0x00, 0x67, 0x5D, 0x00, 0x3D, 0x88, 0x89, 0xA6, 0x54, 0x75, 0x0A, 0x36, 0xE1, 0x82, 0xAE, 0xFA, 0x7A, 0x1A, 0xA6, 0xFC, 0xA2, 0xED, 0x49, 0x46, 0xC6, 0xC6, 0x5E, 0x71, 0x77, 0xBB, 0xD0, 0x57, 0x35, 0x30, 0x6F, 0xB1, 0x01, 0x1E, 0xC6, 0xA2, 0x57, 0x43, 0xCE, 0xC0, 0xC5, 0x3D, 0xEE, 0x53, 0xEF, 0xBE, 0xEF, 0x46, 0x79, 0x22, 0x5F, 0xA2, 0x3B, 0x7A, 0x9E, 0x5F, 0x08, 0x15, 0x2E, 0x6D, 0x8F, 0x33, 0x6E, 0x32, 0x2D, 0x90, 0x28, 0x24, 0xAD, 0xC9, 0x2B, 0x80, 0xEA, 0x83, 0x38, 0xC0, 0xB8, 0xBB, 0xED, 0x03, 0xBB, 0x11, 0x1A, 0x76, 0x2C, 0xFF, 0x9B, 0x6B, 0x30, 0x9B, 0xD8, 0xC0, 0x7A, 0x54, 0x12, 0xDC, 0x52, 0xB9, 0x68, 0xCD, 0xC7, 0x53, 0x00, 0x00, 0x00, 0xE8, 0x57, 0x7F, 0x5D, 0x9F, 0x25, 0x44, 0xBA, 0x00, 0x01, 0x83, 0x01, 0x94, 0x01, 0x00, 0x00, 0xDF, 0x87, 0xF1, 0x55, 0xB1, 0xC4, 0x67, 0xFB, 0x02, 0x00, 0x00, 0x00, 0x00, 0x04, 0x59, 0x5A];

const VOLUME_DOWN: u16 = 0x00AA;
const VOLUME_UP: u16 = 0x00A9;

#[derive(Default)]
struct State {
    knob: [u16; 2],
    layout: u8,
    term: u16,
    writes: usize,
    /// It takes a change and does not keep it.
    deaf: bool,
    unplugged: bool,
    dir: std::path::PathBuf,
    /// Whether the file with the old value was there when a change came.
    kept: Vec<bool>,
}

#[derive(Clone, Default)]
struct Keyboard(Arc<Mutex<State>>);

impl Keyboard {
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl State {
    /// Whether it takes this change.
    fn takes(&mut self) -> bool {
        self.writes += 1;
        let file = std::fs::read_to_string(self.dir.join("extras.json"));
        self.kept.push(file.is_ok_and(|t| t.contains("\"value\":")));
        !self.deaf
    }

    fn respond(&mut self, sent: &[u8]) -> Vec<u8> {
        let asked = &sent[1..];
        let mut said = sent.to_vec();
        let mut put = |bytes: &[u8]| said[1..=bytes.len()].copy_from_slice(bytes);
        match asked {
            [0x01, ..] => put(&[1, 0, 9]),
            [0x11, ..] => put(&[0x11, 1]),
            [0x02, 0x02, ..] => put(&[2, 2, 0, 0, 0, self.layout]),
            [0x03, 0x02, _, _, _, layout, ..] => {
                if self.takes() {
                    self.layout = *layout;
                }
            }
            [0xFE, 0x00, ..] => put(&[6, 0, 0, 0]),
            [0xFE, 0x01, ..] => put(&u32::try_from(PACKED.len()).unwrap().to_le_bytes()),
            [0xFE, 0x02, part, ..] => {
                let from = usize::from(*part) * 32;
                put(&PACKED[from..PACKED.len().min(from + 32)]);
            }
            [0xFE, 0x03, ..] => put(&self.knob.map(u16::to_be_bytes).concat()),
            [0xFE, 0x04, _, _, way, high, low, ..] => {
                if self.takes() {
                    self.knob[usize::from(*way)] = u16::from_be_bytes([*high, *low]);
                }
            }
            [0xFE, 0x09, 0, ..] => {
                let mut list = [0xFF; 32];
                list[..2].copy_from_slice(&[7, 0]);
                put(&list);
            }
            [0xFE, 0x0A, 7, ..] => {
                let [low, high] = self.term.to_le_bytes();
                put(&[0, low, high]);
            }
            [0xFE, 0x0B, 7, 0, low, high, ..] => {
                if self.takes() {
                    self.term = u16::from_le_bytes([*low, *high]);
                }
                put(&[0]);
            }
            _ => put(&[0xFF]),
        }
        said
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let one = Interface {
            model: &via::MODEL,
            ids: (0xFEED, 0x1234),
            name: Some("Hobby Board".to_owned()),
            identity: b"SYNTHETIC-SERIAL".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        };
        Ok(self.with(|k| if k.unplugged { vec![] } else { vec![one] }))
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Link(self.clone(), Vec::new())))
    }
}

struct Link(Keyboard, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.with(|k| k.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(std::mem::take(&mut self.1))
    }
}

const LEFT: Extra = Extra::Knob {
    layer: 0,
    knob: 0,
    right: false,
};
const TERM: Extra = Extra::Tap(Tap::Term);
const BACKSPACE: Extra = Extra::Layout(0);

fn service(keyboard: &Keyboard, dir: &std::path::Path) -> (InputDevices, DeviceId) {
    talk::QUICK.set(true);
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir);
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    (service, id)
}

fn keyboard(dir: &std::path::Path) -> Keyboard {
    let keyboard = Keyboard::default();
    keyboard.with(|k| {
        k.knob = [VOLUME_DOWN, VOLUME_UP];
        k.term = 200;
        k.dir = dir.to_owned();
    });
    keyboard
}

fn view(service: &InputDevices, id: DeviceId, which: Extra) -> ExtraView {
    let all = service.extras(id).unwrap().all;
    all.into_iter().find(|v| v.which == which).unwrap()
}

#[test]
fn the_old_value_is_on_the_disk_first_and_can_be_put_back_by_the_next_run() {
    let dir = tempfile::tempdir().unwrap();
    let keyboard = keyboard(dir.path());
    let (service_, id) = service(&keyboard, dir.path());
    assert!(
        service_.set_extra(id, TERM, 250).wait().is_err(),
        "not read"
    );
    service_.read_extras(id).wait().unwrap();
    assert_eq!(service_.extras(id).unwrap().all.len(), 4);
    assert_eq!(keyboard.with(|k| k.writes), 0);
    let mute = extra_code(&ExtraTakes::Keys, KeyChange::Media(MediaKey::Mute)).unwrap();
    for (which, new) in [(TERM, 250), (BACKSPACE, 1), (LEFT, mute)] {
        let old = view(&service_, id, which).value.unwrap();
        let end = service_.set_extra(id, which, new).wait();
        assert_eq!(end, Ok(WriteOutcome::Confirmed));
        let now = view(&service_, id, which);
        assert_eq!((now.value.clone(), now.original), (Ok(new), Some(old)));
        assert!(now.is_changed());
    }
    assert_eq!(keyboard.with(|k| k.kept.clone()), [true; 3]);
    // A second change does not touch the original.
    service_.set_extra(id, TERM, 300).wait().unwrap();
    drop(service_);
    let (service_, id) = service(&keyboard, dir.path());
    service_.read_extras(id).wait().unwrap();
    for which in [TERM, BACKSPACE, LEFT] {
        let end = service_.put_extra_back(id, which).wait();
        assert_eq!(end, Ok(WriteOutcome::Confirmed));
        assert!(!view(&service_, id, which).is_changed());
    }
    let now = keyboard.with(|k| (k.term, k.layout, k.knob));
    assert_eq!(now, (200, 0, [VOLUME_DOWN, VOLUME_UP]));
}

#[test]
fn nothing_counts_that_the_keyboard_does_not_say() {
    let dir = tempfile::tempdir().unwrap();
    let keyboard = keyboard(dir.path());
    let (service, id) = service(&keyboard, dir.path());
    service.read_extras(id).wait().unwrap();
    keyboard.with(|k| k.deaf = true);
    let end = service.set_extra(id, TERM, 250).wait();
    assert_eq!(end, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(view(&service, id, TERM).value, Ok(200));
    // Somebody else changed it since it was read: nothing is sent, and no wrong old value is kept.
    keyboard.with(|k| (k.deaf, k.layout) = (false, 1));
    let writes = keyboard.with(|k| k.writes);
    let two = service.set_extra(id, BACKSPACE, 1).wait();
    assert_eq!(two, Ok(WriteOutcome::Confirmed), "it has it already");
    keyboard.with(|k| k.knob[0] = VOLUME_UP);
    let end = service.set_extra(id, LEFT, 4).wait().unwrap_err();
    assert!(end.to_string().contains("Read it again"), "{end}");
    assert_eq!(keyboard.with(|k| k.writes), writes);
    service.read_extras(id).wait().unwrap();
    assert_eq!(view(&service, id, LEFT).original, None);
    // Values it does not take, and nothing to put back.
    assert!(service.set_extra(id, TERM, 251).wait().is_err());
    assert!(service.set_extra(id, BACKSPACE, 2).wait().is_err());
    assert!(service.put_extra_back(id, LEFT).wait().is_err());
    assert_eq!(keyboard.with(|k| k.writes), writes);
}

#[test]
fn without_a_place_for_the_old_value_nothing_is_changed_and_unplugged_nothing_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    let keyboard = keyboard(dir.path());
    let (service, id) = service(&keyboard, dir.path());
    service.read_extras(id).wait().unwrap();
    std::fs::write(dir.path().join("extras.json"), "not ours").unwrap();
    let end = service.set_extra(id, TERM, 250).wait().unwrap_err();
    assert!(end.to_string().contains("extras.json"), "{end}");
    assert_eq!(keyboard.with(|k| k.writes), 0);
    let file = std::fs::read_to_string(dir.path().join("extras.json"));
    assert_eq!(file.unwrap(), "not ours");
    keyboard.with(|k| k.unplugged = true);
    service.open_devices(false);
    service.open_devices(true);
    service.listed().wait().unwrap();
    assert_eq!(service.extras(id), None);
}

#[test]
fn every_one_has_its_own_name_and_words() {
    let taps = Tap::ALL.map(Extra::Tap);
    let names: BTreeSet<String> = taps.iter().map(|t| extra_name(*t, "")).collect();
    assert_eq!(names.len(), taps.len());
    assert_eq!(extra_name(LEFT, ""), "knob-1-left-layer-1");
    let range = ExtraTakes::Range {
        min: 0,
        max: 500,
        step: 5,
        unit: "ms",
    };
    assert_eq!(extra_value(&range, 200), "200 ms");
    assert_eq!(extra_value(&ExtraTakes::Switch, 1), "on");
}
