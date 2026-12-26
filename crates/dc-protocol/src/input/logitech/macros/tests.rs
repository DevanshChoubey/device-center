//! A made-up mouse with sixteen sectors, five of them profiles. Its profile and its list are derived-upstream
//! (`sector::tests`); what it holds beyond them is made up, unless a test names its source.

use dc_core::Timestamp;
use dc_core::input_keys::{KeyAction, KeyChange, KeyStroke, MediaKey, OtherAction};
use dc_core::macros::MacroStep;
use proptest::prelude::*;

use super::super::sector::tests::{list, profile, shape};
use super::super::wire::{DEVICE_NAME, ROOT};
use super::*;
use crate::input::guard::{Frame, Purpose};
use crate::input::keys::{self, KeyBackup, KeyReading};
use crate::input::macros::{self, ButtonTo, InMouse};
use crate::input::{Family, find};

const NAME: &str = "G502 LIGHTSPEED";
const IDS: (u16, u16) = (0x046D, 0xC547);
/// The button with a place of its own in both layers that the tests use.
const BUTTON: KeyPosition = KeyPosition(5);

fn model() -> &'static Model {
    find(IDS.0, IDS.1).unwrap()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    /// It says yes and keeps what it had.
    Keeps,
    /// One byte is another.
    Garbles,
    /// It does not answer the fifth part, and stores the rest.
    Silent,
}

#[derive(Debug, Clone)]
struct Mouse {
    says: [u8; 11],
    mode: u8,
    /// `None`: it refuses to give this sector.
    memory: Vec<Option<Vec<u8>>>,
    writing: Option<(u8, usize, Vec<u8>)>,
    fault: Fault,
    /// So many times it gives this sector with one byte wrong.
    misreads: Option<(u8, u32)>,
    /// The cable is pulled after this many exchanges.
    pulled: Option<u32>,
    exchanges: u32,
    /// The sectors that were written, in order.
    written: Vec<u8>,
    /// The function and first parameters of each question about its memory.
    asked: Vec<(u8, [u8; 2])>,
}

impl Default for Mouse {
    fn default() -> Self {
        let mut memory = vec![Some(list())];
        memory.extend(std::iter::repeat_n(Some(profile()), 5));
        memory.extend(std::iter::repeat_n(Some(vec![0xFF; 255]), 10));
        Self {
            says: [1, 3, 1, 5, 2, 11, 16, 0, 255, 0x0A, 4],
            mode: 1,
            memory,
            writing: None,
            fault: Fault::None,
            misreads: None,
            pulled: None,
            exchanges: 0,
            written: Vec::new(),
            asked: Vec::new(),
        }
    }
}

impl Mouse {
    fn bytes(&self, number: u8) -> &[u8] {
        self.memory[usize::from(number)].as_ref().unwrap()
    }

    fn fill(&mut self, number: u8, start: &[u8]) {
        let mut bytes = vec![0xFF; 255];
        bytes[..start.len()].copy_from_slice(start);
        sector::seal(&mut bytes);
        self.memory[usize::from(number)] = Some(bytes);
    }

    fn bind(&mut self, profile: u8, layer: u8, position: u8, to: [u8; 4]) {
        let bytes = self.memory[usize::from(profile)].as_mut().unwrap();
        shape().set_binding(bytes, layer, position, to);
        sector::seal(bytes);
    }

    fn onboard(&mut self, function: u8, p: &[u8]) -> Option<Vec<u8>> {
        Some(match function {
            0 => self.says.to_vec(),
            2 => vec![self.mode],
            4 => vec![0, 1],
            5 => {
                let at = usize::from(u16::from_be_bytes([p[2], p[3]]));
                let sector = self.memory.get(usize::from(p[1]))?.as_ref()?;
                let mut part = sector.get(at..at.checked_add(16)?)?.to_vec();
                if let Some((number, times @ 1..)) = &mut self.misreads
                    && (*number, at) == (p[1], 48)
                {
                    // Where the buttons are: one that plays a macro reads as one that does not.
                    *times = times.saturating_sub(1);
                    part.fill(0x80);
                }
                part
            }
            0xB => vec![2],
            3 | 0xC => p.to_vec(),
            6 => {
                self.writing = Some((p[1], usize::from(p[5]), Vec::new()));
                p.to_vec()
            }
            7 => {
                let (_, _, data) = self.writing.as_mut()?;
                data.extend(p);
                if self.fault == Fault::Silent && data.len() == 80 {
                    return Some(Vec::new());
                }
                p.to_vec()
            }
            8 => {
                let (number, size, mut data) = self.writing.take()?;
                data.truncate(size);
                assert_eq!(data.len(), size, "it was given all of it");
                self.written.push(number);
                match self.fault {
                    Fault::Keeps => {}
                    Fault::Garbles => {
                        data[3] ^= 1;
                        self.memory[usize::from(number)] = Some(data);
                    }
                    Fault::None | Fault::Silent => {
                        self.memory[usize::from(number)] = Some(data);
                    }
                }
                vec![0]
            }
            other => panic!("function {other} was asked"),
        })
    }

    fn answer(&mut self, q: &[u8]) -> Vec<u8> {
        self.exchanges = self.exchanges.saturating_add(1);
        if self.pulled.is_some_and(|n| self.exchanges > n) {
            return Vec::new();
        }
        let (device, index, byte, p) = (q[1], q[2], q[3], &q[4..]);
        let features = [DEVICE_NAME, ONBOARD_PROFILES];
        if index == 2 {
            self.asked.push((byte >> 4, [p[0], p[1]]));
        }
        let params = match (index, byte >> 4) {
            (ROOT, 1) => Some(vec![4, 5, p[2]]),
            (ROOT, _) => {
                let feature = u16::from_be_bytes([p[0], p[1]]);
                let at = features.iter().position(|f| *f == feature);
                Some(vec![
                    at.map_or(0, |i| u8::try_from(i.saturating_add(1)).unwrap()),
                ])
            }
            (1, 0) => Some(vec![u8::try_from(NAME.len()).unwrap()]),
            (1, 1) => Some(NAME.as_bytes()[usize::from(p[0])..].to_vec()),
            (1, 2) => Some(vec![3]),
            (_, function) => self.onboard(function, p),
        };
        let Some(mut params) = params else {
            let mut error = vec![0x11, device, 0xFF, index, byte, 2];
            error.resize(20, 0);
            return error;
        };
        if params.is_empty() {
            return params;
        }
        params.resize(16, 0);
        [&[0x11, device, index, byte], params.as_slice()].concat()
    }
}

/// Both kinds of dialog end by themselves.
macro_rules! run {
    ($talk:expr, $mouse:expr) => {{
        let mut talk = $talk;
        let mut last = Vec::new();
        let mut exchanges = 0_u32;
        while let Some(next) = talk.next() {
            exchanges = exchanges.saturating_add(1);
            assert!(exchanges < 2000, "never ends");
            if let Some(frame) = next.frame {
                last = $mouse.answer(frame.bytes());
            }
            talk.answer(&last);
        }
        talk.outcome()
    }};
}

const NONE: [KeyPosition; 0] = [];

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn key(modifiers: u8, usage: u8, wait_ms: u16) -> MacroStep {
    let key = KeyStroke::new(modifiers, usage).unwrap();
    MacroStep {
        press: MacroPress::Key(key),
        wait_ms,
    }
}

fn typed(text: &str, wait_ms: u16) -> Vec<MacroStep> {
    let usage = |c: u8| c.saturating_sub(b'a').saturating_add(4);
    text.bytes().map(|c| key(0, usage(c), wait_ms)).collect()
}

fn once(steps: Vec<MacroStep>) -> Macro {
    Macro::new(steps, MacroPlay::Times(1)).unwrap()
}

fn read(mouse: &mut Mouse, ours: &[MacroCopy]) -> MacroOutcome {
    run!(macros::read(model(), 1, ours).unwrap(), mouse)
}

fn reading(mouse: &mut Mouse, ours: &[MacroCopy]) -> MacroReading {
    let end = read(mouse, ours);
    let MacroOutcome::Read(reading) = end else {
        panic!("{end:?}");
    };
    reading
}

fn buttons(mouse: &mut Mouse) -> KeyReading {
    let end = run!(keys::read(model(), 1, IDS).unwrap(), mouse);
    let KeyOutcome::Read(reading) = end else {
        panic!("{end:?}");
    };
    reading
}

fn backup(mouse: &mut Mouse) -> KeyBackup {
    keys::back_up(&buttons(mouse)).unwrap()
}

/// A copy for `ab`, planned for this mouse.
fn planned(mouse: &mut Mouse) -> MacroCopy {
    let reading = reading(mouse, &[]);
    macros::place(&reading, &once(typed("ab", 50))).unwrap()
}

fn store(mouse: &mut Mouse, copy: &MacroCopy) -> MacroOutcome {
    let mut backup = backup(&mut Mouse::default());
    run!(
        macros::store(model(), 1, &mut backup, copy, at(0)).unwrap(),
        mouse
    )
}

fn remove(mouse: &mut Mouse, copy: &MacroCopy) -> MacroOutcome {
    let mut backup = backup(&mut Mouse::default());
    run!(
        macros::remove(model(), 1, &mut backup, copy, true, at(0)).unwrap(),
        mouse
    )
}

fn stored(mouse: &mut Mouse) -> InMouse {
    let copy = planned(mouse);
    let end = store(mouse, &copy);
    let MacroOutcome::Stored(there) = end else {
        panic!("{end:?}");
    };
    there
}

fn set(
    mouse: &mut Mouse,
    backup: &mut KeyBackup,
    to: ButtonTo<'_>,
    ours: &[InMouse],
) -> KeyOutcome {
    // Each an hour after the one before: the memory rests between two changes.
    let now = i64::from(mouse.exchanges).saturating_mul(3_600_000);
    let dialog = macros::set_button(model(), 1, backup, BUTTON, to, (ours, &[]), at(now));
    run!(dialog.unwrap(), mouse)
}

// derived-upstream: wjrichards/860-control c5e6c9d3, hardware.md lines 29 to 45, as docs/research/stored-macros.md gives it:
// a real G502 HERO typed "ab" with these bytes.
#[test]
fn a_macro_is_the_one_that_a_real_mouse_typed() {
    let ab = encode_with(&once(typed("ab", 0)), 0);
    let real = [0x43, 0, 4, 0x44, 0, 4, 0x43, 0, 5, 0x44, 0, 5, 0xFF];
    assert_eq!(ab, real);
}

// derived-upstream: hex-dump/perihub 809041bf, crates/perihub-core/tests/fixtures/g502-macro/sector_0006.bin, read from a real
// G502 HERO that typed "heyclaude" with it. The checksum is over all of its 254 bytes, so that it agrees only with the same ones.
#[test]
fn a_whole_sector_is_the_one_of_a_real_mouse() {
    let mut steps = typed("heyclaude", 10);
    steps.last_mut().unwrap().wait_ms = 0;
    let layout = Layout::Logitech {
        name: 1,
        format: 2,
        size: 256,
        buttons: 11,
    };
    let all = sealed(layout, &encode_with(&once(steps), 10)).unwrap();
    let start = [
        0x43, 0, 0x0B, 0x40, 0, 0x0A, 0x44, 0, 0x0B, 0x40, 0, 0x0A, 0x43, 0, 0x08,
    ];
    assert_eq!(all[..15], start);
    assert_eq!(all[254..], [0x16, 0xA8]);
    assert!(is_whole(layout, 6, &all));
}

// derived-upstream: the same project, crates/perihub-core/src/hidpp/macros.rs lines 9 to 20 (each played on a real G502 HERO):
// buttons as bits, media keys and waits with the high byte first, wheel steps with a sign, and 02 to begin again while held.
#[test]
fn clicks_media_keys_the_wheel_and_a_held_button_have_their_bytes() {
    let of = |press| {
        let step = MacroStep {
            press,
            wait_ms: 300,
        };
        encode_with(&once(vec![step]), 0)
    };
    let wait = [0x40, 1, 0x2C, 0xFF];
    let with = |start: &[u8]| [start, &wait].concat();
    let click = |button| of(MacroPress::Mouse(button));
    assert_eq!(click(MouseButton::Left), with(&[0x41, 0, 1, 0x42, 0, 1]));
    assert_eq!(
        click(MouseButton::Forward),
        with(&[0x41, 0, 16, 0x42, 0, 16])
    );
    assert_eq!(click(MouseButton::WheelUp), with(&[0x20, 1]));
    assert_eq!(click(MouseButton::WheelDown), with(&[0x20, 0xFF]));
    let louder = of(MacroPress::Media(MediaKey::VolumeUp));
    assert_eq!(louder, with(&[0x45, 0, 0xE9, 0x46, 0, 0xE9]));
    let held = Macro::new(typed("a", 0), MacroPlay::WhileHeld).unwrap();
    let a = [0x43, 0, 4, 0x44, 0, 4];
    assert_eq!(encode_with(&held, 0), [&a[..], &[0x02, 0xFF]].concat());
    let twice = Macro::new(typed("a", 0), MacroPlay::Times(2)).unwrap();
    assert_eq!(encode_with(&twice, 0), [&a[..], &a, &[0xFF]].concat());
}

#[test]
fn a_macro_goes_into_an_empty_sector_and_nothing_else_changes() {
    let mut mouse = Mouse::default();
    mouse.fill(6, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    mouse.bind(2, 1, 7, [0, 6, 0, 0]);
    let before = mouse.clone();
    let all = reading(&mut mouse, &[]);
    assert_eq!((all.most, all.free, all.others), (10, 9, 1));
    assert_eq!(all.next, Some(Place::Sector(7)));
    assert!(!all.unread && !all.not_tried);
    assert_eq!(mouse.written, Vec::<u8>::new(), "reading writes nothing");
    let copy = macros::place(&all, &once(typed("ab", 50))).unwrap();
    let MacroOutcome::Stored(there) = store(&mut mouse, &copy) else {
        panic!("not stored");
    };
    assert_eq!(there.copy().progress(), Progress::Whole);
    assert_eq!(mouse.written, [7]);
    assert_eq!(mouse.bytes(7), copy.bytes());
    for number in (0..16).filter(|n| *n != 7) {
        assert_eq!(mouse.bytes(number), before.bytes(number), "sector {number}");
    }
    // Asked again, it is there, and nothing is written.
    assert_eq!(
        store(&mut mouse, there.copy()),
        MacroOutcome::Stored(there.clone())
    );
    assert_eq!(mouse.written, [7]);
    let ours = [copy];
    let all = reading(&mut mouse, &ours);
    assert_eq!((all.free, all.others), (8, 1));
    assert_eq!((all.ours[0].there, all.ours[0].on.len()), (There::Whole, 0));
}

#[test]
fn a_button_gets_it_gives_it_back_and_then_it_can_be_removed() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let before = mouse.bytes(1).to_vec();
    let there = stored(&mut mouse);
    let ours = [there.clone()];
    let KeyOutcome::Confirmed(now) = set(&mut mouse, &mut backup, ButtonTo::Macro(&there), &ours)
    else {
        panic!("the button did not take it");
    };
    let plays = KeyAction::Other(OtherAction::Macro);
    assert_eq!(now.map.action(BUTTON), Some(plays));
    let copies = [there.copy().clone()];
    let on = reading(&mut mouse, &copies).ours[0].on.clone();
    let button = Use {
        profile: 1,
        position: BUTTON,
    };
    assert_eq!(on, [button]);
    let refused = MacroOutcome::Refused(NotStored::InUse(button));
    assert_eq!(remove(&mut mouse, there.copy()), refused);
    let back = set(
        &mut mouse,
        &mut backup,
        ButtonTo::Key(KeyChange::Original),
        &ours,
    );
    assert!(matches!(back, KeyOutcome::Confirmed(_)), "{back:?}");
    assert_eq!(mouse.bytes(1), before);
    mouse.written.clear();
    assert_eq!(remove(&mut mouse, there.copy()), MacroOutcome::Removed);
    assert_eq!(mouse.written, [6]);
    // As docs/research/stored-macros.md advises: FF, with a checksum.
    let mut blank = vec![0xFF; 255];
    sector::seal(&mut blank);
    assert_eq!(mouse.bytes(6), blank);
    assert_eq!(reading(&mut mouse, &copies).free, 10);
    // Another mouse of the model would say the same: nothing is called removed.
    assert_eq!(
        remove(&mut mouse, there.copy()),
        MacroOutcome::Refused(NotStored::NotThere)
    );
}

#[test]
fn a_macro_is_confirmed_without_a_write() {
    let mut mouse = Mouse::default();
    let there = stored(&mut mouse);
    mouse.written.clear();
    let confirm = |mouse: &mut Mouse| {
        let dialog = macros::confirm(model(), 1, there.copy()).unwrap();
        run!(dialog, mouse)
    };
    assert_eq!(confirm(&mut mouse), MacroOutcome::Stored(there.clone()));
    let not_ours = MacroOutcome::Refused(NotStored::NotOurs);
    let bytes = mouse.memory[6].as_mut().unwrap();
    bytes[30] ^= 1;
    // Its checksum does not agree: it may have been read wrong.
    let mut damaged = mouse.clone();
    assert_eq!(confirm(&mut damaged), MacroOutcome::Refused(UNREAD));
    sector::seal(mouse.memory[6].as_mut().unwrap());
    assert_eq!(confirm(&mut mouse), not_ours);
    mouse.memory[6] = None;
    assert_eq!(confirm(&mut mouse), MacroOutcome::Refused(UNREAD));
    assert_eq!(mouse.written, Vec::<u8>::new());
}

#[test]
fn putting_every_original_back_takes_the_macro_from_its_button() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let before = mouse.bytes(1).to_vec();
    let there = stored(&mut mouse);
    set(&mut mouse, &mut backup, ButtonTo::Macro(&there), &[]);
    assert_ne!(mouse.bytes(1), before);
    let back = keys::restore(model(), 1, &mut backup, at(99_000_000)).unwrap();
    assert!(matches!(run!(back, mouse), KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.bytes(1), before);
}

#[test]
fn a_macro_of_another_program_stays_on_its_button_and_the_main_buttons_are_never_given_one() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let there = stored(&mut mouse);
    mouse.fill(9, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    mouse.bind(1, 0, 5, [0, 9, 0, 0]);
    let before = mouse.clone();
    let ours = [there.clone()];
    for to in [
        ButtonTo::Macro(&there),
        ButtonTo::Key(KeyChange::Original),
        ButtonTo::Key(KeyChange::Off),
    ] {
        let end = set(&mut mouse, &mut backup, to, &ours);
        assert!(matches!(end, KeyOutcome::Refused(NotChanged::ReadOnly(_))));
        assert_eq!(mouse.memory, before.memory);
        backup = keys::back_up(&buttons(&mut Mouse::default())).unwrap();
    }
    for main in [1, 2, 0x101, 0x102] {
        let to = ButtonTo::Macro(&there);
        let end = macros::set_button(
            model(),
            1,
            &mut backup,
            KeyPosition(main),
            to,
            (&ours, &[]),
            at(0),
        );
        assert!(matches!(end, Err(NotChanged::ReadOnly(_))), "{main:#x}");
    }
}

/// What makes a place count as used, or everything as not known.
#[test]
fn a_place_is_free_only_when_nothing_can_point_to_it() {
    let next = |mouse: &mut Mouse| {
        let reading = reading(mouse, &[]);
        (reading.next, reading.free, reading.unread)
    };
    let sector = |n| Some(Place::Sector(n));
    let mut mouse = Mouse::default();
    assert_eq!(next(&mut mouse), (sector(6), 10, false));
    // A button of a profile that is not in use, in the second layer, points to an empty one.
    mouse.bind(4, 1, 3, [0, 6, 0, 0]);
    assert_eq!(next(&mut mouse), (sector(7), 9, false));
    // One that points to a macro without an end: where it goes on is not known, so nothing is free.
    mouse.fill(6, &[0x40; 253]);
    assert_eq!(next(&mut mouse), (None, 0, true));
    let mut mouse = Mouse::default();
    mouse.fill(6, &[0x43, 0, 9, 0x44, 0, 9, 0x60, 0, 7, 0, 4]);
    mouse.fill(7, &[0xFF, 0xFF, 0xFF, 0xFF, 0x40, 0, 9, 0xFF]);
    mouse.bind(5, 0, 11, [0, 6, 0, 0]);
    assert_eq!(next(&mut mouse), (sector(8), 8, false));
    // A place the mouse has no button for counts, too.
    let mut mouse = Mouse::default();
    mouse.fill(6, &[0xFF]);
    mouse.bind(1, 0, 16, [0, 6, 0, 0]);
    assert_eq!(next(&mut mouse), (sector(7), 9, false));
    // One that could not be read is used, and it is said.
    let mut mouse = Mouse::default();
    mouse.memory[6] = None;
    assert_eq!(next(&mut mouse), (sector(7), 9, true));
    // All zeros, and FF with its checksum, are empty; anything else is not.
    let mut mouse = Mouse::default();
    mouse.memory[6] = Some(vec![0; 255]);
    assert_eq!(next(&mut mouse), (sector(6), 10, false));
    mouse.fill(6, &[]);
    assert_eq!(next(&mut mouse), (sector(6), 10, false));
    mouse.memory[6].as_mut().unwrap()[200] = 0;
    assert_eq!(next(&mut mouse), (sector(7), 9, false));
}

// derived-upstream: hex-dump/perihub 809041bf, docs/protocols/logitech-onboard-profiles.md lines 582 to 585: a G305, with one
// profile and six sectors, refuses to give an empty one.
#[test]
fn a_mouse_that_does_not_give_its_empty_sectors_has_no_free_place() {
    let mut mouse = Mouse {
        says: [1, 3, 1, 1, 1, 6, 6, 0, 255, 0x0A, 4],
        ..Mouse::default()
    };
    mouse.memory.truncate(2);
    let mut only = vec![0xFF; 255];
    only[..4].copy_from_slice(&[0, 1, 1, 0]);
    sector::seal(&mut only);
    mouse.memory[0] = Some(only);
    mouse.memory.extend([None, None, None, None]);
    let all = reading(&mut mouse, &[]);
    assert_eq!((all.most, all.free, all.unread), (4, 0, true));
    let none = macros::place(&all, &once(typed("a", 0)));
    assert_eq!(none, Err(UNREAD));
}

#[test]
fn nothing_is_stored_or_removed_when_not_everything_was_read() {
    let mut mouse = Mouse::default();
    let there = stored(&mut mouse);
    let mut new = planned(&mut mouse);
    new.came_to(Progress::Begun(0));
    let before = mouse.clone();
    for number in [1, 3, 5, 6, 7] {
        mouse.memory[number] = None;
        mouse.written.clear();
        let refuses =
            |end: &MacroOutcome| matches!(end, MacroOutcome::Refused(_) | MacroOutcome::NotRead(_));
        if number != 6 {
            assert!(refuses(&store(&mut mouse, &new)), "{number}");
        }
        if number != 7 {
            assert!(refuses(&remove(&mut mouse, there.copy())), "{number}");
        }
        assert_eq!(mouse.written, Vec::<u8>::new());
        mouse.memory.clone_from(&before.memory);
    }
    // A macro that a button plays and that has no end that can be found.
    mouse.fill(12, &[0x80]);
    mouse.bind(3, 0, 4, [0, 12, 0, 0]);
    assert!(matches!(store(&mut mouse, &new), MacroOutcome::Refused(_)));
    assert!(matches!(
        remove(&mut mouse, there.copy()),
        MacroOutcome::Refused(_)
    ));
    assert_eq!(mouse.written, Vec::<u8>::new());
}

#[test]
fn a_place_that_another_program_took_meanwhile_is_left_alone() {
    let mut mouse = Mouse::default();
    let copy = planned(&mut mouse);
    mouse.fill(6, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    let taken = MacroOutcome::Refused(NotStored::PlaceTaken);
    assert_eq!(store(&mut mouse, &copy), taken);
    let mut mouse = Mouse::default();
    // Empty, but a button plays it by now.
    mouse.fill(9, &[0x60, 0, 6, 0, 0]);
    mouse.fill(6, &[]);
    mouse.bind(2, 0, 4, [0, 6, 0, 0]);
    let end = store(&mut mouse, &copy);
    assert_eq!(end, taken);
    assert_eq!(mouse.written, Vec::<u8>::new());
}

#[test]
fn a_macro_that_goes_on_in_ours_keeps_it_there() {
    let mut mouse = Mouse::default();
    let there = stored(&mut mouse);
    mouse.fill(9, &[0x60, 0, 6, 0, 0]);
    mouse.bind(2, 0, 4, [0, 9, 0, 0]);
    assert_eq!(
        remove(&mut mouse, there.copy()),
        MacroOutcome::Refused(GOES_ON)
    );
}

#[test]
fn what_was_changed_in_place_of_ours_is_told_and_never_removed() {
    let mut mouse = Mouse::default();
    let there = stored(&mut mouse);
    let mut begun = there.copy().clone();
    begun.came_to(Progress::Begun(0));
    let bytes = mouse.memory[6].as_mut().unwrap();
    bytes[1] = 1;
    sector::seal(bytes);
    for (copy, says) in [(there.copy(), There::Other), (&begun, There::Other)] {
        let ours = [copy.clone()];
        assert_eq!(reading(&mut mouse, &ours).ours[0].there, says);
        assert_eq!(
            remove(&mut mouse, copy),
            MacroOutcome::Refused(NotStored::NotOurs)
        );
    }
    mouse.fill(6, &[]);
    let ours = [there.copy().clone()];
    assert_eq!(reading(&mut mouse, &ours).ours[0].there, There::Nothing);
    // One that was cut off is not removed after the mouse was away.
    let end = macros::remove(model(), 1, &mut backup(&mut mouse), &begun, false, at(0)).err();
    assert_eq!(end, Some(NotStored::NotOurs));
}

#[test]
fn a_write_that_was_not_kept_is_never_called_stored() {
    for (fault, kept) in [
        (Fault::Keeps, false),
        (Fault::Garbles, false),
        (Fault::Silent, false),
    ] {
        let mut mouse = Mouse::default();
        let copy = planned(&mut mouse);
        mouse.fault = fault;
        let before = mouse.clone();
        let end = store(&mut mouse, &copy);
        assert_eq!(matches!(end, MacroOutcome::Stored(_)), kept, "{fault:?}");
        assert_eq!(end, MacroOutcome::NotKept(Progress::Begun(0)), "{fault:?}");
        for number in (0..16).filter(|n| *n != 6) {
            assert_eq!(mouse.bytes(number), before.bytes(number), "{fault:?}");
        }
    }
}

/// Runs `job` with the cable pulled after every number of exchanges, until it goes through.
fn pulled_everywhere(mouse: &Mouse, mut job: impl FnMut(&mut Mouse, u32) -> bool) {
    for after in 0..2000 {
        let mut mouse = mouse.clone();
        mouse.exchanges = 0;
        mouse.pulled = Some(after);
        if job(&mut mouse, after) {
            assert!(after > 20, "it was pulled on the way, too");
            return;
        }
    }
    panic!("it never went through");
}

#[test]
fn a_cable_that_is_pulled_at_any_step_leaves_every_other_macro_and_button() {
    let mut mouse = Mouse::default();
    mouse.fill(9, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    mouse.bind(2, 0, 4, [0, 9, 0, 0]);
    let copy = planned(&mut mouse);
    let others = |now: &Mouse, was: &Mouse, ours: u8, after: u32| {
        for number in (0..16).filter(|n| *n != ours) {
            assert_eq!(now.bytes(number), was.bytes(number), "{after}: {number}");
        }
    };
    let was = mouse.clone();
    pulled_everywhere(&mouse, |now, after| {
        let end = store(now, &copy);
        others(now, &was, 6, after);
        let through = matches!(end, MacroOutcome::Stored(_));
        assert!(!through || now.bytes(6) == copy.bytes());
        if matches!(end, MacroOutcome::NotRead(_)) {
            assert_eq!(now.written, Vec::<u8>::new());
        }
        through
    });
    let there = stored(&mut mouse);
    let was = mouse.clone();
    pulled_everywhere(&mouse, |now, after| {
        let end = remove(now, there.copy());
        others(now, &was, 6, after);
        end == MacroOutcome::Removed
    });
    // The button: what it did before can be put back from the copy, whatever came through.
    let first = backup(&mut mouse.clone());
    pulled_everywhere(&mouse, |now, after| {
        let mut copy = first.clone();
        let end = set(
            now,
            &mut copy,
            ButtonTo::Macro(&there),
            std::slice::from_ref(&there),
        );
        others(now, &was, 1, after);
        let through = matches!(end, KeyOutcome::Confirmed(_));
        now.pulled = None;
        let back = keys::restore(model(), 1, &mut copy, at(99_000_000)).unwrap();
        run!(back, now);
        assert_eq!(now.bytes(1), was.bytes(1), "{after}");
        through
    });
}

#[test]
fn a_mouse_whose_memory_is_not_known_or_not_in_use_has_no_macros() {
    let mut mouse = Mouse {
        mode: 2,
        ..Mouse::default()
    };
    let end = read(&mut mouse, &[]);
    assert!(matches!(end, MacroOutcome::Refused(NotStored::Mouse(_))));
    // Format 10: its profiles are known, its macros were seen by nobody.
    let mut mouse = Mouse::default();
    mouse.says[1] = 10;
    assert_eq!(
        read(&mut mouse, &[]),
        MacroOutcome::Refused(NotStored::OtherMemory)
    );
    // Another macro format, another memory.
    for at in [0, 2] {
        let mut mouse = Mouse::default();
        mouse.says[at] = 2;
        assert!(matches!(read(&mut mouse, &[]), MacroOutcome::Refused(_)));
    }
}

#[test]
fn a_macro_that_is_too_long_is_refused_before_anything_is_sent() {
    let reading = reading(&mut Mouse::default(), &[]);
    let of = |n: usize| once(vec![key(0, 4, 50); n]);
    // Twelve bytes each and the end, in 253.
    assert!(macros::place(&reading, &of(21)).is_ok());
    assert_eq!(macros::place(&reading, &of(22)), Err(NotStored::TooLong));
    let often = Macro::new(vec![key(0, 4, 50); 11], MacroPlay::Times(2)).unwrap();
    assert_eq!(macros::fits(&reading, &often), Err(NotStored::TooLong));
}

/// Each condition of the owner's decision of 2026-12-25, one at a time.
#[test]
fn the_guard_lets_only_an_empty_sector_or_one_of_ours_be_written() {
    let all = shape();
    let empty = vec![0xFF; 255];
    let ours = sealed(
        planned(&mut Mouse::default()).layout(),
        &[0x43, 0, 4, 0x44, 0, 4, 0xFF],
    );
    let ours = ours.unwrap();
    let mut other = ours.clone();
    other[2] = 5;
    assert!(MacroUse::to_fill(all, 6, &empty, false).is_some());
    assert!(MacroUse::to_empty(all, 6, &ours, &ours, false).is_some());
    // A button points to it.
    assert_eq!(MacroUse::to_fill(all, 6, &empty, true), None);
    assert_eq!(MacroUse::to_empty(all, 6, &ours, &ours, true), None);
    // Something is in it; it is not what we keep, also when only the checksum is another one.
    assert_eq!(MacroUse::to_fill(all, 6, &ours, false), None);
    assert_eq!(MacroUse::to_empty(all, 6, &other, &ours, false), None);
    assert_eq!(MacroUse::to_empty(all, 6, &other, &other, false), None);
    // The list, every profile, and what is beyond the memory.
    for number in [0, 1, 2, 3, 4, 5, 16, 17, 255] {
        assert_eq!(
            MacroUse::to_fill(all, number, &empty, false),
            None,
            "{number}"
        );
        assert_eq!(
            MacroUse::to_empty(all, number, &ours, &ours, false),
            None,
            "{number}"
        );
    }
    // Not all of it was read, and formats that nobody described.
    assert_eq!(MacroUse::to_fill(all, 6, &empty[..254], false), None);
    for format in [0, 6, 7, 10] {
        let other = Shape { format, ..all };
        assert_eq!(MacroUse::to_fill(other, 6, &empty, false), None);
    }
}

#[test]
fn what_is_allowed_is_one_write_of_one_whole_sector() {
    let long = |function, params: &[u8]| super::super::wire::long(1, 8, function, params);
    let start = |sector, high, size| long(6, &[0, sector, 0, high, 0, size]);
    let may = MacroUse::to_fill(shape(), 6, &[0xFF; 255], false).unwrap();
    let passes = |report: Vec<u8>, may| Frame::logitech_macro(report, may).ok();
    let frame = passes(start(6, 0, 255), &may).unwrap();
    assert!(matches!(frame.command().purpose, Purpose::Change { .. }));
    for wrong in [
        start(7, 0, 255),
        start(5, 0, 255),
        start(0, 0, 255),
        start(6, 16, 255),
        start(6, 0, 254),
        long(6, &[1, 6, 0, 0, 0, 255]),
        long(6, &[0, 6, 0, 0, 0, 255, 1]),
        // Switching profiles, a part, an end: those are none of its business.
        long(3, &[0, 6]),
        long(7, &[0; 16]),
        long(5, &[0, 6, 0, 0]),
    ] {
        assert_eq!(passes(wrong.clone(), &may), None, "{wrong:?}");
    }
    let read = MacroUse::to_read();
    assert!(passes(long(5, &[0, 15, 0, 240]), &read).is_some());
    assert_eq!(passes(start(6, 0, 255), &read), None);
    assert_eq!(passes(long(5, &[0, 0, 0, 0]), &read), None);
    assert_eq!(passes(long(5, &[0, 32, 0, 0]), &read), None);
    // Without it, everything beyond the profiles stays closed.
    for report in [start(6, 0, 255), long(5, &[0, 6, 0, 0])] {
        assert!(Frame::logitech(ONBOARD_PROFILES, report.clone()).is_err());
        assert!(Frame::new(Family::Logitech, report).is_err());
    }
}

#[test]
fn a_copy_is_kept_in_a_file_and_a_damaged_one_is_not_taken() {
    let copy = planned(&mut Mouse::default());
    let text = serde_json::to_string(&copy).unwrap();
    assert_eq!(serde_json::from_str::<MacroCopy>(&text).unwrap(), copy);
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    for (field, wrong) in [
        ("bytes", serde_json::json!([1, 2, 3])),
        ("bytes", serde_json::json!(vec![0xFF; 255])),
        ("place", serde_json::json!({ "Sector": 1 })),
        ("place", serde_json::json!({ "Number": 6 })),
        ("progress", serde_json::json!({ "Begun": 256 })),
    ] {
        let mut value = value.clone();
        value[field] = wrong;
        let taken = serde_json::from_value::<MacroCopy>(value);
        assert!(taken.is_err(), "{field}");
    }
}

#[test]
fn nothing_of_what_is_in_a_macro_is_said_by_debug() {
    let of = |text: &str| {
        let mut mouse = Mouse::default();
        let reading = reading(&mut mouse, &[]);
        let copy = macros::place(&reading, &once(typed(text, 50))).unwrap();
        format!("{:?}", store(&mut mouse, &copy))
    };
    assert_eq!(of("abc"), of("xyz"));
}

fn any_step() -> impl Strategy<Value = MacroStep> {
    let button = prop::sample::select(vec![
        MouseButton::Left,
        MouseButton::Middle,
        MouseButton::Back,
        MouseButton::WheelUp,
        MouseButton::WheelDown,
    ]);
    let press = prop_oneof![
        (any::<u8>(), 4_u8..0x66).prop_map(|(m, u)| MacroPress::Key(KeyStroke::new(m, u).unwrap())),
        button.prop_map(MacroPress::Mouse),
        prop::sample::select(MediaKey::ALL.to_vec()).prop_map(MacroPress::Media),
    ];
    (press, 0_u16..200).prop_map(|(press, wait_ms)| MacroStep { press, wait_ms })
}

proptest! {
    // The bytes are gone through as the mouse does it, not by what made them.
    #[test]
    fn every_key_that_goes_down_comes_up_before_the_next(
        steps in prop::collection::vec(any_step(), 1..40),
        held in any::<bool>(),
    ) {
        let play = if held { MacroPlay::WhileHeld } else { MacroPlay::Times(3) };
        let bytes = encode(&Macro::new(steps, play).unwrap());
        let mut at = 0;
        let mut down: Option<[u8; 3]> = None;
        while bytes[at] >= 0x20 && bytes[at] != END {
            let step = &bytes[at..];
            match step[0] {
                0x43 | 0x41 | 0x45 => {
                    prop_assert_eq!(down, None);
                    down = Some([step[0].saturating_add(1), step[1], step[2]]);
                }
                0x44 | 0x42 | 0x46 => {
                    prop_assert_eq!(down.take(), Some([step[0], step[1], step[2]]));
                }
                0x40 | 0x20 => {}
                other => prop_assert!(false, "{:#x}", other),
            }
            at = usize::saturating_add(at, if step[0] == 0x20 { 2 } else { 3 });
        }
        prop_assert_eq!(down, None, "nothing is held at the end");
        let end: &[u8] = if held { &[0x02, 0xFF] } else { &[0xFF] };
        prop_assert_eq!(&bytes[at..], end);
    }

    #[test]
    fn whatever_the_memory_holds_only_an_empty_place_is_written(
        fills in prop::collection::vec((6_usize..16, prop::collection::vec(any::<u8>(), 1..20)), 0..8),
        binds in prop::collection::vec((1_u8..6, 0_u8..2, 3_u8..17, 0_u8..18, 0_u8..20), 0..8),
    ) {
        let mut mouse = Mouse::default();
        for (number, start) in fills {
            mouse.fill(u8::try_from(number).unwrap(), &start);
        }
        for (profile, layer, position, sector, offset) in binds {
            mouse.bind(profile, layer, position, [0, sector, 0, offset]);
        }
        let before = mouse.clone();
        let MacroOutcome::Read(all) = read(&mut mouse, &[]) else { return Ok(()); };
        let Ok(copy) = macros::place(&all, &once(typed("ab", 50))) else { return Ok(()); };
        let end = store(&mut mouse, &copy);
        prop_assert!(matches!(end, MacroOutcome::Stored(_)), "{:?}", end);
        let Place::Sector(number) = copy.place() else { panic!("a sector") };
        prop_assert!(is_empty(before.bytes(number)));
        for other in (0..16).filter(|n| *n != number) {
            prop_assert_eq!(mouse.bytes(other), before.bytes(other));
        }
    }
}

// ---- What the review of 2026-12-25 found on the other family, looked for here.

#[test]
fn a_button_gets_a_macro_only_while_that_is_there() {
    let mut mouse = Mouse::default();
    let there = stored(&mut mouse);
    let mut whole = vec![0x43; 255];
    sector::seal(&mut whole);
    for (theirs, why) in [
        (None, NotChanged::MacroUnread),
        (Some(vec![0x43; 255]), NotChanged::MacroUnread),
        (Some(vec![0xFF; 255]), NotChanged::MacroGone),
        (Some(whole), NotChanged::MacroGone),
    ] {
        let mut other = mouse.clone();
        other.memory[6] = theirs;
        other.written.clear();
        let before = other.memory.clone();
        let mut backup = backup(&mut other);
        let end = set(&mut other, &mut backup, ButtonTo::Macro(&there), &[]);
        assert_eq!(end, KeyOutcome::Refused(why));
        assert_eq!((other.written.len(), &other.memory), (0, &before));
    }
}

#[test]
fn whether_a_button_can_have_it_is_asked_before_it_is_stored() {
    let mut mouse = Mouse::default();
    let copy = planned(&mut mouse);
    let backup = backup(&mut mouse);
    let check = |mouse: &mut Mouse| {
        run!(
            macros::can_give(model(), 1, &backup, BUTTON, &copy, (&[], &[])).unwrap(),
            mouse
        )
    };
    assert!(matches!(check(&mut mouse), KeyOutcome::Read(_)));
    // Another program gave it a macro since.
    let (layer, position) = BUTTON.of_layer();
    mouse.fill(9, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    mouse.bind(1, layer, position, [0, 9, 0, 0]);
    let refused = check(&mut mouse);
    assert!(
        matches!(refused, KeyOutcome::Refused(NotChanged::ReadOnly(_))),
        "{refused:?}"
    );
    assert_eq!(mouse.written, Vec::<u8>::new());
}

#[test]
fn the_same_bytes_from_another_program_are_not_called_ours() {
    let mut mouse = Mouse::default();
    let copy = planned(&mut mouse);
    mouse.memory[6] = Some(copy.bytes().to_vec());
    let taken = MacroOutcome::Refused(NotStored::PlaceTaken);
    assert_eq!(store(&mut mouse, &copy), taken);
    assert_eq!(mouse.written, Vec::<u8>::new());
}

#[test]
fn a_reading_with_a_button_that_plays_ours_is_known() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let there = stored(&mut mouse);
    let ours = [there.copy().clone()];
    assert_eq!(macros::plays_ours(&buttons(&mut mouse), &ours), NONE);
    set(&mut mouse, &mut backup, ButtonTo::Macro(&there), &[]);
    let now = buttons(&mut mouse);
    assert_ne!(macros::plays_ours(&now, &ours), NONE);
    assert_eq!(macros::plays_ours(&now, &[]), NONE);
}

#[test]
fn a_profile_that_is_not_whole_hides_no_button_that_plays_a_macro() {
    let mut mouse = Mouse::default();
    let there = stored(&mut mouse);
    // The buttons of one part, which is the one that is misread.
    for position in 5..=8 {
        mouse.bind(3, 0, position, [0, 6, 0, 0]);
    }
    mouse.written.clear();
    let in_use = |end: &MacroOutcome| matches!(end, MacroOutcome::Refused(NotStored::InUse(_)));
    // Misread once: it is read once more.
    let mut once = mouse.clone();
    once.misreads = Some((3, 1));
    let end = remove(&mut once, there.copy());
    assert!(in_use(&end), "{end:?}");
    // Half written: nothing is said of who plays what.
    for broken in [1, 60, 200] {
        let mut half = mouse.clone();
        let bytes = half.memory[3].as_mut().unwrap();
        for position in 5..=8 {
            shape().set_binding(bytes, 0, position, [0x80, 1, 0, 4]);
        }
        bytes[broken] ^= 1;
        let copy = there.copy().clone();
        let damaged = MacroOutcome::Refused(NotStored::Damaged(3));
        assert_eq!(remove(&mut half, &copy), damaged);
        let planned = MacroCopy::begun(
            copy.layout(),
            Place::Sector(7),
            copy.bytes().to_vec(),
            copy.made_of().clone(),
        );
        assert_eq!(store(&mut half, &planned), damaged);
        assert_eq!(half.written, Vec::<u8>::new());
    }
    // One that was never written has no buttons.
    mouse.memory[3] = Some(vec![0xFF; 255]);
    assert_eq!(remove(&mut mouse, there.copy()), MacroOutcome::Removed);
}

#[test]
fn the_whole_macro_of_another_program_is_no_part_of_ours() {
    let mut mouse = Mouse::default();
    let copy = planned(&mut mouse);
    let there = |mouse: &mut Mouse| reading(mouse, std::slice::from_ref(&copy)).ours[0].there;
    mouse.fill(6, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    assert_eq!(there(&mut mouse), There::Other);
    let all = reading(&mut mouse, std::slice::from_ref(&copy));
    assert_eq!(all.others, 1);
    // What begins as ours and has no checksum was cut off.
    let mut cut = copy.bytes().to_vec();
    cut[20..].fill(0xFF);
    mouse.memory[6] = Some(cut);
    assert_eq!(there(&mut mouse), There::Part);
    mouse.memory[6] = Some(vec![0xFF; 255]);
    assert_eq!(there(&mut mouse), There::Nothing);
}

#[test]
fn giving_and_removing_a_macro_count_as_changes() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let there = stored(&mut mouse);
    let give = |backup: &mut KeyBackup, ms| {
        let to = ButtonTo::Macro(&there);
        macros::set_button(model(), 1, backup, BUTTON, to, (&[], &[]), at(ms)).err()
    };
    let too_often = Some(NotChanged::TooOften);
    assert_eq!(give(&mut backup, 10_000), None);
    assert_eq!(give(&mut backup, 10_100), too_often);
    let remove = |backup: &mut KeyBackup, ms| {
        macros::remove(model(), 1, backup, there.copy(), true, at(ms)).err()
    };
    assert_eq!(remove(&mut backup, 10_200), Some(NotStored::TooOften));
    assert_eq!(remove(&mut backup, 20_000), None);
    let mut given = 0;
    for n in 1..150 {
        given += u32::from(give(&mut backup, 20_000 + n * 2_000).is_none());
    }
    assert!(given < 100, "{given} writes in some minutes");
    assert_eq!(give(&mut backup, 400_000), too_often);
}

#[test]
fn a_copy_that_took_our_macro_for_the_original_has_a_way_out() {
    let mut mouse = Mouse::default();
    let mut first = backup(&mut mouse);
    let there = stored(&mut mouse);
    let ours = [there.clone()];
    set(&mut mouse, &mut first, ButtonTo::Macro(&there), &[]);
    // Made while the button played it.
    let mut bad = backup(&mut mouse);
    let copies = [there.copy().clone()];
    assert!(macros::original_is_ours(&bad, BUTTON, &copies));
    assert!(!macros::original_is_ours(&first, BUTTON, &copies));
    let mut now = 50_000_000;
    let mut to = |mouse: &mut Mouse, change, ours: &[InMouse]| {
        now += 3_600_000;
        let to = ButtonTo::Key(change);
        let talk = macros::set_button(model(), 1, &mut bad, BUTTON, to, (ours, &copies), at(now));
        talk.map(|talk| run!(talk, mouse))
    };
    let refused = to(&mut mouse, KeyChange::Original, &ours);
    assert_eq!(refused, Err(NotChanged::NoOriginal));
    let off = to(&mut mouse, KeyChange::Off, &ours);
    assert!(matches!(off, Ok(KeyOutcome::Confirmed(_))), "{off:?}");
    let more = to(&mut mouse, KeyChange::Mouse(MouseButton::Back), &[]);
    assert!(matches!(more, Ok(KeyOutcome::Confirmed(_))), "{more:?}");
    assert_eq!(remove(&mut mouse, there.copy()), MacroOutcome::Removed);
}

// ---- What the second review of 2026-12-25 found.

#[test]
fn a_sector_that_is_not_whole_or_not_read_is_not_called_of_another_program() {
    let mut mouse = Mouse::default();
    let ours = stored(&mut mouse).copy().clone();
    let there = |mouse: &mut Mouse| reading(mouse, std::slice::from_ref(&ours)).ours[0].there;
    // Read wrong once: it is asked again.
    let mut once = mouse.clone();
    once.misreads = Some((6, 1));
    assert_eq!(there(&mut once), There::Whole);
    let mut damaged = mouse.clone();
    damaged.memory[6].as_mut().unwrap()[2] ^= 1;
    // The same both times, and not whole: that is what is there, and it does not go by itself.
    assert_eq!(there(&mut damaged), There::Damaged);
    // Another thing each time.
    damaged.misreads = Some((6, 1));
    assert_eq!(there(&mut damaged), There::Unsure);
    let mut silent = mouse.clone();
    silent.memory[6] = None;
    assert_eq!(there(&mut silent), There::Unsure);
    // Whole by its own checksum, it is of another program.
    mouse.fill(6, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    assert_eq!(there(&mut mouse), There::Other);
}

#[test]
fn a_damaged_profile_that_is_not_in_use_keeps_no_macro_on_a_button() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let there = stored(&mut mouse);
    set(&mut mouse, &mut backup, ButtonTo::Macro(&there), &[]);
    mouse.memory[3].as_mut().unwrap()[60] ^= 1;
    let end = read(&mut mouse, std::slice::from_ref(there.copy()));
    assert_eq!(end, MacroOutcome::Refused(NotStored::Damaged(3)));
    // The profile in use and that one sector are enough to say whose macro it is, and to take it off.
    let confirmed = run!(
        macros::confirm(model(), 1, there.copy()).unwrap(),
        &mut mouse
    );
    assert_eq!(confirmed, MacroOutcome::Stored(there.clone()));
    let off = ButtonTo::Key(KeyChange::Off);
    let end = set(&mut mouse, &mut backup, off, &[there]);
    assert!(matches!(end, KeyOutcome::Confirmed(_)), "{end:?}");
}

#[test]
fn a_macro_that_cannot_be_read_now_is_not_called_gone() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let there = stored(&mut mouse);
    let sector = mouse.memory[6].take();
    let end = set(&mut mouse, &mut backup, ButtonTo::Macro(&there), &[]);
    assert_eq!(end, KeyOutcome::Refused(NotChanged::MacroUnread));
    let confirmed = run!(
        macros::confirm(model(), 1, there.copy()).unwrap(),
        &mut mouse
    );
    assert_eq!(confirmed, MacroOutcome::Refused(UNREAD));
    mouse.memory[6] = sector;
    let end = set(&mut mouse, &mut backup, ButtonTo::Macro(&there), &[]);
    assert!(matches!(end, KeyOutcome::Confirmed(_)), "{end:?}");
}

// ---- What the third review of 2026-12-25 found.

#[test]
fn a_damaged_profile_gets_no_macro_back_from_the_copy() {
    let mut mouse = Mouse::default();
    // The macro of another program, on a button, in the second layer, and on a place without a button.
    mouse.fill(9, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    let theirs = [0, 9, 0, 0];
    for (layer, position) in [(0, 5), (1, 6), (0, 15)] {
        mouse.bind(1, layer, position, theirs);
    }
    let mut copy = backup(&mut mouse);
    // Gone since, and the profile in use is damaged.
    mouse.memory[9] = Some(vec![0xFF; 255]);
    mouse.memory[1].as_mut().unwrap()[100] ^= 1;
    let end = run!(
        keys::restore(model(), 1, &mut copy, at(0)).unwrap(),
        &mut mouse
    );
    let KeyOutcome::Differs(now, places) = end else {
        panic!("{end:?}");
    };
    assert_eq!(places, [KeyPosition(5), KeyPosition::in_layer(1, 6)]);
    assert!(sector::is_whole(mouse.bytes(1)));
    for (layer, position) in places_of_all() {
        let does = shape().binding(mouse.bytes(1), layer, position);
        assert!(!does.is_some_and(sector::is_macro), "{layer} {position}");
    }
    // What it is now is all that can go back.
    assert!(!keys::is_back(&copy, &now));
    copy.mark_unknown(&places);
    assert!(keys::is_back(&copy, &now));
}

fn places_of_all() -> impl Iterator<Item = (u8, u8)> {
    (0..2).flat_map(|layer| (1..=16).map(move |position| (layer, position)))
}

#[test]
fn a_button_loses_ours_only_while_that_is_there() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let there = stored(&mut mouse);
    set(&mut mouse, &mut backup, ButtonTo::Macro(&there), &[]);
    // Another program wrote there after it was read back.
    mouse.fill(6, &[0x43, 0, 9, 0x44, 0, 9, 0xFF]);
    mouse.written.clear();
    let off = ButtonTo::Key(KeyChange::Off);
    let end = set(&mut mouse, &mut backup, off, &[there]);
    assert_eq!(end, KeyOutcome::Refused(NotChanged::MacroGone));
    assert_eq!(mouse.written, Vec::<u8>::new());
}

// Found by the random walk: one question lay between, and another program can write in that time.
#[test]
fn nothing_is_asked_between_the_macro_and_the_write_of_its_button() {
    let mut mouse = Mouse::default();
    let mut backup = backup(&mut mouse);
    let there = stored(&mut mouse);
    let before_a_write = |mouse: &Mouse| {
        let first = mouse.asked.iter().position(|q| q.0 == 6).unwrap();
        mouse.asked[first - 1]
    };
    assert_eq!(before_a_write(&mouse), (5, [0, 6]), "it is seen empty");
    let to = [ButtonTo::Macro(&there), ButtonTo::Key(KeyChange::Off)];
    for (to, ours) in to.into_iter().zip([&[][..], std::slice::from_ref(&there)]) {
        mouse.asked.clear();
        let end = set(&mut mouse, &mut backup, to, ours);
        assert!(matches!(end, KeyOutcome::Confirmed(_)), "{end:?}");
        assert_eq!(before_a_write(&mouse), (5, [0, 6]), "a part of its sector");
    }
    mouse.asked.clear();
    let end = remove(&mut mouse, there.copy());
    assert_eq!(end, MacroOutcome::Removed);
    assert_eq!(before_a_write(&mouse), (5, [0, 6]), "it is seen whole");
}
