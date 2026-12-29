//! A change counts only when the mouse says the new value afterwards: a Ninjutso TEN and a Glorious Model O 3 in the service. Both are made up; they
//! answer in the form that `dc_protocol::input`'s tests of `ninjutso` and `glorious` have from the sources named there.

use std::collections::BTreeMap;

use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::*;

/// What a mouse does with a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keeps {
    What,
    /// It says the old value.
    Nothing,
    /// It says a third one.
    Another,
}

struct State {
    ids: (u16, u16),
    /// Its answers, by the number of the question.
    says: BTreeMap<u16, Vec<u8>>,
    keeps: Keeps,
    changes: Vec<Vec<u8>>,
}

const TEN: (u16, u16) = (0x093A, 0xE020);
const O3: (u16, u16) = (0x3794, 0xA312);

impl State {
    /// The number of the question whose answer a change changes, and what it is then.
    fn keep(&mut self, question: u16, new: Vec<u8>, another: &[u8]) {
        match self.keeps {
            Keeps::What => self.says.insert(question, new),
            Keeps::Nothing => None,
            Keeps::Another => self.says.insert(question, another.to_vec()),
        };
    }

    fn ninjutso(&mut self, asked: &[u8]) -> Vec<u8> {
        let command = u16::from(asked[1]);
        if let Some(value) = self.says.get(&command) {
            return [&[6, asked[1], 0, 0, 0, 0, 1, 0][..], value].concat();
        }
        self.changes.push(asked[1..10].to_vec());
        self.keep(command + 1, vec![asked[8]], &[2]);
        Vec::new()
    }

    fn glorious(&mut self, asked: &[u8]) -> Vec<u8> {
        let command = u16::from_be_bytes([asked[1], asked[2]]);
        let length = usize::from(asked[3]);
        let mut value = self.says.get(&command).cloned();
        // The six stages have one number.
        if let (Some(stage), 0xBB8F) = (&mut value, command) {
            stage[0] = asked[4];
        }
        if let Some(value) = value {
            let length = u8::try_from(value.len()).unwrap();
            return [&asked[..3], &[length], &value].concat();
        }
        self.changes.push(asked[1..4 + length].to_vec());
        let question = command | 0x80;
        self.keep(question, asked[4..4 + length].to_vec(), &[0x01, 0xF4]);
        Vec::new()
    }

    fn respond(&mut self, asked: &[u8]) -> Vec<u8> {
        let mut said = if self.ids == TEN {
            self.ninjutso(asked)
        } else {
            self.glorious(asked)
        };
        if said.is_empty() {
            said.push(asked[0]);
        }
        said.resize(asked.len(), 0);
        said
    }
}

#[derive(Clone)]
struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(ids: (u16, u16), keeps: Keeps, says: &[(u16, &[u8])]) -> Self {
        let says = says.iter().map(|(c, value)| (*c, value.to_vec())).collect();
        let changes = Vec::new();
        Self(Arc::new(Mutex::new(State {
            ids,
            says,
            keeps,
            changes,
        })))
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let ids = self.0.lock().unwrap().ids;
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

struct Link(Mouse, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        self.1 = self.0.0.lock().unwrap().respond(frame.bytes());
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

/// Sets the rate to 4000 or 250 Hz: what comes of it, the rate that is shown then, and what was sent.
fn set_rate(mouse: &Mouse, hz: u16) -> (bool, InputSetting, Vec<Vec<u8>>) {
    let clock = Clock::fixed(Timestamp::from_millis(0));
    talk::QUICK.set(true);
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock.clone(), Arc::new(|| {}), true).unwrap();
    service.listed().wait().unwrap();
    let id = service.snapshots().remove(0).peripheral.id;
    service.read_settings(id).wait().unwrap();
    clock.advance(2_000);
    let done = service.set(id, InputSetting::PollingRate(hz)).wait();
    let settings = service.snapshots().remove(0).settings.unwrap();
    let Some(Reading::Value { value, .. }) = settings.values.get(&InputField::PollingRate) else {
        panic!("it has a rate: {done:?}");
    };
    let sent = mouse.0.lock().unwrap().changes.clone();
    let done = done == Ok(WriteOutcome::Confirmed);
    (done, value.shown().clone(), sent)
}

const HZ: fn(u16) -> InputSetting = InputSetting::PollingRate;

#[test]
fn a_change_of_a_ninjutso_mouse_counts_only_when_it_says_so() {
    for (keeps, done, shown) in [
        (Keeps::What, true, 4000),
        (Keeps::Nothing, false, 1000),
        (Keeps::Another, false, 2000),
    ] {
        let says: [(u16, &[u8]); 11] = [
            (17, &[0]),
            (18, &[93]),
            (16, &[1]),
            (30, &[1]),
            (28, &[0]),
            (4, &[7, 0, 0]),
            (6, &[1]),
            (8, &[1]),
            (14, &[1]),
            (25, &[2]),
            (19, &[1]),
        ];
        let mouse = Mouse::new(TEN, keeps, &says);
        let once = vec![vec![5, 0, 0, 1, 0, 1, 1, 3, 0]];
        assert_eq!(set_rate(&mouse, 4000), (done, HZ(shown), once), "{keeps:?}");
    }
}

const GLORIOUS: [(u16, &[u8]); 10] = [
    (0xBB82, &[2, 0x50, 0x0F, 0xA0, 1, 0x4C, 0x0F, 0xA0]),
    (0xAA80, &[1, 3, 3]),
    (0xBB84, &[0, 4, 0x93, 0xE0, 0, 0, 0xEA, 0x60]),
    (0xBB89, &[1]),
    (0xBB8D, &[3, 0xE8]),
    (0xBB8E, &[0x0F, 0xA0]),
    (0xBB8F, &[0, 1, 0x90, 0, 0, 0xFF, 0, 0, 0xFF]),
    (0xBB90, &[1]),
    (0xBB95, &[1]),
    (0xBB99, b"MOUSE_O3_WIRELESS"),
];

#[test]
fn a_change_of_a_glorious_mouse_counts_only_when_it_says_so() {
    for (keeps, done, shown) in [
        (Keeps::What, true, 250),
        (Keeps::Nothing, false, 1000),
        (Keeps::Another, false, 500),
    ] {
        let mouse = Mouse::new(O3, keeps, &GLORIOUS);
        let (confirmed, now, sent) = set_rate(&mouse, 250);
        assert_eq!((confirmed, now), (done, HZ(shown)), "{keeps:?}");
        assert_eq!(sent.len(), 1, "{sent:02x?}");
        assert!(sent[0].ends_with(&[0, 250]));
    }
}
