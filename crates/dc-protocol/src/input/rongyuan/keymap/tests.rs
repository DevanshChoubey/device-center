use dc_core::input_keys::KeyDepth;
use proptest::prelude::*;

use super::*;
use crate::input::keys::{
    back_up, change, change_depth, change_depths, plan as plan_of, read, restore,
};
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

mod bottom;
mod deep;
mod jobs;
mod letting_go;
mod several;
mod top;
mod trying;

/// A keyboard built from the layouts the sources describe. Synthetic: no bytes of a real one.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one fault it can have"
)]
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
    waiting_depths: Vec<(u8, [u8; 2])>,
    waiting_modes: Vec<(u8, u8)>,
    waiting_bottoms: Vec<(u8, [u8; 2])>,
    waiting_steps: Vec<(usize, u8, [u8; 2])>,
    /// It takes a distance for rapid trigger and does not keep it.
    deaf_steps: bool,
    /// The same for whether a key has it.
    deaf_modes: bool,
    /// The tables that were written to.
    sets: Vec<u8>,
    /// Those whose report said to store.
    stores: Vec<u8>,
    /// A key that takes a depth and does not keep it.
    deaf_key: Option<u8>,
    /// How far each key moves for rapid trigger, down and up.
    steps: [Vec<u8>; 2],
    /// The number for letting go and the dead zone at the bottom of each key.
    ends: [Vec<u8>; 2],
    /// It answers no question about them; it takes a dead zone and does not keep it.
    no_ends: bool,
    /// Only a test about the trial lets the number for letting go be written.
    may_let_go: bool,
    /// The dead zones at the top. It answers for them only when it has them, and one is written only in a test about them.
    tops: Option<Vec<u8>>,
    /// It takes one, or a depth, and does not keep it.
    deaf_tops: bool,
    /// Its dead zones at the top have two bytes each, as one reading says.
    wide_tops: bool,
    deaf_ends: bool,
    /// Keeps this instead of what is written.
    stubborn: Option<[u8; 4]>,
    /// Hears nothing after this many reports.
    leaves: Option<usize>,
    /// What belongs to second jobs: the other key of a pair, the time of a tap, and what a tap types.
    partners: Vec<u8>,
    holds: Vec<u8>,
    taps: Vec<u8>,
    waiting_bytes: Vec<(u8, u8, u8)>,
    /// It takes the other key of a pair and does not keep it.
    deaf_partners: bool,
    /// It answers no question about what a tap types, and nothing after one when it hangs.
    no_taps: bool,
    hangs: bool,
    /// How often it was asked for that.
    asked_taps: usize,
    /// What belongs to keys that do several things by depth: the first points, what happens, and what the layers 2 and 3 type.
    firsts: Vec<u8>,
    does: Vec<u8>,
    layers: [Vec<u8>; 2],
    waiting_deep: Vec<(u8, u8, [u8; 4])>,
    waiting_types: Vec<(u8, u8, [u8; 4])>,
    /// It answers no question about what happens; it takes that and does not keep it.
    no_deep: bool,
    deaf_deep: bool,
}

const FUN60_ULTRA: u32 = 2307;
/// 8 pages of keys, 2 of modes, 4 of depths, 4 of each distance, 4 of each number for the bottom, 2 of other keys, 2 of times, 8 of what taps type.
const PAGES_OF_ALL: usize = 8 + 2 + 4 + 8 + 8 + 2 + 2 + 8;

/// What every key types as long as nobody changed it.
fn factory(id: u32) -> Vec<u8> {
    let mut keys = vec![0; 512];
    let (blocks, _) = keys.as_chunks_mut::<4>();
    for (place, name) in super::board(id).unwrap().keys() {
        blocks[usize::from(place)] = printed::usage(name).map_or([10, 1, 0, 0], |u| [0, 0, u, 0]);
    }
    keys
}

impl Board {
    fn new() -> Self {
        Self::of(FUN60_ULTRA, 0x0306)
    }

    fn of(id: u32, firmware: u16) -> Self {
        // derived-upstream: OpenFun60, docs/PROTOCOL.md lines 74 to 80: the factory depth is 200.
        let depths = [200_u16; 128].iter().flat_map(|d| d.to_le_bytes());
        Self {
            id,
            firmware,
            profile: 0,
            keys: factory(id),
            depths: depths.collect(),
            modes: vec![0; 128],
            asked: Vec::new(),
            busy: 0,
            late: false,
            waiting: Vec::new(),
            waiting_depths: Vec::new(),
            waiting_modes: Vec::new(),
            waiting_bottoms: Vec::new(),
            waiting_steps: Vec::new(),
            deaf_steps: false,
            deaf_modes: false,
            sets: Vec::new(),
            stores: Vec::new(),
            deaf_key: None,
            // The same table: 50 for both.
            steps: [0, 1].map(|_| [50_u8, 0].repeat(128)),
            // The same table: 280 and 30.
            ends: [280_u16, 30].map(|n| n.to_le_bytes().repeat(128)),
            no_ends: false,
            may_let_go: false,
            tops: None,
            deaf_tops: false,
            wide_tops: false,
            deaf_ends: false,
            stubborn: None,
            leaves: None,
            // derived-upstream: the same table: 0 and 255.
            partners: vec![255; 128],
            holds: vec![0; 128],
            taps: vec![0; 512],
            waiting_bytes: Vec::new(),
            deaf_partners: false,
            no_taps: false,
            hangs: false,
            asked_taps: 0,
            // derived-upstream: the same table: 50 and 0.
            firsts: [50_u8, 0].repeat(128),
            does: vec![0; 512],
            layers: [0, 1].map(|_| vec![0; 512]),
            waiting_deep: Vec::new(),
            waiting_types: Vec::new(),
            no_deep: false,
            deaf_deep: false,
        }
    }

    fn respond(&mut self, frame: &[u8], last: &[u8]) -> Vec<u8> {
        self.asked.push(frame[0]);
        if frame[0] == SET {
            self.set(frame);
            return Vec::new();
        }
        if frame[0] == SET_OLD {
            assert_eq!(frame[1], self.profile);
            let (keys, _) = self.keys.as_chunks_mut::<4>();
            let value: [u8; 4] = frame[8..12].try_into().unwrap();
            keys[usize::from(frame[2])] = self.stubborn.unwrap_or(value);
            return Vec::new();
        }
        if frame[0] == magnetic::SET {
            self.set_reaction(frame);
            return Vec::new();
        }
        if frame[0] == KEYS && frame[4] == 1 {
            self.asked_taps = self.asked_taps.saturating_add(1);
        }
        if self.no_taps
            && self.asked_taps > 0
            && (self.hangs || (frame[0] == KEYS && frame[4] == 1))
        {
            return Vec::new();
        }
        if self.no_ends && frame[0] == magnetic::TABLE && matches!(frame[1], 1 | 6) {
            return Vec::new();
        }
        if self.no_deep && frame[0] == magnetic::TABLE && frame[1] == 0x0A {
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
            PROFILE | PROFILE_OLD => {
                answer.copy_from_slice(frame);
                answer[1] = self.profile;
            }
            _ if self.late => return last.to_vec(),
            KEYS => {
                assert_eq!(frame[1], self.profile);
                let keys = match frame[4] {
                    0 => &self.keys,
                    1 => &self.taps,
                    layer => &self.layers[usize::from(layer == 3)],
                };
                return page(keys, frame[3]);
            }
            KEYS_OLD => {
                assert_eq!(frame[1], self.profile);
                return page(&self.keys, frame[2]);
            }
            magnetic::TABLE if frame[1] == 0 => return page(&self.depths, frame[3]),
            magnetic::TABLE if frame[1] == 7 => return page(&self.modes, frame[3]),
            magnetic::TABLE if frame[1] == 2 => return page(&self.steps[0], frame[3]),
            magnetic::TABLE if frame[1] == 3 => return page(&self.steps[1], frame[3]),
            magnetic::TABLE if frame[1] == 1 => return page(&self.ends[0], frame[3]),
            magnetic::TABLE if frame[1] == 6 => return page(&self.ends[1], frame[3]),
            magnetic::TABLE if frame[1] == 0xFB => {
                let tops = self.tops.as_ref();
                return tops.map_or_else(Vec::new, |tops| page(tops, frame[3]));
            }
            magnetic::TABLE if frame[1] == 5 => return page(&self.holds, frame[3]),
            magnetic::TABLE if frame[1] == 9 => return page(&self.partners, frame[3]),
            magnetic::TABLE if frame[1] == 4 => return page(&self.firsts, frame[3]),
            magnetic::TABLE if frame[1] == 0x0A => return page(&self.does, frame[3]),
            other => panic!("{other:02X}"),
        }
        answer
    }

    /// Keeps a depth, a mode or a distance, and uses it once one says to store.
    fn set_reaction(&mut self, frame: &[u8]) {
        self.sets.push(frame[1]);
        if frame[4] == 1 {
            self.stores.push(frame[1]);
        }
        assert_eq!(frame[2], 0);
        if matches!(frame[1], 5 | 9) {
            return self.set_byte(frame);
        }
        if matches!(frame[1], 4 | 8) {
            return self.set_deep(frame);
        }
        if frame[1] == 7 {
            self.waiting_modes.push((frame[3], frame[8]));
            if frame[4] == 1 {
                for (place, mode) in self.waiting_modes.split_off(0) {
                    let at = usize::from(place);
                    let zero = self
                        .steps
                        .iter()
                        .any(|s| s.as_chunks::<2>().0[at] == [0, 0]);
                    assert!(
                        mode & 0x80 == 0 || !zero,
                        "rapid trigger with a distance of 0"
                    );
                    let alone = mode & 0x7F == 7 && self.partners[at] > 125;
                    assert!(!alone, "a pair without the other key");
                    if !self.deaf_modes {
                        self.modes[usize::from(place)] = mode;
                    }
                }
            }
            return;
        }
        if matches!(frame[1], 2 | 3) {
            let step = (usize::from(frame[1] == 3), frame[3], [frame[8], frame[9]]);
            self.waiting_steps.push(step);
            if frame[4] == 1 {
                for (table, place, value) in self.waiting_steps.split_off(0) {
                    // Without a mistake of ours no key has rapid trigger with 0.
                    let on = self.modes[usize::from(place)] & 0x80 != 0;
                    assert!(!on || value != [0, 0], "a distance of 0 with rapid trigger");
                    let (steps, _) = self.steps[table].as_chunks_mut::<2>();
                    if !self.deaf_steps {
                        steps[usize::from(place)] = value;
                    }
                }
            }
            return;
        }
        if frame[1] == 6 {
            return self.set_bottom(frame);
        }
        if frame[1] == 0xFB {
            return self.set_top(frame);
        }
        if frame[1] == 1 {
            return self.set_let_go(frame);
        }
        assert_eq!(frame[1], 0);
        self.waiting_depths.push((frame[3], [frame[8], frame[9]]));
        if frame[4] == 1 {
            for (place, value) in self.waiting_depths.split_off(0) {
                let (depths, _) = self.depths.as_chunks_mut::<2>();
                if self.deaf_key != Some(place) {
                    depths[usize::from(place)] = value;
                }
            }
        }
    }

    /// The time of a tap, or the other key of a pair.
    fn set_byte(&mut self, frame: &[u8]) {
        self.waiting_bytes.push((frame[1], frame[3], frame[8]));
        if frame[4] == 1 {
            for (table, place, value) in self.waiting_bytes.split_off(0) {
                let at = usize::from(place);
                if table == 5 {
                    self.holds[at] = value;
                } else if !self.deaf_partners {
                    let snap = self.modes[at] & 0x7F == 7;
                    assert!(!snap || value < 126, "a pair without the other key");
                    self.partners[at] = value;
                }
            }
        }
    }

    /// The first point of a key, or what happens. Never while the key does several things.
    fn set_deep(&mut self, frame: &[u8]) {
        let value = frame[8..12].try_into().unwrap();
        self.waiting_deep.push((frame[1], frame[3], value));
        if frame[4] == 0 {
            return;
        }
        for (table, place, value) in self.waiting_deep.split_off(0) {
            let at = usize::from(place);
            assert_ne!(self.modes[at] & 0x7F, 2, "it is changed while it is in use");
            if self.deaf_deep {
                continue;
            }
            if table == 4 {
                self.firsts.as_chunks_mut::<2>().0[at] = [value[0], value[1]];
            } else {
                let (rows, _) = self.does.as_chunks_mut::<128>();
                for (row, byte) in rows.iter_mut().zip(value) {
                    row[at] = byte;
                }
            }
        }
    }

    /// The dead zone at the top: one key and one report at a time.
    fn set_top(&mut self, frame: &[u8]) {
        assert_eq!((frame[4], frame[9]), (1, 0));
        let deaf = self.deaf_tops;
        let tops = self.tops.as_mut().expect("it has none");
        if !deaf {
            if self.wide_tops {
                tops[usize::from(frame[3]) * 2..][..2].copy_from_slice(&frame[8..10]);
            } else {
                tops[usize::from(frame[3])] = frame[8];
            }
        }
    }

    /// The number for letting go: one key and one report at a time.
    fn set_let_go(&mut self, frame: &[u8]) {
        assert!(self.may_let_go && frame[4] == 1);
        let (numbers, _) = self.ends[0].as_chunks_mut::<2>();
        if !self.deaf_ends {
            numbers[usize::from(frame[3])] = [frame[8], frame[9]];
        }
    }

    /// The same for a dead zone at the bottom.
    fn set_bottom(&mut self, frame: &[u8]) {
        self.waiting_bottoms.push((frame[3], [frame[8], frame[9]]));
        if frame[4] == 1 {
            for (place, value) in self.waiting_bottoms.split_off(0) {
                let (zones, _) = self.ends[1].as_chunks_mut::<2>();
                if !self.deaf_ends {
                    zones[usize::from(place)] = value;
                }
            }
        }
    }

    /// Keeps a change, and uses it once one says to store.
    fn set(&mut self, frame: &[u8]) {
        assert_eq!(frame[1], self.profile);
        let value: [u8; 4] = frame[8..12].try_into().unwrap();
        if frame[6] == 1 {
            assert_eq!(frame[5], 1);
            let (taps, _) = self.taps.as_chunks_mut::<4>();
            taps[usize::from(frame[2])] = value;
            return;
        }
        if frame[6] > 1 {
            self.waiting_types.push((frame[6], frame[2], value));
            if frame[5] == 1 {
                for (layer, place, value) in self.waiting_types.split_off(0) {
                    let (keys, _) = self.layers[usize::from(layer == 3)].as_chunks_mut::<4>();
                    keys[usize::from(place)] = value;
                }
            }
            return;
        }
        assert_eq!(frame[6], 0);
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
        self.talk(read(&CABLE, 0, (0, 0)).unwrap())
    }

    fn talk(&mut self, mut talk: Box<dyn KeyDialog>) -> KeyOutcome {
        self.asked.clear();
        let mut last = vec![0; REPORT];
        while let Some(next) = talk.next() {
            // A whole reading of a keyboard with everything is about 130 questions, and a change reads three times.
            assert!(self.asked.len() < 600, "it never ends");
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
    assert!(passes(magnetic::TABLE, [1, 1, 3, 0]) && passes(magnetic::TABLE, [6, 1, 3, 0]));
    for args in [
        [4, PAGE, 0, 0],
        [0, PAGE, 8, 0],
        // Layer 1 has what taps type, 2 and 3 what a key types by depth.
        [0, PAGE, 0, 4],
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
        // The number for letting go, the dead zone at the bottom and the first points, but not their fifth page; what happens by depth, but
        // not the ninth, and only where it is read.
        [1, 1, 4, 0],
        [6, 1, 4, 0],
        [4, 1, 4, 0],
        [8, 1, 0, 0],
        [0x0A, 1, 8, 0],
        [0, 0, 0, 0],
    ] {
        assert!(!passes(magnetic::TABLE, args), "{args:?}");
    }
    // Setting keys and depths. 13 is sent to older boards, for a key that exists in a profile that exists.
    for command in [0x65, 0x10] {
        assert!(!passes(command, [0, 7, 0, 0]));
    }
    for args in [[4, 7, 0, 0], [0, 126, 0, 0], [0, 7, 1, 0], [0, 7, 0, 1]] {
        assert!(!passes(SET_OLD, args), "{args:?}");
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
        job: Some(dc_core::input_keys::KeyJob::None),
        moves: Some(RapidMoves {
            press: RapidMove {
                count: 50,
                per_mm: 100
            },
            release: RapidMove {
                count: 50,
                per_mm: 100
            },
        }),
        ends: Some(KeyEnds {
            top: None,
            farthest: PressDepth(100),
            release: Some(RapidMove {
                count: 280,
                per_mm: 100
            }),
            bottom: RapidMove {
                count: 30,
                per_mm: 100
            },
        }),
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
        // No list has the places of these.
        (4208, 0x0306),
        (3869, 0x0306),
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
    let mut talk = read(&CABLE, 0, (0, 0)).unwrap();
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
    for board in all_boards() {
        let mut places: Vec<u8> = board.keys().map(|p| p.0).collect();
        let all = places.len();
        places.sort_unstable();
        places.dedup();
        assert_eq!(places.len(), all, "{:?}", board.ids);
        assert!(places.iter().all(|p| *p < 126));
        let typed = |k: Place| k.1 == "Fn" || printed::usage(k.1).is_some();
        assert!(board.keys().all(typed), "{:?}", board.ids);
    }
}

#[test]
fn a_change_for_one_model_is_not_sent_to_another() {
    for id in [2352, 2387, 2949] {
        let mut mine = back_up_of(&mut Board::new());
        let mut board = Board::of(id, 0x0306);
        let talk = change(&CABLE, 0, &mut mine, KeyPosition(9), KeyChange::Off, at(0)).unwrap();
        let refused = KeyOutcome::Refused(NotChanged::OtherDevice);
        assert_eq!(board.talk(talk), refused);
        assert_eq!(board.asked, [INFO]);
    }
}

#[test]
fn no_model_has_two_tables_and_each_is_of_the_right_set() {
    let mut ids: Vec<u32> = all_boards().flat_map(|b| b.ids).copied().collect();
    let all = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all);
    for board in all_boards() {
        for id in board.ids.iter().filter(|id| ![2704, 2744].contains(*id)) {
            let known = super::super::boards::board(*id).unwrap();
            let old = known.commands == super::super::boards::Commands::Old;
            assert_eq!(old, board.old, "{id}");
        }
    }
    // These drop the command that sets one key (sharkfin 5402ec28, docs/PROTOCOL.md).
    for id in [69, 138, 447, 594, 909, 1033, 1386] {
        assert_eq!(super::board(id), None, "{id}");
    }
    // How the magnetic keys of the older set react is not known from two sources.
    for id in [1025, 1466, 1478, 1604, 1637, 1674, 3160, 3161] {
        assert_eq!(super::board(id), None, "{id}");
    }
}

#[test]
fn newer_firmware_counts_halves_and_is_not_rounded() {
    let mut board = Board::of(2949, 0x0505);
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

// derived-upstream: PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux e805f865, ui/js/protocol.js L673-L688, from the tables of the maker's web app.
#[test]
fn a_key_asks_the_computer_with_the_bytes_of_the_makers_app() {
    let of = |key| KeyChange::Function(MouseFunction::Computer(key));
    let all = [
        (ComputerKey::Calculator, [3, 0, 146, 1]),
        (ComputerKey::Mail, [3, 0, 138, 1]),
        (ComputerKey::Browser, [3, 0, 35, 2]),
        (ComputerKey::ScreenDarker, [3, 0, 112, 0]),
        (ComputerKey::ScreenBrighter, [3, 0, 111, 0]),
        (ComputerKey::Sleep, [2, 0, 130, 0]),
        (ComputerKey::Wake, [2, 0, 131, 0]),
    ];
    assert_eq!(functions().len(), all.len());
    for (key, bytes) in all {
        assert_eq!(encode(of(key)), Some(bytes));
        let does = KeyAction::Function(MouseFunction::Computer(key));
        assert_eq!((decode(bytes), can_write(bytes)), (does, true));
        assert!(Frame::new(Family::RongYuan, set_key(0, 9, true, bytes)).is_ok());
    }
    // It never switches the computer off, and nothing beside these passes.
    for bytes in [
        [2, 0, 129, 0],
        [2, 0, 130, 1],
        [2, 1, 130, 0],
        [3, 0, 148, 1],
    ] {
        assert!(!can_write(bytes), "{bytes:?}");
        assert!(Frame::new(Family::RongYuan, set_key(0, 9, true, bytes)).is_err());
    }
    let mut board = Board::new();
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    assert_eq!(reading.functions.len(), all.len());
    let mut backup = back_up(&reading).unwrap();
    let mail = of(ComputerKey::Mail);
    let talk = change(&CABLE, 0, &mut backup, KeyPosition(9), mail, at(0)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.keys[36..40], [3, 0, 138, 1]);
}

// derived-upstream: PlayerintheBUG e805f865 ui/PROTOCOLLO.md L137-L138 ("Ctrl+Shift+Esc = [0,0xE0,0xE1,0x29]", the buttons and the wheel); hallboard
// e44694eb hallboard/tests/test_keys.py L77-L82; OpenFun60 3f2e28f1 docs/PROTOCOL.md L56-L57.
#[test]
fn a_key_clicks_and_types_several_keys_at_once() {
    let stroke = |held, usage| KeyChange::Key(KeyStroke::new(held, usage).unwrap());
    let all = [
        (stroke(0x03, 0x29), [0, 0xE0, 0xE1, 0x29]),
        (stroke(0x01, 0x06), [0, 0xE0, 0x06, 0]),
        (KeyChange::Mouse(MouseButton::Left), [1, 0, 240, 0]),
        (KeyChange::Mouse(MouseButton::Right), [1, 0, 241, 0]),
        (KeyChange::Mouse(MouseButton::Middle), [1, 0, 242, 0]),
        (KeyChange::Mouse(MouseButton::Back), [1, 0, 243, 0]),
        (KeyChange::Mouse(MouseButton::Forward), [1, 0, 244, 0]),
        (KeyChange::Mouse(MouseButton::WheelUp), [1, 0, 245, 1]),
        (KeyChange::Mouse(MouseButton::WheelDown), [1, 0, 245, 255]),
    ];
    let mut board = Board::new();
    let start = board.keys.clone();
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    assert_eq!((reading.more.mouse, reading.more.held), (true, 2));
    assert!(reading.more.not_tried);
    let mut backup = back_up(&reading).unwrap();
    for (ms, (wanted, bytes)) in (0..).step_by(5000).zip(all) {
        assert!(Frame::new(Family::RongYuan, set_key(0, 9, true, bytes)).is_ok());
        let talk = change(&CABLE, 0, &mut backup, KeyPosition(9), wanted, at(ms)).unwrap();
        let KeyOutcome::Confirmed(now) = board.talk(talk) else {
            panic!("not confirmed");
        };
        assert_eq!(board.keys[36..40], bytes);
        let does = match wanted {
            KeyChange::Key(key) => KeyAction::Key(key),
            KeyChange::Mouse(button) => KeyAction::Mouse(button),
            KeyChange::Media(_) | KeyChange::Function(_) | KeyChange::Off | KeyChange::Original => {
                panic!("not in the list")
            }
        };
        assert_eq!(now.map.action(KeyPosition(9)), Some(does));
    }
    let original = KeyChange::Original;
    let talk = change(&CABLE, 0, &mut backup, KeyPosition(9), original, at(90_000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.keys, start);
    // Three held keys are more than there is room for.
    let three = change(
        &CABLE,
        0,
        &mut backup,
        KeyPosition(9),
        stroke(7, 4),
        at(99_000),
    );
    assert_eq!(three.err(), Some(NotChanged::NotPossible));
    // What a tap types stays one key.
    assert!(!super::jobs::is_tap([1, 0, 240, 0]) && !super::jobs::is_tap([0, 0xE0, 0xE1, 0x29]));
    assert!(super::jobs::is_tap([0, 0xE0, 0x06, 0]));
}

#[test]
fn an_older_board_is_offered_none_of_these() {
    let old = all_boards().find(|b| b.old && !b.listed).unwrap();
    let mut board = Board::of(old.ids[0], 0x0306);
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    assert_eq!(reading.functions, []);
    let mut backup = back_up(&reading).unwrap();
    let place = old.places[0][0].0;
    let mail = KeyChange::Function(MouseFunction::Computer(ComputerKey::Mail));
    let two = KeyChange::Key(KeyStroke::new(3, 4).unwrap());
    let click = KeyChange::Mouse(MouseButton::Middle);
    assert_eq!((reading.more.mouse, reading.more.held), (false, 0));
    for wanted in [mail, two, click] {
        let refused = change(&CABLE, 0, &mut backup, place.into(), wanted, at(0)).err();
        assert_eq!(refused, Some(NotChanged::NotPossible));
    }
}

#[test]
fn only_exact_changes_of_listed_keys_pass_the_guard() {
    let passes = |report: Vec<u8>| Frame::new(Family::RongYuan, report).is_ok();
    let a = [0, 0, 4, 0];
    assert!(passes(set_key(0, 9, false, a)) && passes(set_key(3, 9, true, a)));
    // No such profile, no key there on any keyboard, past the end.
    for (profile, place) in [(4, 9), (0, 125), (0, 126), (0, 0xFF)] {
        assert!(!passes(set_key(profile, place, true, a)));
    }
    // No key there on this keyboard, and its Fn key: no report for them is made while talking to it.
    let write = |place| {
        Write::Key(RawKey {
            layer: LAYER,
            position: place,
            block: block(a),
        })
    };
    assert!(may_send(FUN60_ULTRA, 0x0306, write(9)));
    for place in [0, 10, 65, 126, 0xFF] {
        assert!(!may_send(FUN60_ULTRA, 0x0306, write(place)), "{place}");
    }
    // How a newer or an older firmware counts is not known, nor where the keys of 4208 are.
    for (id, firmware) in [(FUN60_ULTRA, 0x0600), (2949, 0x02FF), (4208, 0x0306)] {
        assert!(!may_send(id, firmware, write(9)));
    }
    // A macro, Fn, what is no button or step of the wheel, the power key, two modifiers in the wrong place, three.
    for value in [
        [9, 0, 0, 0],
        [10, 1, 0, 0],
        [1, 0, 239, 0],
        [1, 0, 240, 1],
        [1, 1, 240, 0],
        [1, 0, 245, 0],
        [1, 0, 246, 1],
        [0, 0xE0, 0xE1, 0xE2],
        [0, 0xE0, 0xE0, 4],
        [0, 0xE0, 0xE1, 0],
        [0, 0, 0x66, 0],
        [0, 4, 5, 0],
        [0, 0xE0, 4, 5],
    ] {
        assert!(!passes(set_key(0, 9, true, value)), "{value:?}");
    }
    // Layer 1 has what a tap types, 2 and 3 what a key types by depth: `jobs::nothing_near_them_passes_the_guard` and `deep`.
    for to in [4_u8, 5, 0xFF] {
        let mut layer = set_key(0, 9, true, a);
        layer[6] = to;
        layer[7] = layer[7].wrapping_sub(to);
        assert!(!passes(layer), "{to}");
    }
}

#[test]
fn a_key_is_changed_and_put_back_to_the_exact_bytes() {
    let mut board = Board::new();
    board.profile = 3;
    let before = board.keys.clone();
    let mut backup = back_up_of(&mut board);
    let mute = KeyChange::Media(MediaKey::Mute);
    let talk = change(&CABLE, 0, &mut backup, KeyPosition(3), mute, at(0)).unwrap();
    let KeyOutcome::Confirmed(now) = board.talk(talk) else {
        panic!("not confirmed");
    };
    let action = now.map.action(KeyPosition(3));
    assert_eq!(action, Some(KeyAction::Media(MediaKey::Mute)));
    let original = KeyChange::Original;
    let talk = change(&CABLE, 0, &mut backup, KeyPosition(3), original, at(5000)).unwrap();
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
    let reads = 1 + 2 * PAGES_OF_ALL + 1;
    // It goes away during the three writes.
    for leaves in reads..reads + 3 {
        board.leaves = Some(leaves);
        let talk = restore(&CABLE, 0, &mut backup, at(0)).unwrap();
        let outcome = board.talk(talk);
        assert!(matches!(outcome, KeyOutcome::NotConfirmed(_)), "{leaves}");
        assert_eq!(board.keys, changed);
        board.waiting.clear();
    }
    board.leaves = None;
    let talk = restore(&CABLE, 0, &mut backup, at(0)).unwrap();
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
    let talk = change(
        &CABLE,
        0,
        &mut backup,
        KeyPosition(9),
        KeyChange::Off,
        at(0),
    )
    .unwrap();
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
        change(&CABLE, 0, &mut backup, KeyPosition(place), wish, at(0))
            .err()
            .unwrap()
    };
    // One more than there is room for. Two are possible since 2026-12-29.
    let three = KeyChange::Key(KeyStroke::new(7, 4).unwrap());
    let dpi = KeyChange::Function(MouseFunction::DpiUp);
    assert_eq!(ask(9, three), NotChanged::NotPossible);
    assert_eq!(ask(9, dpi), NotChanged::NotPossible);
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
        let talk = change(
            &CABLE,
            0,
            &mut backup,
            KeyPosition(9),
            KeyChange::Off,
            at(0),
        )
        .unwrap();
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
    let talk = change(
        &CABLE,
        0,
        &mut backup,
        KeyPosition(9),
        KeyChange::Off,
        at(0),
    )
    .unwrap();
    let refused = KeyOutcome::Refused(NotChanged::OtherProfile);
    assert_eq!(board.talk(talk), refused);
    assert!(!board.asked.contains(&SET));
}

fn depth_of(board: &Board, place: usize) -> u16 {
    let (depths, _) = board.depths.as_chunks::<2>();
    u16::from_le_bytes(depths[place])
}

#[test]
fn every_model_with_known_places_is_changed_and_put_back() {
    let models: Vec<u32> = all_boards().flat_map(|b| b.ids).copied().collect();
    assert_eq!(models.len(), 182);
    for (id, firmware) in models.iter().flat_map(|id| [(*id, 0x0306), (*id, 0x0501)]) {
        let mut board = Board::of(id, firmware);
        let before = (board.keys.clone(), board.depths.clone());
        let mut backup = back_up_of(&mut board);
        let caps = KeyPosition(3);
        let esc = KeyChange::Key(KeyStroke::new(0, 0x29).unwrap());
        let talk = change(&CABLE, 0, &mut backup, caps, esc, at(0)).unwrap();
        let KeyOutcome::Confirmed(now) = board.talk(talk) else {
            panic!("{id} is not changed");
        };
        assert_eq!(board.keys[12..16], [0, 0, 0x29, 0]);
        // It is still the key it was: what it does now does not count.
        let offers = crate::input::keys::offers(&now, Some(&backup));
        let closed: Vec<_> = offers.iter().filter(|o| o.read_only.is_some()).collect();
        assert!(closed.iter().all(|o| o.name == "Fn"), "{id} {closed:?}");
        let to = DepthChange::To(PressDepth(150));
        let talk = change_depth(&CABLE, &mut backup, caps, to, at(5000));
        assert_eq!(talk.is_ok(), super::board(id).unwrap().magnetic, "{id}");
        if let Ok(talk) = talk {
            assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)), "{id}");
            let halves = firmware >= 0x0500;
            assert_eq!(depth_of(&board, 3), if halves { 300 } else { 150 }, "{id}");
        }
        let talk = restore(&CABLE, 0, &mut backup, at(9000)).unwrap();
        assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)), "{id}");
        assert_eq!((board.keys, board.depths), before, "{id}");
    }
}

/// The offer for the key at `place`, of a keyboard that is read for the first time.
fn first_offer(board: &mut Board, place: u8) -> KeyOffer {
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    let offers = crate::input::keys::offers(&reading, None);
    let found = offers.into_iter().find(|o| o.position == place.into());
    found.unwrap()
}

// 2811 is known only from the maker's list: the keyboard must have the same key at the same place.
#[test]
fn a_key_only_a_list_knows_is_changed_when_the_keyboard_says_the_same() {
    let mut board = Board::of(2811, 0x0501);
    board.keys[9 * 4 + 2] = 5;
    assert_eq!(
        first_offer(&mut board, 9).read_only.as_deref(),
        Some(NOT_SHOWN)
    );
    assert_eq!(first_offer(&mut board, 15).read_only, None);
    let mut backup = back_up_of(&mut board);
    let refused = NotChanged::ReadOnly(NOT_SHOWN);
    let key = change(
        &CABLE,
        0,
        &mut backup,
        KeyPosition(9),
        KeyChange::Off,
        at(0),
    )
    .err();
    assert_eq!(key, Some(refused));
    let to = DepthChange::To(PressDepth(150));
    let depth = change_depth(&CABLE, &mut backup, KeyPosition(9), to, at(0)).err();
    assert_eq!(depth, Some(refused));
    // A keyboard whose places someone tried is not asked for that.
    let mut tried = Board::of(4211, 0x0501);
    tried.keys[9 * 4 + 2] = 5;
    assert_eq!(first_offer(&mut tried, 9).read_only, None);
}

#[test]
fn a_list_that_fits_only_two_of_three_keys_is_not_believed() {
    let mut board = Board::of(2811, 0x0501);
    for place in 7..30 {
        board.keys[place * 4 + 2] = 5;
    }
    assert_eq!(
        first_offer(&mut board, 63).read_only.as_deref(),
        Some(MOVED)
    );
    let mut backup = back_up_of(&mut board);
    let refused = Some(NotChanged::ReadOnly(MOVED));
    let key = change(
        &CABLE,
        0,
        &mut backup,
        KeyPosition(63),
        KeyChange::Off,
        at(0),
    )
    .err();
    assert_eq!(key, refused);
}

#[test]
fn a_report_that_is_only_its_command_is_never_sent() {
    let mut board = Board::of(4211, 0x0501);
    board.keys[..4].fill(0);
    let before = board.keys.clone();
    let mut backup = back_up_of(&mut board);
    for key in [0, 9] {
        board.keys[key * 4..key * 4 + 4].copy_from_slice(&[0, 0, 5, 0]);
    }
    assert!(Frame::new(Family::RongYuan, set_key(0, 0, false, [0; 4])).is_err());
    let talk = restore(&CABLE, 0, &mut backup, at(0)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!(board.keys, before);
}

// derived-upstream: kuaner/monsgeek-webdriver 8f396ccf, docs/protocol-notes.md lines 126 to 151 (F12, place 78, as F11
// on a real M1W), and sherlockholmese/monsgeek-linux ab98cd2c, docs/PROTOCOL.md lines 99 to 105.
#[test]
fn a_change_of_an_older_board_is_the_one_of_the_sources() {
    let report = set_key_old(0, 78, [0, 0, 0x44, 0]);
    assert_eq!(report[..12], [0x13, 0, 78, 0, 0, 0, 0, 0x9E, 0, 0, 0x44, 0]);
    assert!(Frame::new(Family::RongYuan, report).is_ok());
    let page = packet_with(KEYS_OLD, [3, 7, 0, 0]);
    assert!(Frame::new(Family::RongYuan, page).is_ok());
    for (a, b) in [(4, 0), (0, 8)] {
        let page = packet_with(KEYS_OLD, [a, b, 0, 0]);
        assert!(Frame::new(Family::RongYuan, page).is_err());
    }
    for (profile, place, value) in [
        (4, 78, [0, 0, 4, 0]),
        (0, 126, [0, 0, 4, 0]),
        (0, 78, [9, 0, 0, 0]),
        (0, 0, [0; 4]),
    ] {
        let report = set_key_old(profile, place, value);
        assert!(Frame::new(Family::RongYuan, report).is_err());
    }
}

#[test]
fn an_older_board_that_is_busy_or_changes_its_profile_is_not_read() {
    for (busy, late) in [(3, false), (0, true)] {
        let mut board = Board::of(983, 0x0108);
        board.busy = busy;
        board.late = late;
        let outcome = board.run();
        assert!(matches!(outcome, KeyOutcome::NotRead(_)), "{outcome:?}");
    }
    // The profile is asked twice with another answer between: a change in the middle is seen.
    let mut board = Board::of(983, 0x0108);
    let mut talk = read(&CABLE, 0, (0, 0)).unwrap();
    let mut last = Vec::new();
    while let Some(next) = talk.next() {
        if board.asked.len() == 4 {
            board.profile = 2;
        }
        last = board.respond(next.frame.unwrap().bytes(), &last);
        talk.answer(&last);
    }
    assert_eq!(talk.outcome(), KeyOutcome::NotRead(ReadError::NotReadYet));
}

#[test]
fn a_change_that_would_be_an_empty_report_is_refused() {
    let mut board = Board::of(983, 0x0108);
    let mut backup = back_up_of(&mut board);
    let talk = change(
        &CABLE,
        0,
        &mut backup,
        KeyPosition(0),
        KeyChange::Off,
        at(0),
    )
    .unwrap();
    let refused = KeyOutcome::Refused(NotChanged::NotPossible);
    assert_eq!(board.talk(talk), refused);
    assert!(!board.asked.contains(&SET_OLD));
    board.profile = 1;
    let mut backup = back_up_of(&mut board);
    let talk = change(
        &CABLE,
        0,
        &mut backup,
        KeyPosition(0),
        KeyChange::Off,
        at(0),
    )
    .unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
}

#[test]
fn a_backup_of_one_model_never_goes_to_another() {
    let mut backup = back_up_of(&mut Board::of(4211, 0x0501));
    let mut other = Board::of(3163, 0x0501);
    let refused = KeyOutcome::Refused(NotChanged::OtherDevice);
    let talk = restore(&CABLE, 0, &mut backup, at(0)).unwrap();
    assert_eq!(other.talk(talk), refused);
    assert_eq!(other.asked, [INFO]);
}

#[test]
fn a_keyboard_whose_keys_are_somewhere_else_is_not_changed() {
    // The map of another board, as if our table were wrong.
    let mut board = Board::of(4211, 0x0501);
    let mut backup = back_up_of(&mut board);
    board.keys.rotate_left(4);
    let talk = change(
        &CABLE,
        0,
        &mut backup,
        KeyPosition(3),
        KeyChange::Off,
        at(0),
    )
    .unwrap();
    let refused = KeyOutcome::Refused(NotChanged::OtherPlaces);
    assert_eq!(board.talk(talk), refused);
    let to = DepthChange::To(PressDepth(150));
    let talk = change_depth(&CABLE, &mut backup, KeyPosition(3), to, at(5000)).unwrap();
    assert_eq!(board.talk(talk), refused);
    assert!(!board.asked.contains(&SET) && !board.asked.contains(&magnetic::SET));
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    assert!(back_up(&reading).is_none());
    assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
}

// derived-upstream: OpenFun60 2da31a06, docs/PROTOCOL.md line 70, and PlayerintheBUG 1f28144e, ui/PROTOCOLLO.md line
// 96: 65, table, 0, key, store, 0, 0, check, the value from byte 8; 1.00 mm is 200 there (traffic.rs line 301).
#[test]
fn a_depth_is_the_one_of_the_sources() {
    let report = magnetic::set_depth(11, true, 200).unwrap();
    assert_eq!(report[..10], [0x65, 0, 0, 11, 1, 0, 0, 0x8E, 200, 0]);
    assert!(Frame::new(Family::RongYuan, report).is_ok());
}

#[test]
fn only_the_depth_of_a_key_that_exists_passes_the_guard() {
    let passes = |report: Vec<u8>| Frame::new(Family::RongYuan, report).is_ok();
    for (place, count) in [(0x7F, 200), (126, 200), (125, 200)] {
        assert!(!passes(magnetic::set_depth(place, true, count).unwrap()));
    }
    for count in [0, 9, 681, u16::MAX] {
        assert_eq!(magnetic::set_depth(9, true, count), None);
    }
    // Any other table, all keys at once, or another value behind the first.
    for (at, value) in [
        // Tables 2 and 3 take this value: `a_distance_is_one_value_of_one_key`. So do 6: `bottom::only_a_dead_zone_of_one_key_passes`,
        // and 4 and 8: `deep`.
        (1, 1),
        (1, 5),
        (1, 7),
        (1, 0xFC),
        (2, 1),
        (4, 2),
        (10, 1),
    ] {
        let mut report = magnetic::set_depth(9, true, 200).unwrap();
        report[at] = value;
        let sum = report[..7].iter().fold(0_u8, |s, b| s.wrapping_add(*b));
        report[7] = 0xFF - sum;
        assert!(!passes(report), "{at} {value}");
    }
}

#[test]
fn a_depth_outside_its_limits_or_of_a_key_of_several_steps_is_refused() {
    let mut board = Board::of(4211, 0x0501);
    let mut backup = back_up_of(&mut board);
    let mut ask = |place, depth| {
        let to = DepthChange::To(PressDepth(depth));
        change_depth(&CABLE, &mut backup, KeyPosition(place), to, at(0)).err()
    };
    assert_eq!(ask(9, 9), Some(NotChanged::Depth));
    assert_eq!(ask(9, 331), Some(NotChanged::Depth));
    assert_eq!(ask(65, 100), Some(NotChanged::ReadOnly(FN)));
    assert_eq!(ask(80, 100), Some(NotChanged::NoSuchKey));
    board.modes[9] = 2;
    let to = DepthChange::To(PressDepth(150));
    let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), to, at(0)).unwrap();
    let refused = KeyOutcome::Refused(NotChanged::ReadOnly(BY_PRESS));
    assert_eq!(board.talk(talk), refused);
    assert!(!board.asked.contains(&magnetic::SET));
}

#[test]
fn a_depth_that_does_not_arrive_is_not_called_done() {
    let mut board = Board::of(4211, 0x0501);
    let mut backup = back_up_of(&mut board);
    let to = DepthChange::To(PressDepth(150));
    board.leaves = Some(1 + 2 * PAGES_OF_ALL + 1);
    let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), to, at(0)).unwrap();
    let outcome = board.talk(talk);
    assert!(
        matches!(outcome, KeyOutcome::NotConfirmed(_)),
        "{outcome:?}"
    );
    assert_eq!(depth_of(&board, 9), 200);
}

#[test]
fn depths_of_another_unit_are_left_out_of_a_restore() {
    let backup = back_up_of(&mut Board::of(2744, 0x0306));
    let mut newer = Board::of(2744, 0x0501);
    newer.depths[18] = 100;
    let KeyOutcome::Read(reading) = newer.run() else {
        panic!("not read");
    };
    let plan = plan_of(&backup, &reading).unwrap();
    assert_eq!((plan.writes.len(), plan.depths.len()), (0, 0));
    assert_eq!(plan.left_out.len(), 60 + 1);
}

// derived-upstream: OpenFun60 fb385b9 src/Core/Keyboard.cs L214 (65, table, 0, key, store) with mcp/Tools.cs L210 (the byte
// of table 7 with bit 80 set or cleared); hallboard e44694eb hallboard/protocol.py L390-L392 and magnet.py `mode_byte`.
#[test]
fn rapid_trigger_is_one_bit_of_one_key() {
    let passes = |report: Vec<u8>| Frame::new(Family::RongYuan, report).is_ok();
    let on = magnetic::set_rapid(9, true, true);
    assert_eq!(on[..10], [0x65, 7, 0, 9, 1, 0, 0, 0x89, 0x80, 0]);
    assert_eq!(magnetic::set_rapid(9, true, false)[8..10], [0, 0]);
    assert!(passes(on.clone()));
    // Any other way to react, another key behind it, and places without a key. The second jobs are in `jobs`.
    for (at, value) in [(8, 0x81), (8, 1), (8, 6), (8, 0x87 + 1), (9, 1), (2, 1)] {
        let mut report = on.clone();
        report[at] = value;
        let sum = report[..7].iter().fold(0_u8, |s, b| s.wrapping_add(*b));
        report[7] = 0xFF - sum;
        assert!(!passes(report), "{at} {value}");
    }
    assert!(!passes(magnetic::set_rapid(125, true, true)));
}

const RAPID_ON: DepthChange = DepthChange::Rapid(true);

#[test]
fn rapid_trigger_is_turned_on_and_goes_back_with_the_depth() {
    for (id, firmware) in [(FUN60_ULTRA, 0x0306), (4211, 0x0501)] {
        let mut board = Board::of(id, firmware);
        let before = (
            board.keys.clone(),
            board.depths.clone(),
            board.modes.clone(),
        );
        let mut backup = back_up_of(&mut board);
        let mut ask = |board: &mut Board, change, ms| {
            let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), change, at(ms));
            board.talk(talk.unwrap())
        };
        let KeyOutcome::Confirmed(now) = ask(&mut board, RAPID_ON, 0) else {
            panic!("{id} is not changed");
        };
        let key = now.depths.iter().find(|d| d.position == KeyPosition(9));
        assert!(key.unwrap().rapid);
        assert_eq!(board.modes.iter().filter(|m| **m != 0).count(), 1);
        assert_eq!((board.modes[9], &board.depths), (0x80, &before.1));
        // It is so already: nothing is written.
        let again = ask(&mut board, RAPID_ON, 5000);
        assert!(matches!(again, KeyOutcome::Read(_)), "{again:?}");
        assert!(!board.asked.contains(&magnetic::SET));
        let deeper = ask(&mut board, DepthChange::To(PressDepth(150)), 10_000);
        assert!(matches!(deeper, KeyOutcome::Confirmed(_)));
        assert_eq!(board.modes[9], 0x80);
        let back = ask(&mut board, DepthChange::Original, 15_000);
        assert!(matches!(back, KeyOutcome::Confirmed(_)), "{back:?}");
        assert_eq!((&board.depths, &board.modes), (&before.1, &before.2));
        // And with every other key.
        assert!(matches!(
            ask(&mut board, RAPID_ON, 20_000),
            KeyOutcome::Confirmed(_)
        ));
        let KeyOutcome::Read(reading) = board.run() else {
            panic!("not read");
        };
        let changed = crate::input::keys::changed_rapid(&backup, &reading).unwrap();
        assert_eq!(changed, [(KeyPosition(9), false)]);
        let talk = restore(&CABLE, 0, &mut backup, at(25_000)).unwrap();
        assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
        assert_eq!((board.keys, board.depths, board.modes), before, "{id}");
    }
}

// A key that must move further than its whole way for it would not work again.
#[test]
fn rapid_trigger_is_not_turned_on_with_a_distance_nobody_knows() {
    for (table, step) in [(0, 0_u16), (1, 0), (0, 201), (1, 0xFFFF)] {
        let mut board = Board::new();
        board.steps[table][18..20].copy_from_slice(&step.to_le_bytes());
        let mut backup = back_up_of(&mut board);
        let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), RAPID_ON, at(0)).unwrap();
        let refused = KeyOutcome::Refused(NotChanged::Steps);
        assert_eq!(board.talk(talk), refused, "{table} {step}");
        assert!(!board.asked.contains(&magnetic::SET));
        // Turning it off needs none of them.
        board.modes[9] = 0x80;
        let off = DepthChange::Rapid(false);
        let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), off, at(5000)).unwrap();
        assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
        assert_eq!(board.modes[9], 0);
    }
}

/// A copy of the version before.
fn without_steps(backup: &KeyBackup) -> KeyBackup {
    let mut file = serde_json::to_value(backup).unwrap();
    for depth in file["depths"].as_array_mut().unwrap() {
        depth.as_object_mut().unwrap().remove("steps").unwrap();
    }
    serde_json::from_value(file).unwrap()
}

// Going back can turn it on, too: the same two distances count then.
#[test]
fn rapid_trigger_does_not_go_back_on_with_a_distance_nobody_knows() {
    for (table, step) in [(0, 0_u16), (1, 0xFFFF)] {
        let mut board = Board::new();
        board.modes[9] = 0x80;
        // A copy from before the distances were kept.
        let mut backup = without_steps(&back_up_of(&mut board));
        // It is turned off, and another program changes a distance.
        let off = DepthChange::Rapid(false);
        let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), off, at(0)).unwrap();
        assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
        let known = board.steps[table].clone();
        board.steps[table][18..20].copy_from_slice(&step.to_le_bytes());
        let refused = KeyOutcome::Refused(NotChanged::Steps);
        let original = DepthChange::Original;
        let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), original, at(5000)).unwrap();
        assert_eq!(board.talk(talk), refused, "{table} {step}");
        let talk = restore(&CABLE, 0, &mut backup, at(10_000)).unwrap();
        assert_eq!(board.talk(talk), refused, "{table} {step}");
        assert!(!board.asked.contains(&magnetic::SET));
        // What else was changed goes back all the same, and this key is named.
        let mute = KeyChange::Media(MediaKey::Mute);
        let talk = change(&CABLE, 0, &mut backup, KeyPosition(15), mute, at(15_000)).unwrap();
        assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
        let talk = restore(&CABLE, 0, &mut backup, at(20_000)).unwrap();
        let KeyOutcome::Differs(_, wrong) = board.talk(talk) else {
            panic!("rapid trigger was turned on");
        };
        assert_eq!((wrong, board.modes[9]), (vec![KeyPosition(9)], 0));
        // With the distances as they were, it does.
        board.steps[table] = known;
        let talk = restore(&CABLE, 0, &mut backup, at(25_000)).unwrap();
        assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
        assert_eq!(board.modes[9], 0x80);
    }
}

fn distances(press: u16, release: u16) -> DepthChange {
    DepthChange::Distances(RapidDistances {
        press: Some(PressDepth(press)),
        release: Some(PressDepth(release)),
    })
}

// A real MonsGeek M1 V5 TMR refused rapid trigger, probably because it answers 0: hallboard e44694eb `hallboard/magnet.py` L230-L240 writes
// 0 for a key without it, as the maker's program does, and sharkfin 5402ec28 `docs/PROTOCOL.md` L690 has the firmware take 0 as 1.
// The keyboard here is synthetic.
#[test]
fn a_key_that_answers_0_gets_two_distances_then_rapid_trigger_and_goes_back() {
    for (id, firmware, two) in [(2949, 0x040A, 20_u8), (4211, 0x0501, 40)] {
        let mut board = Board::of(id, firmware);
        for table in &mut board.steps {
            table.fill(0);
        }
        let before = (board.steps.clone(), board.modes.clone());
        let mut backup = back_up_of(&mut board);
        let mut ask = |board: &mut Board, change, ms| {
            let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), change, at(ms));
            board.talk(talk.unwrap())
        };
        let refused = KeyOutcome::Refused(NotChanged::Steps);
        assert_eq!(ask(&mut board, RAPID_ON, 0), refused);
        let KeyOutcome::Confirmed(now) = ask(&mut board, distances(20, 20), 5000) else {
            panic!("{id}: no distances");
        };
        let key = now.depths.iter().find(|d| d.position == KeyPosition(9));
        let moves = key.unwrap().moves.unwrap();
        assert_eq!((moves.press.thousandths(), moves.are_known()), (200, true));
        assert_eq!(board.steps[1][16..22], [0, 0, two, 0, 0, 0]);
        assert_eq!(board.modes, before.1, "it is not turned on by that");
        let on = ask(&mut board, RAPID_ON, 10_000);
        assert!(matches!(on, KeyOutcome::Confirmed(_)));
        assert_eq!(board.modes[9], 0x80);
        // Off first, seen to be off, then the zeros: `Board` would not take them otherwise.
        let back = ask(&mut board, DepthChange::Original, 15_000);
        assert!(matches!(back, KeyOutcome::Confirmed(_)), "{back:?}");
        assert_eq!((&board.steps, &board.modes), (&before.0, &before.1));
        // And with every other key.
        ask(&mut board, distances(10, 200), 20_000);
        ask(&mut board, RAPID_ON, 25_000);
        assert_eq!(board.modes[9], 0x80);
        let KeyOutcome::Read(reading) = board.run() else {
            panic!("not read");
        };
        let changed = crate::input::keys::changed_moves(&backup, &reading).unwrap();
        assert_eq!((changed.len(), changed[0].1.press.count), (1, 0));
        let talk = restore(&CABLE, 0, &mut backup, at(30_000)).unwrap();
        assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
        assert_eq!((board.steps, board.modes), before);
    }
}

#[test]
fn one_distance_alone_leaves_the_other_and_is_not_enough_beside_a_0() {
    let up = |mm| {
        DepthChange::Distances(RapidDistances {
            press: None,
            release: Some(PressDepth(mm)),
        })
    };
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), up(30), at(0)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!((board.steps[0][18], board.steps[1][18]), (50, 30));
    let sets: Vec<_> = board
        .asked
        .iter()
        .filter(|c| **c == magnetic::SET)
        .collect();
    assert_eq!(sets.len(), 1);
    board.steps[0][18] = 0;
    let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), up(40), at(5000)).unwrap();
    assert_eq!(board.talk(talk), KeyOutcome::Refused(NotChanged::Steps));
}

// The original has rapid trigger, and other distances: those go back first.
#[test]
fn distances_go_back_before_rapid_trigger_goes_on() {
    let mut board = Board::new();
    board.modes[9] = 0x80;
    let steps = board.steps.clone();
    let mut backup = back_up_of(&mut board);
    for (change, ms) in [(distances(150, 30), 0), (DepthChange::Rapid(false), 5000)] {
        let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), change, at(ms)).unwrap();
        assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    }
    // Another program leaves zeros there.
    for table in &mut board.steps {
        table[18..20].fill(0);
    }
    let original = DepthChange::Original;
    let mut lost = backup.clone();
    let talk = change_depth(&CABLE, &mut lost, KeyPosition(9), original, at(10_000)).unwrap();
    board.deaf_steps = true;
    let KeyOutcome::Differs(_, wrong) = board.talk(talk) else {
        panic!("rapid trigger was turned on without its distances");
    };
    assert_eq!((wrong, board.modes[9]), (vec![KeyPosition(9)], 0));
    board.deaf_steps = false;
    let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), original, at(10_000)).unwrap();
    assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
    assert_eq!((board.modes[9], board.steps), (0x80, steps));
}

// The order of putting back: rapid trigger off and read as off, the distances, the depth. A keyboard that keeps it on keeps
// its distances.
#[test]
fn rapid_trigger_goes_off_and_is_read_as_off_before_its_distances_go_back() {
    for keeps_on in [false, true] {
        let mut board = Board::new();
        for table in &mut board.steps {
            table.fill(0);
        }
        let mut backup = back_up_of(&mut board);
        let to = DepthChange::To(PressDepth(150));
        for (change, ms) in [(distances(20, 20), 0), (RAPID_ON, 5000), (to, 10_000)] {
            let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), change, at(ms)).unwrap();
            assert!(matches!(board.talk(talk), KeyOutcome::Confirmed(_)));
        }
        board.deaf_modes = keeps_on;
        board.sets.clear();
        let talk = restore(&CABLE, 0, &mut backup, at(15_000)).unwrap();
        let outcome = board.talk(talk);
        if keeps_on {
            assert!(matches!(outcome, KeyOutcome::Differs(_, wrong) if wrong == [KeyPosition(9)]));
            assert_eq!(board.sets, [7, 0]);
            assert_eq!((board.modes[9], board.steps[0][18]), (0x80, 20));
        } else {
            assert!(matches!(outcome, KeyOutcome::Confirmed(_)));
            assert_eq!(board.sets, [7, 2, 3, 0]);
        }
        assert_eq!(depth_of(&board, 9), 200);
    }
}

#[test]
fn distances_that_could_not_go_back_or_are_none_are_refused() {
    let ask = |step: u16, mode: u8, position, to| {
        let mut board = Board::new();
        board.steps[1][18..20].copy_from_slice(&step.to_le_bytes());
        board.modes[9] = mode;
        let mut backup = back_up_of(&mut board);
        change_depth(&CABLE, &mut backup, KeyPosition(position), to, at(0)).err()
    };
    let good = distances(20, 20);
    assert_eq!(ask(0, 0, 9, good), None);
    // A number no source knows, and rapid trigger that is on with 0.
    assert_eq!(ask(201, 0, 9, good), Some(NotChanged::Steps));
    assert_eq!(ask(0, 0x80, 9, good), Some(NotChanged::Steps));
    // A key that does several things.
    assert_eq!(ask(0, 2, 9, good), Some(NotChanged::NoWayBack));
    for to in [distances(9, 20), distances(20, 201), distances(0, 0)] {
        assert_eq!(ask(0, 0, 9, to), Some(NotChanged::Depth));
    }
    let fn_key = super::board(FUN60_ULTRA).unwrap().fn_key.unwrap();
    assert_eq!(
        ask(0, 0, fn_key.into(), good),
        Some(NotChanged::ReadOnly(FN))
    );
}

// derived-upstream: the report as OpenFun60 fb385b9 `docs/PROTOCOL.md` L70-L76 and hallboard e44694eb `hallboard/protocol.py` have it: table, 0,
// key, whether to store, then the count from byte 8, low byte first.
#[test]
fn a_distance_is_one_value_of_one_key() {
    let passes = |bytes: Vec<u8>| Frame::new(Family::RongYuan, bytes).is_ok();
    let step = magnetic::set_step(1, 9, true, 20).unwrap();
    assert_eq!(step[..5], [0x65, 3, 0, 9, 1]);
    assert_eq!((step.len(), &step[8..11]), (64, &[20, 0, 0][..]));
    assert!(passes(step.clone()) && passes(magnetic::set_step(0, 9, false, 0).unwrap()));
    assert_eq!(magnetic::set_step(0, 9, true, 401), None);
    assert_eq!(magnetic::set_step(2, 9, true, 20), None);
    let mut long = step.clone();
    long[8..10].copy_from_slice(&401_u16.to_le_bytes());
    assert!(!passes(long));
    // All keys at once, a place without a key, and something behind it.
    for (at, value) in [(2, 1), (3, 125), (10, 1)] {
        let mut report = step.clone();
        report[at] = value;
        let sum = report[..7].iter().fold(0_u8, |s, b| s.wrapping_add(*b));
        report[7] = 0xFF - sum;
        assert!(!passes(report), "{at} {value}");
    }
    // The release depth, whose meaning is not settled.
    let mut other = step;
    other[1] = 1;
    assert!(!passes(other));
}

// Where it was on in the original, with a distance nobody knows, turning it off could not be undone.
#[test]
fn rapid_trigger_that_could_not_go_back_on_is_not_turned_off() {
    let mut board = Board::new();
    board.modes[9] = 0x80;
    board.steps[0][18..20].copy_from_slice(&[0, 0]);
    let mut backup = back_up_of(&mut board);
    let off = DepthChange::Rapid(false);
    let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), off, at(0)).unwrap();
    assert_eq!(board.talk(talk), KeyOutcome::Refused(NotChanged::Steps));
    assert_eq!(board.modes[9], 0x80);
}

#[test]
fn rapid_trigger_of_a_key_of_several_steps_stays() {
    // It became one after the copy was made, or was one before.
    let mut board = Board::new();
    let mut backup = back_up_of(&mut board);
    board.modes[9] = 2;
    let talk = change_depth(&CABLE, &mut backup, KeyPosition(9), RAPID_ON, at(0)).unwrap();
    let refused = KeyOutcome::Refused(NotChanged::ReadOnly(BY_PRESS));
    assert_eq!(board.talk(talk), refused);
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    let plan = plan_of(&backup, &reading).unwrap();
    assert_eq!((plan.rapid.len(), plan.left_out), (0, vec![KeyPosition(9)]));
    let mut backup = back_up_of(&mut board);
    let refused = change_depth(&CABLE, &mut backup, KeyPosition(9), RAPID_ON, at(0)).err();
    assert_eq!(refused, Some(NotChanged::NoWayBack));
}

// A copy from before this version has no word on how the keys react. The first reading adds it.
#[test]
fn an_older_copy_gets_what_it_lacks_and_is_no_other_copy() {
    let mut board = Board::new();
    board.modes[9] = 0x80;
    let new = back_up_of(&mut board);
    let text = serde_json::to_string(&new).unwrap();
    let old = text.replace(",\"mode\":0", "").replace(",\"mode\":128", "");
    assert!(text != old && !old.contains("mode"));
    let mut old: KeyBackup = serde_json::from_str(&old).unwrap();
    let off = DepthChange::Rapid(false);
    let refused = change_depth(&CABLE, &mut old, KeyPosition(9), off, at(0)).err();
    assert_eq!(refused, Some(NotChanged::NoWayBack));
    let KeyOutcome::Read(reading) = board.run() else {
        panic!("not read");
    };
    let mut others = old.depths().iter().zip(new.depths());
    assert!(others.all(|(a, b)| a.agrees(b)));
    assert_eq!(plan_of(&old, &reading).unwrap().rapid, []);
    assert!(old.lacks(&reading) && old.complete(&reading, &[]));
    assert_eq!(old.depths(), new.depths());
    assert!(!old.complete(&reading, &[]), "only once");
}

// At another port the same keyboard has another copy, which can be from before this version. What was changed since, with
// the first copy, is not the original.
#[test]
fn a_change_of_ours_never_completes_an_older_copy() {
    let mut board = Board::new();
    let mut here = back_up_of(&mut board);
    let text = serde_json::to_string(&here).unwrap();
    let old = text.replace(",\"mode\":0", "");
    let mut there: KeyBackup = serde_json::from_str(&old).unwrap();
    let talk = change_depth(&CABLE, &mut here, KeyPosition(9), RAPID_ON, at(0)).unwrap();
    let KeyOutcome::Confirmed(reading) = board.talk(talk) else {
        panic!("not changed");
    };
    assert!(there.complete(&reading, &[&here]));
    let of = |position| there.depths().iter().find(|d| d.position == position);
    assert_eq!((of(9).unwrap().mode, of(15).unwrap().mode), (None, Some(0)));
    let off = DepthChange::Rapid(false);
    let refused = change_depth(&CABLE, &mut there, KeyPosition(9), off, at(5000)).err();
    assert_eq!(refused, Some(NotChanged::NoWayBack));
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
        let two = modifiers.count_ones() == 2 && usage != 0;
        prop_assert!(!two || encode(KeyChange::Key(key)).is_some());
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

#[test]
fn a_model_on_which_nobody_was_seen_to_change_a_key_says_so() {
    let told = |id, firmware| {
        let KeyOutcome::Read(reading) = Board::of(id, firmware).run() else {
            panic!("{id} is not read");
        };
        assert_eq!(
            reading.rapid_not_tried,
            id != FUN60_ULTRA && super::board(id).unwrap().magnetic
        );
        (reading.not_tried, reading.depths_not_tried)
    };
    assert_eq!(told(FUN60_ULTRA, 0x0306), (false, false));
    assert_eq!(told(4211, 0x0501), (false, false));
    // Tried with another firmware, or only one of the two.
    assert_eq!(told(4211, 0x0402), (true, true));
    assert_eq!(told(2304, 0x0306), (true, false));
    assert_eq!(told(2819, 0x0501), (false, true));
    // Known from a list; and one whose keys do not measure.
    assert_eq!(told(2811, 0x0501), (true, true));
    assert_eq!(told(1200, 0x0100), (true, false));
}
