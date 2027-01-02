// What the buttons do. See `super` for where the bytes are from.
use dc_core::Timestamp;
use dc_core::input_keys::{
    KeyAction, KeyChange, KeyPosition, KeyStroke, MediaKey, MouseButton, MouseFunction, OtherAction,
};

use super::*;
use crate::input::keys::{self, KeyDialog, KeyOutcome, KeyReading, NotChanged};

fn end(talk: &mut dyn KeyDialog, mut reply: impl FnMut(&[u8]) -> Vec<u8>) -> KeyOutcome {
    let mut waiting = None;
    let mut exchanges = 0;
    while let Some(next) = talk.next() {
        exchanges += 1;
        assert!(exchanges < 200, "it never ends");
        if let Some(frame) = next.frame {
            assert!(guard::allowed(Family::Atk, frame.bytes()));
            waiting = Some(reply(frame.bytes()));
        }
        if next.read {
            talk.answer(&waiting.take().unwrap_or_default());
        }
    }
    talk.outcome()
}

/// A mouse of either protocol.
trait Mouse {
    fn say(&mut self, frame: &[u8]) -> Vec<u8>;
    const IDS: (u16, u16);

    fn keys(&mut self) -> KeyReading {
        let mut talk = keys::read(listed(Self::IDS), 0, Self::IDS).expect("has buttons");
        let outcome = end(talk.as_mut(), |f| self.say(f));
        let KeyOutcome::Read(reading) = outcome else {
            panic!("{outcome:?}");
        };
        reading
    }

    fn set(&mut self, backup: &mut keys::KeyBackup, position: u8, change: KeyChange) -> KeyOutcome {
        // Far enough apart for the memory to rest.
        let last = backup_time(backup);
        let mut talk = keys::change(listed(Self::IDS), 0, backup, position.into(), change, last)
            .expect("offered");
        end(talk.as_mut(), |f| self.say(f))
    }

    fn put_back(&mut self, backup: &mut keys::KeyBackup) -> KeyOutcome {
        let now = backup_time(backup);
        let mut talk = keys::restore(listed(Self::IDS), 0, backup, now).expect("a copy of it");
        end(talk.as_mut(), |f| self.say(f))
    }
}

/// A moment in which the copy may be used again.
fn backup_time(backup: &keys::KeyBackup) -> Timestamp {
    let mut now = Timestamp::from_millis(0);
    while backup.must_rest(now) {
        now = Timestamp::from_millis(now.as_millis() + 2_000);
    }
    now
}

impl Mouse for First {
    const IDS: (u16, u16) = (0x3554, 0xF58A);

    fn say(&mut self, frame: &[u8]) -> Vec<u8> {
        self.reply(frame)
    }
}

impl Mouse for Second {
    const IDS: (u16, u16) = NK_RECEIVER;

    fn say(&mut self, frame: &[u8]) -> Vec<u8> {
        self.reply(frame)
    }
}

fn action(reading: &KeyReading, position: u8) -> KeyAction {
    let place = KeyPosition::from(position);
    reading.map.action(place).expect("has it")
}

const NEW: [KeyAction; 6] = [
    KeyAction::Mouse(MouseButton::Left),
    KeyAction::Mouse(MouseButton::Right),
    KeyAction::Mouse(MouseButton::Middle),
    KeyAction::Mouse(MouseButton::Back),
    KeyAction::Mouse(MouseButton::Forward),
    KeyAction::Function(MouseFunction::DpiNext),
];

#[test]
fn the_buttons_of_real_mice_are_read() {
    // Both are as they were when they were new; the R1 NK says 0 for that.
    for reading in [First::r1().keys(), Second::nk().keys()] {
        let actions: Vec<_> = reading.map.keys.iter().map(|k| k.action).collect();
        assert_eq!(actions, NEW);
        let open: Vec<_> = reading
            .offers
            .iter()
            .map(|o| o.read_only.is_none())
            .collect();
        assert_eq!(open, [false, false, true, true, true, true]);
        assert!(keys::back_up(&reading).is_some());
        assert!(!reading.not_tried);
    }
    // No button below on an X1 Ultimate: it is not listed.
    let mut mouse = First::with([2, 46], &R1_PRO);
    assert_eq!(mouse.keys().offers.len(), 5);
}

#[test]
fn a_button_gets_something_else_and_back() {
    let copy = KeyStroke::new(1, 0x06).unwrap();
    for change in [
        KeyChange::Off,
        KeyChange::Mouse(MouseButton::Middle),
        KeyChange::Mouse(MouseButton::WheelDown),
        KeyChange::Function(MouseFunction::DpiUp),
        KeyChange::Function(MouseFunction::ScrollLeft),
        KeyChange::Key(copy),
    ] {
        let mut mouse = First::r1();
        both(&mut mouse, change);
        assert_eq!(
            mouse.memory[0x60..0x78],
            hex(&[R1_PRO[4].1, R1_PRO[5].1].join(" "))
        );
        let mut mouse = Second::nk();
        both(&mut mouse, change);
        assert_eq!(mouse.memory[82..107], [0; 25]);
    }
}

fn both<M: Mouse>(mouse: &mut M, change: KeyChange) {
    let expected = match change {
        KeyChange::Off => KeyAction::Off,
        KeyChange::Mouse(b) => KeyAction::Mouse(b),
        KeyChange::Function(f) => KeyAction::Function(f),
        KeyChange::Key(k) => KeyAction::Key(k),
        KeyChange::Media(k) => KeyAction::Media(k),
        KeyChange::Original => panic!("not asked here"),
    };
    let mut backup = keys::back_up(&mouse.keys()).expect("whole");
    let KeyOutcome::Confirmed(after) = mouse.set(&mut backup, 3, change) else {
        panic!("{change:?}");
    };
    let mut wanted = NEW;
    wanted[3] = expected;
    let actions: Vec<_> = after.map.keys.iter().map(|k| k.action).collect();
    assert_eq!(actions, wanted);
    assert_eq!(keys::changed(&backup, &after).unwrap().len(), 1);
    let KeyOutcome::Confirmed(back) = mouse.set(&mut backup, 3, KeyChange::Original) else {
        panic!("{change:?}");
    };
    assert_eq!(keys::changed(&backup, &back), Ok(Vec::new()));
}

// `gryzon`, `src/mouse.rs`, `changes_touch_only_their_own_bytes`: what it wrote to a real A9 Ultimate+.
#[test]
fn a_media_key_is_the_bytes_that_were_written_to_a_real_mouse() {
    let mut mouse = First::a9_plus();
    let mut backup = keys::back_up(&mouse.keys()).expect("whole");
    let play = KeyChange::Media(MediaKey::PlayPause);
    let KeyOutcome::Confirmed(after) = mouse.set(&mut backup, 4, play) else {
        panic!("not confirmed");
    };
    assert_eq!(action(&after, 4), KeyAction::Media(MediaKey::PlayPause));
    let expected = [
        (0x180, hex("02 82 cd 00 42 cd 00 f5")),
        (0x70, hex("05 00 00 50")),
    ];
    assert_eq!(mouse.written, expected);
}

#[test]
fn the_keys_of_a_button_go_back_byte_for_byte() {
    // The back button of the R1 Pro opens the calculator; the bytes are from its recording, at 0160.
    let mut mouse = First::r1();
    mouse.memory[0x6C..0x70].copy_from_slice(&hex("05 00 00 50"));
    let before = mouse.memory.clone();
    let reading = mouse.keys();
    assert_eq!(action(&reading, 3), KeyAction::Other(OtherAction::Unknown));
    let mut backup = keys::back_up(&reading).expect("whole");
    // Also after the copy was on disk.
    let stored = serde_json::to_string(&backup).unwrap();
    backup = serde_json::from_str(&stored).unwrap();
    let redo = KeyStroke::new(3, 0x1D).unwrap();
    for change in [KeyChange::Key(redo), KeyChange::Media(MediaKey::Mute)] {
        let outcome = mouse.set(&mut backup, 3, change);
        assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
        assert_ne!(mouse.memory[0x160..0x168], before[0x160..0x168]);
        let outcome = mouse.put_back(&mut backup);
        assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{outcome:?}");
        assert_eq!(mouse.memory[0x60..0x78], before[0x60..0x78]);
        assert_eq!(mouse.memory[0x160..0x174], before[0x160..0x174]);
    }
}

#[test]
fn a_macro_plays_again_after_the_way_back() {
    let mut mouse = Second::nk();
    // Forward plays macro 9, as `hw-re-docs` bound it: `04 00 00 <id> 00`.
    mouse.memory[102..107].copy_from_slice(&[4, 0, 0, 9, 0]);
    let reading = mouse.keys();
    assert_eq!(action(&reading, 4), KeyAction::Other(OtherAction::Macro));
    let mut backup = keys::back_up(&reading).expect("whole");
    let outcome = mouse.set(&mut backup, 4, KeyChange::Off);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)));
    let outcome = mouse.put_back(&mut backup);
    assert!(matches!(outcome, KeyOutcome::Confirmed(_)));
    assert_eq!(mouse.memory[102..107], [4, 0, 0, 9, 0]);
}

#[test]
fn the_left_and_right_buttons_are_never_written() {
    let mut mouse = First::r1();
    let mut backup = keys::back_up(&mouse.keys()).expect("whole");
    let now = Timestamp::from_millis(0);
    for position in [0_u8, 1] {
        let refused = keys::change(
            listed(First::IDS),
            0,
            &mut backup,
            position.into(),
            KeyChange::Mouse(MouseButton::Middle),
            now,
        );
        assert!(matches!(refused, Err(NotChanged::ReadOnly(_))));
    }
    // Another program changed the right one: putting everything back leaves it, and says so.
    mouse.memory[0x64..0x68].copy_from_slice(&hex("01 04 00 50"));
    let plan = keys::plan(&backup, &mouse.keys()).unwrap();
    assert_eq!((plan.writes.len(), plan.left_out), (0, vec![1_u8.into()]));
    let outcome = mouse.put_back(&mut backup);
    assert!(matches!(outcome, KeyOutcome::Differs(_, p) if p == [1_u8.into()]));
    assert_eq!(mouse.written.len(), 0);
}

#[test]
fn without_another_left_click_the_only_one_stays() {
    // The left click is on the back button alone.
    let mut mouse = First::r1();
    mouse.memory[0x60..0x64].copy_from_slice(&hex("00 00 00 55"));
    mouse.memory[0x6C..0x70].copy_from_slice(&hex("01 01 00 53"));
    let mut backup = keys::back_up(&mouse.keys()).expect("whole");
    let outcome = mouse.set(&mut backup, 3, KeyChange::Off);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::LeftClick));
    assert_eq!(mouse.written.len(), 0);
}

#[test]
fn a_copy_is_only_for_its_mouse_and_profile() {
    let mut mouse = First::r1();
    let mut backup = keys::back_up(&mouse.keys()).expect("whole");
    mouse.profile = 1;
    let outcome = mouse.set(&mut backup, 3, KeyChange::Off);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherProfile));
    mouse.profile = 0;
    mouse.numbers = [2, 27];
    let outcome = mouse.set(&mut backup, 3, KeyChange::Off);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherDevice));
    assert_eq!(mouse.written.len(), 0);
    let now = Timestamp::from_millis(9_000_000);
    let other = keys::change(
        listed(NK_CABLE),
        0,
        &mut backup,
        3_u8.into(),
        KeyChange::Off,
        now,
    );
    // The same numbers in the other protocol: the dialog finds out.
    let mut nk = Second::nk();
    let outcome = end(other.expect("a mouse of the family").as_mut(), |f| {
        nk.reply(f)
    });
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherDevice));
    assert_eq!(nk.written.len(), 0);
}

#[test]
fn a_button_that_could_not_be_put_back_is_left_alone() {
    // A9 Plus NK (2,13): nobody said that 0 is what the button did when it was new.
    let mut mouse = Second::nk();
    mouse.numbers = (2, 13);
    let reading = mouse.keys();
    assert_eq!(action(&reading, 3), KeyAction::Other(OtherAction::Unknown));
    assert!(reading.offers[..5].iter().all(|o| o.read_only.is_some()));
    assert!(keys::back_up(&reading).is_none());
    // A record of the first protocol whose check byte is wrong.
    let mut mouse = First::r1();
    mouse.memory[0x6F] ^= 1;
    let reading = mouse.keys();
    assert!(reading.offers.iter().all(|o| o.read_only.is_some()));
    assert!(keys::back_up(&reading).is_none());
}

#[test]
fn a_mouse_that_does_not_take_it_or_goes_away_is_not_confirmed() {
    let mut mouse = First::r1();
    let mut backup = keys::back_up(&mouse.keys()).expect("whole");
    mouse.stubborn = true;
    let outcome = mouse.set(&mut backup, 3, KeyChange::Off);
    assert!(matches!(outcome, KeyOutcome::Differs(_, p) if p == [3_u8.into()]));
    assert_eq!(mouse.written.len(), 1);
    let mut mouse = First::r1();
    let now = Timestamp::from_millis(9_000_000);
    let ids = First::IDS;
    let mut talk = keys::change(
        listed(ids),
        0,
        &mut backup,
        3_u8.into(),
        KeyChange::Off,
        now,
    )
    .expect("offered");
    let outcome = end(talk.as_mut(), |f| {
        if mouse.written.is_empty() {
            mouse.reply(f)
        } else {
            Vec::new()
        }
    });
    assert_eq!(outcome, KeyOutcome::NotConfirmed(ReadError::NoReply));
    // Switched off: nothing was changed.
    mouse.online = false;
    let mut talk = keys::read(listed(ids), 0, ids).expect("has buttons");
    let outcome = end(talk.as_mut(), |f| mouse.reply(f));
    assert_eq!(outcome, KeyOutcome::NotRead(ReadError::NotConnected));
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    // The right click is on the back button alone.
    let mut mouse = First::r1();
    mouse.memory[0x64..0x68].copy_from_slice(&hex("01 04 00 50"));
    mouse.memory[0x6C..0x70].copy_from_slice(&hex("01 02 00 52"));
    let mut backup = keys::back_up(&mouse.keys()).expect("whole");
    let outcome = mouse.set(&mut backup, 3, KeyChange::Off);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(mouse.written.len(), 0);
}

#[test]
fn a_put_back_that_stops_halfway_keeps_a_left_click() {
    for reading in [First::r1().keys(), Second::nk().keys()] {
        crate::input::clicks::tests::a_left_click_at_every_cut(&reading, [0, 2, 3], |block, _| {
            block
        });
    }
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = First::r1().keys();
    let refused = crate::input::clicks::refused::of(listed(First::IDS), &reading, 3);
    assert_eq!(refused, ["modifiers alone"]);
}

#[test]
fn what_a_button_of_the_other_protocol_refuses_has_no_chip() {
    let reading = Second::nk().keys();
    let refused = crate::input::clicks::refused::of(listed(Second::IDS), &reading, 3);
    assert_eq!(
        refused,
        [
            "Media(VolumeUp)",
            "Media(VolumeDown)",
            "Media(Mute)",
            "Media(PlayPause)",
            "Media(Next)",
            "Media(Previous)",
            "Media(Stop)",
            "modifiers alone"
        ]
    );
}
