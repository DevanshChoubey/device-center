//! Macros, with the real conversations and a made-up mouse that keeps what it is given: a Basilisk V3 Pro on its
//! cable. It is synthetic, built from what `docs/research/stored-macros.md`
//! describes. These tests are about the copies on disk, the order of things, and what the service says.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use dc_core::Timestamp;
use dc_core::macros::HOLD_MS;
use dc_protocol::input::{Frame, find};
use dc_transport::input::{HidError, InputLink};

use super::tests_walk::{Trouble, Truth, Upset, Walked, When, fetched};
use super::*;

type Block = [u8; 7];
const THUMB: KeyPosition = KeyPosition(0x0F);
/// It plays the macro of another program.
const THEIRS: Block = [3, 3, 0, 1, 1, 0, 0];
const DPI: Block = [6, 1, 6, 0, 0, 0, 0];

#[expect(
    clippy::arithmetic_side_effects,
    reason = "places in a report of 90 bytes"
)]
mod sums {
    pub(super) fn place(at: usize) -> usize {
        4 + 2 * at
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Mood {
    #[default]
    Well,
    /// It takes a macro and stores nothing of it.
    Blank,
    /// It takes a long macro and stores only its first part.
    LosesTheRest,
    /// It is gone after this many reports that change something.
    GoneAfter(usize),
    /// It does not keep a change of a button.
    ForgetsButtons,
    /// Another program gives the thumb button its own macro while ours is stored.
    ButtonTaken,
    /// Once the macro is stored another mouse of the model is at its place.
    Exchanged,
}

#[derive(Default)]
struct State {
    /// By profile, layer and button.
    keys: BTreeMap<(u8, u8, u8), Block>,
    macros: BTreeMap<u16, Vec<u8>>,
    /// The class and id of each report that changed something.
    writes: Vec<u16>,
    mood: Mood,
    /// The app's folder: what must be there before a write is looked at in it.
    dir: PathBuf,
    port: &'static str,
    /// It says that it has no memory for macros.
    none: bool,
    /// How many reports it got.
    asked: usize,
    /// How many questions about macros it got.
    asked_macros: usize,
    /// How often it was plugged in. A handle from before is dead.
    plugs: usize,
    /// The handle that asks now; one that was opened later has a higher number.
    link: usize,
    links: usize,
    /// The macros that were begun: the handle that began them, how many bytes were sent, and which.
    sent: BTreeMap<u16, (usize, usize, Vec<u8>)>,
    /// What goes wrong in a random walk.
    upset: Upset,
    /// So many times it refuses to give the length of the second macro.
    refuses_length: usize,
}

#[derive(Clone, Default)]
pub(super) struct Mouse(Arc<Mutex<State>>);

impl Mouse {
    fn new(dir: &Path) -> Self {
        let mouse = Self::default();
        mouse.with(|m| {
            m.dir = dir.to_owned();
            for profile in 0..=5 {
                for layer in 0..=1 {
                    for button in [1, 2, 3, 4, 5, 9, 10] {
                        m.keys
                            .insert((profile, layer, button), [1, 1, button, 0, 0, 0, 0]);
                    }
                    for button in [0x0F, 0x34, 0x35, 0x60, 0x6A, 0x0E] {
                        m.keys.insert((profile, layer, button), DPI);
                    }
                }
            }
            // Of another program.
            m.macros.insert(1, vec![1, 9, 2, 9]);
        });
        mouse
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        // Who asks after it stopped hears why.
        let mut state = match self.0.lock() {
            Ok(state) => state,
            Err(stopped) => panic!(
                "the made-up mouse stopped: {}",
                stopped.get_ref().upset.reason()
            ),
        };
        f(&mut state)
    }

    fn thumb(&self) -> Block {
        self.with(|m| m.keys[&(1, 0, 0x0F)])
    }

    fn writes(&self) -> Vec<u16> {
        self.with(|m| std::mem::take(&mut m.writes))
    }
}

impl State {
    fn files(&self, folder: &str) -> Vec<String> {
        let files = std::fs::read_dir(self.dir.join(folder));
        let files = files.into_iter().flatten().flatten();
        files
            .filter(|f| f.path().extension().is_some_and(|e| e == "json"))
            .map(|f| std::fs::read_to_string(f.path()).unwrap())
            .collect()
    }

    /// The buttons that play this macro.
    fn uses(&self, number: u16) -> Vec<(u8, KeyPosition)> {
        let uses = self
            .keys
            .iter()
            .filter(|(_, b)| played(**b) == Some(number));
        uses.map(|((profile, layer, button), _)| (*profile, at(*layer, *button)))
            .collect()
    }

    /// `None` when it refuses.
    #[expect(clippy::too_many_lines, reason = "one arm for each command")]
    fn said(&mut self, id: u16, a: &[u8]) -> Option<Vec<u8>> {
        let number = u16::from_be_bytes([a[0], a[1]]);
        let count = u16::try_from(self.macros.len()).unwrap().to_be_bytes();
        let mut said = a.to_vec();
        let key = (a[0], a[2], a[1]);
        match id {
            0x0780 => said[1] = 0xD9,
            0x0784 => {}
            0x0584 => said[0] = 1,
            // One profile: every other one is asked the same, which only takes time.
            0x0581 => said[..6].copy_from_slice(&[5, 1, 0, 0, 0, 0]),
            0x028C if self.mood == Mood::Exchanged && self.macros.len() > 1 => {
                self.macros.remove(&2);
                said[3..10].copy_from_slice(self.keys.get(&key)?);
            }
            0x028C => said[3..10].copy_from_slice(self.keys.get(&key)?),
            0x068E if self.none => return None,
            0x068E => {
                said[..14].copy_from_slice(&[0, 100, 0, 4, 0xC0, 0, 0, 4, 0, 0, 0, 0, 0, 0]);
            }
            0x0680 => said[..2].copy_from_slice(&count),
            0x068B => {
                said[2..4].copy_from_slice(&count);
                for (at, n) in self.macros.keys().enumerate() {
                    said[sums::place(at)..][..2].copy_from_slice(&n.to_be_bytes());
                }
            }
            0x0688 if number == 2 && self.refuses_length > 0 => {
                self.refuses_length = self.refuses_length.saturating_sub(1);
                return None;
            }
            0x0688 => {
                let length = u32::try_from(self.macros.get(&number)?.len()).unwrap();
                said[2..6].copy_from_slice(&length.to_be_bytes());
            }
            0x0689 => {
                let from = usize::from(a[5]);
                let part = self
                    .macros
                    .get(&number)?
                    .get(from..)?
                    .get(..usize::from(a[6]))?;
                said[7..][..part.len()].copy_from_slice(part);
            }
            0x0608 if self.upset.walks => {
                let free = !self.macros.contains_key(&number);
                self.upset.must(free, "the number was free");
                self.macros.insert(number, vec![0; usize::from(a[5])]);
                let sent = (self.link, 0, vec![0; usize::from(a[5])]);
                self.sent.insert(number, sent);
            }
            0x0608 => {
                let copies = self.files("macro-copies");
                let kept = copies.iter().any(|c| c.contains("{\"Begun\":0}"));
                let buttons = self.files("key-backups").len() == 1;
                let free = !self.macros.contains_key(&number);
                let upset = &mut self.upset;
                upset.must(kept, "the copy of the macro is on the disk first");
                upset.must(buttons, "and that of the buttons");
                upset.must(free, "the number was free");
                self.macros.insert(number, vec![0; usize::from(a[5])]);
            }
            0x0609 if self.mood == Mood::Blank => {}
            0x0609 if self.mood == Mood::LosesTheRest && a[5] >= 64 => {}
            0x0609 => {
                let (from, length) = (usize::from(a[5]), usize::from(a[6]));
                let bytes = self.macros.get_mut(&number)?;
                bytes[from..][..length].copy_from_slice(&a[7..][..length]);
                if let Some((_, count, sent)) = self.sent.get_mut(&number) {
                    *count = count.saturating_add(length);
                    sent[from..][..length].copy_from_slice(&a[7..][..length]);
                }
                if self.mood == Mood::ButtonTaken {
                    for profile in [0, 1] {
                        self.keys.insert((profile, 0, 0x0F), THEIRS);
                    }
                }
            }
            0x0603 => {
                let free = self.uses(number).is_empty();
                let ours = self.upset.walks || number != 1;
                self.upset.must(free, "no button plays what is deleted");
                self.upset.must(ours, "never one of another program");
                // One opened later could be of another mouse, and bytes that are not all there do not say whose they are.
                let has = self.macros.get(&number);
                let known = self.sent.remove(&number).is_none_or(|(link, count, sent)| {
                    self.link <= link || (count == sent.len() && has == Some(&sent))
                });
                self.upset
                    .must(known, "a part is deleted by the handle that was there");
                self.macros.remove(&number)?;
            }
            0x020C => {
                let block: Block = a[3..10].try_into().unwrap();
                if block[0] == 3 && !self.upset.walks {
                    let copies = self.files("macro-copies");
                    assert!(copies.iter().all(|c| c.contains("\"Whole\"")));
                }
                if self.mood != Mood::ForgetsButtons {
                    self.keys.insert(key, block);
                    self.keys.insert((0, a[2], a[1]), block);
                }
            }
            // What it does not know it refuses; what would change it must be known here.
            other if other & 0x80 != 0 => return None,
            other => panic!("{other:04X}"),
        }
        Some(said)
    }

    fn respond(&mut self, frame: &[u8]) -> Result<VecDeque<Vec<u8>>, HidError> {
        self.asked = self.asked.saturating_add(1);
        self.asked_macros = self.asked_macros.saturating_add((frame[6] == 6).into());
        let id = u16::from_be_bytes([frame[6], frame[7]]);
        let trouble = self.upset.now(id & 0x80 == 0);
        if let Some(Trouble::Meddles(place, key)) = trouble {
            self.macros.insert(place, vec![1, key, 2, key]);
            self.sent.remove(&place);
        }
        if let Some(Trouble::Pulled(arrives)) = trouble {
            if arrives {
                let _ = self.said(id, &frame[8..88]);
            }
            self.plugs = self.plugs.saturating_add(1);
            return Err(HidError::Unplugged);
        }
        if id & 0x80 == 0 {
            if self.mood == Mood::GoneAfter(self.writes.len()) {
                return Err(HidError::Unplugged);
            }
            self.writes.push(id);
        }
        let mut answer = frame.to_vec();
        let refuses = trouble == Some(Trouble::Refuses);
        let before = (self.keys.clone(), self.macros.clone());
        let said = (!refuses).then(|| self.said(id, &frame[8..88])).flatten();
        match trouble {
            Some(Trouble::KeepsNothing) => (self.keys, self.macros) = before,
            // The class of a button is stored, and not which macro; a part of a macro is stored to its middle.
            Some(Trouble::KeepsHalf) if id != 0x0609 => (self.keys, self.macros) = before,
            Some(Trouble::KeepsHalf) => {
                let number = u16::from_be_bytes([frame[8], frame[9]]);
                if let Some(bytes) = self.macros.get_mut(&number) {
                    let half = bytes.len() / 2;
                    bytes[half..].fill(0);
                }
            }
            _ => {}
        }
        match said {
            Some(said) => {
                answer[0] = 2;
                answer[8..88].copy_from_slice(&said);
            }
            None => answer[0] = 3,
        }
        answer[88] = answer[2..88].iter().fold(0, |sum, b| sum ^ b);
        if trouble == Some(Trouble::Garbles) {
            answer[12] ^= 0x10;
        }
        let busy = |answer: &[u8]| {
            let mut busy = answer.to_vec();
            busy[0] = 1;
            busy[8..88].fill(0);
            busy[88] = busy[2..88].iter().fold(0, |sum, b| sum ^ b);
            busy
        };
        Ok(self.upset.answers(trouble, answer, busy))
    }
}

impl InputBus for Mouse {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let port = self.with(|m| m.port);
        // By its cable, where it answers in half the time.
        let ids = (0x1532, 0x00AA);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: format!("SYNTHETIC-SERIAL{port}").into_bytes(),
            node: "made-up".to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        let (plugs, number) = self.with(|m| {
            m.links = m.links.saturating_add(1);
            (m.plugs, m.links)
        });
        Ok(Box::new(Link(self.clone(), VecDeque::new(), plugs, number)))
    }
}

struct Link(Mouse, VecDeque<Vec<u8>>, usize, usize);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        if self.0.with(|m| m.plugs) != self.2 {
            return Err(HidError::Unplugged);
        }
        self.1 = self.0.with(|m| {
            m.link = self.3;
            m.respond(frame.bytes())
        })?;
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(fetched(&mut self.1))
    }
}

/// The macro that these bytes of a button play.
fn played(block: Block) -> Option<u16> {
    match block {
        [3, 3, high, low, ..] | [4, 2, high, low, ..] => Some(u16::from_be_bytes([high, low])),
        _ => None,
    }
}

fn at(layer: u8, button: u8) -> KeyPosition {
    KeyPosition(u16::from_be_bytes([layer, button]))
}

impl Walked for Mouse {
    const BUTTONS: [KeyPosition; 3] = [THUMB, KeyPosition(4), KeyPosition(5)];
    const WALKS: u64 = 4;
    const GROUPS: u64 = 10;
    const GIVES: usize = 150;
    const LONG: std::ops::Range<usize> = 16..25;
    const PLACES: std::ops::Range<u16> = 1..7;
    const OFF: &'static [u8] = &[0; 7];

    fn cut(_: Trouble, n: usize) -> When {
        // The first one makes the macro.
        When::Change(n.saturating_add(1))
    }

    fn made(dir: &Path, port: &'static str) -> Self {
        let mouse = Self::new(dir);
        mouse.with(|m| (m.upset.walks, m.port) = (true, port));
        mouse
    }

    fn truth(&self) -> Truth {
        self.with(|m| {
            let stored = m.keys.iter().filter(|((profile, ..), _)| *profile == 1);
            let of = |(_, layer, button): &(u8, u8, u8)| at(*layer, *button);
            Truth {
                macros: m.macros.clone(),
                uses: stored
                    .clone()
                    .filter_map(|(k, b)| Some((1, of(k), played(*b)?)))
                    .collect(),
                blocks: stored.map(|(k, b)| (of(k), b.to_vec())).collect(),
                settings: Vec::new(),
                damaged: None,
            }
        })
    }

    fn put(&self, place: u16, theirs: Option<u8>) {
        self.with(|m| {
            m.sent.remove(&place);
            match theirs {
                Some(key) => m.macros.insert(place, vec![1, key, 2, key]),
                None => m.macros.remove(&place),
            }
        });
    }

    fn bind(&self, button: KeyPosition, place: u16) {
        let ([layer, button], [high, low]) = (button.0.to_be_bytes(), place.to_be_bytes());
        self.with(|m| {
            for profile in [0, 1] {
                let plays = [3, 3, high, low, 1, 0, 0];
                m.keys.insert((profile, layer, button), plays);
            }
        });
    }

    fn plug_again(&self) {
        self.with(|m| m.plugs = m.plugs.saturating_add(1));
    }

    fn upset<T>(&self, f: impl FnOnce(&mut Upset) -> T) -> T {
        self.with(|m| f(&mut m.upset))
    }

    fn damage(&self, _: Option<u8>) {}

    fn has_rate(&self, _: u16) -> Option<bool> {
        None
    }
}

fn start(mouse: &Mouse) -> (InputDevices, DeviceId) {
    talk::QUICK.set(true);
    let service = InputDevices::with(
        Box::new(mouse.clone()),
        [7; 32],
        // A minute later each time it is asked: the memory rests between two changes.
        ticking(),
        Arc::new(|| {}),
        true,
        Dialogs::REAL,
    )
    .unwrap();
    service.keep_backups_in(&mouse.with(|m| m.dir.clone()));
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    (service, id)
}

fn ticking() -> Clock {
    static NOW: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    let tick = || Timestamp::from_millis(NOW.fetch_add(60_000, Ordering::Relaxed));
    Clock::from_source(Arc::new(tick))
}

fn snapshot(service: &InputDevices) -> InputSnapshot {
    service.snapshots().remove(0)
}

fn macros(service: &InputDevices, id: DeviceId) -> InputMacros {
    service.read_macros(id).wait().unwrap();
    snapshot(service).macros.unwrap().value().unwrap().clone()
}

/// What it had when the last change was over: the service reads it again by itself, before it does anything else.
fn after(service: &InputDevices) -> InputMacros {
    service.listed().wait().unwrap();
    let Some(Reading::Value { value, freshness }) = snapshot(service).macros else {
        panic!("no macros");
    };
    assert!(matches!(freshness, dc_core::Freshness::Snapshot { .. }));
    value
}

/// Types "a" and "b", twice, with a wait of 50 ms after each.
fn ab() -> Macro {
    let step = |usage| MacroStep {
        press: MacroPress::Key(KeyStroke::new(0, usage).unwrap()),
        wait_ms: 50,
    };
    Macro::new(vec![step(4), step(5)], MacroPlay::Times(2)).unwrap()
}

fn store(service: &InputDevices, id: DeviceId) -> Result<MacroEnd, ApiError> {
    service.store_macro(id, THUMB, "Type ab", ab()).wait()
}

// Synthetic, by the steps of docs/research/stored-macros.md: 01 and 02 with the key, 11 with milliseconds.
fn ab_bytes() -> Vec<u8> {
    let hold = u8::try_from(HOLD_MS).unwrap();
    let step = |usage| [1, usage, 0x11, hold, 2, usage, 0x11, 50];
    [step(4), step(5)].concat()
}

#[test]
fn a_macro_is_kept_stored_read_back_and_then_given_to_the_button() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    let before = macros(&service, id);
    assert_eq!((before.most, before.free, before.others), (100, 99, 1));
    assert!(before.stored.is_empty() && !before.unread);
    assert_eq!(mouse.writes(), [0_u16; 0], "reading changes nothing");
    assert_eq!(store(&service, id), Ok(MacroEnd::Done));
    assert_eq!(mouse.writes(), [0x0608, 0x0609, 0x020C]);
    assert_eq!(mouse.with(|m| m.macros[&2].clone()), ab_bytes());
    assert_eq!(mouse.thumb(), [3, 3, 0, 2, 2, 0, 0]);
    let after = after(&service);
    let [stored] = &after.stored[..] else {
        panic!("one is ours");
    };
    assert_eq!(
        (stored.name.as_str(), stored.there),
        ("Type ab", MacroThere::Whole)
    );
    let on = MacroUse {
        profile: 1,
        position: THUMB,
    };
    assert_eq!(
        (stored.on.as_slice(), stored.can_delete),
        (&[on][..], false)
    );
    let now = snapshot(&service);
    assert_eq!(now.macro_stage, None);
    assert_eq!(now.macro_on(THUMB).map(|m| m.id), Some(stored.id));
    let told = now.macros_not_tried().unwrap();
    assert!(told.starts_with("As far as we know, nobody has tried to store a macro"));
    // Only this user can read the copy.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let file = dir.path().join(format!("macro-copies/{}.json", stored.id));
        let mode = std::fs::metadata(file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn the_original_goes_back_and_then_the_macro_can_be_deleted_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    drop(service);
    let (service, id) = start(&mouse);
    mouse.writes();
    let which = macros(&service, id).stored[0].id;
    // While its button plays it nothing is sent.
    assert!(matches!(
        service.delete_macro(id, which).wait(),
        Err(ApiError::Refused { .. })
    ));
    assert_eq!(mouse.writes(), [0_u16; 0]);
    service.read_keys(id).wait().unwrap();
    let back = service.set_key(id, THUMB, KeyChange::Original).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    assert_eq!((mouse.thumb(), mouse.writes()), (DPI, vec![0x020C]));
    let there = after(&service).stored.remove(0);
    assert!(there.on.is_empty() && there.can_delete);
    // It can go on a button again, without being stored again.
    let given = service.give_macro(id, THUMB, which).wait();
    assert_eq!(given, Ok(MacroEnd::Done));
    assert_eq!(mouse.writes(), [0x020C]);
    assert_eq!(after(&service).stored[0].on.len(), 1);
    let all = service.restore_keys(id).wait();
    assert_eq!((all, mouse.thumb()), (Ok(WriteOutcome::Confirmed), DPI));
    mouse.writes();
    let gone = service.delete_macro(id, which).wait();
    assert_eq!(gone, Ok(MacroEnd::Done));
    assert_eq!(mouse.writes(), [0x0603]);
    assert_eq!(after(&service).stored, []);
    assert_eq!(
        mouse.with(|m| m.macros.keys().copied().collect::<Vec<_>>()),
        [1]
    );
    assert_eq!(mouse.with(|m| m.files("macro-copies")).len(), 0);
    let again = service.delete_macro(id, which).wait();
    assert!(matches!(again, Err(ApiError::Refused { .. })));
}

#[test]
fn whatever_goes_wrong_before_the_button_leaves_the_button() {
    for (mood, end) in [
        (Mood::Blank, Ok(MacroEnd::NotKept)),
        (Mood::GoneAfter(1), Ok(MacroEnd::CutOff)),
        (Mood::ForgetsButtons, Ok(MacroEnd::ButtonNotConfirmed)),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mouse = Mouse::new(dir.path());
        let (service, id) = start(&mouse);
        mouse.with(|m| m.mood = mood);
        assert_eq!(store(&service, id), end, "{mood:?}");
        assert_eq!(mouse.thumb(), DPI, "{mood:?}");
        assert_eq!(mouse.with(|m| m.macros[&1].clone()), [1, 9, 2, 9]);
        mouse.with(|m| m.mood = Mood::Well);
        drop(service);
        // After a restart it is told what is there, and what was cut off cannot be deleted.
        let (service, id) = start(&mouse);
        let all = macros(&service, id);
        let there = &all.stored[0];
        if mood == Mood::ForgetsButtons {
            assert_eq!((there.there, there.can_delete), (MacroThere::Whole, true));
        } else {
            assert_eq!((there.there, there.can_delete), (MacroThere::Part, false));
            mouse.writes();
            let refused = service.delete_macro(id, there.id).wait();
            assert!(matches!(refused, Err(ApiError::Refused { .. })), "{mood:?}");
            assert_eq!(mouse.writes(), [0_u16; 0]);
        }
    }
}

#[test]
fn what_another_program_wrote_in_its_place_is_told_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    after(&service);
    mouse.with(|m| m.macros.get_mut(&2).unwrap()[1] = 9);
    mouse.writes();
    let there = macros(&service, id).stored.remove(0);
    assert_eq!((there.there, there.can_delete), (MacroThere::Other, false));
    assert!(service.delete_macro(id, there.id).wait().is_err());
    assert!(
        service
            .give_macro(id, KeyPosition(4), there.id)
            .wait()
            .is_err()
    );
    // Its button plays a macro that is not ours any more, so it stays, as any other.
    service.read_keys(id).wait().unwrap();
    assert!(
        service
            .set_key(id, THUMB, KeyChange::Original)
            .wait()
            .is_err()
    );
    assert_eq!(mouse.writes(), [0_u16; 0]);
}

#[test]
fn a_mouse_without_the_memory_says_so_and_a_copy_that_cannot_be_kept_stops_everything() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    mouse.with(|m| m.none = true);
    let (service, id) = start(&mouse);
    service.read_macros(id).wait().unwrap();
    let said = snapshot(&service).macros.unwrap();
    assert!(matches!(said, Reading::Unsupported { .. }), "{said:?}");
    assert!(store(&service, id).is_err());
    mouse.with(|m| m.none = false);
    // A file where the folder should be.
    std::fs::write(dir.path().join("macro-copies"), b"").unwrap();
    service.read_macros(id).wait().unwrap();
    assert!(store(&service, id).is_err());
    assert_eq!((mouse.writes(), mouse.thumb()), (vec![], DPI));
}

#[test]
fn the_main_buttons_get_no_macro_and_the_wrong_ones_are_refused_before_anything_is_stored() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    for position in [KeyPosition(1), KeyPosition(2), KeyPosition(0x77)] {
        let end = service.store_macro(id, position, "x", ab()).wait();
        assert!(end.is_err(), "{position:?}");
    }
    let middle = MacroStep {
        press: MacroPress::Mouse(MouseButton::Middle),
        wait_ms: 0,
    };
    let new = Macro::new(vec![middle], MacroPlay::Times(1)).unwrap();
    assert!(macros(&service, id).fits(&new).is_err());
    assert!(service.store_macro(id, THUMB, "x", new).wait().is_err());
    assert_eq!(mouse.writes(), [0_u16; 0]);
    assert_eq!(mouse.with(|m| m.files("macro-copies")).len(), 0);
}

#[test]
fn a_report_counts_the_macros_and_says_nothing_of_them() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    after(&service);
    mouse.writes();
    let text = service.check(id).wait().unwrap().text;
    let line = "Macros in the mouse: room for 100, 98 free; 1 of this app, 1 of other programs\n";
    assert!(text.contains(line), "{text}");
    assert!(!text.contains("Type ab"), "{text}");
    assert_eq!(mouse.writes(), [0_u16; 0], "it only reads");
}

#[test]
fn nothing_of_a_macro_is_in_the_debug_of_a_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    after(&service);
    let text = format!("{:?}", snapshot(&service).macros);
    assert!(text.contains("steps: 2"), "{text}");
    assert!(
        !text.contains("KeyStroke") && !text.contains("bytes"),
        "{text}"
    );
}

// ---- What the review of 2026-12-25 found.

#[test]
fn nothing_is_stored_for_a_button_that_plays_the_macro_of_another_program() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    macros(&service, id);
    service.read_keys(id).wait().unwrap();
    // It got it after everything was read.
    mouse.with(|m| {
        for profile in [0, 1] {
            m.keys.insert((profile, 0, 0x0F), THEIRS);
        }
    });
    assert!(matches!(store(&service, id), Err(ApiError::Refused { .. })));
    assert_eq!((mouse.writes(), mouse.thumb()), (vec![], THEIRS));
    assert_eq!(mouse.with(|m| m.files("macro-copies")).len(), 0);
}

#[test]
fn after_a_macro_was_stored_every_failure_says_that_it_is_there() {
    for mood in [Mood::ButtonTaken, Mood::Exchanged] {
        let dir = tempfile::tempdir().unwrap();
        let mouse = Mouse::new(dir.path());
        let (service, id) = start(&mouse);
        macros(&service, id);
        // A copy of the buttons is there, so that they are not read once more in between.
        mouse.with(|m| m.mood = mood);
        let end = store(&service, id);
        let refused = matches!(end, Ok(MacroEnd::ButtonRefused(ApiError::Refused { .. })));
        assert!(refused, "{mood:?}: {end:?}");
        assert!(!mouse.writes().contains(&0x020C), "{mood:?}");
        let expected = if mood == Mood::ButtonTaken {
            THEIRS
        } else {
            DPI
        };
        assert_eq!(mouse.thumb(), expected);
        assert_eq!(mouse.with(|m| m.files("macro-copies")).len(), 1);
    }
}

#[test]
fn the_record_of_a_macro_that_is_not_in_this_mouse_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    service.read_keys(id).wait().unwrap();
    let back = service.set_key(id, THUMB, KeyChange::Original).wait();
    assert_eq!(back, Ok(WriteOutcome::Confirmed));
    let which = after(&service).stored[0].id;
    mouse.writes();
    // Another mouse of the model at the same port, or a moment in which it says nothing of it.
    let there = mouse.with(|m| m.macros.remove(&2)).unwrap();
    let end = service.delete_macro(id, which).wait();
    assert!(matches!(end, Err(ApiError::Refused { .. })), "{end:?}");
    assert_eq!(mouse.writes(), [0_u16; 0]);
    assert_eq!(mouse.with(|m| m.files("macro-copies")).len(), 1);
    // The right one again: it is known as ours.
    mouse.with(|m| m.macros.insert(2, there));
    let again = macros(&service, id).stored.remove(0);
    assert_eq!((again.id, again.can_delete), (which, true));
}

#[test]
fn a_button_that_plays_our_macro_never_becomes_its_own_original() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    drop(service);
    std::fs::remove_dir_all(dir.path().join("key-backups")).unwrap();
    mouse.writes();
    let (service, id) = start(&mouse);
    // Every other button can be changed: only of this one nobody knows what it did.
    let other = service.set_key(id, KeyPosition(4), KeyChange::Off).wait();
    assert_eq!(other, Ok(WriteOutcome::Confirmed));
    service.read_keys(id).wait().unwrap();
    assert_eq!(snapshot(&service).keys.unwrap().no_original, [THUMB]);
    let back = service.set_key(id, THUMB, KeyChange::Original).wait();
    let why = back.err().map_or_default(|e| e.to_string());
    assert!(
        why.contains("what it did before cannot be put back"),
        "{why}"
    );
    let off = service.set_key(id, THUMB, KeyChange::Off).wait();
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    // It stays so when the macro and its record are gone.
    let which = macros(&service, id).stored[0].id;
    assert_eq!(service.delete_macro(id, which).wait(), Ok(MacroEnd::Done));
    drop(service);
    let (service, id) = start(&mouse);
    service.read_keys(id).wait().unwrap();
    assert_eq!(snapshot(&service).keys.unwrap().no_original, [THUMB]);
    // What is known goes back, and what is not known is no failure of that.
    let all = service.restore_keys(id).wait();
    assert_eq!(all, Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.thumb(), [0; 7]);
}

/// A copy as versions before that rule made it: the button played our macro, and that became its original.
fn with_a_bad_copy(dir: &Path, mouse: &Mouse) {
    let (service, id) = start(mouse);
    store(&service, id).unwrap();
    drop(service);
    let file = std::fs::read_dir(dir.join("key-backups")).unwrap().next();
    let file = file.unwrap().unwrap().path();
    let text = std::fs::read_to_string(&file).unwrap();
    // The original of the thumb button in the first layer.
    let mut bad: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut keys = bad["keys"].as_array_mut().unwrap().iter_mut();
    let thumb = keys.find(|k| k["position"] == 15 && k["layer"] == 0);
    thumb.unwrap()["block"] = serde_json::json!([3, 3, 0, 2, 2, 0, 0]);
    std::fs::write(&file, bad.to_string()).unwrap();
    mouse.writes();
}

#[test]
fn a_bad_original_of_an_older_version_has_a_way_out() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    with_a_bad_copy(dir.path(), &mouse);
    let (service, id) = start(&mouse);
    service.read_keys(id).wait().unwrap();
    assert_eq!(snapshot(&service).keys.unwrap().no_original, [THUMB]);
    let set = |change| service.set_key(id, THUMB, change).wait();
    let refused = |end: Result<WriteOutcome, ApiError>| {
        let text = end.err().map_or_default(|e| e.to_string());
        assert!(
            text.contains("what it did before cannot be put back"),
            "{text}"
        );
    };
    // The macro is no original, whether the button plays it or not.
    refused(set(KeyChange::Original));
    assert_eq!(mouse.writes(), [0_u16; 0]);
    assert_eq!(set(KeyChange::Off), Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.thumb(), [0; 7]);
    refused(set(KeyChange::Original));
    let left = KeyChange::Mouse(MouseButton::Left);
    assert_eq!(set(left), Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.writes(), [0x020C, 0x020C]);
    // Nothing plays the macro now, so it can go.
    let there = macros(&service, id).stored.remove(0);
    assert!(there.can_delete);
    assert_eq!(
        service.delete_macro(id, there.id).wait(),
        Ok(MacroEnd::Done)
    );
}

#[test]
fn an_entry_that_is_hidden_is_shown_again_when_its_macro_turns_up() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    let which = after(&service).stored[0].id;
    let hide = || service.hide_macro(id, which).wait();
    assert!(
        matches!(hide(), Err(ApiError::Refused { .. })),
        "it is there"
    );
    for theirs in [None, Some(vec![1, 9, 2, 9])] {
        let ours = mouse.with(|m| m.macros.remove(&2)).unwrap();
        mouse.with(|m| m.macros.extend(theirs.clone().map(|t| (2, t))));
        let one = macros(&service, id).stored.remove(0);
        let expected = if theirs.is_some() {
            MacroThere::Other
        } else {
            MacroThere::Gone
        };
        assert_eq!((one.there, one.can_hide), (expected, true));
        service.listed().wait().unwrap();
        mouse.with(|m| m.asked = 0);
        assert_eq!(hide(), Ok(MacroEnd::Done));
        assert_eq!(
            snapshot(&service).macros.unwrap().value().unwrap().stored,
            []
        );
        assert_eq!(mouse.with(|m| m.asked), 0, "nothing was sent");
        // It stays hidden, and its copy stays.
        assert_eq!(macros(&service, id).stored, []);
        assert_eq!(mouse.with(|m| m.files("macro-copies")).len(), 1);
        // The mouse from before is back.
        mouse.with(|m| m.macros.insert(2, ours));
        let one = macros(&service, id).stored.remove(0);
        assert_eq!((one.id, one.there), (which, MacroThere::Whole));
    }
}

#[test]
fn right_after_storing_the_original_can_go_back() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    macros(&service, id);
    service.read_keys(id).wait().unwrap();
    assert_eq!(store(&service, id), Ok(MacroEnd::Done));
    // The macros are being read again now, and that gives way to this: only the store itself tells whose macro it is.
    let back = service.set_key(id, THUMB, KeyChange::Original).wait();
    assert_eq!((back, mouse.thumb()), (Ok(WriteOutcome::Confirmed), DPI));
    let now = snapshot(&service);
    assert!(now.macro_on(THUMB).is_none());
    let offers = now.keys.unwrap().offers;
    let thumb = offers.iter().find(|o| o.position == THUMB).unwrap();
    assert_eq!(thumb.read_only, None);
}

#[test]
fn giving_and_deleting_count_as_changes_of_the_memory() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    let written = || {
        let file = mouse.with(|m| m.files("key-backups")).remove(0);
        let all: serde_json::Value = serde_json::from_str(&file).unwrap();
        all["written"].as_array().unwrap().len()
    };
    store(&service, id).unwrap();
    assert_eq!(written(), 2, "the macro and its button");
    let which = after(&service).stored[0].id;
    let back = || service.set_key(id, THUMB, KeyChange::Original).wait();
    assert_eq!((back(), written()), (Ok(WriteOutcome::Confirmed), 3));
    service.give_macro(id, THUMB, which).wait().unwrap();
    assert_eq!(written(), 4);
    assert_eq!((back(), written()), (Ok(WriteOutcome::Confirmed), 5));
    service.delete_macro(id, which).wait().unwrap();
    assert_eq!(written(), 6);
}

#[test]
fn the_app_and_dcx_take_turns() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    macros(&service, id);
    let other = std::fs::File::create(dir.path().join("input-devices.lock")).unwrap();
    other.lock().unwrap();
    let refused = |end: Option<ApiError>| {
        let text = end.map_or_default(|e| e.to_string());
        assert!(text.contains("another Device Center"), "{text}");
    };
    refused(store(&service, id).err());
    refused(service.read_macros(id).wait().err());
    let change = service.set_key(id, KeyPosition(4), KeyChange::Off);
    refused(change.wait().err());
    assert_eq!(mouse.writes(), [0_u16; 0]);
    drop(other);
    assert_eq!(store(&service, id), Ok(MacroEnd::Done));
}

// ---- What the second review of 2026-12-25 found.

#[test]
fn a_record_of_another_mouse_of_the_model_says_nothing_of_this_one() {
    let dir = tempfile::tempdir().unwrap();
    let first = Mouse::new(dir.path());
    let (service, id) = start(&first);
    store(&service, id).unwrap();
    drop(service);
    // Another one, where another program made a macro with the same number, which a button plays.
    let second = Mouse::new(dir.path());
    second.with(|m| {
        m.port = "-2";
        m.macros.insert(2, vec![1, 7, 2, 7]);
        for profile in [0, 1] {
            m.keys.insert((profile, 0, 0x0F), [3, 3, 0, 2, 2, 0, 0]);
        }
    });
    let (service, id) = start(&second);
    service.read_keys(id).wait().unwrap();
    service
        .choose_key_copy(id, KeyCopyChoice::New)
        .wait()
        .unwrap();
    assert_eq!(snapshot(&service).keys.unwrap().no_original, []);
    let off = service.set_key(id, KeyPosition(4), KeyChange::Off).wait();
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    // The macro of the other program stays, as any other.
    assert!(service.set_key(id, THUMB, KeyChange::Off).wait().is_err());
}

#[test]
fn a_lock_file_that_cannot_be_opened_stops_only_the_macros() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    std::fs::create_dir(dir.path().join("input-devices.lock")).unwrap();
    let (service, id) = start(&mouse);
    let off = service.set_key(id, KeyPosition(4), KeyChange::Off).wait();
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    assert_eq!(macros(&service, id).free, 99);
    mouse.writes();
    let why = store(&service, id).err().map_or_default(|e| e.to_string());
    assert!(
        why.contains("input-devices.lock") && why.contains("delete that file"),
        "{why}"
    );
    assert_eq!(mouse.writes(), [0_u16; 0]);
}

/// More than the 64 bytes of one report.
fn long() -> Macro {
    let press = MacroPress::Key(KeyStroke::new(0, 4).unwrap());
    let steps = vec![MacroStep { press, wait_ms: 50 }; 10];
    Macro::new(steps, MacroPlay::Times(1)).unwrap()
}

#[test]
fn a_part_is_deleted_only_by_the_handle_from_when_it_was_stored() {
    for unplugged in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mouse = Mouse::new(dir.path());
        let (service, id) = start(&mouse);
        mouse.with(|m| m.mood = Mood::LosesTheRest);
        let end = service.store_macro(id, THUMB, "Long", long()).wait();
        assert_eq!(end, Ok(MacroEnd::NotKept));
        mouse.with(|m| m.mood = Mood::Well);
        let part = after(&service).stored.remove(0);
        assert_eq!((part.there, part.can_delete), (MacroThere::Part, true));
        mouse.writes();
        if unplugged {
            // Out and in again before anybody looked: it can be another mouse of the model.
            mouse.with(|m| m.plugs = 1);
        }
        let end = service.delete_macro(id, part.id).wait();
        if unplugged {
            assert!(end.is_err(), "{end:?}");
            assert_eq!(mouse.writes(), [0_u16; 0]);
            let part = macros(&service, id).stored.remove(0);
            assert_eq!((part.there, part.can_delete), (MacroThere::Part, false));
        } else {
            assert_eq!((end, mouse.writes()), (Ok(MacroEnd::Done), vec![0x0603]));
        }
    }
}

// Found by the random walk.
#[test]
fn a_whole_macro_is_deleted_also_when_an_old_handle_is_dead() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    mouse.with(|m| m.mood = Mood::LosesTheRest);
    let end = service.store_macro(id, THUMB, "Long", long()).wait();
    assert_eq!(end, Ok(MacroEnd::NotKept));
    after(&service);
    // It was there all the same, and is seen whole later.
    let file = mouse.with(|m| m.files("macro-copies")).remove(0);
    let record: serde_json::Value = serde_json::from_str(&file).unwrap();
    let bytes: Vec<u8> = serde_json::from_value(record["copy"]["bytes"].clone()).unwrap();
    mouse.with(|m| m.macros.insert(2, bytes));
    let one = macros(&service, id).stored.remove(0);
    assert_eq!((one.there, one.can_delete), (MacroThere::Whole, true));
    mouse.with(|m| m.plugs = 1);
    assert_eq!(service.delete_macro(id, one.id).wait(), Ok(MacroEnd::Done));
}

// Found by the random walk.
#[test]
fn a_part_is_not_offered_once_the_cable_was_seen_pulled() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    mouse.with(|m| m.mood = Mood::LosesTheRest);
    let end = service.store_macro(id, THUMB, "Long", long()).wait();
    assert_eq!(end, Ok(MacroEnd::NotKept));
    let one = after(&service).stored.remove(0);
    assert_eq!((one.there, one.can_delete), (MacroThere::Part, true));
    // The cable is out and in again while the list is read, and the service sees it.
    let pulled = Some((When::Report(5), Trouble::Pulled(false)));
    mouse.with(|m| m.upset.arm(pulled));
    let read = service.read_macros(id).wait();
    assert_eq!(read, Err(ApiError::NotConnected));
    let one = macros(&service, id).stored.remove(0);
    assert_eq!((one.there, one.can_delete), (MacroThere::Part, false));
}

#[test]
fn a_store_that_failed_says_nothing_of_what_gets_its_number_later() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    mouse.with(|m| m.mood = Mood::GoneAfter(1));
    assert_eq!(store(&service, id), Ok(MacroEnd::CutOff));
    drop(service);
    std::fs::remove_dir_all(dir.path().join("key-backups")).unwrap();
    // Another program deletes the rest of it and makes its own macro with that number.
    mouse.with(|m| {
        m.mood = Mood::Well;
        m.macros.insert(2, vec![1, 7, 2, 7]);
        for profile in [0, 1] {
            m.keys.insert((profile, 0, 0x0F), [3, 3, 0, 2, 2, 0, 0]);
        }
    });
    let (service, id) = start(&mouse);
    service.read_keys(id).wait().unwrap();
    let off = service.set_key(id, KeyPosition(4), KeyChange::Off).wait();
    assert_eq!(off, Ok(WriteOutcome::Confirmed));
    assert_eq!(snapshot(&service).keys.unwrap().no_original, []);
    assert!(service.set_key(id, THUMB, KeyChange::Off).wait().is_err());
    assert_eq!(macros(&service, id).stored, []);
}

#[test]
fn a_length_that_is_refused_once_says_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    after(&service);
    // It refuses to give its length, but its list still has it.
    mouse.with(|m| m.refuses_length = 2);
    let one = macros(&service, id).stored.remove(0);
    assert_eq!((one.there, one.can_hide), (MacroThere::Unsure, false));
    assert!(service.hide_macro(id, one.id).wait().is_err());
}

// ---- What the third review of 2026-12-25 found.

#[test]
fn reading_the_buttons_asks_nothing_of_macros_while_dcx_stores_one() {
    let dir = tempfile::tempdir().unwrap();
    let mouse = Mouse::new(dir.path());
    let (service, id) = start(&mouse);
    store(&service, id).unwrap();
    after(&service);
    let dcx = std::fs::File::create(dir.path().join("input-devices.lock")).unwrap();
    dcx.lock().unwrap();
    mouse.with(|m| m.asked_macros = 0);
    service.read_keys(id).wait().unwrap();
    assert_eq!(mouse.with(|m| m.asked_macros), 0);
    let why = |service: &InputDevices| {
        let offers = snapshot(service).keys.unwrap().offers;
        let thumb = offers.into_iter().find(|o| o.position == THUMB);
        thumb.unwrap().read_only
    };
    let said = why(&service).unwrap();
    assert!(said.contains("another Device Center"), "{said}");
    // No copy of the buttons is made without knowing whose macro it is.
    std::fs::remove_dir_all(dir.path().join("key-backups")).unwrap();
    let copy = service.choose_key_copy(id, KeyCopyChoice::New).wait();
    assert!(copy.is_err());
    drop(dcx);
    service.read_keys(id).wait().unwrap();
    assert_eq!(why(&service), None);
}
