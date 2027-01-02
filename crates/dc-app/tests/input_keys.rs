//! The pages of what each key or button does and how deep each key must go.
//!
//! derived-doc: the texts are the mock's (design/mock/inputs.js), the names and reasons the service's. What the keys
//! do is made up. The service is a fake one that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    ComputerKey, DepthChange, InputSetting, InputSnapshot, InputState, KeyAction, KeyBinding,
    KeyChange, KeyCopyChoice, KeyPosition, KeyRequest, KeySet, KeyStroke, KeyWrite, LayerKey,
    MediaKey, MoreKeys, MouseButton, MouseFunction, OtherAction, PressDepth, RapidDistances,
    layer_action,
};
use dc_api::{ApiError, WriteOutcome};
use dc_app::route::{InputSub, Route};
use dc_core::{DeviceId, Freshness, Reading, Timestamp};
use egui::accesskit::Role;
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const FUN60: &str = "MonsGeek FUN60 Ultra";

/// The page `sub` of `s`, in a window tall enough for all of it.
fn open_in(s: &InputSnapshot, sub: InputSub, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1300.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, sub));
    rig.advance_ms(100);
    (rig, fake)
}

fn keys_of(s: &InputSnapshot) -> (Rig, Fake) {
    open_in(s, InputSub::Keys, ThemeMode::Dark)
}

fn depths_of(s: &InputSnapshot) -> (Rig, Fake) {
    open_in(s, InputSub::Depth, ThemeMode::Dark)
}

fn key(usage: u8) -> KeyChange {
    KeyChange::Key(KeyStroke::new(0, usage).unwrap())
}

fn ends(fake: &Fake, end: Result<WriteOutcome, ApiError>) {
    fake.0.lock().unwrap().set_ends = Some(end);
}

#[test]
fn a_model_whose_keys_nobody_has_tried_to_change_says_so() {
    const NOBODY: &str = "nobody has tried to change";
    // The sentence is the end of a footnote, so it is looked for inside the texts.
    let says = |rig: &Rig, what: &str| painted(rig).iter().any(|t| t.contains(what));
    let mut mouse = mouse_with_keys();
    let mut board = fun60();
    for (s, sub) in [(&mouse, InputSub::Keys), (&board, InputSub::Depth)] {
        assert!(!says(&open_in(s, sub, ThemeMode::Dark).0, NOBODY));
    }
    mouse.keys.as_mut().unwrap().not_tried = true;
    board.keys.as_mut().unwrap().depths_not_tried = true;
    let buttons = "Letters are those of a US keyboard. As far as we know, nobody has tried to change a button of this \
                   model yet. A change counts only when the mouse confirms it.";
    assert!(says(&keys_of(&mouse).0, buttons));
    assert!(!says(&keys_of(&board).0, NOBODY));
    let depths = "nobody has tried to change how deep a key of this model must go yet.";
    assert!(says(&depths_of(&board).0, depths));
    // Where neither was tried, both are named.
    board.keys.as_mut().unwrap().rapid_not_tried = true;
    let both = "nobody has tried to change how deep a key of this model must go, or its rapid trigger, yet. A change counts only when the keyboard confirms it.";
    assert!(says(&depths_of(&board).0, both));
    board.keys.as_mut().unwrap().depths_not_tried = false;
    let rapid = "nobody has tried to change rapid trigger of this model yet.";
    assert!(says(&depths_of(&board).0, rapid));
    // Of a keyboard where only another key was put on one.
    board.keys.as_mut().unwrap().media_not_tried = true;
    let media = "nobody has tried to turn a key off or make it a media key on this model yet.";
    assert!(says(&keys_of(&board).0, media));
}

#[test]
fn a_mouse_whose_buttons_nobody_put_a_key_on_says_so() {
    let mut mouse = rig::inputs::mouse();
    let offers = vec![(
        rig::inputs::offer(4, "Forward button", None),
        rig::inputs::stroke(0, 4),
    )];
    mouse.keys = Some(rig::inputs::keys(offers, &[]));
    assert_eq!(mouse.media_not_tried(), None);
    mouse.keys.as_mut().unwrap().media_not_tried = true;
    let told = mouse.media_not_tried().unwrap();
    assert!(
        told.contains("nobody has tried to put a key or a media key on a button of this model yet")
    );
}

#[test]
fn keys_that_can_be_of_another_profile_are_not_changed() {
    let mut board = fun60();
    let keys = board.keys.as_mut().unwrap();
    keys.other_keys = Some("synthetic");
    keys.changed.clear();
    for offer in &mut keys.offers {
        offer.read_only = Some("the keyboard can be using another profile".to_owned());
    }
    let (rig, _) = keys_of(&board);
    let says = |what: &str| painted(&rig).iter().any(|t| t.contains(what));
    assert!(says(
        "so nothing is changed here. Choose the profile you changed first"
    ));
    hides(
        "fixed",
        &rig,
        &["Put every original back\u{2026}", "F keys"],
    );
}

#[test]
fn a_mouse_that_forgets_its_buttons_says_so() {
    let says =
        |s: &InputSnapshot, what: &str| painted(&keys_of(s).0).iter().any(|t| t.contains(what));
    let (kept, lost) = (
        "The mouse keeps this itself",
        "The mouse can forget a change when it is switched off. Device Center never reads what you click",
    );
    let mut s = mouse_with_keys();
    assert!(says(&s, kept) && !says(&s, lost));
    s.keys.as_mut().unwrap().memory = dc_api::input_devices::KeyMemory::Working;
    assert!(says(&s, lost) && !says(&s, kept));
}

#[test]
fn the_page_of_the_buttons_lists_what_the_mouse_has() {
    let (mut rig, fake) = keys_of(&mouse_with_keys());
    shows(
        "buttons",
        &rig,
        &[
            "Buttons",
            "What each button does",
            "Left click \u{b7} can't be changed",
            "Wheel tilt left",
            "Volume down \u{b7} changed",
            "Changes the DPI",
            "Switches the wheel mode \u{b7} can't be changed",
            "13",
            "2 changed",
            "Choose a button in the drawing or in the list. 10 to 13 are only in the list.",
            // A changed one is open at first, with the kind of what it does.
            "Does now: Volume down",
            "The original: repeats while held.",
            "Put every original back\u{2026}",
            "2 buttons changed",
        ],
    );
    assert_eq!(rig.selected("Wheel tilt left: Volume down"), Some(true));
    // Its keys were asked for, and its settings were not.
    let asked = |fake: &Fake| {
        let state = fake.0.lock().unwrap();
        (state.key_reads, state.reads.len())
    };
    assert_eq!(asked(&fake), (1, 0));
    // One that stays as it is says why, and has nothing to choose.
    rig.click("Left button: Left click, can't be changed");
    shows(
        "left",
        &rig,
        &["It can't be changed here: the main buttons and the wheel stay as they are."],
    );
    for name in ["Put the original back", "Special keys", "Left button: Mute"] {
        assert_eq!(rig.count(name), 0, "{name}");
    }
    // A number in the drawing chooses too.
    rig.click("Forward button, in the drawing");
    shows("forward", &rig, &["Does now: Forward", "Not changed here."]);
    assert!(rig.disabled("Put the original back"));
    assert_eq!(fake.key_sets(), []);
}

#[test]
fn a_mouse_that_stores_its_settings_with_its_buttons_puts_both_back() {
    let (mut rig, _) = keys_of(&g502x());
    shows(
        "stored",
        &rig,
        &[
            "DPI shift button",
            "Mute \u{b7} changed",
            "Scrolls sideways",
            "The original: changes the DPI.",
            "Changed: 1 button, the DPI stages and the polling rate",
        ],
    );
    rig.click("Put every original back\u{2026}");
    shows(
        "question",
        &rig,
        &[
            "Every button does again what it did before the first change made here, and the DPI stages and the polling \
             rate are as they were then, too. Your changes will be gone.",
            "1 button and the DPI stages and the polling rate put back",
        ],
    );
    // Also when only a setting was changed.
    let mut s = g502x();
    let keys = s.keys.as_mut().unwrap();
    keys.changed.clear();
    keys.changed_settings = vec![dc_core::input::InputField::PollingRate];
    let (rig, _) = keys_of(&s);
    shows("rate", &rig, &["Changed: the polling rate"]);
    assert!(!rig.disabled("Put every original back\u{2026}"));
}

#[test]
fn an_action_is_asked_once_and_shown_when_the_mouse_says_it() {
    let (mut rig, fake) = keys_of(&mouse_with_keys());
    rig.click("Wheel tilt left: Mute");
    let mute = KeyRequest::One(TILT_LEFT, KeyChange::Media(MediaKey::Mute));
    assert_eq!(fake.key_sets(), [mute]);
    let waits = "Waiting for Razer Basilisk V3 Pro to confirm Wheel tilt left as Mute\u{2026}";
    shows("waits", &rig, &[waits, "Does now: Volume down"]);
    assert!(rig.disabled("Wheel tilt left: Stop") && rig.disabled("Put the original back"));
    assert_eq!(rig.selected("Wheel tilt left: Mute"), Some(false));
    // The settings wait too.
    let id = mouse().peripheral.id;
    rig.go(Route::Device(id));
    assert!(rig.disabled("Polling rate: 500"));
    rig.go(Route::Input(id, InputSub::Keys));
    let mut done = mouse_with_keys();
    let keys = done.keys.as_mut().unwrap();
    let map = keys.map.value().unwrap().clone();
    let bindings = map.keys.iter().map(|b| {
        let mut b = *b;
        if b.position == TILT_LEFT {
            b.action = KeyAction::Media(MediaKey::Mute);
        }
        b
    });
    let keys_now = bindings.collect();
    keys.map = read(dc_api::input_devices::KeyMap {
        keys: keys_now,
        ..map
    });
    fake.0.lock().unwrap().list = vec![done];
    ends(&fake, Ok(WriteOutcome::Confirmed));
    rig.advance_ms(100);
    shows("done", &rig, &["Does now: Mute"]);
    hides("done", &rig, &[waits]);
    assert_eq!(rig.selected("Wheel tilt left: Mute"), Some(true));
    // The one that is on asks for nothing.
    rig.click("Wheel tilt left: Mute");
    assert_eq!(fake.key_sets().len(), 1);
}

#[test]
fn a_key_is_chosen_in_the_drawing_and_its_action_in_a_list() {
    let (mut rig, fake) = keys_of(&fun60());
    shows(
        "keys",
        &rig,
        &[
            "Keys",
            "Caps Lock",
            "Does now: Left Ctrl",
            "The original is Caps Lock.",
            "Mute",
        ],
    );
    rig.click("G");
    shows("g", &rig, &["Does now: G", "Not changed here."]);
    assert_eq!(rig.selected("G: G"), Some(true));
    rig.click("F keys");
    rig.click("G: F13");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::One(KeyPosition(33), key(0x68))]
    );
    // A keyboard here has no mouse buttons to choose, and no key is chosen that is not in the list.
    assert_eq!(rig.count("Mouse"), 0);
    // Every key of the drawing has a name in words.
    for name in [
        "Minus",
        "Backquote",
        "Left bracket",
        "Right Ctrl: Mute, changed",
        "Space",
    ] {
        let there = rig.count(name) == 1;
        assert_eq!(there, name != "Backquote", "{name}");
    }
}

// The two keys beside Enter and Z are not the same in every country: their caps show what they do.
#[test]
fn a_keyboard_with_a_tall_enter_has_all_its_keys() {
    let (mut rig, _) = keys_of(&m1v5_iso());
    shows("iso", &rig, &["#", "\\", "Choose a key in the drawing."]);
    let (enter, home) = (rig.rect_of("Enter"), rig.rect_of("Page Up"));
    assert!(enter.height() > 1.9 * home.height(), "{enter:?} {home:?}");
    rig.click("Key left of Enter: Hash, beside Enter");
    shows(
        "iso",
        &rig,
        &["Key left of Enter", "Does now: Hash, beside Enter"],
    );
}

#[test]
fn a_keyboard_whose_places_are_not_known_says_so() {
    let (mut rig, _) = keys_of(&other_places());
    let hint = "Choose a key. They are in the order of a list, not as on the keyboard.";
    shows("order", &rig, &[hint]);
    rig.click("Caps Lock");
    shows("order", &rig, &["Does now: Caps Lock"]);
}

// What a person types is not read here: a key that is pressed chooses and sends nothing.
#[test]
fn typing_does_nothing() {
    let (mut rig, fake) = keys_of(&fun60());
    rig.press_keys(egui::Modifiers::NONE, egui::Key::A);
    rig.press_keys(egui::Modifiers::NONE, egui::Key::F5);
    shows("typed", &rig, &["Does now: Left Ctrl"]);
    assert_eq!(fake.key_sets(), []);
}

#[test]
fn one_original_goes_back_at_once() {
    let (mut rig, fake) = keys_of(&fun60());
    rig.click("Put the original back");
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::One(CAPS, KeyChange::Original)]
    );
    let waits = "Waiting for MonsGeek FUN60 Ultra to confirm the original of Caps Lock\u{2026}";
    shows("back", &rig, &[waits]);
}

#[test]
fn all_originals_go_back_only_after_a_question() {
    let (mut rig, fake) = keys_of(&fun60());
    let row = "Put every original back\u{2026}";
    rig.click(row);
    shows(
        "asked",
        &rig,
        &[
            "Put every original back?",
            "Device",
            FUN60,
            "All keys and depths, in this profile",
            "6 keys put back",
            "Other profiles, lights, settings",
        ],
    );
    rig.click("Cancel");
    hides("cancelled", &rig, &["Put every original back?"]);
    assert_eq!(fake.key_sets(), []);
    rig.click(row);
    rig.click("Put back");
    assert_eq!(fake.key_sets(), [KeyRequest::PutAllBack]);
    hides("confirmed", &rig, &["Put every original back?"]);
    shows(
        "waits",
        &rig,
        &["Waiting for MonsGeek FUN60 Ultra to confirm the originals\u{2026}"],
    );
}

#[test]
fn the_question_goes_with_the_keyboard() {
    let (mut rig, fake) = keys_of(&fun60());
    rig.click("Put every original back\u{2026}");
    fake.0.lock().unwrap().list = vec![away(fun60(), InputState::Unplugged)];
    rig.advance_ms(100);
    hides("gone", &rig, &["Put every original back?", "Put back"]);
    assert_eq!(fake.key_sets(), []);
}

#[test]
fn a_change_that_was_not_confirmed_says_what_the_key_still_does() {
    let requested = KeyRequest::One(CAPS, key(0x29));
    let failed = |requested, differing| KeyWrite::NotConfirmed {
        requested,
        differing,
    };
    let (mut rig, fake) = keys_of(&told(fun60(), failed(requested, vec![CAPS])));
    let text = "MonsGeek FUN60 Ultra did not confirm Caps Lock as Escape. Still Left Ctrl.";
    shows("one", &rig, &[text]);
    rig.click("Try again");
    assert_eq!(fake.key_sets(), [requested]);

    // Some keys are not back; trying again asks first, as the first time.
    let right = KeyPosition(77);
    let all = failed(KeyRequest::PutAllBack, vec![CAPS, right]);
    let (mut rig, fake) = keys_of(&told(fun60(), all));
    let text =
        "MonsGeek FUN60 Ultra did not confirm the originals. Not back: Caps Lock, Right Ctrl.";
    shows("all", &rig, &[text]);
    rig.click("Try again");
    shows("asks", &rig, &["Put every original back?"]);
    assert_eq!(fake.key_sets(), []);

    // It could not be asked afterwards: nothing is said of what the key does now.
    let gone = away(
        told(fun60(), failed(requested, Vec::new())),
        InputState::Off,
    );
    let (rig, _) = keys_of(&gone);
    let text =
        "MonsGeek FUN60 Ultra did not confirm Caps Lock as Escape. What it does now is not known.";
    shows("gone", &rig, &[text]);
    assert!(rig.disabled("Try again"));
}

#[test]
fn a_change_that_reached_another_key_says_which() {
    let change = KeyWrite::OtherChanged {
        requested: KeyRequest::One(KeyPosition(77), key(0x29)),
        changed: vec![CAPS],
    };
    let (rig, _) = keys_of(&told(fun60(), change.clone()));
    let text = "MonsGeek FUN60 Ultra was asked for Right Ctrl as Escape and changed something else: Caps Lock is now \
                Left Ctrl. Nothing more was sent, and no more keys are changed here.";
    shows("keys", &rig, &[text]);
    hides("again", &rig, &["Try again"]);
    let mut rig = home(&Fake::with(vec![told(fun60(), change)]), ThemeMode::Dark);
    rig.open_notices();
    shows("notices", &rig, &["A change reached another key"]);
}

#[test]
fn a_refused_change_says_why_and_the_keys_are_read_again() {
    let (mut rig, fake) = keys_of(&fun60());
    fake.0.lock().unwrap().key_read_ends = Some(Ok(()));
    rig.advance_ms(100);
    let reason = "what this key does could not be put back later";
    ends(&fake, Err(ApiError::Refused { reason }));
    rig.click("Caps Lock: Tab");
    rig.advance_ms(100);
    shows(
        "refused",
        &rig,
        &["What this key does could not be put back later."],
    );
    hides("refused", &rig, &["Try again"]);
    assert_eq!(fake.0.lock().unwrap().key_reads, 2);
}

#[test]
fn a_change_of_a_setting_locks_the_keys() {
    let (mut rig, fake) = keys_of(&mouse_with_keys());
    let id = mouse().peripheral.id;
    rig.go(Route::Device(id));
    rig.resize(1140.0, 1900.0, 1.0);
    rig.click("Polling rate: 500");
    assert_eq!(fake.sets(), [InputSetting::PollingRate(500)]);
    rig.go(Route::Input(id, InputSub::Keys));
    assert!(rig.disabled("Wheel tilt left: Mute"));
    rig.click("Wheel tilt left: Mute");
    assert_eq!(fake.key_sets(), []);
}

// An action that cannot be chosen here is told, and nothing is marked in its place.
#[test]
fn another_action_is_named_and_not_offered() {
    for (other, text) in [
        (OtherAction::Macro, "Does now: plays a macro"),
        (
            OtherAction::Unknown,
            "Does now: does something Device Center does not know",
        ),
        (
            OtherAction::ByPress,
            "Does now: does more than one thing, by how it is pressed",
        ),
    ] {
        let mut s = mouse_with_keys();
        let place = KeyPosition(5);
        let keys = s.keys.as_mut().unwrap();
        let mut map = keys.map.value().unwrap().clone();
        let forward = map.keys.iter_mut().find(|b| b.position == place).unwrap();
        forward.action = KeyAction::Other(other);
        keys.map = read(map);
        let (mut rig, _) = keys_of(&s);
        rig.click("Forward button, in the drawing");
        shows("other", &rig, &[text]);
        for chip in ["Left click", "Back", "Forward", "Scroll up"] {
            let chip = format!("Forward button: {chip}");
            assert_eq!(rig.selected(&chip), Some(false), "{chip}");
        }
    }
}

#[test]
fn old_keys_are_dated_and_cannot_be_changed() {
    let (rig, fake) = keys_of(&away(fun60(), InputState::Unplugged));
    shows(
        "old",
        &rig,
        &[
            "Does now: Left Ctrl",
            "Values from 14:29. Changes are off until the keyboard is plugged in.",
        ],
    );
    assert!(rig.has("The keyboard is unplugged."));
    for name in [
        "Put the original back",
        "Caps Lock: Tab",
        "Put every original back\u{2026}",
    ] {
        assert!(rig.all_disabled(name) || rig.count(name) == 0, "{name}");
    }
    assert_eq!(fake.0.lock().unwrap().key_reads, 0);
}

#[test]
fn without_a_copy_nothing_can_be_put_back() {
    let mut s = fun60();
    let keys = s.keys.as_mut().unwrap();
    (keys.has_backup, keys.changed) = (false, Vec::new());
    let (mut rig, fake) = keys_of(&s);
    shows(
        "none",
        &rig,
        &["Nothing is changed here", "Not changed here."],
    );
    assert!(rig.disabled("Put the original back"));
    rig.click("Put every original back\u{2026}");
    hides("none", &rig, &["Put every original back?"]);
    assert_eq!(fake.key_sets(), []);
}

#[test]
fn a_keyboard_that_is_only_read_has_nothing_to_change() {
    let (rig, _) = keys_of(&m1v5());
    shows(
        "read",
        &rig,
        &[
            "It can't be changed here: no second source changed the keys of this keyboard.",
            "Each key shows what the keyboard last said.",
            "PgUp",
            "F12",
        ],
    );
    let gone = [
        "Special keys",
        "Put the original back",
        "Put every original back\u{2026}",
    ];
    hides("read", &rig, &gone);
}

#[test]
fn keys_that_are_not_read_are_not_guessed() {
    let mut s = fun60();
    s.keys = None;
    let (mut rig, fake) = keys_of(&s);
    let waits = "Waiting for the keyboard to say what its keys do. This can take some seconds.";
    shows("reading", &rig, &["What each key does", waits]);
    let reason = "the device does not answer";
    fake.0.lock().unwrap().key_read_ends = Some(Err(ApiError::Refused { reason }));
    rig.advance_ms(100);
    assert!(rig.has("Device Center could not read the keys of this keyboard."));
    assert!(rig.has("The device does not answer. It is tried again every minute."));
    // The page of the device leads here all the same, and says that they were not read.
    rig.click("Back to MonsGeek FUN60 Ultra");
    shows("device", &rig, &["What each key does", "Not read"]);
    // A model whose keys are not known has no such page.
    let reason = "not known";
    let end = Some(Err(ApiError::NotSupported { reason }));
    let (mut rig, fake) = keys_of(&s);
    fake.0.lock().unwrap().key_read_ends = end;
    rig.advance_ms(100);
    assert_eq!(rig.route(), Route::Device(s.peripheral.id));
    hides(
        "none",
        &rig,
        &["What each key does", "How deep each key must go"],
    );
}

#[test]
fn the_rows_of_the_device_lead_to_the_pages_and_back() {
    let s = fun60();
    let id = s.peripheral.id;
    let fake = Fake::with(vec![s]);
    fake.0.lock().unwrap().read_ends = Some(Ok(()));
    let mut rig = page_in(&fake, ThemeMode::Dark);
    rig.advance_ms(100);
    shows(
        "rows",
        &rig,
        &["What each key does", "2 changed", "0.4 to 2.0 mm"],
    );
    // Read once for these rows, after the settings.
    assert_eq!(fake.0.lock().unwrap().key_reads, 1);
    rig.click("How deep each key must go");
    assert_eq!(rig.route(), Route::Input(id, InputSub::Depth));
    rig.click("Back to MonsGeek FUN60 Ultra");
    assert_eq!(rig.route(), Route::Device(id));
    rig.click("What each key does");
    assert_eq!(rig.route(), Route::Input(id, InputSub::Keys));
    rig.click("Back to Home");
    assert_eq!(rig.route(), Route::Home);
    // A mouse has no depths.
    let (mut rig, _) = depths_of(&mouse_with_keys());
    rig.advance_ms(100);
    assert_eq!(rig.route(), Route::Device(mouse().peripheral.id));
}

// The settings come first; what the keys do is read after them, and the page says so meanwhile.
#[test]
fn the_page_of_the_device_says_that_its_keys_are_being_read() {
    let mut s = fun60();
    let keys = s.keys.take();
    let fake = Fake::with(vec![s.clone()]);
    fake.0.lock().unwrap().key_read_ends = None;
    let mut rig = page_in(&fake, ThemeMode::Dark);
    let reads = |fake: &Fake| fake.0.lock().unwrap().key_reads;
    assert_eq!(reads(&fake), 0, "the settings are read first");
    fake.0.lock().unwrap().read_ends = Some(Ok(()));
    rig.advance_ms(100);
    assert_eq!(reads(&fake), 1);
    // Not at once: a device without known keys answers before that, and nothing moves on its page.
    hides("at once", &rig, &["Reading\u{2026}"]);
    std::thread::sleep(std::time::Duration::from_millis(250));
    rig.advance_ms(100);
    shows(
        "reading",
        &rig,
        &["What each key does", "Reading\u{2026}", "Lighting"],
    );
    // A change goes before the rest of it, which is asked again afterwards.
    rig.click("Profile in use: 2");
    fake.0.lock().unwrap().key_read_ends = Some(Err(ApiError::WritePending));
    rig.advance_ms(100);
    assert_eq!((fake.sets().len(), reads(&fake)), (1, 1));
    fake.0.lock().unwrap().key_read_ends = None;
    ends(&fake, Ok(WriteOutcome::Confirmed));
    rig.advance_ms(100);
    assert_eq!(reads(&fake), 2);
    s.keys = keys;
    fake.0.lock().unwrap().list = vec![s];
    fake.0.lock().unwrap().key_read_ends = Some(Ok(()));
    rig.advance_ms(100);
    shows("read", &rig, &["2 changed"]);
    hides("read", &rig, &["Reading\u{2026}"]);
}

// The cable is put in: the page follows the mouse to it, as its own page does.
#[test]
fn the_page_follows_the_mouse_to_its_cable() {
    let (mut rig, fake) = keys_of(&mouse_with_keys());
    let mut cable = mouse_with_keys();
    cable.peripheral.id = DeviceId::from_bytes([9; 16]);
    cable.by_cable = true;
    fake.0.lock().unwrap().list = vec![away(mouse_with_keys(), InputState::Off), cable];
    rig.advance_ms(100);
    let there = Route::Input(DeviceId::from_bytes([9; 16]), InputSub::Keys);
    assert_eq!(rig.route(), there);
    fake.0.lock().unwrap().list.clear();
    rig.advance_ms(100);
    assert_eq!(rig.route(), Route::Home);
}

#[test]
fn the_depth_of_one_key_is_set_where_the_slider_is_let_go() {
    let (mut rig, fake) = depths_of(&fun60());
    rig.click("W, 0.4 millimetres, changed");
    shows(
        "w",
        &rig,
        &[
            "Key depth",
            "How deep each key must go",
            "4 changed",
            "0.4 mm",
            "The original is 2.0 mm.",
            "Light touch, 0.1 mm",
            "All the way, 3.4 mm",
            "Rapid trigger",
            "6 keys changed: what they do, or how deep they go",
        ],
    );
    assert!(!rig.has("Key depth can be seen here and not changed yet."));
    let sliders = rig.sliders();
    // Then the two distances of rapid trigger, which it has.
    let [(rect, disabled, _), _, _] = sliders.as_slice() else {
        assert_eq!(sliders.len(), 3);
        return;
    };
    assert!(!disabled);
    let w = KeyPosition(14);
    rig.click_at(rect.right_center() - egui::vec2(10.0, 0.0));
    let deepest = DepthChange::To(PressDepth(340));
    assert_eq!(fake.key_sets(), [KeyRequest::Depth(w, deepest)]);
    let waits = "Waiting for MonsGeek FUN60 Ultra to confirm W at 3.4 mm\u{2026}";
    shows("waits", &rig, &[waits, "0.4 mm"]);
    assert!(rig.sliders().iter().all(|(_, disabled, _)| *disabled));
    // One that was not changed has nothing to put back, and Fn stays as it is.
    let (mut rig, fake) = depths_of(&fun60());
    rig.click("Enter, 2.0 millimetres");
    shows("enter", &rig, &["2.0 mm", "Not changed here."]);
    assert!(rig.disabled("Put the original back"));
    rig.click("Fn, 2.0 millimetres");
    shows(
        "fn",
        &rig,
        &["It can't be changed here: the Fn key always stays the Fn key."],
    );
    assert_eq!(rig.sliders(), []);
    rig.click("A, 0.4 millimetres, changed");
    rig.click("Put the original back");
    let back = KeyRequest::Depth(KeyPosition(9), DepthChange::Original);
    assert_eq!(fake.key_sets(), [back]);
}

// `in-depth-rapid-wait`, `in-depth-rapid-failed`: the switch shows only what the keyboard said.
#[test]
fn rapid_trigger_is_a_switch_that_waits_for_the_keyboard() {
    let enter = KeyPosition(81);
    let on = KeyRequest::Depth(enter, DepthChange::Rapid(true));
    let (mut rig, fake) = depths_of(&fun60());
    rig.click("Enter, 2.0 millimetres");
    assert!(!rig.switch_on("Rapid trigger"));
    rig.click("Rapid trigger");
    assert_eq!(fake.key_sets(), [on]);
    let waits = "Waiting for MonsGeek FUN60 Ultra to confirm rapid trigger of Enter\u{2026}";
    shows("waits", &rig, &[waits]);
    assert!(!rig.switch_on("Rapid trigger"));
    // Confirmed: the key counts as changed, and there is an original to put back.
    let mut s = fun60();
    let keys = s.keys.as_mut().unwrap();
    let key = keys.depths.iter_mut().find(|d| d.position == enter);
    key.unwrap().rapid = true;
    keys.changed_rapid = vec![(enter, false)];
    let (mut rig, fake) = depths_of(&s);
    shows("changed", &rig, &["5 changed"]);
    rig.click("Enter, 2.0 millimetres, changed");
    let sub = "Also reacts when the key changes direction further down. The original is off.";
    shows("on", &rig, &[sub, "Not changed here."]);
    assert!(rig.switch_on("Rapid trigger"));
    rig.click("Put the original back");
    let back = KeyRequest::Depth(enter, DepthChange::Original);
    assert_eq!(fake.key_sets(), [back]);
    // Not confirmed.
    let change = KeyWrite::NotConfirmed {
        requested: on,
        differing: vec![enter],
    };
    let (rig, _) = depths_of(&told(fun60(), change));
    let text =
        "MonsGeek FUN60 Ultra did not confirm rapid trigger of Enter. Still without rapid trigger.";
    shows("failed", &rig, &[text]);
}

/// A keyboard that says 0 for both distances of every key.
fn no_distances() -> InputSnapshot {
    let mut s = fun60();
    for depth in &mut s.keys.as_mut().unwrap().depths {
        (depth.moves, depth.rapid) = (Some(moves(0)), false);
    }
    s
}

/// Its first key has rapid trigger, with distances that were set here.
fn with_distances() -> InputSnapshot {
    let mut s = no_distances();
    let keys = s.keys.as_mut().unwrap();
    let first = keys.depths.first_mut().unwrap();
    (first.moves, first.rapid) = (Some(moves(20)), true);
    keys.changed_moves = vec![(first.position, moves(0))];
    keys.changed_rapid = vec![(first.position, false)];
    s
}

#[test]
fn one_distance_is_set_where_its_slider_is_let_go_and_the_other_stays() {
    let (mut rig, fake) = depths_of(&with_distances());
    let sliders = rig.sliders();
    assert_eq!(sliders.len(), 3);
    // The last one is how far up.
    let up = sliders[2].0;
    rig.click_at(up.right_center() - egui::vec2(10.0, 0.0));
    let to = RapidDistances {
        press: None,
        release: Some(PressDepth(200)),
    };
    let asked = KeyRequest::Depth(KeyPosition(1), DepthChange::Distances(to));
    assert_eq!(fake.key_sets(), [asked]);
    let waits = "Waiting for MonsGeek FUN60 Ultra to confirm rapid trigger of Escape with 2.0 mm up\u{2026}";
    shows("waits", &rig, &[waits]);
    assert!(rig.sliders().iter().all(|(_, disabled, _)| *disabled));
}

// `in-depth-rapid-zero`: no switch that would only fail. The keyboard is told both distances, and then has one.
#[test]
fn a_key_whose_distances_are_0_gets_them_before_a_switch() {
    let enter = KeyPosition(81);
    let with = |moves, rapid| {
        let mut s = fun60();
        let keys = s.keys.as_mut().unwrap();
        let mut all = keys.depths.iter_mut();
        let key = all.find(|d| d.position == enter).unwrap();
        (key.moves, key.rapid) = (Some(moves), rapid);
        s
    };
    let zero = with(moves(0), false);
    let (mut rig, fake) = depths_of(&zero);
    rig.click("Enter, 2.0 millimetres");
    let sub = "This key has no distances for rapid trigger yet (the keyboard says 0 mm). Set both first; you can change them \
               afterwards.";
    shows("zero", &rig, &[sub]);
    assert_eq!(rig.count_with_role(Role::CheckBox, "Rapid trigger"), 0);
    rig.click("Set both to 0.2 mm");
    let both = DepthChange::Distances(RapidDistances::both(PressDepth(20)));
    assert_eq!(fake.key_sets(), [KeyRequest::Depth(enter, both)]);
    let waits = "Waiting for MonsGeek FUN60 Ultra to confirm rapid trigger of Enter with 0.2 mm down and 0.2 mm up\u{2026}";
    shows("waits", &rig, &[waits]);

    // Before they are read there is none.
    let mut early = zero.clone();
    for depth in &mut early.keys.as_mut().unwrap().depths {
        depth.moves = None;
    }
    let (mut rig, _) = depths_of(&early);
    rig.click("Enter, 2.0 millimetres");
    assert_eq!(rig.count_with_role(Role::CheckBox, "Rapid trigger"), 0);

    // With them there is a switch; the distances are shown while it is on, each with the original.
    let (mut rig, _) = depths_of(&with(moves(20), false));
    rig.click("Enter, 2.0 millimetres");
    assert!(!rig.switch_on("Rapid trigger"));
    hides("off", &rig, &["Presses again after", "Set both to 0.2 mm"]);
    let mut on = with(moves(20), true);
    on.keys.as_mut().unwrap().changed_moves = vec![(enter, moves(0))];
    let (mut rig, _) = depths_of(&on);
    rig.click("Enter, 2.0 millimetres, changed");
    let rows = [
        "Presses again after",
        "Lets go after",
        "0.2 mm",
        "How far up it must move. The original is 0 mm.",
    ];
    shows("on", &rig, &rows);

    // A number no source knows: nothing to press, and where to find it for a report.
    let odd = with(moves(255), false);
    let (mut rig, _) = depths_of(&odd);
    rig.click("Enter, 2.0 millimetres");
    assert!(
        painted(&rig)
            .iter()
            .any(|t| t.contains("2.55 mm down and 2.55 mm up"))
    );
    hides("odd", &rig, &["Set both to 0.2 mm"]);
    assert_eq!(rig.count_with_role(Role::CheckBox, "Rapid trigger"), 0);
    rig.click("Check my device");
    assert_eq!(rig.route(), Route::Check(Some(odd.peripheral.id)));
}

#[test]
fn a_depth_that_was_not_confirmed_says_what_it_still_is() {
    let w = KeyPosition(14);
    let requested = KeyRequest::Depth(w, DepthChange::To(PressDepth(80)));
    let change = KeyWrite::NotConfirmed {
        requested,
        differing: vec![w],
    };
    let failed = told(fun60(), change);
    let (mut rig, fake) = depths_of(&failed);
    let text = "MonsGeek FUN60 Ultra did not confirm W at 0.8 mm. Still 0.4 mm.";
    shows("failed", &rig, &[text]);
    rig.click("Try again");
    assert_eq!(fake.key_sets(), [requested]);
    let mut rig = home(&Fake::with(vec![failed]), ThemeMode::Dark);
    rig.open_notices();
    shows("notices", &rig, &["W: still 0.4 mm"]);
}

/// The keys of `names`, as the page asks for them.
fn set(places: impl IntoIterator<Item = u16>) -> KeySet {
    KeySet::of(places.into_iter().map(KeyPosition)).unwrap()
}

const WASD: [u16; 4] = [14, 9, 15, 21];

/// Every key has these distances, and W, A, S and D rapid trigger, as in the mock.
fn all_with(count: u16) -> InputSnapshot {
    let mut s = fun60();
    for depth in &mut s.keys.as_mut().unwrap().depths {
        depth.moves = Some(moves(if depth.rapid { 50 } else { count }));
    }
    s
}

// `in-depth-several`, `-own`, `-all`, `-none`: choosing sends nothing, and a change is one for all of them.
#[test]
fn several_keys_are_chosen_and_changed_at_once() {
    let (mut rig, fake) = depths_of(&all_with(50));
    let choices = ["One key", "W A S D", "Several", "All keys"];
    shows("choices", &rig, &choices);
    rig.click("W A S D");
    let hint = "Click a key to add it or to take it out.";
    let texts = ["W, A, S and D", "0.4 mm", "The original is 2.0 mm."];
    shows("wasd", &rig, &texts);
    assert!(rig.painted_texts().iter().any(|(t, ..)| t == hint));
    assert_eq!(fake.key_sets(), []);
    let end = rig.sliders()[0].0.right_center() - egui::vec2(10.0, 0.0);
    rig.click_at(end);
    let deepest = DepthChange::To(PressDepth(340));
    assert_eq!(fake.key_sets(), [KeyRequest::Depths(set(WASD), deepest)]);
    let waits = "Waiting for MonsGeek FUN60 Ultra to confirm 3.4 mm for W, A, S and D\u{2026}";
    shows("waits", &rig, &[waits, "0.4 mm"]);
    assert!(rig.sliders().iter().all(|(_, disabled, _)| *disabled));

    // A key is added, and the page goes on from there. Now they have different depths.
    let (mut rig, fake) = depths_of(&all_with(50));
    rig.click("W A S D");
    rig.click("Q, 2.0 millimetres");
    let mixed = "These keys have different depths. The slider gives them all the same.";
    shows("five", &rig, &["5 keys", "0.4 to 2.0 mm", mixed]);
    rig.click("Put the originals back");
    let back = KeyRequest::Depths(set([14, 9, 15, 21, 8]), DepthChange::Original);
    assert_eq!(fake.key_sets(), [back]);

    // One left is one key, and none can do nothing.
    let (mut rig, fake) = depths_of(&all_with(50));
    rig.click("Q, 2.0 millimetres");
    rig.click("Several");
    shows("one", &rig, &["Q", "Not changed here."]);
    rig.click_at(rig.sliders()[0].0.right_center() - egui::vec2(10.0, 0.0));
    assert_eq!(
        fake.key_sets(),
        [KeyRequest::Depth(KeyPosition(8), deepest)]
    );
    let (mut rig, _) = depths_of(&all_with(50));
    rig.click("Q, 2.0 millimetres");
    rig.click("Several");
    rig.click("Q, 2.0 millimetres");
    shows(
        "none",
        &rig,
        &["No key is chosen", "Choose keys in the drawing first."],
    );
    assert!(rig.sliders().iter().all(|(_, disabled, _)| *disabled));
    hides("none", &rig, &["Rapid trigger"]);
}

#[test]
fn all_keys_say_how_many_and_which_stay() {
    let (mut rig, fake) = depths_of(&all_with(50));
    rig.click("All keys");
    shows("all", &rig, &["All 60 keys", "0.4 to 2.0 mm"]);
    let foot = "Every key but Fn, which stays as it is.";
    assert!(
        rig.painted_texts()
            .iter()
            .any(|(t, ..)| t.starts_with(foot))
    );
    rig.click_at(rig.sliders()[0].0.right_center() - egui::vec2(10.0, 0.0));
    let sets = fake.key_sets();
    let [KeyRequest::Depths(keys, _)] = sets.as_slice() else {
        panic!("{sets:?}");
    };
    assert_eq!(keys.len(), 60);
    // Fn, at place 65, is not one of them, and a click on it changes nothing.
    assert!(!keys.contains(KeyPosition(65)));
    let (mut rig, _) = depths_of(&all_with(50));
    rig.click("All keys");
    rig.click("Fn, 2.0 millimetres");
    shows("still", &rig, &["All 60 keys"]);
}

// `in-depth-several-own`, `-rapid-wait`, `-mixed`: keys that do not agree have two buttons in place of a switch.
#[test]
fn rapid_trigger_of_several_keys() {
    let (mut rig, fake) = depths_of(&all_with(50));
    rig.click("W A S D");
    assert!(rig.switch_on("Rapid trigger"));
    rig.click("Rapid trigger");
    let off = KeyRequest::Depths(set(WASD), DepthChange::Rapid(false));
    assert_eq!(fake.key_sets(), [off]);

    let (mut rig, fake) = depths_of(&all_with(50));
    rig.click("W A S D");
    rig.click("E, 2.0 millimetres");
    let sub =
        "Also reacts when a key changes direction further down. On for W, A, S and D, off for E.";
    shows("do not agree", &rig, &[sub]);
    assert_eq!(rig.count_with_role(Role::CheckBox, "Rapid trigger"), 0);
    rig.click("Turn on for all");
    let on = KeyRequest::Depths(set([14, 9, 15, 21, 20]), DepthChange::Rapid(true));
    assert_eq!(fake.key_sets(), [on]);

    let mut mixed = all_with(50);
    let depths = &mut mixed.keys.as_mut().unwrap().depths;
    let w = depths.iter_mut().find(|d| d.position == KeyPosition(14));
    w.unwrap().moves = Some(moves(20));
    let (mut rig, fake) = depths_of(&mixed);
    rig.click("W A S D");
    let sub = "How far down a key must move again. The slider gives them all the same.";
    shows("mixed", &rig, &["0.2 to 0.5 mm", sub]);
    rig.click_at(rig.sliders()[1].0.right_center() - egui::vec2(10.0, 0.0));
    let down = DepthChange::Distances(RapidDistances {
        press: Some(PressDepth(200)),
        release: None,
    });
    assert_eq!(fake.key_sets(), [KeyRequest::Depths(set(WASD), down)]);
}

// `in-depth-several-zero`, `-odd`: a key without distances gets both first, and one with others keeps what it has.
#[test]
fn keys_without_distances_get_both_and_odd_ones_are_left_out() {
    let (mut rig, fake) = depths_of(&all_with(0));
    rig.click("All keys");
    let sub = "56 of these keys have no distances for rapid trigger yet (the keyboard says 0 mm). Set both first; you can change \
               them afterwards. The others keep theirs.";
    shows("zero", &rig, &[sub]);
    rig.click("Set both to 0.2 mm");
    let sets = fake.key_sets();
    let both = DepthChange::Distances(RapidDistances::both(PressDepth(20)));
    let [KeyRequest::Depths(keys, asked)] = sets.as_slice() else {
        panic!("{sets:?}");
    };
    assert_eq!((keys.len(), *asked), (56, both));
    assert!(WASD.iter().all(|k| !keys.contains(KeyPosition(*k))));

    let mut odd = all_with(50);
    let depths = &mut odd.keys.as_mut().unwrap().depths;
    let q = depths.iter_mut().find(|d| d.position == KeyPosition(8));
    q.unwrap().moves = Some(moves(255));
    let (mut rig, fake) = depths_of(&odd);
    rig.click("W A S D");
    rig.click("Q, 2.0 millimetres");
    let sub = "Q keeps its rapid trigger as it is: the keyboard says a distance Device Center does not know.";
    shows("odd", &rig, &[sub, "Check my device"]);
    rig.click("Rapid trigger");
    let off = KeyRequest::Depths(set(WASD), DepthChange::Rapid(false));
    assert_eq!(fake.key_sets(), [off]);
}

// `in-depth-several-cut`.
#[test]
fn a_change_that_was_cut_off_says_that_it_may_not_be_in_effect() {
    let mut s = fun60();
    s.keys.as_mut().unwrap().cut_off = true;
    let text = "A change of several keys was cut off, so what the keyboard says of them may not be in effect. Change the \
                keys again, or put the originals back.";
    shows("cut", &depths_of(&s).0, &[text]);
    hides("not", &depths_of(&fun60()).0, &[text]);
}

// `in-depth-several-some`, `-failed`, `-silent`, `-wait`: the words about a change of several keys.
#[test]
fn a_change_of_several_keys_says_which_did_not_take_it() {
    let [w, a, s, d] = [14, 9, 15, 21].map(KeyPosition);
    let requested = |change| KeyRequest::Depths(KeySet::of([w, a, s, d]).unwrap(), change);
    let failed = |change, differing| {
        let requested = requested(change);
        let change = KeyWrite::NotConfirmed {
            requested,
            differing,
        };
        told(fun60(), change)
    };
    let to = DepthChange::To(PressDepth(80));
    let mut one = failed(to, vec![d]);
    for depth in &mut one.keys.as_mut().unwrap().depths {
        if [w, a, s].contains(&depth.position) {
            depth.press = PressDepth(80);
        }
    }
    let (mut rig, fake) = depths_of(&one);
    let text =
        "MonsGeek FUN60 Ultra took 0.8 mm for W, A and S, but not for D. D is still at 0.4 mm.";
    shows("one", &rig, &[text]);
    rig.click("Try again");
    assert_eq!(fake.key_sets(), [requested(to)]);
    let mut rig = home(&Fake::with(vec![one]), ThemeMode::Dark);
    rig.open_notices();
    shows(
        "notices",
        &rig,
        &["Not every key took the change of its depth"],
    );

    let (rig, _) = depths_of(&failed(to, vec![w, a, s, d]));
    let text =
        "MonsGeek FUN60 Ultra did not confirm 0.8 mm for W, A, S and D. They are still at 0.4 mm.";
    shows("none", &rig, &[text]);
    // It said nothing any more, so what is there is from before. The service marks it as old.
    let mut silent = failed(to, Vec::new());
    if let Reading::Value { freshness, .. } = &mut silent.keys.as_mut().unwrap().map {
        *freshness = Freshness::Stale {
            since: Timestamp::from_millis(0),
        };
    }
    let (rig, _) = depths_of(&silent);
    let text = "MonsGeek FUN60 Ultra did not say whether it took 0.8 mm for W, A, S and D. The numbers are what it said before.";
    shows("silent", &rig, &[text]);
    // It was plugged in again, and read since (found by walking through the built app, 2026-12-27).
    let (rig, _) = depths_of(&failed(to, Vec::new()));
    let text = "MonsGeek FUN60 Ultra did not say whether it took 0.8 mm for W, A, S and D. The numbers are what it says now.";
    shows("read again", &rig, &[text]);
    let rapid = DepthChange::Rapid(false);
    let (rig, _) = depths_of(&failed(rapid, vec![w, a]));
    let text = "MonsGeek FUN60 Ultra turned rapid trigger off for S and D, but not for W and A. They are still with rapid trigger.";
    shows("rapid", &rig, &[text]);

    let since = Timestamp::from_millis(0);
    let waits = KeyWrite::Pending {
        requested: requested(to),
        since,
    };
    let (rig, _) = depths_of(&told(fun60(), waits));
    let text = "Waiting for MonsGeek FUN60 Ultra to confirm 0.8 mm for W, A, S and D\u{2026}";
    shows("waits", &rig, &[text]);
}

#[test]
fn a_very_light_touch_has_a_warning() {
    let mut s = fun60();
    let keys = s.keys.as_mut().unwrap();
    let w = keys
        .depths
        .iter_mut()
        .find(|d| d.position == KeyPosition(14));
    // Not on the grid of the slider: the words say exactly what it is.
    w.unwrap().press = PressDepth(25);
    let (mut rig, _) = depths_of(&s);
    rig.click("W, 0.25 millimetres, changed");
    let note = "This shallow, a resting finger can press the key.";
    shows("shallow", &rig, &["0.25 mm", note]);
}

#[test]
fn depths_that_are_only_read_have_no_control() {
    let (rig, fake) = depths_of(&depths_only_read());
    assert!(rig.has("Key depth can be seen here and not changed yet."));
    shows("read", &rig, &["2.0 mm", "Rapid trigger"]);
    assert_eq!(rig.sliders(), []);
    let gone = [
        "Put the original back",
        "Put every original back\u{2026}",
        "Nothing is changed here",
    ];
    hides("read", &rig, &gone);
    assert_eq!(fake.key_sets(), []);
}

// Copies of its keys are there from another port, or from another keyboard of the model.
#[test]
fn an_older_copy_is_chosen_before_anything_is_changed() {
    for sub in [InputSub::Keys, InputSub::Depth] {
        let (mut rig, fake) = open_in(&older_copies(), sub, ThemeMode::Dark);
        shows(
            "older",
            &rig,
            &[
                "Which ones are the original?",
                "As saved on 22 Nov, 14:29",
                "2 keys differ now",
                "As saved before, the day is not known",
                "1 key differs now",
                "As they are now",
            ],
        );
        assert!(rig.has("No copy is deleted."));
        shows(
            "older",
            &rig,
            &["Choose above which ones are the original."],
        );
        hides(
            "older",
            &rig,
            &["Nothing is changed here", "Not changed here."],
        );
        for name in ["Caps Lock: Tab", "Put every original back\u{2026}"] {
            assert!(rig.count(name) == 0 || rig.disabled(name), "{name}");
        }
        assert!(rig.sliders().iter().all(|(_, disabled, _)| *disabled));
        assert_eq!(fake.0.lock().unwrap().copies, []);
        rig.click("Use this copy: As saved on 22 Nov, 14:29");
        let first = KeyCopyChoice::Older(DeviceId::from_bytes([21; 16]));
        assert_eq!(fake.0.lock().unwrap().copies, [first]);
        shows("waits", &rig, &["Keeping your choice\u{2026}"]);
        assert!(rig.disabled("Use these: As they are now"));
        // Kept: the question is gone, and keys can be changed.
        fake.0.lock().unwrap().copy_ends = Some(Ok(()));
        fake.0.lock().unwrap().list = vec![fun60()];
        rig.advance_ms(100);
        hides("chosen", &rig, &["Which ones are the original?"]);
        assert_eq!(fake.key_sets(), []);
    }
}

#[test]
fn a_choice_that_was_not_kept_says_why() {
    let (mut rig, fake) = keys_of(&older_copies());
    let reason = "the copy could not be written";
    fake.0.lock().unwrap().copy_ends = Some(Err(ApiError::Refused { reason }));
    rig.click("Use these: As they are now");
    rig.advance_ms(100);
    shows("not kept", &rig, &["The copy could not be written."]);
    assert_eq!(fake.0.lock().unwrap().copies, [KeyCopyChoice::New]);
    assert!(!rig.disabled("Use these: As they are now"));
}

#[test]
fn one_layer_is_shown_at_a_time() {
    let (mut rig, fake) = keys_of(&layers());
    shows("first", &rig, &["Layer 1", "Layer 2", "1 changed", "Q"]);
    assert_eq!(rig.count("Row 2, column 1: N"), 1);
    rig.click("Layer 2");
    shows(
        "second",
        &rig,
        &[
            "None",
            "Row 1, column 2: B",
            "Does now: nothing",
            "The original is B.",
        ],
    );
    rig.click("Letters, digits");
    rig.click("Row 1, column 2: B: C");
    assert_eq!(fake.key_sets(), [KeyRequest::One(KeyPosition(27), key(6))]);
    let waits = "Waiting for Hobby Board to confirm Layer 2, row 1, column 2: B as C\u{2026}";
    shows("waits", &rig, &[waits]);
}

#[test]
fn a_depth_that_is_not_known_is_a_dash() {
    let mut s = fun60();
    let keys = s.keys.as_mut().unwrap();
    keys.depths.retain(|d| d.position != CAPS);
    let (mut rig, _) = depths_of(&s);
    rig.click("Caps Lock, \u{2014} millimetres");
    shows(
        "dash",
        &rig,
        &[
            "\u{2014}",
            "The keyboard gave no depth that can be shown exactly.",
        ],
    );
    hides("dash", &rig, &["Rapid trigger"]);
    assert_eq!(rig.sliders(), []);
    let (rig, _) = depths_of(&away(depths_only_read(), InputState::Unplugged));
    shows("old", &rig, &["Values from 14:29."]);
}

#[test]
fn a_key_that_was_not_confirmed_needs_attention() {
    let requested = KeyRequest::One(TILT_LEFT, KeyChange::Off);
    let change = KeyWrite::NotConfirmed {
        requested,
        differing: vec![TILT_LEFT],
    };
    let fake = Fake::with(vec![told(mouse_with_keys(), change)]);
    let mut rig = home(&fake, ThemeMode::Dark);
    rig.open_notices();
    shows("notices", &rig, &["Wheel tilt left: still Volume down"]);
    rig.click("Razer Basilisk V3 Pro did not confirm a change");
    let id = mouse().peripheral.id;
    assert_eq!(rig.route(), Route::Input(id, InputSub::Keys));
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let escape = KeyRequest::One(CAPS, key(0x29));
    let pending = KeyWrite::Pending {
        requested: escape,
        since: at("14:32"),
    };
    let failed = KeyWrite::NotConfirmed {
        requested: escape,
        differing: vec![CAPS],
    };
    let w = KeyPosition(14);
    let deeper = KeyWrite::NotConfirmed {
        requested: KeyRequest::Depth(w, DepthChange::To(PressDepth(80))),
        differing: vec![w],
    };
    let mut unread = fun60();
    unread.keys = None;
    let scenes: Vec<(&str, InputSnapshot, InputSub, f32)> = vec![
        ("input_buttons_stored", g502x(), InputSub::Keys, 1000.0),
        ("input_keys_older", older_copies(), InputSub::Keys, 1140.0),
        ("input_keys_layers", layers(), InputSub::Keys, 800.0),
        (
            "input_depth_failed",
            told(fun60(), deeper),
            InputSub::Depth,
            900.0,
        ),
        ("input_keys_iso", m1v5_iso(), InputSub::Keys, 930.0),
        ("input_keys_order", other_places(), InputSub::Keys, 930.0),
        ("input_keys", fun60(), InputSub::Keys, 850.0),
        (
            "input_keys_wait",
            told(fun60(), pending),
            InputSub::Keys,
            890.0,
        ),
        (
            "input_keys_failed",
            told(fun60(), failed),
            InputSub::Keys,
            890.0,
        ),
        (
            "input_keys_unplugged",
            away(fun60(), InputState::Unplugged),
            InputSub::Keys,
            910.0,
        ),
        ("input_keys_fixed", m1v5(), InputSub::Keys, 780.0),
        ("input_keys_reading", unread, InputSub::Keys, 780.0),
        ("input_buttons", mouse_with_keys(), InputSub::Keys, 1180.0),
        ("input_depth", fun60(), InputSub::Depth, 860.0),
        (
            "input_depth_read",
            depths_only_read(),
            InputSub::Depth,
            860.0,
        ),
    ];
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, sub, height) in &scenes {
            let (mut rig, _) = open_in(s, *sub, mode);
            rig.resize(1140.0, *height, 1.0);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
        // The page of the keyboard with the rows that lead to them.
        let mut rig = page_in(&Fake::with(vec![fun60()]), mode);
        rig.snapshot(&format!("input_keyboard_keys_{theme}"));
        results.extend(rig.take_snapshot_results());
        let (mut rig, _) = keys_of_in(mode);
        rig.click("Put every original back\u{2026}");
        rig.snapshot(&format!("input_keys_reset_{theme}"));
        results.extend(rig.take_snapshot_results());
        for (name, s) in [("keys", fun60()), ("buttons", mouse_with_keys())] {
            let (mut rig, _) = open_in(&s, InputSub::Keys, mode);
            rig.resize(760.0, 1250.0, 1.0);
            rig.snapshot(&format!("input_{name}_narrow_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn rapid_trigger_and_its_distances_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, height) in [
            ("rapid", with_distances(), 1060.0),
            ("zero", no_distances(), 900.0),
        ] {
            let (mut rig, _) = open_in(&s, InputSub::Depth, mode);
            rig.resize(1140.0, height, 1.0);
            rig.snapshot(&format!("input_depth_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

// design/mock/review/in-depth-several*.png.
#[cfg(feature = "snapshots")]
#[test]
fn several_keys_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let some = {
        let requested = KeyRequest::Depths(set(WASD), DepthChange::To(PressDepth(80)));
        let differing = vec![KeyPosition(21)];
        let mut s = told(
            all_with(50),
            KeyWrite::NotConfirmed {
                requested,
                differing,
            },
        );
        for depth in &mut s.keys.as_mut().unwrap().depths {
            if [14, 9, 15].map(KeyPosition).contains(&depth.position) {
                depth.press = PressDepth(80);
            }
        }
        s
    };
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, s, clicks, height) in [
            ("wasd", all_with(50), &["W A S D"][..], 1120.0),
            (
                "own",
                all_with(50),
                &["W A S D", "E, 2.0 millimetres"],
                1000.0,
            ),
            ("all", all_with(0), &["All keys"], 1000.0),
            ("some", some.clone(), &["W A S D"], 1160.0),
        ] {
            let (mut rig, _) = open_in(&s, InputSub::Depth, mode);
            for click in clicks {
                rig.click(click);
            }
            rig.resize(1140.0, height, 1.0);
            rig.snapshot(&format!("input_depth_several_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

#[cfg(feature = "snapshots")]
fn keys_of_in(mode: ThemeMode) -> (Rig, Fake) {
    let (mut rig, fake) = open_in(&fun60(), InputSub::Keys, mode);
    rig.resize(1140.0, 850.0, 1.0);
    (rig, fake)
}

const OF_FN: &str = "Layer 2 is what the keys do while the Fn key is held.";

#[test]
fn what_the_keys_do_while_fn_is_held_has_the_same_keys() {
    let (mut rig, fake) = keys_of(&with_fn_layer());
    shows("first", &rig, &["Layer 1", "Layer 2", OF_FN, "1 changed"]);
    hides("first", &rig, &["D: Volume down, changed"]);
    let minus = rig.count("Minus");
    rig.click("Layer 2");
    rig.advance_ms(100);
    let second = [
        "Does now: Volume down",
        "The original: nothing.",
        "As far as we know, nobody has tried to change layer 2 of this model yet.",
    ];
    for text in second {
        let there = painted(&rig).iter().any(|t| t.contains(text));
        assert!(there, "{text}");
    }
    // The keys have the same names as in the first layer.
    assert_eq!((rig.count("Minus"), minus), (1, 1));
    let back = ["Put the original back", "Put every original back\u{2026}"];
    assert!(back.iter().all(|b| !rig.disabled(b)));
    rig.click("Media");
    rig.click("D: Mute");
    let mute = KeyChange::Media(MediaKey::Mute);
    let d = with_fn_layer().keys.unwrap().changed[0].position;
    assert_eq!(fake.key_sets(), [KeyRequest::One(d, mute)]);
}

#[cfg(feature = "snapshots")]
#[test]
fn the_layer_of_the_fn_key_matches_its_snapshot() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let (mut rig, _) = open_in(&with_fn_layer(), InputSub::Keys, mode);
        rig.resize(1140.0, 960.0, 1.0);
        rig.click("Layer 2");
        rig.advance_ms(300);
        rig.snapshot(&format!("input_keys_fn_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

/// The FUN60 Ultra with all that a key of a newer board can do; Caps Lock does this.
fn fun60_more(caps: KeyAction) -> InputSnapshot {
    let mut s = fun60();
    let keys = s.keys.as_mut().unwrap();
    keys.more = MoreKeys {
        mouse: true,
        held: 2,
        not_tried: true,
        layers: None,
        profiles: None,
        half: [None; 2],
        keys_for: dc_api::input_devices::KeysFor::Windows,
        no_keys_in_copy: false,
        unfinished: dc_api::input_devices::KeySet::default(),
    };
    if let Reading::Value { value, .. } = &mut keys.map {
        let mut all = value.keys.iter_mut();
        all.find(|k| k.position == CAPS).unwrap().action = caps;
    }
    s
}

const CAPS: KeyPosition = KeyPosition(3);
const CTRL_SHIFT_ESC: u8 = 3;

fn stroke(held: u8, usage: u8) -> KeyStroke {
    KeyStroke::new(held, usage).unwrap()
}

// `in-several`, `in-several-ready`: nothing goes out before "Use it", and what the key will type is said first.
#[test]
fn several_keys_are_put_together_and_sent_once() {
    let (mut rig, fake) = keys_of(&fun60_more(KeyAction::Key(stroke(0, 0x39))));
    rig.click("Several keys");
    let nothing = "Choose what is held, and one more key.";
    shows("nothing", &rig, &["Held", "Together with", nothing]);
    rig.click("Use it");
    rig.click("Caps Lock, together: Ctrl");
    rig.click("Caps Lock, together: Shift");
    shows("two held", &rig, &[nothing]);
    // There is room for no third one.
    rig.click("Caps Lock, together: Alt");
    rig.click_last("Special keys");
    rig.click("Caps Lock, together: Escape");
    shows(
        "ready",
        &rig,
        &["The key will type Left Ctrl + Left Shift + Escape."],
    );
    assert_eq!(fake.key_sets(), []);
    rig.click("Use it");
    let wanted = KeyChange::Key(stroke(CTRL_SHIFT_ESC, 0x29));
    assert_eq!(fake.key_sets(), [KeyRequest::One(CAPS, wanted)]);
}

// The maker's program can hold keys of the right side, too, which have no chip here: nobody could take one out.
#[test]
fn a_held_key_of_the_right_side_is_not_in_the_draft() {
    let right_ctrl = 0x10;
    let (mut rig, fake) = keys_of(&fun60_more(KeyAction::Key(stroke(right_ctrl, A))));
    shows("now", &rig, &["Does now: Right Ctrl + A"]);
    rig.click("Several keys");
    shows("start", &rig, &["Choose what is held, and one more key."]);
    rig.click("Caps Lock, together: Shift");
    shows("ready", &rig, &["The key will type Left Shift + A."]);
    rig.click("Use it");
    let wanted = KeyChange::Key(stroke(0x02, A));
    assert_eq!(fake.key_sets(), [KeyRequest::One(CAPS, wanted)]);
}

// `in-several-set`: it opens where the key is, and the cap says the last key.
#[test]
fn a_key_with_several_is_shown_as_it_is() {
    let does = KeyAction::Key(stroke(CTRL_SHIFT_ESC, 0x29));
    let (mut rig, fake) = keys_of(&fun60_more(does));
    let texts = [
        "Does now: Left Ctrl + Left Shift + Escape",
        "Left Ctrl + Left Shift + Escape: in use.",
        "+Esc",
    ];
    shows("in use", &rig, &texts);
    rig.click("Use it");
    assert_eq!(fake.key_sets(), []);
    let nobody =
        "nobody has tried several keys at once or a mouse button on a key of this model yet";
    assert!(painted(&rig).iter().any(|t| t.contains(nobody)));
}

// `in-several-mouse`, and a keyboard that has none of it.
#[test]
fn a_key_clicks_only_where_the_keyboard_can() {
    let middle = KeyAction::Mouse(MouseButton::Middle);
    let (mut rig, fake) = keys_of(&fun60_more(middle));
    shows("middle", &rig, &["Does now: Middle click", "Middle"]);
    rig.click("Caps Lock: Scroll down");
    let wheel = KeyChange::Mouse(MouseButton::WheelDown);
    assert_eq!(fake.key_sets(), [KeyRequest::One(CAPS, wheel)]);
    let (rig, _) = keys_of(&fun60());
    hides("without", &rig, &["Mouse", "Several keys"]);
}

#[cfg(feature = "snapshots")]
#[test]
fn keys_put_together_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let does = KeyAction::Key(stroke(CTRL_SHIFT_ESC, 0x29));
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let (mut rig, _) = open_in(&fun60_more(does), InputSub::Keys, mode);
        rig.advance_ms(300);
        rig.snapshot(&format!("input_keys_several_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

// `ks-…`: what goes to the computer at once is said before it is chosen.
#[test]
fn the_choice_that_sends_the_computer_to_sleep_says_so() {
    let mut s = fun60();
    let all = [ComputerKey::Calculator, ComputerKey::Sleep];
    s.keys.as_mut().unwrap().functions = all.map(MouseFunction::Computer).to_vec();
    let line = "\u{201c}Computer sleeps\u{201d}: the computer goes to sleep at once.";
    let (mut rig, _) = keys_of(&s);
    rig.click("Computer");
    shows("sleep", &rig, &["Computer sleeps", "Calculator", line]);
    s.keys.as_mut().unwrap().functions.pop();
    let (mut rig, _) = keys_of(&s);
    rig.click("Computer");
    hides("without", &rig, &[line]);
}

const KEY_A: KeyPosition = KeyPosition(0);
const A: u8 = 4;

fn layer_change(key: LayerKey) -> KeyChange {
    KeyChange::Function(MouseFunction::Layers(key))
}

/// Whether one of the texts has this in it.
fn says(rig: &Rig, part: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(part))
}

/// The chips of the chosen key that cannot be used.
fn off<'a>(rig: &Rig, of: &str, names: &[&'a str]) -> Vec<&'a str> {
    let off = names.iter().filter(|n| rig.disabled(&format!("{of}: {n}")));
    off.copied().collect()
}

// `in-layer`, `in-layer-wait`.
#[test]
fn a_key_can_lead_to_another_layer() {
    let (mut rig, fake) = keys_of(&four_layers(&[]));
    rig.click("Layers");
    let texts = [
        "Another layer while it is held",
        "Meanwhile the other keys do what they have on that layer. Let go, and all is as before.",
        "A layer on and off",
    ];
    shows("nothing chosen", &rig, &texts);
    // On the first layer there is none below.
    hides("nothing chosen", &rig, &["Same as the layer below"]);
    let nobody = "nobody has tried layer keys or tap and hold on this model yet";
    assert!(says(&rig, nobody));
    rig.click("Row 1, column 1: A: Layer 2 while held");
    let held = KeyRequest::One(KEY_A, layer_change(LayerKey::Held(1)));
    assert_eq!(fake.key_sets(), [held]);
}

#[test]
fn a_keyboard_without_layer_keys_has_none_of_it() {
    let mut s = four_layers(&[]);
    s.keys.as_mut().unwrap().more = MoreKeys::default();
    let (rig, _) = keys_of(&s);
    hides("without", &rig, &["Layers", "Tap and hold"]);
}

// `in-layer-taken`: held, only the layer itself must be free; on and off, all of them.
#[test]
fn a_layer_without_a_way_back_is_not_offered() {
    let own = KeyAction::Off;
    let s = four_layers(&[(2, 'A', own), (3, 'A', own)]);
    let (mut rig, fake) = keys_of(&s);
    rig.click("Layers");
    let busy = "On layers 2 and 3 this key does something of its own, so it could not bring you back from there. Choose \u{201c}Same as the \
                layer below\u{201d} for it on layers 2 and 3 first.";
    shows("taken", &rig, &[busy]);
    let held = [
        "Layer 2 while held",
        "Layer 3 while held",
        "Layer 4 while held",
    ];
    let of = "Row 1, column 1: A";
    assert_eq!(off(&rig, of, &held), held[..2]);
    let on_off = [
        "Layer 2 on and off",
        "Layer 3 on and off",
        "Layer 4 on and off",
    ];
    assert_eq!(off(&rig, of, &on_off), on_off);
    rig.click(&format!("{of}: {}", held[0]));
    assert_eq!(fake.key_sets(), []);
    rig.click("Tap and hold");
    shows("taken", &rig, &[busy]);
    let tap = [
        "A, Layer 2 when held",
        "A, Layer 3 when held",
        "A, Layer 4 when held",
    ];
    assert_eq!(off(&rig, of, &tap), tap[..2]);
    assert_eq!(off(&rig, of, &["A, Left Ctrl when held"]), [""; 0]);
}

// `in-layer-on`, `in-layer-way-back`.
#[test]
fn a_layer_that_is_switched_on_keeps_its_way_back() {
    let on = layer_action(LayerKey::OnOff(1));
    let mut s = four_layers(&[(1, 'A', on)]);
    let before = KeyBinding {
        position: KEY_A,
        action: KeyAction::Key(stroke(0, A)),
    };
    s.keys.as_mut().unwrap().changed = vec![before];
    let (mut rig, _) = keys_of(&s);
    let texts = [
        "Does now: Layer 2 on and off",
        "The original is A.",
        "L2 on",
    ];
    shows("in use", &rig, &texts);
    assert!(says(
        &rig,
        "Turn layer 2 off before you change this key. Device Center can't see"
    ));
    // It was given that here: nothing is lost with it.
    assert!(!says(&rig, "This key leads to"));
    for layer in ["Layer 2", "Layer 4"] {
        rig.click(layer);
        rig.advance_ms(100);
        let stays = [
            "Does now: the same as the layer below",
            "It can't be changed here: on layer 1 this key leads to layer 2. It must be the same as there, so that there is always a way back.",
        ];
        shows(layer, &rig, &stays);
        hides(layer, &rig, &["Letters, digits", "Put the original back"]);
        // Another key can.
        rig.click("Row 1, column 2: B: Same as the layer below");
        rig.advance_ms(100);
        shows(layer, &rig, &["Letters, digits"]);
        rig.click("Row 1, column 1: A: Same as the layer below, can't be changed");
        rig.advance_ms(100);
    }
}

// `in-layer-above`.
#[test]
fn a_key_of_an_upper_layer_is_the_same_as_below_or_leads_higher() {
    let (mut rig, fake) = keys_of(&four_layers(&[(2, 'A', KeyAction::Off)]));
    rig.click("Layer 2");
    rig.advance_ms(100);
    rig.click("Layers");
    let only = "Only a key of layer 1 can do this: from there the same key always brings you back.";
    shows(
        "above",
        &rig,
        &["This layer changes nothing for this key.", only],
    );
    hides("above", &rig, &["Row 1, column 1: A: Layer 2 while held"]);
    rig.click("Row 1, column 1: A: Layer 4 while held");
    let above = KeyPosition(26);
    let wanted = KeyRequest::One(above, layer_change(LayerKey::Held(3)));
    assert_eq!(fake.key_sets(), [wanted]);
}

// `in-layer-fn`: it can be changed, and the page says what is lost.
#[test]
fn a_key_that_led_to_a_layer_before_says_what_a_change_costs() {
    let cost = "If no other key does, you can't get there after a change. \u{201c}Put the original back\u{201d} brings it again.";
    let led = [
        (
            layer_action(LayerKey::Held(1)),
            "This key leads to layer 2.",
        ),
        (
            KeyAction::Other(OtherAction::Layer),
            "This key leads to another layer.",
        ),
    ];
    for (does, leads) in led {
        // It does something of its own there: that was so before, and is no reason to close it.
        let (mut rig, fake) = keys_of(&four_layers(&[(1, 'A', does), (2, 'A', KeyAction::Off)]));
        shows("before", &rig, &["Letters, digits"]);
        assert!(says(&rig, &format!("{leads} {cost}")));
        rig.click("Letters, digits");
        rig.click("Row 1, column 1: A: B");
        assert_eq!(fake.key_sets(), [KeyRequest::One(KEY_A, key(5))]);
    }
    let mut s = four_layers(&[(2, 'A', KeyAction::Off)]);
    let action = layer_action(LayerKey::Held(1));
    s.keys.as_mut().unwrap().changed = vec![KeyBinding {
        position: KEY_A,
        action,
    }];
    s.keys.as_mut().unwrap().has_backup = true;
    let (mut rig, fake) = keys_of(&s);
    assert!(!says(&rig, cost));
    rig.click("Put the original back");
    let back = KeyRequest::One(KEY_A, KeyChange::Original);
    assert_eq!(fake.key_sets(), [back]);
}

// `in-hold`, `in-hold-on`, `in-hold-none`.
#[test]
fn a_key_can_be_something_else_while_it_is_held() {
    let (mut rig, fake) = keys_of(&four_layers(&[]));
    rig.click("Tap and hold");
    let goes_on =
        "It goes on typing A. To type something else, choose that key first and come back here.";
    shows("nothing yet", &rig, &["Tapped", goes_on, "Held, it is"]);
    rig.click("Row 1, column 1: A: A, Left Ctrl when held");
    let ctrl = LayerKey::TapOrHold { tap: A, held: 1 };
    let wanted = KeyRequest::One(KEY_A, layer_change(ctrl));
    assert_eq!(fake.key_sets(), [wanted]);

    let (rig, _) = keys_of(&four_layers(&[(1, 'A', layer_action(ctrl))]));
    let held = ["Does now: A, Left Ctrl when held", "A Ctrl", goes_on];
    shows("in use", &rig, &held);
    // Another thing for holding, with the same tap.
    let (mut rig, fake) = keys_of(&four_layers(&[(1, 'A', layer_action(ctrl))]));
    rig.click("Row 1, column 1: A: A, Layer 3 when held");
    let layer = LayerKey::TapOrLayer { tap: A, layer: 2 };
    let wanted = KeyRequest::One(KEY_A, layer_change(layer));
    assert_eq!(fake.key_sets(), [wanted]);

    let mute = KeyAction::Media(MediaKey::Mute);
    let (mut rig, _) = keys_of(&four_layers(&[(1, 'A', mute)]));
    rig.click("Tap and hold");
    shows("types nothing", &rig, &["Choose a key for tapping first"]);
    hides("types nothing", &rig, &["Held, it is"]);
}

#[cfg(feature = "snapshots")]
#[test]
fn layer_keys_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    let scenes = [
        ("layers", "Layers", vec![(3, 'A', KeyAction::Off)]),
        (
            "layer_led",
            "Layers",
            vec![(1, 'A', layer_action(LayerKey::OnOff(1)))],
        ),
        (
            "hold",
            "Tap and hold",
            vec![(
                1,
                'A',
                layer_action(LayerKey::TapOrHold { tap: A, held: 1 }),
            )],
        ),
    ];
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        for (name, kind, own) in &scenes {
            let (mut rig, _) = open_in(&four_layers(own), InputSub::Keys, mode);
            rig.click(kind);
            rig.advance_ms(300);
            rig.snapshot(&format!("input_keys_via_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

/// An MCHOSE magnetic keyboard, made up like the others, that goes through three profiles, with Caps Lock changed.
fn mchose_profiles() -> InputSnapshot {
    let mut s = fun60_more(KeyAction::Off);
    s.peripheral.name = Some("MCHOSE Ace 68 Air III".to_owned());
    s.keys.as_mut().unwrap().more.profiles = Some(dc_api::input_devices::KeyProfiles {
        in_use: 1,
        count: 3,
        not_tried: false,
    });
    s
}

#[test]
fn another_profile_of_a_keyboard_is_asked_for_from_the_keys_page() {
    let (mut rig, fake) = open_in(&mchose_profiles(), InputSub::Keys, ThemeMode::Dark);
    shows("profiles", &rig, &["Profile 1", "Profile 2", "Profile 3"]);
    // The one in use asks for nothing.
    rig.click("Profile 2");
    assert_eq!(fake.key_sets(), []);
    rig.click("Profile 3");
    assert_eq!(fake.key_sets(), [KeyRequest::Profile(2)]);
}

#[cfg(feature = "snapshots")]
#[test]
fn the_profiles_of_a_keyboard_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (mode, theme) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let (mut rig, _) = open_in(&mchose_profiles(), InputSub::Keys, mode);
        rig.snapshot(&format!("input_keys_profile_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

#[test]
fn a_change_that_was_not_confirmed_names_the_key_and_a_copy_without_keys_can_be_made_again() {
    let mut s = mchose_profiles();
    let keys = s.keys.as_mut().unwrap();
    (keys.more.unfinished, keys.more.no_keys_in_copy) = (KeySet::of([CAPS]).unwrap(), true);
    let (mut rig, fake) = open_in(&s, InputSub::Keys, ThemeMode::Dark);
    assert!(says(&rig, "A change of Caps Lock was not confirmed"));
    rig.click("Make a new copy");
    assert_eq!(fake.0.lock().unwrap().copies, [KeyCopyChoice::New]);
}

/// Mock `in-buttons-unstored`: the change is done, so it is a notice with no "Try again".
#[test]
fn a_change_that_was_not_stored_is_said_and_not_asked_again() {
    let requested = KeyRequest::One(CAPS, key(0x29));
    let (rig, _) = keys_of(&told(fun60(), KeyWrite::NotStored { requested }));
    shows("unstored", &rig, &[dc_api::input_devices::NOT_STORED]);
    hides("unstored", &rig, &["Try again"]);
}
