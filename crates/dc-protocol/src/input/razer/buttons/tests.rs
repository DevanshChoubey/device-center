use dc_core::Timestamp;
use dc_core::input_keys::{
    ComputerKey, KeyChange, KeyStroke, MediaKey, MouseButton, MouseFunction, OtherAction,
};
use proptest::prelude::*;

use super::*;
use crate::input::find;
use crate::input::keys::{back_up, change, plan as plan_of, read, restore};

fn mouse() -> &'static Model {
    find(0x1532, 0x00AB).unwrap()
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

// derived-upstream: bhattyash32/razer-basilisk-v3-pro 67d6a782, probe/PHASE3.md lines 54 to 77: what a real
// Basilisk V3 Pro gave for profile 1, with the thumb button and the wheel's tilt as in lines 1 to 2 of the captured
// writes of freddirty/basilisk-profiler 3257c3ef, data/session2/session2_cmds.txt (they can be written back).
const NORMAL_KEYS: [(u8, Block); 13] = [
    (0x01, LEFT),
    (0x02, [1, 1, 2, 0, 0, 0, 0]),
    (0x03, [1, 1, 3, 0, 0, 0, 0]),
    (0x04, [1, 1, 4, 0, 0, 0, 0]),
    (0x05, [1, 1, 5, 0, 0, 0, 0]),
    (0x0F, [6, 5, 5, 1, 0x90, 1, 0x90]),
    (0x34, [2, 2, 0, 0x50, 0, 0, 0]),
    (0x35, [0x0E, 3, 0x69, 0, 0x14, 0, 0]),
    (0x60, [6, 1, 6, 0, 0, 0, 0]),
    (0x09, [1, 1, 9, 0, 0, 0, 0]),
    (0x0A, [1, 1, 10, 0, 0, 0, 0]),
    (0x6A, [0x12, 1, 1, 0, 0, 0, 0]),
    (0x0E, [7, 1, 4, 0, 0, 0, 0]),
];

fn v3_pro() -> &'static super::Mouse {
    super::mouse(mouse()).unwrap()
}

fn places() -> impl Iterator<Item = (u8, u8)> {
    v3_pro().places(BOTH)
}

/// Every mouse that is changed, by one of its ids.
fn changed() -> impl Iterator<Item = (&'static Model, &'static super::Mouse)> {
    let of = |m: &'static super::Mouse| (find(0x1532, m.products[0]).unwrap(), m);
    MICE.iter().filter(|m| m.layout.is_some()).map(of)
}

/// What a mouse says of its profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Says {
    /// Which one is in use.
    InUse,
    /// Only which there are.
    List(Vec<u8>),
    /// Nothing.
    Nothing,
}

/// A mouse that keeps what it is told, built from the behaviour the sources describe. Synthetic.
#[derive(Clone)]
struct Mouse {
    model: &'static Model,
    /// By profile, layer and place; profile 0 is what it does now.
    keys: std::collections::BTreeMap<(u8, u8, u8), Block>,
    profile: u8,
    writes: Vec<Vec<u8>>,
    last: Vec<u8>,
    /// Holds this instead of what is written.
    stubborn: Option<Block>,
    /// Stops answering after this many exchanges.
    leaves: Option<usize>,
    /// Takes writes and does not answer them.
    silent_writes: bool,
    exchanges: usize,
    asked_profile: bool,
    says: Says,
    /// The buttons it does not have.
    lacks: Vec<u8>,
    /// Refuses the next question about a button.
    stumbles: bool,
}

impl Mouse {
    fn new() -> Self {
        let mut keys = std::collections::BTreeMap::new();
        for profile in 0..=5 {
            for (position, block) in NORMAL_KEYS {
                keys.insert((profile, 0, position), block);
                keys.insert((profile, 1, position), block);
            }
            keys.insert((profile, 1, 0x09), [0x0A, 2, 0, 0xE9, 0, 0, 0]);
        }
        Self {
            model: mouse(),
            keys,
            profile: 1,
            writes: Vec::new(),
            last: vec![0; REPORT],
            stubborn: None,
            leaves: None,
            silent_writes: false,
            exchanges: 0,
            asked_profile: false,
            says: Says::InUse,
            lacks: Vec::new(),
            stumbles: false,
        }
    }

    /// Another model, with a click, the makers' form of a key, or a DPI function on each button.
    fn of(model: &'static Model) -> Self {
        let mut new = Self::new();
        new.model = model;
        new.keys.clear();
        for profile in 0..=5 {
            for (layer, position) in super::mouse(model).unwrap().places(BOTH) {
                let block = match position {
                    1..=5 | 9 | 10 => [1, 1, position, 0, 0, 0, 0],
                    0x0B => [6, 1, 1, 0, 0, 0, 0],
                    0x0C => [6, 1, 2, 0, 0, 0, 0],
                    0x34 | 0x35 => [0x0E, 1, position.wrapping_add(0x34), 0, 0x14, 0, 0],
                    0x40..=0x55 => [2, 1, 0, position.wrapping_sub(0x22), 0, 0, 0],
                    _ => [0x0C, 1, 1, 0, 0, 0, 0],
                };
                new.keys.insert((profile, layer, position), block);
            }
        }
        new
    }

    fn set(&mut self, position: u8, block: Block) {
        self.keys.insert((0, 0, position), block);
        self.keys.insert((self.profile, 0, position), block);
    }

    fn stored(&self) -> Vec<Block> {
        let of = |l, p| self.keys[&(self.profile, l, p)];
        places().map(|(l, p)| of(l, p)).collect()
    }

    fn respond(&mut self, frame: &[u8]) -> Vec<u8> {
        let command = u16::from_be_bytes([frame[CLASS], frame[ID]]);
        let (profile, position, layer) = (frame[8], frame[9], frame[10]);
        let mut answer = frame.to_vec();
        let refused = match command {
            PROFILE => self.says != Says::InUse,
            PROFILES => self.says == Says::Nothing,
            GET => self.lacks.contains(&position) || std::mem::take(&mut self.stumbles),
            _ => false,
        };
        if refused {
            answer[STATUS] = 3;
            answer[CHECKSUM] = checksum(&answer);
            self.asked_profile |= command == PROFILE;
            return answer;
        }
        match command {
            PROFILE => {
                self.asked_profile = true;
                answer[8] = self.profile;
            }
            PROFILES => {
                let Says::List(all) = &self.says else {
                    panic!("asked which profiles there are");
                };
                answer[8] = 5;
                answer[9..][..all.len()].copy_from_slice(all);
            }
            GET => {
                answer[10] = u8::from(position > 5);
                answer[11..18].copy_from_slice(&self.keys[&(profile, layer, position)]);
            }
            SET => {
                self.writes.push(frame.to_vec());
                let block = self.stubborn.unwrap_or(frame[11..18].try_into().unwrap());
                self.keys.insert((profile, layer, position), block);
                if profile == self.profile {
                    self.keys.insert((0, layer, position), block);
                }
                if self.silent_writes {
                    return vec![0; REPORT];
                }
            }
            _ => panic!("{command:04X}"),
        }
        answer[STATUS] = 2;
        answer[CHECKSUM] = checksum(&answer);
        answer
    }

    fn run(&mut self, mut dialog: Box<dyn KeyDialog>) -> KeyOutcome {
        self.exchanges = 0;
        while let Some(next) = dialog.next() {
            self.exchanges = self.exchanges.saturating_add(1);
            assert!(self.exchanges < 2000, "it never ends");
            if self.leaves.is_some_and(|n| self.exchanges > n) {
                dialog.answer(&[]);
                continue;
            }
            if let Some(frame) = next.frame {
                self.last = self.respond(frame.bytes());
            }
            dialog.answer(&self.last);
        }
        dialog.outcome()
    }

    fn read(&mut self) -> KeyReading {
        let KeyOutcome::Read(reading) = self.run(read(self.model, 0, (0, 0)).unwrap()) else {
            panic!("not read");
        };
        reading
    }
}

fn stroke(usage: u8) -> KeyStroke {
    KeyStroke::new(0, usage).unwrap()
}

// derived-upstream: freddirty/basilisk-profiler 3257c3ef, data/session2/session2_cmds.txt line 111 (19:32:54.456,
// the maker's app sets the wheel's tilt to the key 2), with the transaction id 1F that openrazer uses; the checksum
// is the exclusive or of the bytes given there.
#[test]
fn a_change_is_the_one_of_the_makers_app() {
    let args = [1, 0x34, 0, 2, 2, 0, 0x1F, 0, 0, 0];
    let mut expected = vec![0, 0x1F, 0, 0, 0, 0x0A, 2, 0x0C];
    expected.extend(args);
    expected.resize(88, 0);
    expected.extend([0x2E, 0]);
    let sum = expected[2..88].iter().fold(0, |s, b| s ^ b);
    assert_eq!(sum, 0x2E);
    assert_eq!(report(OURS, &command(SET, args.to_vec())), expected);
    let key = KeyChange::Key(stroke(0x1F));
    assert_eq!(encode(key).unwrap(), args[3..]);
    assert!(Frame::new(Family::Razer, expected).is_ok());
}

// derived-upstream: the captured writes of the same file, lines 106 to 191, and probe/PHASE3.md lines 69 to 77.
#[test]
fn captured_bytes_mean_what_the_sources_say() {
    for (block, action) in [
        ([0; 7], KeyAction::Off),
        (
            [1, 1, 9, 0, 0, 0, 0],
            KeyAction::Mouse(MouseButton::WheelUp),
        ),
        ([2, 2, 0, 0x1E, 0, 0, 0], KeyAction::Key(stroke(0x1E))),
        (
            [0x0A, 2, 0, 0xCD, 0, 0, 0],
            KeyAction::Media(MediaKey::PlayPause),
        ),
        (
            [6, 1, 1, 0, 0, 0, 0],
            KeyAction::Function(MouseFunction::DpiUp),
        ),
        (
            [6, 5, 5, 1, 0x90, 1, 0x90],
            KeyAction::Function(MouseFunction::DpiHeld(400)),
        ),
        // Not the same for both axes, which has no name here.
        (
            [6, 5, 5, 1, 0x90, 1, 0x91],
            KeyAction::Other(OtherAction::Dpi),
        ),
        (
            [0x0E, 3, 0x69, 0, 0x14, 0, 0],
            KeyAction::Function(MouseFunction::ScrollRight),
        ),
        (
            [7, 1, 4, 0, 0, 0, 0],
            KeyAction::Function(MouseFunction::ProfileNext),
        ),
        // The profile with a number, which has no name here.
        (
            [7, 2, 3, 2, 0, 0, 0],
            KeyAction::Other(OtherAction::Profile),
        ),
        // The mail program, and a number of that page without a name.
        (
            [0x0A, 2, 1, 0x8A, 0, 0, 0],
            KeyAction::Function(MouseFunction::Computer(ComputerKey::Mail)),
        ),
        (
            [0x0A, 2, 1, 0x8B, 0, 0, 0],
            KeyAction::Other(OtherAction::Unknown),
        ),
        // On a mouse the sources disagree on what puts the computer to sleep.
        (
            [9, 1, 0x82, 0, 0, 0, 0],
            KeyAction::Other(OtherAction::Unknown),
        ),
        (
            [0x0C, 1, 1, 0, 0, 0, 0],
            KeyAction::Function(MouseFunction::LayerHeld),
        ),
        (
            [1, 1, 0x77, 0, 0, 0, 0],
            KeyAction::Other(OtherAction::Unknown),
        ),
        (
            [2, 2, 0, 0x04, 9, 0, 0],
            KeyAction::Other(OtherAction::Unknown),
        ),
    ] {
        assert_eq!(decode(block), action, "{block:?}");
    }
}

#[test]
fn only_exact_changes_of_listed_buttons_pass_the_guard() {
    let good = [1, 0x04, 0, 2, 2, 0, 0x04, 0, 0, 0];
    let sent = |transaction, args: &[u8]| {
        Frame::new(
            Family::Razer,
            report(transaction, &command(SET, args.to_vec())),
        )
        .is_ok()
    };
    assert!(sent(OURS, &good));
    // The Viper Ultimate has this button and that id; no mouse with that id has side buttons of this number.
    assert!(sent(0x3F, &good));
    assert!(!sent(0x3F, &[1, 0x40, 0, 2, 2, 0, 0x04, 0, 0, 0]));
    assert!(!sent(0x2F, &good), "a transaction id of no mouse");
    for (index, wrong) in [
        (0, 0),    // what the mouse does now: not stored
        (0, 6),    // a profile it does not have
        (1, 0x01), // the left button
        (1, 0x02),
        (1, 0x08), // no such button
        (1, 0x6A),
        (1, 0xFF),
        (2, 2), // no such layer
        (3, 3), // a macro
        (3, 0x0F),
        (4, 6),    // a length that is too long
        (6, 0x66), // the power key
        (9, 1),    // more than was said
    ] {
        let mut args = good;
        args[index] = wrong;
        assert!(!sent(OURS, &args), "{args:?}");
    }
    let mut longer = report(OURS, &command(SET, good.to_vec()));
    longer[40] = 1;
    longer[CHECKSUM] = checksum(&longer);
    assert!(Frame::new(Family::Razer, longer).is_err());
    for args in [[1, 0x04, 2], [6, 0x04, 0], [1, 0x08, 0]] {
        let mut question = args.to_vec();
        question.resize(10, 0);
        assert!(Frame::new(Family::Razer, report(OURS, &command(GET, question))).is_err());
    }
}

/// Whether a change of `place`, as `[profile, button, layer, bytes…]`, may be sent to `product`.
fn passes(product: u16, args: [u8; 10]) -> bool {
    let model = find(0x1532, product).unwrap();
    let id = super::mouse(model).unwrap().transaction(model);
    Frame::new(Family::Razer, report(id, &command(SET, args.to_vec()))).is_ok()
}

// The guard sees bytes, not the mouse they go to: which mouse takes them is `nothing_is_written_to_the_second_layer_of_a_viper…`.
#[test]
fn the_second_layer_is_written_only_where_it_is_changed() {
    let a = [2, 2, 0, 4, 0, 0, 0];
    let at = |position, layer| {
        let mut args = [1, position, layer, 0, 0, 0, 0, 0, 0, 0];
        args[3..].copy_from_slice(&a);
        args
    };
    assert!(passes(0x00DE, at(4, 1)));
    // Never the main buttons, in no layer.
    for main in [1, 2] {
        assert!(!passes(0x00DE, at(main, 0)) && !passes(0x00DE, at(main, 1)));
    }
    // The number pad of a Naga, since 2026-12-25; and a button that no mouse has.
    assert!(passes(0x00B4, at(0x40, 0)) && passes(0x00B4, at(0x40, 1)));
    assert!(!passes(0x00B4, at(0x4C, 0)) && !passes(0x00B4, at(0x4C, 1)));
    // What cannot be put back: a macro.
    let mut macros = at(4, 1);
    macros[3..6].copy_from_slice(&[3, 3, 1]);
    assert!(!passes(0x00DE, macros));
}

// derived-upstream: OpenMouse-Project/mouse-protocol da38edb5, docs/razer-testing.md lines 398 to 412 (tilt on a side button, the
// layer button); ParkerFoundry/MotusVane 88be81cc, docs/PROTOCOL.md lines 98 and 101 (DPI functions, the layer button);
// freddirty/basilisk-profiler 3257c3ef, data/session2/session2_cmds.txt lines 1 to 2 (400 DPI while held).
#[test]
fn a_function_has_the_bytes_the_sources_saw() {
    for (function, bytes) in [
        (MouseFunction::DpiUp, [6, 1, 1, 0, 0, 0, 0]),
        (MouseFunction::DpiDown, [6, 1, 2, 0, 0, 0, 0]),
        (MouseFunction::DpiNext, [6, 1, 6, 0, 0, 0, 0]),
        (MouseFunction::DpiHeld(400), [6, 5, 5, 1, 0x90, 1, 0x90]),
        (MouseFunction::ScrollLeft, [0x0E, 1, 0x68, 0, 0x14, 0, 0]),
        (MouseFunction::ScrollRight, [0x0E, 1, 0x69, 0, 0x14, 0, 0]),
        (MouseFunction::LayerHeld, [0x0C, 1, 1, 0, 0, 0, 0]),
        // derived-upstream: geezmolycos/razerqdhid 4363a883, docs/cmd_button-en.md lines 221 to 236; janeblower/easyrazer 695830eb,
        // docs/en/devices/huntsman-v2-analog/protocol.md lines 103 and 106 (firmware); Couiz/rztray 6518c4db, docs/protocol.md line 370.
        (MouseFunction::ProfileNext, [7, 1, 4, 0, 0, 0, 0]),
        (MouseFunction::ProfilePrevious, [7, 1, 5, 0, 0, 0, 0]),
        (
            MouseFunction::Computer(ComputerKey::ScreenBrighter),
            [0x0A, 2, 0, 0x6F, 0, 0, 0],
        ),
        (
            MouseFunction::Computer(ComputerKey::Browser),
            [0x0A, 2, 2, 0x23, 0, 0, 0],
        ),
    ] {
        assert_eq!(encode(KeyChange::Function(function)), Some(bytes));
        assert_eq!(decode(bytes), KeyAction::Function(function));
        assert!(can_write(bytes));
    }
    for none in [
        MouseFunction::DpiShift,
        MouseFunction::DpiHeld(99),
        MouseFunction::DpiHeld(6401),
    ] {
        assert_eq!(encode(KeyChange::Function(none)), None);
    }
}

#[test]
fn a_mouse_changes_its_profile_only_where_it_has_several_and_never_puts_the_computer_to_sleep() {
    let functions = |product| {
        let mouse = tables::MICE.iter().find(|m| m.products.contains(&product));
        mouse.unwrap().functions()
    };
    // Basilisk V3 Pro; Viper V3 Pro, which has one.
    for (product, several) in [(0x00AA, true), (0x00C0, false)] {
        let all = functions(product);
        for profile in [MouseFunction::ProfileNext, MouseFunction::ProfilePrevious] {
            assert_eq!(all.contains(&profile), several, "{product:#x}");
        }
        let computer = |k| all.contains(&MouseFunction::Computer(k));
        assert!(ComputerKey::OF_MEDIA.into_iter().all(computer));
        for system in [ComputerKey::Sleep, ComputerKey::Wake] {
            assert!(!computer(system));
        }
    }
    for number in [1, 2, 4, 0x81, 0x82, 0x83] {
        assert!(!can_write([9, 1, number, 0, 0, 0, 0]));
    }
    // A profile by its number, one without going round, and a number of the consumer page without a name.
    for block in [
        [7, 2, 3, 1, 0, 0, 0],
        [7, 1, 1, 0, 0, 0, 0],
        [0x0A, 2, 0, 0x30, 0, 0, 0],
    ] {
        assert!(!can_write(block), "{block:?}");
    }
}

fn set(
    mouse: &mut Mouse,
    backup: &mut KeyBackup,
    place: u16,
    to: KeyChange,
    ms: i64,
) -> KeyOutcome {
    let talk = change(mouse.model, 0, backup, KeyPosition(place), to, at(ms));
    mouse.run(talk.unwrap())
}

const HOLDS: KeyChange = KeyChange::Function(MouseFunction::LayerHeld);

#[test]
fn a_button_of_the_second_layer_is_changed_alone_and_put_back() {
    let mut mouse = Mouse::new();
    let before = mouse.keys.clone();
    let mut backup = back_up(&mouse.read()).unwrap();
    let a = KeyChange::Key(stroke(4));
    let KeyOutcome::Confirmed(now) = set(&mut mouse, &mut backup, 0x104, a, 0) else {
        panic!("not confirmed");
    };
    assert_eq!(
        now.map.action(KeyPosition(0x104)),
        Some(KeyAction::Key(stroke(4)))
    );
    assert_eq!(
        now.map.action(KeyPosition(4)),
        Some(KeyAction::Mouse(MouseButton::Back))
    );
    assert_eq!(mouse.writes.len(), 1);
    assert_eq!(mouse.writes[0][8..11], [1, 4, 1]);
    let changed = crate::input::keys::changed(&backup, &now).unwrap();
    let places: Vec<_> = changed.iter().map(|b| b.position.0).collect();
    assert_eq!(places, [0x104]);
    let end = set(&mut mouse, &mut backup, 0x104, KeyChange::Original, 5000);
    assert!(matches!(end, KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.keys, before);
}

#[test]
fn the_button_for_the_second_layer_has_it_in_both_and_gives_both_back() {
    for back in [KeyChange::Original, KeyChange::Off] {
        let mut mouse = Mouse::new();
        let before = mouse.keys.clone();
        let mut backup = back_up(&mouse.read()).unwrap();
        let end = set(&mut mouse, &mut backup, 4, HOLDS, 0);
        assert!(matches!(end, KeyOutcome::Confirmed(_)));
        assert_eq!(mouse.keys[&(1, 0, 4)], HOLD);
        assert_eq!(mouse.keys[&(1, 1, 4)], HOLD);
        let end = set(&mut mouse, &mut backup, 4, back, 5000);
        assert!(matches!(end, KeyOutcome::Confirmed(_)));
        assert_eq!(mouse.keys[&(1, 1, 4)], before[&(1, 1, 4)]);
        let talk = restore(mouse.model, 0, &mut backup, at(9000)).unwrap();
        mouse.run(talk);
        assert_eq!(mouse.keys, before);
    }
}

#[test]
fn what_the_second_layer_has_and_cannot_be_put_back_stays() {
    let mut mouse = Mouse::new();
    mouse.keys.insert((1, 1, 4), [3, 3, 1, 2, 3, 0, 0]);
    let mut backup = back_up(&mouse.read()).unwrap();
    for (place, to) in [(4, HOLDS), (0x104, KeyChange::Off)] {
        let end = change(mouse.model, 0, &mut backup, KeyPosition(place), to, at(0));
        assert_eq!(end.err(), Some(NotChanged::NoWayBack));
    }
    // The first layer is its own.
    let end = set(&mut mouse, &mut backup, 4, KeyChange::Off, 0);
    assert!(matches!(end, KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.keys[&(1, 1, 4)], [3, 3, 1, 2, 3, 0, 0]);
}

/// A real Viper Mini and, by one of two reports, a Viper V3 Pro answered for the other layer; the rest are of their kind.
const VIPERS: [u16; 12] = [
    0x008A, 0x0078, 0x007A, 0x007B, 0x0091, 0x00A5, 0x00A6, 0x00B8, 0x009E, 0x009F, 0x00C0, 0x00C1,
];

#[test]
fn nothing_is_written_to_the_second_layer_of_a_viper_that_may_answer_for_the_first() {
    for product in VIPERS {
        let model = find(0x1532, product).unwrap();
        let mut mouse = Mouse::of(model);
        let reading = mouse.read();
        assert!(reading.layer_unsure && !reading.layer_not_tried);
        assert!(reading.offers.iter().all(|o| o.position.0 < 0x100));
        assert!(reading.map.keys.iter().all(|k| k.position.0 < 0x100));
        // A copy from before, when the layer was open and something was changed in it: it goes back without that layer.
        let mut backup = back_up(&reading).unwrap();
        for ((_, layer, position), block) in &mut mouse.keys {
            if (*layer, *position) == (1, 4) || (*layer, *position) == (0, 5) {
                *block = [0; 7];
            }
        }
        let place = KeyPosition(0x104);
        let end = change(model, 0, &mut backup, place, KeyChange::Off, at(0));
        assert_eq!(end.err(), Some(NotChanged::NoSuchKey));
        let end = change(model, 0, &mut backup, KeyPosition(3), HOLDS, at(0));
        assert_eq!(end.err(), Some(NotChanged::NotPossible));
        let talk = restore(model, 0, &mut backup, at(5000)).unwrap();
        mouse.run(talk);
        assert!(!mouse.writes.is_empty(), "{product:04X}");
        assert!(mouse.writes.iter().all(|w| w[10] == 0), "{product:04X}");
    }
}

#[test]
fn a_mouse_without_a_second_layer_here_has_no_place_or_button_for_it() {
    let model = find(0x1532, 0x008A).unwrap();
    let mut mouse = Mouse::of(model);
    let reading = mouse.read();
    assert!(reading.offers.iter().all(|o| o.position.0 < 0x100));
    assert!(!reading.functions.contains(&MouseFunction::LayerHeld));
    assert!(reading.functions.contains(&MouseFunction::DpiNext));
    let mut backup = back_up(&reading).unwrap();
    let place = KeyPosition(0x104);
    let end = change(model, 0, &mut backup, place, KeyChange::Off, at(0));
    assert_eq!(end.err(), Some(NotChanged::NoSuchKey));
    let end = change(model, 0, &mut backup, KeyPosition(3), HOLDS, at(0));
    assert_eq!(end.err(), Some(NotChanged::NotPossible));
    assert_eq!(mouse.writes.len(), 0);
}

#[test]
fn a_second_layer_nobody_changed_on_the_model_says_so() {
    let says = |product| {
        let reading = Mouse::of(find(0x1532, product).unwrap()).read();
        (reading.not_tried, reading.layer_not_tried)
    };
    assert_eq!(says(0x00B7), (false, false));
    assert_eq!(says(0x007D), (false, true));
    // Then the whole mouse says it.
    assert_eq!(says(0x00C3), (true, false));
    // Seen on a Viper V3 Pro SE, a Viper V4 Pro, a Naga V2 HyperSpeed and a Basilisk V3 (freenapse 2957716,
    // FEATURES.md L99-L103).
    for seen in [0x00DE, 0x00DF, 0x00E5, 0x00E6, 0x00B4, 0x0099] {
        assert_eq!(says(seen), (false, false), "{seen:04X}");
    }
}

// derived-upstream: rztray 6518c4db, crates/rzproto/src/catalog/gen/mice.rs and catalog/verified.rs L108 (Viper V4 Pro),
// `hypershift: true` for every one of these. A real Viper Mini gives the layer that was written last for either (OpenMouse
// mouse-protocol da38edb5, viper-mini-hid.test.ts L410-L413), and a Viper V3 Pro too (codec.ts L120-L127): so no Viper but the V3
// Pro SE and the V4 Pro, whose owners changed both and where nobody saw it fail.
#[test]
fn every_mouse_whose_buttons_are_changed_has_its_second_layer_but_most_vipers() {
    for mouse in tables::MICE.iter().filter(|m| m.layout.is_some()) {
        let has = mouse.second.is_open();
        let without = mouse.products.iter().all(|p| VIPERS.contains(p));
        assert_eq!(has, !without, "{:04X?}", mouse.products);
    }
    for mouse in tables::MICE.iter().filter(|m| m.layout.is_none()) {
        assert_eq!(mouse.second, Second::Kept, "{:04X?}", mouse.products);
    }
}

#[test]
fn reads_every_button_and_writes_nothing() {
    let mut mouse = Mouse::new();
    let reading = mouse.read();
    assert_eq!(mouse.writes.len(), 0);
    assert_eq!(reading.map.profile, 1);
    assert_eq!(reading.map.keys.len(), 26);
    let action = |p| reading.map.action(KeyPosition(p));
    assert_eq!(action(1), Some(KeyAction::Mouse(MouseButton::Left)));
    assert_eq!(action(0x34), Some(KeyAction::Key(stroke(0x50))));
    // The layer that is held has places of its own.
    assert_eq!(action(9), Some(KeyAction::Mouse(MouseButton::WheelUp)));
    assert_eq!(action(0x109), Some(KeyAction::Media(MediaKey::VolumeUp)));
    let backup = back_up(&reading).unwrap();
    let blocks: Vec<Block> = backup.keys().iter().map(|k| k.block).collect();
    assert_eq!(blocks, mouse.stored());
}

#[test]
fn other_mice_are_not_asked() {
    // No second source knows their buttons, or the maker's app does not store any on them.
    for product in [0x0043, 0x005C, 0x006B, 0x006E, 0x00B3] {
        assert!(read(find(0x1532, product).unwrap(), 0, (0x1532, product)).is_none());
    }
    assert!(read(find(0x1532, 0x00AA).unwrap(), 0, (0x1532, 0x00AA)).is_some());
}

#[test]
fn one_button_is_changed_read_back_and_put_back_to_the_exact_bytes() {
    let mut mouse = Mouse::new();
    let before = mouse.keys.clone();
    let mut backup = back_up(&mouse.read()).unwrap();
    let to_a = KeyChange::Key(stroke(4));
    let talk = change(self::mouse(), 0, &mut backup, KeyPosition(5), to_a, at(0)).unwrap();
    let KeyOutcome::Confirmed(now) = mouse.run(talk) else {
        panic!("not confirmed");
    };
    assert_eq!(
        now.map.action(KeyPosition(5)),
        Some(KeyAction::Key(stroke(4)))
    );
    assert_eq!(mouse.writes.len(), 1);
    assert_ne!(mouse.keys, before);
    let talk = change(
        self::mouse(),
        0,
        &mut backup,
        KeyPosition(5),
        KeyChange::Original,
        at(5000),
    );
    assert!(matches!(mouse.run(talk.unwrap()), KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.keys, before);
}

#[test]
fn a_change_that_is_already_there_is_not_written() {
    let mut mouse = Mouse::new();
    let mut backup = back_up(&mouse.read()).unwrap();
    let back = KeyChange::Mouse(MouseButton::Back);
    let talk = change(self::mouse(), 0, &mut backup, KeyPosition(4), back, at(0)).unwrap();
    assert!(matches!(mouse.run(talk), KeyOutcome::Read(_)));
    assert_eq!(mouse.writes.len(), 0);
}

#[test]
fn a_mouse_that_keeps_another_value_is_not_called_done() {
    let mut mouse = Mouse::new();
    let mut backup = back_up(&mouse.read()).unwrap();
    mouse.stubborn = Some([1, 1, 2, 0, 0, 0, 0]);
    let talk = change(
        self::mouse(),
        0,
        &mut backup,
        KeyPosition(3),
        KeyChange::Off,
        at(0),
    );
    let KeyOutcome::Differs(now, wrong) = mouse.run(talk.unwrap()) else {
        panic!("it does not say so");
    };
    assert_eq!(wrong, [KeyPosition(3)]);
    let held = now.map.action(KeyPosition(3));
    assert_eq!(held, Some(KeyAction::Mouse(MouseButton::Right)));
    assert_eq!(mouse.writes.len(), 1, "a write is not repeated");
}

#[test]
fn a_write_without_an_answer_is_sent_once_and_judged_by_what_is_read() {
    let mut mouse = Mouse::new();
    let mut backup = back_up(&mouse.read()).unwrap();
    mouse.silent_writes = true;
    let talk = change(
        self::mouse(),
        0,
        &mut backup,
        KeyPosition(3),
        KeyChange::Off,
        at(0),
    );
    assert!(matches!(mouse.run(talk.unwrap()), KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.writes.len(), 1);
}

#[test]
fn a_broken_off_change_is_never_called_done_and_can_be_put_back() {
    let whole = Mouse::new();
    // 28 exchanges read the map and the profile; then the write, the map again, and what the mouse does now.
    for leaves in 0..60 {
        let mut mouse = whole.clone();
        let mut backup = back_up(&mouse.read()).unwrap();
        let talk = change(
            self::mouse(),
            0,
            &mut backup,
            KeyPosition(4),
            KeyChange::Off,
            at(0),
        );
        mouse.leaves = Some(leaves);
        let outcome = mouse.run(talk.unwrap());
        match outcome {
            KeyOutcome::NotRead(_) => assert!(mouse.writes.is_empty(), "{leaves}"),
            KeyOutcome::NotConfirmed(_) => assert!((28..56).contains(&leaves), "{leaves}"),
            KeyOutcome::Confirmed(_) => assert!(leaves >= 56, "{leaves}"),
            KeyOutcome::Read(_)
            | KeyOutcome::Refused(_)
            | KeyOutcome::NotStored(_)
            | KeyOutcome::Differs(..)
            | KeyOutcome::OtherChanged(..) => {
                panic!("{leaves}")
            }
        }
        mouse.leaves = None;
        let talk = restore(self::mouse(), 0, &mut backup, at(1)).unwrap();
        let outcome = mouse.run(talk);
        assert!(matches!(
            outcome,
            KeyOutcome::Confirmed(_) | KeyOutcome::Read(_)
        ));
        assert_eq!(mouse.keys, whole.keys);
    }
}

#[test]
fn a_dialog_that_is_dropped_says_whether_a_write_went_out() {
    let mut mouse = Mouse::new();
    let mut backup = back_up(&mouse.read()).unwrap();
    let mut talk = change(
        self::mouse(),
        0,
        &mut backup,
        KeyPosition(4),
        KeyChange::Off,
        at(0),
    )
    .unwrap();
    while mouse.writes.is_empty() {
        assert!(matches!(talk.outcome(), KeyOutcome::NotRead(_)));
        let frame = talk.next().unwrap().frame.unwrap();
        let answer = mouse.respond(frame.bytes());
        if mouse.writes.is_empty() {
            talk.answer(&answer);
        }
    }
    assert!(matches!(talk.outcome(), KeyOutcome::NotConfirmed(_)));
}

#[test]
fn places_outside_the_model_and_kept_buttons_are_refused() {
    let mut mouse = Mouse::new();
    let mut backup = back_up(&mouse.read()).unwrap();
    for position in [0, 6, 0x33, 0x36, 0x7F, 0xFF] {
        let refused = change(
            self::mouse(),
            0,
            &mut backup,
            KeyPosition(position),
            KeyChange::Off,
            at(0),
        );
        assert_eq!(refused.err(), Some(NotChanged::NoSuchKey), "{position}");
    }
    for position in [0x01, 0x02, 0x09, 0x0A, 0x0E, 0x6A] {
        let refused = change(
            self::mouse(),
            0,
            &mut backup,
            KeyPosition(position),
            KeyChange::Off,
            at(0),
        );
        assert!(matches!(refused.err(), Some(NotChanged::ReadOnly(_))));
    }
}

#[test]
fn the_last_left_click_stays() {
    // The maker's app gave the left button's click to the wheel button.
    let mut mouse = Mouse::new();
    mouse.set(1, [1, 1, 2, 0, 0, 0, 0]);
    mouse.set(3, LEFT);
    let mut backup = back_up(&mouse.read()).unwrap();
    let talk = change(
        self::mouse(),
        0,
        &mut backup,
        KeyPosition(3),
        KeyChange::Off,
        at(0),
    );
    assert_eq!(
        mouse.run(talk.unwrap()),
        KeyOutcome::Refused(NotChanged::LeftClick)
    );
    assert_eq!(mouse.writes.len(), 0);
}

#[test]
fn a_left_click_on_the_wheel_or_in_the_held_layer_does_not_count() {
    let mut mouse = Mouse::new();
    mouse.set(1, [0; 7]);
    mouse.set(0x34, LEFT);
    assert!(back_up(&mouse.read()).is_none());
}

#[test]
fn what_could_not_be_put_back_is_not_changed() {
    let macro_block = [3, 3, 0, 1, 1, 0, 0];
    // In the backup already.
    let mut mouse = Mouse::new();
    mouse.set(4, macro_block);
    let mut backup = back_up(&mouse.read()).unwrap();
    let off = KeyChange::Off;
    let refused = change(self::mouse(), 0, &mut backup, KeyPosition(4), off, at(0));
    assert_eq!(refused.err(), Some(NotChanged::NoWayBack));
    // Put there by another program since.
    mouse.set(5, macro_block);
    let talk = change(self::mouse(), 0, &mut backup, KeyPosition(5), off, at(0)).unwrap();
    assert_eq!(mouse.run(talk), KeyOutcome::Refused(NotChanged::NoWayBack));
    assert_eq!(mouse.writes.len(), 0);
}

#[test]
fn another_profile_than_the_backup_is_left_alone() {
    let mut mouse = Mouse::new();
    let mut backup = back_up(&mouse.read()).unwrap();
    mouse.profile = 3;
    let off = KeyChange::Off;
    let talk = change(self::mouse(), 0, &mut backup, KeyPosition(4), off, at(0)).unwrap();
    let refused = KeyOutcome::Refused(NotChanged::OtherProfile);
    assert_eq!(mouse.run(talk), refused);
    let talk = restore(self::mouse(), 0, &mut backup, at(0)).unwrap();
    assert_eq!(mouse.run(talk), refused);
    assert_eq!(mouse.writes.len(), 0);
}

#[test]
fn a_restore_says_what_it_could_not_put_back() {
    let mut mouse = Mouse::new();
    let mut backup = back_up(&mouse.read()).unwrap();
    mouse.set(4, [0; 7]);
    mouse.set(0x6A, [0; 7]);
    let current = mouse.read();
    let plan = plan_of(&backup, &current).unwrap();
    assert_eq!(plan.left_out, [KeyPosition(0x6A)]);
    assert_eq!(plan.writes.len(), 1);
    let talk = restore(self::mouse(), 0, &mut backup, at(0)).unwrap();
    let KeyOutcome::Differs(_, wrong) = mouse.run(talk) else {
        panic!("it does not say so");
    };
    assert_eq!(wrong, [KeyPosition(0x6A)]);
}

#[test]
fn a_late_answer_about_another_button_is_not_taken() {
    let mut talk = Buttons::read(mouse()).unwrap();
    let mut mouse = Mouse::new();
    let profile = talk.next().unwrap().frame.unwrap();
    talk.answer(&mouse.respond(profile.bytes()));
    let first = talk.next().unwrap().frame.unwrap();
    let late = mouse.respond(first.bytes());
    talk.answer(&late);
    let _ = talk.next().unwrap().frame.unwrap();
    talk.answer(&late);
    assert!(talk.next().unwrap().frame.is_none(), "it waits for its own");
    assert_eq!(talk.raw.len(), 1);
    let mut torn = late;
    torn[12] ^= 1;
    talk.answer(&torn);
    assert_eq!(talk.raw.len(), 1);
}

fn any_change() -> impl Strategy<Value = KeyChange> {
    let button = prop_oneof![
        Just(MouseButton::Left),
        Just(MouseButton::Right),
        Just(MouseButton::Middle),
        Just(MouseButton::Back),
        Just(MouseButton::Forward),
        Just(MouseButton::WheelUp),
        Just(MouseButton::WheelDown),
    ];
    let key =
        (any::<u8>(), any::<u8>()).prop_filter_map("not a key", |(m, u)| KeyStroke::new(m, u));
    prop_oneof![
        Just(KeyChange::Off),
        button.prop_map(KeyChange::Mouse),
        key.prop_map(KeyChange::Key),
        proptest::sample::select(&MediaKey::ALL[..]).prop_map(KeyChange::Media),
    ]
}

fn any_block() -> impl Strategy<Value = Block> {
    prop_oneof![
        3 => any_change().prop_map(|c| encode(c).unwrap()),
        2 => Just(LEFT),
        1 => any::<Block>(),
    ]
}

fn any_keys() -> impl Strategy<Value = Vec<RawKey>> {
    proptest::collection::vec(any_block(), 26).prop_map(|blocks| {
        let key = |((layer, position), block)| RawKey {
            layer,
            position,
            block,
        };
        places().zip(blocks).map(key).collect()
    })
}

#[test]
fn every_mouse_is_changed_and_put_back_with_its_own_buttons() {
    for (model, table) in changed() {
        let mut mouse = Mouse::of(model);
        let before = mouse.keys.clone();
        let mut backup = back_up(&mouse.read()).unwrap();
        for (time, button) in table.buttons.iter().enumerate() {
            let now = at(i64::try_from(time).unwrap().saturating_mul(2000));
            let position = KeyPosition::from(button.0);
            let key = KeyChange::Key(stroke(0x68));
            let talk = change(model, 0, &mut backup, position, key, now);
            if button.2.is_some() {
                assert!(matches!(talk.err(), Some(NotChanged::ReadOnly(_))));
                continue;
            }
            let outcome = mouse.run(talk.unwrap());
            assert!(
                matches!(outcome, KeyOutcome::Confirmed(_)),
                "{}",
                model.name
            );
        }
        let talk = restore(model, 0, &mut backup, at(0)).unwrap();
        assert!(matches!(mouse.run(talk), KeyOutcome::Confirmed(_)));
        assert_eq!(mouse.keys, before, "{}", model.name);
        let asks_profile = matches!(table.profile, Profile::Asked(_) | Profile::Found(_));
        assert_eq!(mouse.asked_profile, asks_profile, "{}", model.name);
    }
}

#[test]
fn a_mouse_that_is_only_read_gives_no_backup_and_takes_no_change() {
    let mut other = back_up(&Mouse::new().read()).unwrap();
    for table in MICE.iter().filter(|m| m.layout.is_none()) {
        for product in table.products {
            let model = find(0x1532, *product).unwrap();
            let mut mouse = Mouse::of(model);
            let reading = mouse.read();
            assert_eq!(reading.map.keys.len(), table.buttons.len());
            assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
            assert!(back_up(&reading).is_none());
            let off = KeyChange::Off;
            let refused = change(model, 0, &mut other, KeyPosition(4), off, at(0));
            assert_eq!(refused.err(), Some(NotChanged::Model));
        }
    }
}

// One that nobody was seen to change, with one stored profile in the maker's list.
fn not_tried() -> &'static Model {
    find(0x1532, 0x00C3).unwrap()
}

// The same, with several.
fn with_several() -> &'static Model {
    find(0x1532, 0x00DB).unwrap()
}

fn wheel_click_off(mouse: &mut Mouse, backup: &mut KeyBackup) -> KeyOutcome {
    let off = KeyChange::Off;
    mouse.run(change(mouse.model, 0, backup, KeyPosition(3), off, at(0)).unwrap())
}

#[test]
fn a_mouse_nobody_changed_says_so_and_a_tried_one_does_not() {
    for (model, table) in changed() {
        let reading = Mouse::of(model).read();
        assert_eq!(reading.not_tried, !table.tried, "{}", model.name);
    }
    assert!(Mouse::of(not_tried()).read().not_tried);
}

// OpenMouse mouse-protocol da38edb, docs/razer-testing.md lines 441 to 443: a real Viper Ultimate is silent to 1F and
// answers 3F. JSa25/FreeRazer 8d42e801 changed a real DeathAdder V2 Pro with 1F.
#[test]
fn a_mouse_is_asked_with_the_id_it_answers() {
    for (product, id) in [
        (0x007B, 0x3F),
        (0x007D, 0x1F),
        (0x0083, 0xFF),
        (0x00B8, 0x1F),
    ] {
        let mut talk = Buttons::read(find(0x1532, product).unwrap()).unwrap();
        let frame = talk.next().unwrap().frame.unwrap();
        assert_eq!(frame.bytes()[TRANSACTION], id, "{product:04X}");
    }
}

#[test]
fn a_mouse_that_has_only_the_first_profile_is_changed_there() {
    // Those with one refuse both questions.
    for (model, says) in [
        (not_tried(), Says::Nothing),
        (with_several(), Says::List(vec![1])),
    ] {
        let mut mouse = Mouse::of(model);
        mouse.says = says;
        let before = mouse.keys.clone();
        let reading = mouse.read();
        assert_eq!(reading.map.profile, 1);
        let mut backup = back_up(&reading).unwrap();
        let outcome = wheel_click_off(&mut mouse, &mut backup);
        assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
        assert_eq!(mouse.writes[0][8], 1);
        let talk = restore(model, 0, &mut backup, at(5000)).unwrap();
        assert!(matches!(mouse.run(talk), KeyOutcome::Confirmed(_)));
        assert_eq!(mouse.keys, before);
    }
}

#[test]
fn a_mouse_that_does_not_say_which_profile_it_uses_is_only_read() {
    let backup = back_up(&Mouse::of(with_several()).read()).unwrap();
    for says in [Says::List(vec![1, 2]), Says::List(vec![2]), Says::Nothing] {
        let mut mouse = Mouse::of(with_several());
        mouse.says = says;
        let reading = mouse.read();
        assert_eq!(reading.map.profile, 0);
        assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
        assert!(!reading.not_tried, "nothing is offered to try");
        assert!(back_up(&reading).is_none());
        let refused = KeyOutcome::Refused(NotChanged::OtherProfile);
        assert_eq!(wheel_click_off(&mut mouse, &mut backup.clone()), refused);
        let talk = restore(with_several(), 0, &mut backup.clone(), at(0)).unwrap();
        assert_eq!(mouse.run(talk), refused);
        assert_eq!(mouse.writes.len(), 0);
    }
}

#[test]
fn a_button_the_mouse_does_not_have_is_left_out() {
    let mut mouse = Mouse::of(not_tried());
    mouse.lacks = vec![5, 0x60];
    let reading = mouse.read();
    let shown: Vec<_> = reading.offers.iter().map(|o| o.position).collect();
    assert_eq!(
        shown,
        [1, 2, 3, 4, 0x101, 0x102, 0x103, 0x104].map(KeyPosition)
    );
    let mut backup = back_up(&reading).unwrap();
    let stored = serde_json::to_string(&backup).unwrap();
    assert_eq!(serde_json::from_str::<KeyBackup>(&stored).unwrap(), backup);
    let off = KeyChange::Off;
    let refused = change(not_tried(), 0, &mut backup, KeyPosition(5), off, at(0));
    assert_eq!(refused.err(), Some(NotChanged::BadBackup));
    let outcome = wheel_click_off(&mut mouse, &mut backup);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
    let talk = restore(not_tried(), 0, &mut backup, at(5000)).unwrap();
    assert!(matches!(mouse.run(talk), KeyOutcome::Confirmed(_)));
}

#[test]
fn one_refusal_is_not_taken_for_a_missing_button() {
    let mut mouse = Mouse::of(not_tried());
    mouse.stumbles = true;
    assert_eq!(mouse.read().offers.len(), 12);
}

#[test]
fn a_restore_needs_the_places_of_the_backup() {
    let mut mouse = Mouse::of(not_tried());
    let mut backup = back_up(&mouse.read()).unwrap();
    mouse.lacks = vec![0x60];
    let talk = restore(not_tried(), 0, &mut backup, at(0)).unwrap();
    let refused = KeyOutcome::Refused(NotChanged::OtherPlaces);
    assert_eq!(mouse.run(talk), refused);
    let plan = plan_of(&backup, &mouse.read()).unwrap();
    assert_eq!(plan.writes.len(), 0);
    assert_eq!(plan.left_out, [0x60, 0x160].map(KeyPosition));
}

#[test]
fn a_mouse_that_does_not_know_the_question_shows_no_buttons() {
    let unknown = KeyOutcome::NotRead(ReadError::ModelNotRecognised);
    let mut mouse = Mouse::of(not_tried());
    mouse.lacks = vec![1, 2, 3, 4, 5, 0x60];
    let talk = read(not_tried(), 0, (0, 0)).unwrap();
    assert_eq!(mouse.run(talk), unknown);
    // Some answer every question they do not know with zeros.
    let mut mouse = Mouse::of(not_tried());
    for block in mouse.keys.values_mut() {
        *block = [0; 7];
    }
    let talk = read(not_tried(), 0, (0, 0)).unwrap();
    assert_eq!(mouse.run(talk), unknown);
}

#[test]
fn a_mouse_that_keeps_no_change_that_works_is_only_read() {
    // Seen: the DeathAdder V4 Pro keeps a change and does not use it; the Naga Trinity says yes and drops it.
    for product in [0x00BF, 0x0067] {
        let model = find(0x1532, product).unwrap();
        let reading = Mouse::of(model).read();
        assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
        assert!(back_up(&reading).is_none());
    }
}

// Couiz/rztray 6518c4db, crates/rzproto/src/action.rs, and OpenMouse mouse-protocol da38edb, src/razer/buttons.ts:
// the tilt of the wheel is also one of the mouse buttons.
#[test]
fn the_tilt_of_the_wheel_can_be_put_back_in_all_its_forms() {
    for tilt in [0x68, 0x69] {
        assert!(can_write([1, 1, tilt, 0, 0, 0, 0]));
        assert!(can_write([0x0E, 1, tilt, 0, 0x14, 0, 0]));
        assert!(can_write([0x0E, 3, tilt, 0, 0x14, 0, 0]));
    }
    assert!(!can_write([1, 1, 0x67, 0, 0, 0, 0]));
}

#[test]
fn a_backup_fits_only_its_own_model() {
    let mut backup = back_up(&Mouse::new().read()).unwrap();
    for (model, table) in changed() {
        let off = KeyChange::Off;
        let made = change(model, 0, &mut backup.clone(), KeyPosition(3), off, at(0));
        let same = table.layout == Some(Layout::BasiliskV3Pro);
        assert_eq!(made.err() == Some(NotChanged::OtherDevice), !same);
        assert_eq!(restore(model, 0, &mut backup, at(0)).is_ok(), same);
    }
}

#[test]
fn the_tables_name_every_button_once_and_every_mouse_is_known() {
    let mut products: Vec<u16> = Vec::new();
    for table in MICE {
        products.extend(table.products);
        for product in table.products {
            let model = find(0x1532, *product).unwrap();
            assert_eq!(model.kind, crate::input::Kind::Mouse, "{product:04X}");
        }
        let mut positions: Vec<u8> = table.buttons.iter().map(|b| b.0).collect();
        let all = positions.len();
        positions.sort_unstable();
        positions.dedup();
        assert_eq!(positions.len(), all);
        for main in [1, 2, 9, 10] {
            assert!(!table.can_change(main));
        }
    }
    let all = products.len();
    products.sort_unstable();
    products.dedup();
    assert_eq!(products.len(), all);
}

proptest! {
    #[test]
    fn what_is_chosen_is_what_is_read(change in any_change()) {
        let block = encode(change).unwrap();
        prop_assert!(can_write(block));
        let same = match decode(block) {
            KeyAction::Key(k) => KeyChange::Key(k),
            KeyAction::Mouse(b) => KeyChange::Mouse(b),
            KeyAction::Media(k) => KeyChange::Media(k),
            KeyAction::Function(f) => KeyChange::Function(f),
            KeyAction::Off => KeyChange::Off,
            KeyAction::Other(o) => return Err(TestCaseError::fail(format!("{o:?}"))),
        };
        prop_assert_eq!(same, change);
    }

    #[test]
    fn any_bytes_can_be_shown_and_no_macro_is_written(block in any::<Block>()) {
        if decode(block) == KeyAction::Other(OtherAction::Macro) {
            prop_assert!(!can_write(block));
        }
    }

    #[test]
    fn no_step_of_a_restore_takes_the_last_left_click(
        backup in any_keys(),
        current in any_keys(),
    ) {
        let plan = plan(Layout::BasiliskV3Pro, &backup, &current);
        let mut keys = current.clone();
        for write in &plan.writes {
            put(&mut keys, *write);
            prop_assert!(has_left(&keys));
        }
        let left_out = |k: &RawKey| plan.left_out.contains(&v3_pro().place(k));
        for key in differing(&backup, &keys) {
            prop_assert!(left_out(&key), "{key:?} is neither written nor told");
        }
    }

    #[test]
    fn changes_are_undone_to_the_byte(
        changes in proptest::collection::vec((0_usize..7, any_change()), 1..5),
    ) {
        let mut mouse = Mouse::new();
        let before = mouse.keys.clone();
        let mut backup = back_up(&mouse.read()).unwrap();
        let can: Vec<u8> = v3_pro().buttons.iter().filter(|b| b.2.is_none()).map(|b| b.0).collect();
        for (index, (button, new)) in changes.iter().enumerate() {
            let time = at(i64::try_from(index).unwrap().saturating_mul(2000));
            let place = KeyPosition::from(can[*button]);
            let talk = change(self::mouse(), 0, &mut backup, place, *new, time).unwrap();
            let done = matches!(mouse.run(talk), KeyOutcome::Confirmed(_) | KeyOutcome::Read(_));
            prop_assert!(done);
        }
        let talk = restore(self::mouse(), 0, &mut backup, at(0)).unwrap();
        let done = matches!(mouse.run(talk), KeyOutcome::Confirmed(_) | KeyOutcome::Read(_));
        prop_assert!(done);
        prop_assert_eq!(mouse.keys, before);
    }

    #[test]
    fn any_answer_is_survived(answers in proptest::collection::vec(
        proptest::collection::vec(any::<u8>(), 0..100), 0..40,
    )) {
        let mut talk = Buttons::read(mouse()).unwrap();
        for answer in answers {
            if talk.next().is_none() { break; }
            talk.answer(&answer);
        }
        prop_assert!(matches!(talk.outcome(), KeyOutcome::NotRead(_)));
    }
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    // The maker's app gave the right button's click to the wheel button.
    let mut mouse = Mouse::new();
    mouse.set(2, [1, 1, 3, 0, 0, 0, 0]);
    mouse.set(3, [1, 1, 2, 0, 0, 0, 0]);
    let mut backup = back_up(&mouse.read()).unwrap();
    let talk = change(
        self::mouse(),
        0,
        &mut backup,
        KeyPosition(3),
        KeyChange::Off,
        at(0),
    );
    assert_eq!(
        mouse.run(talk.unwrap()),
        KeyOutcome::Refused(NotChanged::RightClick)
    );
    assert_eq!(mouse.writes.len(), 0);
}

#[test]
fn a_put_back_that_stops_halfway_keeps_both_clicks() {
    let reading = Mouse::new().read();
    crate::input::clicks::tests::clicks_at_every_cut(&reading, [1, 2, 3, 4, 5], |block, _| block);
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = Mouse::new().read();
    let refused = crate::input::clicks::refused::of(mouse(), &reading, 4);
    assert_eq!(refused, Vec::<String>::new());
}
