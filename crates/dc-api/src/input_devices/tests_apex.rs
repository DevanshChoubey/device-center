//! Keys of a keyboard that does not say which of its profiles it uses, with the real conversation for a `SteelSeries` Apex
//! Pro TKL (2023) and a made-up keyboard: synthetic, in the layout `docs/input-id-audit.md` describes. These tests are
//! about what the service keeps and says.

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

const CAPS: KeyPosition = KeyPosition(0x39);
const F1: KeyPosition = KeyPosition(0x3A);

/// What each key does, by its number, where it is not the key itself.
type Changed = BTreeMap<u8, [u8; 5]>;

#[derive(Default)]
struct State {
    /// The profile in use.
    now: Changed,
    writes: usize,
}

#[derive(Clone, Default)]
struct Keyboard(Arc<Mutex<State>>);

impl Keyboard {
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
}

impl State {
    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let fields = frame[3..].chunks(6).take(frame[2].into());
        if frame[0] == 0x36 {
            self.writes = self.writes.saturating_add(1);
            for f in fields {
                self.now.insert(f[0], f[1..].try_into().unwrap());
            }
            return Vec::new();
        }
        let mut answer = vec![0xB6, 0, 0, frame[2]];
        for f in fields {
            let itself = [0x51, f[0], 0, 0, 0];
            answer.push(f[0]);
            answer.extend(self.now.get(&f[0]).unwrap_or(&itself));
        }
        answer.resize(644, 0);
        answer
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let ids = (0x1038, 0x1628);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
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

struct Link(Keyboard, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.with(|k| k.respond(frame.bytes()));
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

#[test]
fn keys_of_another_profile_are_shown_and_not_changed() {
    let dir = tempfile::tempdir().unwrap();
    let keyboard = Keyboard::default();
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    let keys = || service.snapshots().remove(0).keys.unwrap();
    let set = |key, to| {
        clock.advance(2_000);
        service.set_key(id, key, to).wait()
    };
    assert_eq!(set(CAPS, KeyChange::Off), Ok(WriteOutcome::Confirmed));
    assert_eq!((keys().changed.len(), keys().other_keys), (1, None));
    let told = service.snapshots()[0].media_not_tried().unwrap();
    assert!(told.contains("nobody has tried to turn a key off or make it a media key"));

    // Another profile is chosen on the keyboard.
    let other = Changed::from([(0x3B, [0x51, 4, 0, 0, 0])]);
    let first = keyboard.with(|k| std::mem::replace(&mut k.now, other.clone()));
    clock.advance(2_000);
    let refused = |r: Result<WriteOutcome, ApiError>| matches!(r, Err(ApiError::Refused { .. }));
    assert!(refused(service.restore_keys(id).wait()));
    service.read_keys(id).wait().unwrap();
    let now = keys();
    assert!(now.other_keys.is_some() && now.changed.is_empty());
    assert!(now.offers.iter().all(|o| o.read_only.is_some()));
    assert!(refused(set(F1, KeyChange::Off)) && refused(set(CAPS, KeyChange::Original)));
    keyboard.with(|k| assert_eq!((&k.now, k.writes), (&other, 1)));

    // And the first one again.
    keyboard.with(|k| k.now = first);
    service.read_keys(id).wait().unwrap();
    assert_eq!((keys().changed.len(), keys().other_keys), (1, None));
    clock.advance(2_000);
    let back = service.restore_keys(id).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    keyboard.with(|k| assert_eq!(k.now[&0x39], [0x51, 0x39, 0, 0, 0]));
}
