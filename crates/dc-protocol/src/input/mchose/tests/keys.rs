use dc_core::Timestamp;
use dc_core::input_keys::{
    KeyAction, KeyChange, KeyPosition, KeyStroke, MediaKey, MouseButton, MouseFunction,
};

use super::super::super::keys::{
    KeyBackup, KeyDialog, KeyOutcome, KeyReading, NotChanged, PLAYS_MACRO, back_up, change,
    changed, read, restore,
};
use super::*;

fn now() -> Timestamp {
    Timestamp::from_millis(1_000_000)
}

fn talk(mut dialog: Box<dyn KeyDialog>, device: &mut dyn Device) -> (KeyOutcome, Vec<Vec<u8>>) {
    let mut writes = Vec::new();
    while let Some(next) = dialog.next() {
        if let Some(frame) = next.frame {
            device.hear(frame.bytes());
            if !next.read {
                writes.push(frame.bytes().to_vec());
            }
        }
        if next.read {
            dialog.answer(&device.say());
        }
    }
    (dialog.outcome(), writes)
}

fn reading(mouse: &'static Model, device: &mut dyn Device) -> KeyReading {
    let outcome = talk(read(mouse, 0, (0, 0)).unwrap(), device).0;
    let KeyOutcome::Read(reading) = outcome else {
        panic!("{outcome:?}");
    };
    reading
}

fn copy(mouse: &'static Model, device: &mut dyn Device) -> KeyBackup {
    back_up(&reading(mouse, device)).unwrap()
}

/// An L7 Pro on its receiver.
fn l7_pro() -> Hub {
    Hub::new([0x53, 0x52, 0xB0, 0, 0, 0, 0, 0, 9, 60, 0], L7_BLOCK)
}

const FORWARD: KeyPosition = KeyPosition(3);

#[test]
fn the_buttons_are_read_with_the_main_two_left_alone() {
    let read = reading(model(0x5253, 0x1020), &mut l7_pro());
    let did: Vec<_> = read.map.keys.iter().map(|k| k.action).collect();
    let usual = [
        MouseButton::Left,
        MouseButton::Middle,
        MouseButton::Right,
        MouseButton::Forward,
        MouseButton::Back,
    ];
    assert_eq!(did, usual.map(KeyAction::Mouse));
    let changeable = read.offers.iter().filter(|o| o.read_only.is_none());
    let names: Vec<_> = changeable.map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["Wheel click", "Back button", "Forward button"]);
    assert!(!read.not_tried);
    // Six on an A7 V2, where nobody is known to have changed one on this model.
    let v2 = [0x37, 0x38, 0x19, 0x40, 0, 0, 0, 0, 9, 60, 0];
    let read = reading(model(0x3837, 0x100B), &mut Hub::new(v2, L7_BLOCK));
    let dpi = KeyAction::Function(MouseFunction::DpiNext);
    assert_eq!((read.map.keys[5].action, read.not_tried), (dpi, true));
}

/// `52 03 00 ...` as the maker's app was seen to send it.
#[test]
fn a_button_is_written_as_the_makers_app_writes_it() {
    let mouse = model(0x5253, 0x1020);
    let key = |held, usage| KeyChange::Key(KeyStroke::new(held, usage).unwrap());
    let all: [(KeyChange, [u8; 4]); 11] = [
        (KeyChange::Media(MediaKey::Mute), [3, 0xE2, 0, 0]),
        (KeyChange::Media(MediaKey::Previous), [3, 0xB6, 0, 0]),
        (KeyChange::Mouse(MouseButton::Back), [1, 8, 0, 0]),
        (KeyChange::Mouse(MouseButton::WheelUp), [1, 0, 2, 0]),
        (KeyChange::Mouse(MouseButton::WheelDown), [1, 0, 0xFE, 0]),
        (KeyChange::Function(MouseFunction::DpiUp), [5, 2, 0, 0]),
        (KeyChange::Function(MouseFunction::DpiNext), [5, 1, 0, 0]),
        (key(0, 0x04), [2, 0, 4, 0]),
        (key(1, 0x06), [2, 1, 6, 0]),
        (key(8, 0x07), [2, 8, 7, 0]),
        (KeyChange::Off, [9, 0xFF, 0xFF, 0xFF]),
    ];
    for (wanted, [kind, a, b, c]) in all {
        let mut device = l7_pro();
        let mut copy = copy(mouse, &mut device);
        let dialog = change(mouse, 0, &mut copy, FORWARD, wanted, now()).unwrap();
        let (outcome, writes) = talk(dialog, &mut device);
        assert!(matches!(outcome, KeyOutcome::Confirmed(_)), "{wanted:?}");
        assert_eq!(writes, [plain(0x12, &[0x52, 3, 0, kind, a, b, c])]);
        // And back: `52 03 00 00 00 00 00`.
        let later = Timestamp::from_millis(2_000_000);
        let dialog = change(mouse, 0, &mut copy, FORWARD, KeyChange::Original, later).unwrap();
        let (outcome, writes) = talk(dialog, &mut device);
        assert!(matches!(outcome, KeyOutcome::Confirmed(_)));
        assert_eq!(writes, [plain(0x12, &[0x52, 3])]);
        assert_eq!(device.next, L7_BLOCK);
    }
}

#[test]
fn the_left_and_the_right_button_are_never_written() {
    let mouse = model(0x5253, 0x1020);
    let mut copy = copy(mouse, &mut l7_pro());
    for place in [0, 2] {
        let result = change(
            mouse,
            0,
            &mut copy,
            KeyPosition(place),
            KeyChange::Off,
            now(),
        );
        assert!(matches!(result, Err(NotChanged::ReadOnly(_))));
    }
    let result = change(mouse, 0, &mut copy, KeyPosition(5), KeyChange::Off, now());
    assert!(matches!(result, Err(NotChanged::NoSuchKey)));
    // Somebody else changed the right button: putting back leaves it out, and says so.
    let mut device = l7_pro();
    device.next[28..32].copy_from_slice(&[0x29, 0xFF, 0xFF, 0xFF]);
    device.next[32..36].copy_from_slice(&[0x32, 0, 4, 0]);
    let there = reading(mouse, &mut device);
    assert_eq!(changed(&copy, &there).unwrap().len(), 2);
    let (outcome, writes) = talk(restore(mouse, 0, &mut copy, now()).unwrap(), &mut device);
    assert_eq!(writes, [plain(0x12, &[0x52, 3])]);
    let KeyOutcome::Differs(_, left) = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(left, [KeyPosition(2)]);
}

#[test]
fn a_button_with_a_macro_stays_as_it_is() {
    let mouse = model(0x5253, 0x1020);
    let mut device = l7_pro();
    let mut copy = copy(mouse, &mut device);
    device.next[32..36].copy_from_slice(&[0x34, 0, 0, 1]);
    let read = reading(mouse, &mut device);
    let offer = read.offers.iter().find(|o| o.position == FORWARD).unwrap();
    assert_eq!(offer.read_only.as_deref(), Some(PLAYS_MACRO));
    let dialog = change(mouse, 0, &mut copy, FORWARD, KeyChange::Off, now()).unwrap();
    let (outcome, writes) = talk(dialog, &mut device);
    assert_eq!(
        outcome,
        KeyOutcome::Refused(NotChanged::ReadOnly(PLAYS_MACRO))
    );
    assert_eq!(writes, Vec::<Vec<u8>>::new());
}

#[test]
fn the_last_left_click_stays() {
    let mouse = model(0x5253, 0x1020);
    let mut device = l7_pro();
    // Another program gave the left click to the forward button and turned the left one off.
    device.next[20..24].copy_from_slice(&[9, 0xFF, 0xFF, 0xFF]);
    device.next[32..36].copy_from_slice(&[0x31, 1, 0, 0]);
    let mut copy = copy(mouse, &mut device);
    let dialog = change(mouse, 0, &mut copy, FORWARD, KeyChange::Off, now()).unwrap();
    let (outcome, writes) = talk(dialog, &mut device);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::LeftClick));
    assert_eq!(writes, Vec::<Vec<u8>>::new());
}

#[test]
fn a_copy_of_another_mouse_or_profile_is_not_used() {
    let mouse = model(0x5253, 0x1020);
    let copy = copy(mouse, &mut l7_pro());
    let try_on = |mut device: Hub| {
        let dialog = restore(mouse, 0, &mut copy.clone(), now()).unwrap();
        let (outcome, writes) = talk(dialog, &mut device);
        assert_eq!(writes, Vec::<Vec<u8>>::new());
        outcome
    };
    let other = try_on(Hub::new(L7_RECEIVER, L7_BLOCK));
    assert_eq!(other, KeyOutcome::Refused(NotChanged::OtherDevice));
    let mut second = l7_pro();
    second.next[0] = 1;
    assert_eq!(
        try_on(second),
        KeyOutcome::Refused(NotChanged::OtherProfile)
    );
    let mut off = l7_pro();
    off.power[8] = 1;
    assert_eq!(
        try_on(off),
        KeyOutcome::NotRead(dc_core::ReadError::NotConnected)
    );
}

#[test]
fn buttons_of_the_other_protocols_are_not_read() {
    for (vendor, product) in [
        (0x3837, 0x418C),
        (0x3837, 0x4027),
        (0x2023, 0xF019),
        (0x3837, 0x4010),
    ] {
        assert!(read(model(vendor, product), 0, (0, 0)).is_none());
    }
}

#[test]
fn a_copy_survives_a_file_and_a_broken_one_is_refused() {
    let copy = copy(model(0x5253, 0x1020), &mut l7_pro());
    let text = serde_json::to_string(&copy).unwrap();
    assert_eq!(serde_json::from_str::<KeyBackup>(&text).unwrap(), copy);
    let of_none = text.replace("{\"Mchose\":176}", "{\"Mchose\":4112}");
    assert_ne!(of_none, text);
    assert!(serde_json::from_str::<KeyBackup>(&of_none).is_err());
}

#[test]
fn the_only_right_click_stays_wherever_it_sits() {
    let mouse = model(0x5253, 0x1020);
    let mut device = l7_pro();
    // Another program gave the right click to the forward button and turned the right one off.
    device.next[28..32].copy_from_slice(&[0x29, 0xFF, 0xFF, 0xFF]);
    device.next[32..36].copy_from_slice(&[0x31, 2, 0, 0]);
    let mut copy = copy(mouse, &mut device);
    let dialog = change(mouse, 0, &mut copy, FORWARD, KeyChange::Off, now()).unwrap();
    let (outcome, writes) = talk(dialog, &mut device);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(writes, Vec::<Vec<u8>>::new());
}

#[test]
fn a_put_back_that_stops_halfway_keeps_both_clicks() {
    let reading = reading(model(0x5253, 0x1020), &mut l7_pro());
    crate::input::clicks::tests::clicks_at_every_cut(
        &reading,
        [0, 2, 1, 3, 4],
        |mut block, place| {
            // A button as new says only its place, so its click is written out.
            if block[0] == 0 {
                let usual = [0x01, 0x04, 0x02, 0x10, 0x08][usize::from(block[4])];
                block[..4].copy_from_slice(&[1, usual, 0, 0]);
            }
            block[4] = place;
            block
        },
    );
}

#[test]
fn what_a_button_refuses_has_no_chip() {
    let reading = reading(model(0x5253, 0x1020), &mut l7_pro());
    let refused = crate::input::clicks::refused::of(model(0x5253, 0x1020), &reading, 3);
    assert_eq!(refused, ["modifiers alone"]);
}

#[test]
fn a_right_click_on_the_dpi_button_does_not_count() {
    // Six buttons on an A7 V2, the last one the DPI button.
    let mouse = model(0x3837, 0x100B);
    let v2 = [0x37, 0x38, 0x19, 0x40, 0, 0, 0, 0, 9, 60, 0];
    let mut device = Hub::new(v2, L7_BLOCK);
    device.next[28..32].copy_from_slice(&[0x29, 0xFF, 0xFF, 0xFF]);
    device.next[32..36].copy_from_slice(&[0x31, 2, 0, 0]);
    device.next[40..44].copy_from_slice(&[0x51, 2, 0, 0]);
    let mut copy = copy(mouse, &mut device);
    let dialog = change(mouse, 0, &mut copy, FORWARD, KeyChange::Off, now()).unwrap();
    let (outcome, writes) = talk(dialog, &mut device);
    assert_eq!(outcome, KeyOutcome::Refused(NotChanged::RightClick));
    assert_eq!(writes, Vec::<Vec<u8>>::new());
}
