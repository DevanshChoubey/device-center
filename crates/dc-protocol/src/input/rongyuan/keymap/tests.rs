use dc_core::input_keys::{KeyDepth, PressDepth};
use proptest::prelude::*;

use super::*;
use crate::input::keys::{back_up, change, read, restore};
use crate::input::{Channel, Kind, Plug};
use dc_core::Timestamp;

/// A keyboard on its cable, as inarisound/OpenFun60 2da31a06, docs/PROTOCOL.md lines 7 to 10 gives it. It is not in
/// the list of models.
static CABLE: Model = Model {
    vendor: 0x3151,
    product: 0x5030,
    maker: "MonsGeek",
    name: "FUN60 Ultra",
    kind: Kind::Keyboard,
    plug: Plug::Cable,
    family: Family::RongYuan,
    interface: 2,
    usage: (0xFFFF, 2),
    channel: Channel::Feature(REPORT),
    variant: 0,
    charging: false,
    wait: Duration::from_millis(20),
};

/// A keyboard built from the layouts the sources describe. Synthetic: no bytes of a real one.
struct Board {
    id: u32,
    firmware: u16,
    profile: u8,
    keys: Vec<u8>,
    depths: Vec<u8>,
    modes: Vec<u8>,
    asked: Vec<u8>,
    /// Gives the question back this many times first.
    busy: usize,
    /// Gives the answer before instead of a page.
    late: bool,
    /// Changes that are not stored yet.
    waiting: Vec<(u8, [u8; 4])>,
    /// Keeps this instead of what is written.
    stubborn: Option<[u8; 4]>,
    /// Hears nothing after this many reports.
    leaves: Option<usize>,
}

impl Board {
    fn new() -> Self {
        // Every key types A.
        let keys = [[0, 0, 4, 0]; 128].concat();
        // derived-upstream: OpenFun60, docs/PROTOCOL.md lines 74 to 80: the factory depth is 200.
        let depths = [200_u16; 128].iter().flat_map(|d| d.to_le_bytes());
        Self {
            id: FUN60_ULTRA,
            firmware: 0x0306,
            profile: 0,
            keys,
            depths: depths.collect(),
            modes: vec![0; 128],
            asked: Vec::new(),
            busy: 0,
            late: false,
            waiting: Vec::new(),
            stubborn: None,
            leaves: None,
        }
    }

    fn respond(&mut self, frame: &[u8], last: &[u8]) -> Vec<u8> {
        self.asked.push(frame[0]);
        if frame[0] == SET {
            self.set(frame);
            return Vec::new();
        }
        if self.busy > 0 {
            self.busy = self.busy.saturating_sub(1);
            return frame.to_vec();
        }
        let page = |table: &[u8], page: u8| table.chunks(REPORT).nth(page.into()).unwrap().to_vec();
        let mut answer = vec![0; REPORT];
        match frame[0] {
            INFO => {
                answer[0] = INFO;
                answer[1..5].copy_from_slice(&self.id.to_le_bytes());
                answer[7..9].copy_from_slice(&self.firmware.to_le_bytes());
            }
            PROFILE => {
                answer.copy_from_slice(frame);
                answer[1] = self.profile;
            }
            _ if self.late => return last.to_vec(),
            KEYS => {
                assert_eq!(frame[1], self.profile);
                return page(&self.keys, frame[3]);
            }
            magnetic::TABLE if frame[1] == 0 => return page(&self.depths, frame[3]),
            magnetic::TABLE if frame[1] == 7 => return page(&self.modes, frame[3]),
            other => panic!("{other:02X}"),
        }
        answer
    }

    /// Keeps a change, and uses it once one says to store.
    fn set(&mut self, frame: &[u8]) {
        assert_eq!((frame[1], frame[6]), (self.profile, 0));
        let value: [u8; 4] = frame[8..12].try_into().unwrap();
        self.waiting
            .push((frame[2], self.stubborn.unwrap_or(value)));
        if frame[5] == 1 {
            for (place, value) in self.waiting.split_off(0) {
                let (keys, _) = self.keys.as_chunks_mut::<4>();
                keys[usize::from(place)] = value;
            }
        }
    }

    fn run(&mut self) -> KeyOutcome {
        self.talk(read(&CABLE, (0, 0)).unwrap())
    }

    fn talk(&mut self, mut talk: Box<dyn KeyDialog>) -> KeyOutcome {
        self.asked.clear();
        let mut last = vec![0; REPORT];
        while let Some(next) = talk.next() {
            assert!(self.asked.len() < 200, "it never ends");
            if self.leaves.is_some_and(|n| self.asked.len() >= n) {
                if next.read {
                    talk.answer(&[]);
                }
                continue;
            }
            let answer = self.respond(next.frame.unwrap().bytes(), &last);
            if next.read {
                last = answer;
                talk.answer(&last);
            }
        }
        talk.outcome()
    }
}

// derived-upstream: ravileal/epomaker-linux 792cf516, README.md line 158 (8A, profile, FF, page, layer), and
// dniminenn/sharkfin 5402ec28, docs/PROTOCOL.md line 648 (E5, table, 1, page); byte 7 is FF minus the sum.
#[test]
fn the_questions_are_the_ones_of_the_sources() {
    let start = |bytes: Vec<u8>| bytes[..8].to_vec();
    let keys = packet_with(KEYS, [1, PAGE, 7, LAYER]);
    assert_eq!(start(keys), [0x8A, 1, 0xFF, 7, 0, 0, 0, 0x6E]);
    let depth = packet_with(magnetic::TABLE, [0, 1, 3, 0]);
    assert_eq!(start(depth), [0xE5, 0, 1, 3, 0, 0, 0, 0x16]);
}

#[test]
fn only_pages_that_exist_pass_the_guard() {
    let passes = |command, args| Frame::new(Family::RongYuan, packet_with(command, args)).is_ok();
    assert!(passes(KEYS, [3, PAGE, 7, 0]));
    assert!(passes(magnetic::TABLE, [0, 1, 3, 0]) && passes(magnetic::TABLE, [7, 1, 1, 0]));
    for args in [
        [4, PAGE, 0, 0],
        [0, PAGE, 8, 0],
        [0, PAGE, 0, 1],
        [0, PAGE, 0, 0x40],
        [0, 1, 0, 0],
    ] {
        assert!(!passes(KEYS, args), "{args:?}");
    }
    // FE is what is pressed right now.
    for args in [
        [0xFE, 1, 0, 0],
        [0, 1, 4, 0],
        [7, 1, 2, 0],
        [1, 1, 0, 0],
        [0, 0, 0, 0],
    ] {
        assert!(!passes(magnetic::TABLE, args), "{args:?}");
    }
    // Setting keys and depths.
    for command in [0x65, 0x10, 0x13] {
        assert!(!passes(command, [0, 7, 0, 0]));
    }
}

#[test]
fn reads_keys_and_depths() {
    let mut board = Board::new();
    board.profile = 2;
    board.keys[8 * 4..8 * 4 + 4].copy_from_slice(&[3, 0, 0xE9, 0]);
    board.keys[9 * 4..9 * 4 + 4].copy_from_slice(&[0, 0, 0xE1, 0]);
    board.modes[13] = 0x80;
    board.modes[19] = 2;
    board.depths[13 * 2..13 * 2 + 2].copy_from_slice(&150_u16.to_le_bytes());
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    let action = |p| reading.map.action(KeyPosition::from(p)).unwrap();
    assert_eq!(reading.map.profile, 2);
    assert_eq!(action(8), KeyAction::Media(MediaKey::VolumeUp));
    assert_eq!(action(9), KeyAction::Key(KeyStroke::new(2, 0).unwrap()));
    assert_eq!(action(19), KeyAction::Other(OtherAction::ByPress));
    assert!(reading.depths.contains(&KeyDepth {
        position: KeyPosition(13),
        press: PressDepth(150),
        rapid: true,
    }));
    assert_eq!(reading.map.keys.len(), 61);
    let kept = |o: &&KeyOffer| o.read_only.is_some();
    let kept: Vec<_> = reading.offers.iter().filter(kept).collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].name, "Fn");
}

#[test]
fn a_busy_keyboard_is_asked_again_and_an_old_answer_is_no_page() {
    let mut board = Board::new();
    board.busy = 2;
    assert!(matches!(board.run(), KeyOutcome::Read(_)));
    for (busy, late) in [(3, false), (0, true)] {
        let mut board = Board::new();
        board.busy = busy;
        board.late = late;
        assert_eq!(board.run(), KeyOutcome::NotRead(ReadError::NoReply));
    }
}

#[test]
fn another_model_or_firmware_is_asked_nothing_more() {
    for (id, firmware) in [
        (2306, 0x0306),
        (2811, 0x0306),
        (FUN60_ULTRA, 0x02FF),
        (FUN60_ULTRA, 0x0600),
    ] {
        let mut board = Board::new();
        (board.id, board.firmware) = (id, firmware);
        let unknown = KeyOutcome::NotRead(ReadError::ModelNotRecognised);
        assert_eq!(board.run(), unknown);
        assert_eq!(board.asked, [INFO]);
    }
}

#[test]
fn values_that_cannot_be_are_not_shown() {
    let mut board = Board::new();
    board.profile = 4;
    assert!(matches!(
        board.run(),
        KeyOutcome::NotRead(ReadError::InvalidValue { .. })
    ));
    for wrong in [0_u16, 401, 0xFFFF] {
        let mut board = Board::new();
        board.depths[2..4].copy_from_slice(&wrong.to_le_bytes());
        assert!(matches!(
            board.run(),
            KeyOutcome::NotRead(ReadError::InvalidValue { .. })
        ));
    }
    let mut older = Board::new();
    older.keys.fill(0xFF);
    assert_eq!(older.run(), KeyOutcome::NotRead(ReadError::NoReply));
}

#[test]
fn a_profile_that_changes_meanwhile_ends_it() {
    let mut board = Board::new();
    let mut talk = read(&CABLE, (0, 0)).unwrap();
    let mut last = Vec::new();
    while let Some(next) = talk.next() {
        if board.asked.len() == 5 {
            board.profile = 1;
        }
        last = board.respond(next.frame.unwrap().bytes(), &last);
        talk.answer(&last);
    }
    assert_eq!(talk.outcome(), KeyOutcome::NotRead(ReadError::NotReadYet));
}

#[test]
fn every_place_is_named_once() {
    for board in BOARDS {
        let mut places: Vec<u8> = board.keys().map(|p| p.0).collect();
        let all = places.len();
        places.sort_unstable();
        places.dedup();
        assert_eq!(places.len(), all, "{:?}", board.ids);
        assert!(places.iter().all(|p| *p < 126));
    }
}

#[test]
fn other_boards_are_read_and_never_changed() {
    let mut mine = back_up_of(&mut Board::new());
    for id in [2352, 2387, 2949, 3163] {
        let mut board = Board::new();
        board.id = id;
        let KeyOutcome::Read(reading) = board.run() else {
            panic!("{id} is not read");
        };
        assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
        assert!(back_up(&reading).is_none());
        let talk = change(&CABLE, &mut mine, KeyPosition(9), KeyChange::Off, at(0)).unwrap();
        let refused = KeyOutcome::Refused(NotChanged::OtherDevice);
        assert_eq!(board.talk(talk), refused);
        assert_eq!(board.asked, [INFO]);
        mine = back_up_of(&mut Board::new());
    }
}

#[test]
fn newer_firmware_counts_halves_and_is_not_rounded() {
    let mut board = Board::new();
    board.id = 2949;
    board.firmware = 0x0505;
    board.depths[9 * 2] = 201;
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    let depth = |p| {
        reading
            .depths
            .iter()
            .find(|d| d.position == KeyPosition::from(p))
    };
    assert_eq!(depth(8).unwrap().press, PressDepth(100));
    assert_eq!(depth(9), None);
}

fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(ms)
}

fn back_up_of(board: &mut Board) -> KeyBackup {
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    back_up(&reading).unwrap()
}

// derived-upstream: ravileal/epomaker-linux 792cf516, README.md line 159 (0A, profile, key, 0, 0, 1, layer, the
// value from byte 8), and inarisound/OpenFun60 2da31a06, docs/PROTOCOL.md lines 18, 35 and 54.
#[test]
fn a_change_is_the_one_of_the_sources() {
    let volume = encode(KeyChange::Media(MediaKey::VolumeUp)).unwrap();
    let report = set_key(2, 9, true, volume);
    assert_eq!(report[..12], [0x0A, 2, 9, 0, 0, 1, 0, 0xE9, 3, 0, 0xE9, 0]);
    assert_eq!(report.len(), REPORT);
    assert!(Frame::new(Family::RongYuan, report).is_ok());
}

#[test]
fn only_exact_changes_of_listed_keys_pass_the_guard() {
    let passes = |report: Vec<u8>| Frame::new(Family::RongYuan, report).is_ok();
    let a = [0, 0, 4, 0];
    assert!(passes(set_key(0, 9, false, a)) && passes(set_key(3, 9, true, a)));
    // No such profile, no key there, the Fn key, past the end.
    for (profile, place) in [(4, 9), (0, 0), (0, 10), (0, 65), (0, 126), (0, 0xFF)] {
        assert!(!passes(set_key(profile, place, true, a)));
    }
    // A macro, Fn, a mouse button, the power key, two modifiers in the wrong place.
    for value in [
        [9, 0, 0, 0],
        [10, 1, 0, 0],
        [1, 0, 240, 0],
        [0, 0, 0x66, 0],
        [0, 4, 5, 0],
        [0, 0xE0, 4, 5],
    ] {
        assert!(!passes(set_key(0, 9, true, value)), "{value:?}");
    }
    let mut layer = set_key(0, 9, true, a);
    layer[6] = 1;
    layer[7] = layer[7].wrapping_sub(1);
    assert!(!passes(layer));
}

#[test]
fn a_key_is_changed_and_put_back_to_the_exact_bytes() {
    let mut board = Board::new();
    board.profile = 3;
    let before = board.keys.clone();
    let mut backup = back_up_of(&mut board);
    let mute = KeyChange::Media(MediaKey::Mute);
    let talk = change(&CABLE, &mut backup, KeyPosition(3), mute, at(0)).unwrap();
    let KeyOutcome::Confirmed(now) = board.talk(talk) else {
        panic!("not confirmed");
    };
    let action = now.map.action(KeyPosition(3));
    assert_eq!(action, Some(KeyAction::Media(MediaKey::Mute)));
    let original = KeyChange::Original;
    let talk = change(&CABLE, &mut backup, KeyPosition(3), original, at(5000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.keys, before);
}

#[test]
fn a_restore_is_used_only_when_all_of_it_arrived() {
    let mut board = Board::new();
    let before = board.keys.clone();
    let mut backup = back_up_of(&mut board);
    for place in [8, 9, 14] {
        board.keys[place * 4 + 2] = 5;
    }
    let changed = board.keys.clone();
    let reads = 1 + 2 * 10 + 1;
    // It goes away during the three writes.
    for leaves in reads..reads + 3 {
        board.leaves = Some(leaves);
        let talk = restore(&CABLE, &mut backup, at(0)).unwrap();
        let outcome = board.talk(talk);
        assert!(matches!(outcome, KeyOutcome::NotConfirmed(_)), "{leaves}");
        assert_eq!(board.keys, changed);
        board.waiting.clear();
    }
    board.leaves = None;
    let talk = restore(&CABLE, &mut backup, at(0)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.keys, before);
    let sets: Vec<_> = board.asked.iter().filter(|c| **c == SET).collect();
    assert_eq!(sets.len(), 3);
}

#[test]
fn a_keyboard_that_keeps_another_value_is_not_called_done() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    board.stubborn = Some([0, 0, 6, 0]);
    let talk = change(&CABLE, &mut backup, KeyPosition(9), KeyChange::Off, at(0)).unwrap();
    let KeyOutcome::Differs(_, wrong) = board.talk(talk) else {
        panic!("it does not say so");
    };
    assert_eq!(wrong, [KeyPosition(9)]);
}

#[test]
fn what_a_keyboard_cannot_do_or_put_back_is_refused() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    let mut ask = |place, wish| {
        change(&CABLE, &mut backup, KeyPosition(place), wish, at(0))
            .err()
            .unwrap()
    };
    let two = KeyChange::Key(KeyStroke::new(3, 4).unwrap());
    let mouse = KeyChange::Mouse(dc_core::input_keys::MouseButton::Left);
    assert_eq!(ask(9, two), NotChanged::NotPossible);
    assert_eq!(ask(9, mouse), NotChanged::NotPossible);
    assert_eq!(ask(65, KeyChange::Off), NotChanged::ReadOnly(FN));
    for place in [0, 6, 10, 83, 126, 255] {
        assert_eq!(ask(place, KeyChange::Off), NotChanged::NoSuchKey);
    }
    // A macro, or a key that does two things, was put there since.
    for (mode, value) in [(0, [9, 0, 0, 0]), (2, [0, 0, 4, 0])] {
        let mut board = Board::new();
        let mut backup = back_up_of(&mut board);
        board.modes[9] = mode;
        board.keys[36..40].copy_from_slice(&value);
        let talk = change(&CABLE, &mut backup, KeyPosition(9), KeyChange::Off, at(0)).unwrap();
        let refused = KeyOutcome::Refused(NotChanged::NoWayBack);
        assert_eq!(board.talk(talk), refused);
        assert!(!board.asked.contains(&SET));
    }
}

#[test]
fn another_profile_is_left_alone() {
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    board.profile = 1;
    let talk = change(&CABLE, &mut backup, KeyPosition(9), KeyChange::Off, at(0)).unwrap();
    let refused = KeyOutcome::Refused(NotChanged::OtherProfile);
    assert_eq!(board.talk(talk), refused);
    assert!(!board.asked.contains(&SET));
}

proptest! {
    #[test]
    fn any_bytes_can_be_shown(bytes in any::<[u8; 4]>()) {
        let off = decode(bytes) == KeyAction::Off;
        prop_assert_eq!(off, bytes == [0; 4]);
    }

    #[test]
    fn what_is_chosen_is_what_is_read(modifiers in any::<u8>(), usage in any::<u8>()) {
        let Some(key) = KeyStroke::new(modifiers, usage) else { return Ok(()) };
        match encode(KeyChange::Key(key)) {
            Some(bytes) => {
                prop_assert!(can_write(bytes));
                prop_assert_eq!(decode(bytes), KeyAction::Key(key));
            }
            None => prop_assert!(modifiers.count_ones() > 1),
        }
    }

    #[test]
    fn any_answer_is_survived(answers in proptest::collection::vec(
        proptest::collection::vec(any::<u8>(), 0..70), 0..40,
    )) {
        let mut talk = Keys::read(&CABLE);
        for answer in answers {
            if talk.next().is_none() { break; }
            talk.answer(&answer);
        }
        prop_assert!(matches!(talk.outcome(), KeyOutcome::NotRead(_)));
    }
}
