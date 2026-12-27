//! The pages of the macros that a mouse stores.
//!
//! derived-doc: the texts are the mock's (design/mock/macros.js). What is in the mouse is made up. The service is a fake one
//! that keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    InputMacros, InputSnapshot, InputState, KeyAction, KeyPosition, KeyRequest, KeyStroke,
    KeyWrite, Macro, MacroEnd, MacroId, MacroPlay, MacroPress, MacroStage, MacroStep, MacroThere,
    MacroUse, NO_MACRO_MEMORY, OtherAction, StoredMacro,
};
use dc_api::{ApiError, WriteOutcome};
use dc_app::route::{InputSub, Route};
use dc_core::Reading;
use egui::{Key, Modifiers};
use rig::inputs::*;
use rig::{Rig, ThemeMode};

const THUMB: KeyPosition = KeyPosition(0x0F);
const CTRL: u8 = 1;
const ALT: u8 = 4;

fn id(n: u8) -> MacroId {
    MacroId::try_from(format!("{n:016x}")).unwrap()
}

fn step(modifiers: u8, usage: u8, wait_ms: u16) -> MacroStep {
    MacroStep {
        press: MacroPress::Key(KeyStroke::new(modifiers, usage).unwrap()),
        wait_ms,
    }
}

fn copy_and_paste() -> Macro {
    let steps = vec![
        step(CTRL, 0x06, 50),
        step(ALT, 0x2B, 200),
        step(CTRL, 0x19, 50),
    ];
    Macro::new(steps, MacroPlay::Times(2)).unwrap()
}

fn stored(n: u8, name: &str, made_of: Macro, there: MacroThere, on: &[KeyPosition]) -> StoredMacro {
    let of = |position: &KeyPosition| MacroUse {
        profile: 1,
        position: *position,
    };
    StoredMacro {
        id: id(n),
        name: name.to_owned(),
        made_of,
        there,
        on: on.iter().map(of).collect(),
        can_delete: on.is_empty() && there == MacroThere::Whole,
        can_hide: false,
        stays: None,
    }
}

/// The two of the mock: one is on the thumb button.
fn two() -> Vec<StoredMacro> {
    let rapid = Macro::new(vec![step(0, 0x19, 50)], MacroPlay::WhileHeld).unwrap();
    vec![
        stored(
            1,
            "Copy and paste",
            copy_and_paste(),
            MacroThere::Whole,
            &[THUMB],
        ),
        stored(2, "Rapid fire V", rapid, MacroThere::Whole, &[]),
    ]
}

fn half() -> StoredMacro {
    let made_of = Macro::new(vec![step(0, 4, 50)], MacroPlay::Times(1)).unwrap();
    StoredMacro {
        stays: Some(
            "the mouse was unplugged since, and Device Center can't tell it from another mouse of this model",
        ),
        ..stored(3, "Sign-off", made_of, MacroThere::Part, &[])
    }
}

/// The Basilisk V3 Pro with these macros.
fn with(macros: InputMacros) -> InputSnapshot {
    let mut s = mouse_with_keys();
    s.stores_macros = true;
    let on = macros.stored.iter().any(|m| !m.on.is_empty());
    s.macros = Some(read(macros));
    let keys = s.keys.as_mut().unwrap();
    keys.changed.clear();
    if on {
        let map = match &mut keys.map {
            Reading::Value { value, .. } => Some(value),
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        };
        for key in map.unwrap().keys.iter_mut().filter(|k| k.position == THUMB) {
            keys.changed.push(*key);
            key.action = KeyAction::Other(OtherAction::Macro);
        }
        keys.has_backup = true;
    }
    s
}

fn list() -> InputSnapshot {
    with(InputMacros::made_up((97, 100), 1, two()))
}

fn free() -> InputSnapshot {
    with(InputMacros::made_up((100, 100), 0, Vec::new()))
}

fn open_in(s: &InputSnapshot, sub: InputSub, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    {
        let mut state = fake.0.lock().unwrap();
        state.key_read_ends = Some(Ok(()));
        state.macro_read_ends = s.macros.is_some().then_some(Ok(()));
    }
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1300.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, sub));
    rig.advance_ms(100);
    rig.advance_ms(100);
    (rig, fake)
}

fn open(s: &InputSnapshot, sub: InputSub) -> (Rig, Fake) {
    open_in(s, sub, ThemeMode::Dark)
}

/// The page of a new macro for the thumb button, begun there.
fn new_in(s: &InputSnapshot, theme: ThemeMode) -> (Rig, Fake) {
    let (mut rig, fake) = open_in(s, InputSub::Keys, theme);
    rig.click("Thumb button, in the drawing");
    if !rig
        .painted_texts()
        .iter()
        .any(|t| t.0 == "New macro\u{2026}")
    {
        rig.click("Macros");
    }
    rig.click("Thumb button: New macro\u{2026}");
    rig.advance_ms(100);
    (rig, fake)
}

/// The keys come at one time: how fast this computer is does not count.
fn record(rig: &mut Rig, keys: &[(Key, Modifiers)]) {
    let hub = &mut rig.core_mut().input_devices;
    hub.hear_keys_at(std::time::Instant::now());
    rig.click("Record");
    for (k, modifiers) in keys {
        rig.press_keys(*modifiers, *k);
    }
    rig.click("Stop recording");
}

fn asked(fake: &Fake) -> Vec<AskedMacro> {
    fake.0.lock().unwrap().macro_asks.clone()
}

fn ends(fake: &Fake, rig: &mut Rig, end: Result<MacroEnd, ApiError>) {
    fake.0.lock().unwrap().macro_ends = Some(end);
    rig.advance_ms(100);
    rig.advance_ms(100);
    fake.0.lock().unwrap().macro_ends = None;
}

fn says(rig: &Rig, what: &str) -> bool {
    painted(rig).iter().any(|t| t.contains(what))
}

fn publish(fake: &Fake, rig: &mut Rig, s: InputSnapshot) {
    fake.0.lock().unwrap().list = vec![s];
    rig.advance_ms(100);
}

#[test]
fn the_row_is_there_for_a_mouse_whose_macros_are_known() {
    const ROW: &str = "Keys that the mouse presses by itself, without Device Center";
    let mut s = list();
    let (mut rig, fake) = page(s.clone());
    shows(
        "row",
        &rig,
        &[&format!("{ROW} \u{b7} 2 stored by Device Center")],
    );
    // The page of the device does not ask for them.
    assert_eq!(fake.0.lock().unwrap().macro_reads, 0);
    rig.click("Macros");
    assert_eq!(rig.route(), Route::Input(s.peripheral.id, InputSub::Macros));
    s.macros = None;
    shows("not read", &page(s.clone()).0, &[ROW]);
    s.macros = Some(Reading::Unsupported {
        reason: NO_MACRO_MEMORY.to_owned(),
    });
    let none = format!("{ROW} \u{b7} This mouse has no memory for them");
    shows("none", &page(s.clone()).0, &[&none]);
    s.stores_macros = false;
    hides("not known", &page(s).0, &["Macros"]);
}

#[test]
fn the_list_says_what_is_in_the_mouse_and_how_much_room_is_left() {
    let (mut rig, _) = open(&list(), InputSub::Macros);
    shows(
        "list",
        &rig,
        &[
            "Macros",
            "A macro is stored in the mouse. It works without Device Center, also on another computer.",
            "Presses 3 keys, 2 times \u{b7} Thumb button",
            "Presses 1 key, again while the button is held \u{b7} No button has it",
            "Macros from other programs",
            "Device Center does not show, change or delete them.",
            "97 of 100 places free",
            "A place is free again when no button uses its macro and you delete it.",
            "Stored in the mouse. Some games forbid macros.",
        ],
    );
    rig.click("Copy and paste");
    shows(
        "one",
        &rig,
        &["Then waits 0.2 s", "2 times", "Thumb button"],
    );
    rig.click("Back to Macros");
    assert!(matches!(rig.route(), Route::Input(_, InputSub::Macros)));
}

#[test]
fn a_mouse_without_room_says_why() {
    let full = with(InputMacros::made_up((0, 100), 98, two()));
    let taken = "The mouse takes no more macros. A place is free again when no button uses its macro and you delete it.";
    shows(
        "full",
        &open(&full, InputSub::Macros).0,
        &["None free", taken],
    );
    // It answers that nothing is there and that nothing is free: which places are, it does not tell.
    let untold = with(InputMacros::made_up((0, 4), 0, Vec::new()));
    let why = "This mouse does not tell which places are free, so nothing is stored.";
    shows(
        "untold",
        &open(&untold, InputSub::Macros).0,
        &["None free", why],
    );
    let (mut rig, _) = open(&untold, InputSub::Keys);
    rig.click("Thumb button, in the drawing");
    rig.click("Macros");
    assert!(rig.disabled("Thumb button: New macro\u{2026}"));
}

#[test]
fn macros_that_are_not_known_are_never_shown_as_none() {
    let mut s = list();
    s.macros = None;
    let (rig, fake) = open(&s, InputSub::Macros);
    shows(
        "reading",
        &rig,
        &["Asking the mouse for its macros\u{2026}"],
    );
    hides("reading", &rig, &["Room"]);
    assert_eq!(fake.0.lock().unwrap().macro_reads, 1);
    s.macros = Some(Reading::Error(dc_core::ReadError::NoReply));
    let (mut rig, fake) = open(&s, InputSub::Macros);
    assert!(says(&rig, "The macros of this mouse could not be read."));
    rig.click("Try again");
    rig.advance_ms(100);
    assert_eq!(fake.0.lock().unwrap().macro_reads, 2);
    s.macros = Some(Reading::Unsupported {
        reason: NO_MACRO_MEMORY.to_owned(),
    });
    let (rig, _) = open(&s, InputSub::Macros);
    assert!(says(&rig, "This mouse has no memory for macros."));
    hides("none", &rig, &["Try again", "Room"]);
}

#[test]
fn old_macros_say_from_when_they_are_and_cannot_be_changed() {
    let s = away(list(), InputState::Unplugged);
    let (rig, _) = open(&s, InputSub::Macro(id(2)));
    assert!(says(
        &rig,
        "Changes are off until the receiver is plugged in."
    ));
    assert!(rig.disabled("Delete\u{2026}"));
}

#[test]
fn a_new_macro_is_recorded_stored_and_given_to_its_button() {
    let (mut rig, fake) = new_in(&free(), ThemeMode::Dark);
    assert!(rig.disabled("Store in the mouse"));
    shows(
        "none",
        &rig,
        &["Record the keys", "100 places free", "Thumb button"],
    );
    assert!(says(&rig, "do not put a password in it"));
    assert!(says(
        &rig,
        "nobody has tried to store a macro on this model yet"
    ));
    // Nothing is heard before the click.
    rig.press_keys(Modifiers::NONE, Key::B);
    assert!(!says(&rig, "Record them again"));
    record(
        &mut rig,
        &[
            (Key::A, Modifiers::NONE),
            (Key::Tab, Modifiers::NONE),
            (Key::Escape, Modifiers::NONE),
        ],
    );
    shows("keys", &rig, &["A", "Tab", "Escape", "Record them again"]);
    rig.click("Remove: Tab");
    rig.click("Wait after A: more");
    rig.click("How many times: more");
    rig.click("Store in the mouse");
    let steps = vec![step(0, 4, 100), step(0, 0x29, 50)];
    let made = Macro::new(steps, MacroPlay::Times(2)).unwrap();
    let sent = asked(&fake);
    assert_eq!(sent.len(), 1);
    let AskedMacro::Store(to, name, new) = &sent[0] else {
        panic!("not stored");
    };
    assert_eq!((*to, name.as_str()), (THUMB, "Macro 1"));
    assert_eq!(new.play(), made.play());
    // The first wait is the pause between the two keys, and one more step of it.
    assert_eq!(new.steps().len(), 2);
    assert!(new.steps()[0].wait_ms >= 100);
    assert_eq!(new.steps()[1], made.steps()[1]);

    // Each step of storing it is shown, and nothing else can be asked for.
    let mut s = free();
    let steps = [
        (
            MacroStage::Storing,
            "Step 1 of 3. Storing the macro\u{2026}",
        ),
        (
            MacroStage::ReadingBack,
            "Step 2 of 3. Reading it back\u{2026}",
        ),
        (
            MacroStage::Button,
            "Step 3 of 3. Waiting for the mouse to confirm the thumb button\u{2026}",
        ),
    ];
    for (stage, text) in steps {
        s.macro_stage = Some(stage);
        publish(&fake, &mut rig, s.clone());
        assert!(says(&rig, text), "{text}");
        hides(text, &rig, &["Store in the mouse"]);
    }
    fake.0.lock().unwrap().list = vec![list()];
    ends(&fake, &mut rig, Ok(MacroEnd::Done));
    // It goes on at the button, which has it now.
    assert!(matches!(rig.route(), Route::Input(_, InputSub::Keys)));
    shows(
        "on the button",
        &rig,
        &["Does now: the macro Copy and paste"],
    );
    assert_eq!(asked(&fake).len(), 1);
}

#[test]
fn what_the_mouse_did_not_keep_is_told_and_tried_at_most_three_times() {
    let (mut rig, fake) = new_in(&free(), ThemeMode::Dark);
    record(&mut rig, &[(Key::A, Modifiers::NONE)]);
    rig.click("Store in the mouse");
    for _ in 0..2 {
        ends(&fake, &mut rig, Ok(MacroEnd::NotKept));
        assert!(says(&rig, "The mouse did not keep the macro."));
        assert!(says(
            &rig,
            "may still take a place, and each new try takes another."
        ));
        assert!(says(&rig, "The thumb button is unchanged."));
        rig.click("Try again");
    }
    ends(&fake, &mut rig, Ok(MacroEnd::NotKept));
    assert!(says(&rig, "did not keep the macro three times in a row"));
    hides("three", &rig, &["Try again", "Store in the mouse"]);
    assert_eq!(asked(&fake).len(), 3);
    rig.click("Go to Macros");
    assert!(matches!(rig.route(), Route::Input(_, InputSub::Macros)));
}

#[test]
fn every_other_end_says_what_the_button_does() {
    let start = || {
        let (mut rig, fake) = new_in(&free(), ThemeMode::Dark);
        record(&mut rig, &[(Key::A, Modifiers::NONE)]);
        rig.click("Store in the mouse");
        (rig, fake)
    };
    let (mut rig, fake) = start();
    fake.0.lock().unwrap().list = vec![away(free(), InputState::Unplugged)];
    ends(&fake, &mut rig, Ok(MacroEnd::CutOff));
    assert!(says(
        &rig,
        "The mouse was unplugged or went away while the macro was stored."
    ));
    assert!(says(&rig, "The thumb button is unchanged."));
    hides("cut off", &rig, &["Try again"]);

    let (mut rig, fake) = start();
    ends(&fake, &mut rig, Ok(MacroEnd::ButtonNotConfirmed));
    assert!(says(
        &rig,
        "The macro is stored, but the button did not take it."
    ));
    rig.click("Open\u{2026}");
    assert!(matches!(rig.route(), Route::Input(_, InputSub::Keys)));

    let (mut rig, fake) = start();
    let reason = "what this key does could not be put back later";
    let why = ApiError::Refused { reason };
    ends(&fake, &mut rig, Ok(MacroEnd::ButtonRefused(why)));
    assert!(says(
        &rig,
        "The macro is stored, but the button was not changed."
    ));
    assert!(says(
        &rig,
        "What this key does could not be put back later. Macros shows the macro."
    ));
    hides("refused", &rig, &["Store in the mouse", "Try again"]);

    let (mut rig, fake) = start();
    let reason = "another program used the place of the macro meanwhile; try again";
    ends(&fake, &mut rig, Err(ApiError::Refused { reason }));
    assert!(says(&rig, "Nothing was stored."));
    assert!(says(&rig, "Another program used the place"));
    assert!(!rig.disabled("Store in the mouse"));
}

#[test]
fn back_leads_to_where_a_new_macro_was_begun() {
    let (mut rig, _) = new_in(&free(), ThemeMode::Dark);
    rig.click("Back to Buttons");
    assert!(matches!(rig.route(), Route::Input(_, InputSub::Keys)));
    let (mut rig, fake) = open(&list(), InputSub::Macro(id(1)));
    rig.click("Make a new one from it");
    shows("again", &rig, &["Alt", "Tab", "Macros"]);
    rig.click("Back to Macros");
    assert!(matches!(rig.route(), Route::Input(_, InputSub::Macros)));
    assert_eq!(asked(&fake), []);
}

#[test]
fn a_new_one_from_the_page_of_a_macro_needs_a_button() {
    let s = with(InputMacros::made_up((99, 100), 0, vec![half()]));
    let (mut rig, fake) = open(&s, InputSub::Macro(id(3)));
    assert!(says(&rig, "Only a part of it is in the mouse."));
    assert!(says(
        &rig,
        "The mouse was unplugged since, and Device Center can't tell it"
    ));
    hides("half", &rig, &["Delete\u{2026}", "What it does"]);
    rig.click("Store again\u{2026}");
    assert!(rig.disabled("Store in the mouse"));
    rig.click("Button: Back button");
    rig.click("Store in the mouse");
    let AskedMacro::Store(to, name, _) = asked(&fake).remove(0) else {
        panic!("not stored");
    };
    assert_eq!((to, name.as_str()), (KeyPosition(4), "Sign-off"));
}

#[test]
fn a_macro_that_does_not_fit_is_not_stored() {
    let (mut rig, _) = new_in(&free(), ThemeMode::Dark);
    record(&mut rig, &[(Key::A, Modifiers::NONE); 21]);
    shows("long", &rig, &["Too long for this mouse"]);
    assert!(rig.disabled("Store in the mouse"));
    record(&mut rig, &[(Key::A, Modifiers::CTRL)]);
    shows("mods", &rig, &["Ctrl, Shift, Alt and Win are not tried"]);
    assert!(!rig.disabled("Store in the mouse"));
}

#[test]
fn a_recording_ends_when_another_window_is_used() {
    let (mut rig, _) = new_in(&free(), ThemeMode::Dark);
    rig.click("Record");
    shows("recording", &rig, &["Stop recording"]);
    rig.window_focus(false);
    rig.advance_ms(20);
    hides("ended", &rig, &["Stop recording"]);
    rig.window_focus(true);
    rig.press_keys(Modifiers::NONE, Key::B);
    shows("nothing", &rig, &["Record the keys"]);
}

#[test]
fn deleting_asks_first_and_names_what_it_is_about() {
    let (mut rig, fake) = open(&list(), InputSub::Macro(id(2)));
    rig.click("Delete\u{2026}");
    shows(
        "dialog",
        &rig,
        &[
            "Delete Rapid fire V?",
            "The macro Rapid fire V",
            "It is gone from the mouse",
            "Every button, the other macros, profiles, settings",
        ],
    );
    rig.click("Cancel");
    assert_eq!(asked(&fake), []);
    rig.click("Delete\u{2026}");
    rig.click("Delete");
    assert_eq!(asked(&fake), [AskedMacro::Delete(id(2))]);
    assert!(says(&rig, "then deleting it\u{2026}"));
    let reason = "a button still plays this macro; put its original back first";
    ends(&fake, &mut rig, Err(ApiError::Refused { reason }));
    assert!(says(&rig, "Not deleted."));
    rig.click("Delete\u{2026}");
    rig.click("Delete");
    ends(&fake, &mut rig, Ok(MacroEnd::Done));
    // The list may still have it: what the mouse said last is older than this.
    assert!(matches!(rig.route(), Route::Input(_, InputSub::Macros)));
    assert!(says(&rig, "Rapid fire V is not in the mouse any more."));
    hides("gone", &rig, &["Rapid fire V"]);
}

#[test]
fn a_macro_in_use_has_no_delete_and_leads_to_its_button() {
    let (mut rig, _) = open(&list(), InputSub::Macro(id(1)));
    hides("in use", &rig, &["Delete\u{2026}"]);
    shows("in use", &rig, &["In the profile in use"]);
    rig.click("Thumb button");
    assert!(matches!(rig.route(), Route::Input(_, InputSub::Keys)));
    shows("button", &rig, &["Does now: the macro Copy and paste"]);
}

#[test]
fn a_button_is_given_a_macro_that_is_there() {
    let mut s = list();
    let (mut rig, fake) = open(&s, InputSub::Keys);
    rig.click("Back button, in the drawing");
    rig.click("Macros");
    shows(
        "kind",
        &rig,
        &[
            "Stored in the mouse, works without Device Center",
            "Copy and paste \u{b7} changed",
        ],
    );
    rig.click("Back button: the macro Rapid fire V");
    assert_eq!(asked(&fake), [AskedMacro::Give(KeyPosition(4), id(2))]);
    let waits = "Waiting for Razer Basilisk V3 Pro to confirm the macro Rapid fire V on the back button\u{2026}";
    shows("wait", &rig, &[waits]);
    assert!(rig.disabled("Back button: the macro Copy and paste"));
    s.keys.as_mut().unwrap().change = Some(KeyWrite::NotConfirmed {
        requested: KeyRequest::Macro(KeyPosition(4)),
        differing: vec![KeyPosition(4)],
    });
    fake.0.lock().unwrap().list = vec![s];
    ends(&fake, &mut rig, Ok(MacroEnd::ButtonNotConfirmed));
    let failed = "Razer Basilisk V3 Pro did not confirm the macro Rapid fire V on the back button. Still Back.";
    shows("failed", &rig, &[failed]);
    hides("failed", &rig, &["Try again"]);
}

#[test]
fn the_original_of_a_button_with_a_macro_goes_back_as_always() {
    let (mut rig, fake) = open(&list(), InputSub::Keys);
    rig.click("Thumb button: Copy and paste, changed");
    fake.0.lock().unwrap().set_ends = Some(Ok(WriteOutcome::Confirmed));
    rig.click("Put the original back");
    let original = dc_api::input_devices::KeyChange::Original;
    assert_eq!(fake.key_sets(), [KeyRequest::One(THUMB, original)]);
}

const UNCERTAIN: &str = "not everything in the memory of the mouse could be read, so nobody can tell which places are free";

/// The page `sub` of a mouse whose macros could not be read, for this reason.
fn open_uncertain(s: &InputSnapshot, sub: InputSub, theme: ThemeMode) -> (Rig, Fake) {
    let fake = Fake::with(vec![s.clone()]);
    {
        let mut state = fake.0.lock().unwrap();
        state.key_read_ends = Some(Ok(()));
        state.macro_read_ends = Some(Err(ApiError::Refused { reason: UNCERTAIN }));
    }
    let mut rig = home(&fake, theme);
    rig.resize(1140.0, 1300.0, 1.0);
    rig.go(Route::Input(s.peripheral.id, sub));
    for _ in 0..3 {
        rig.advance_ms(100);
    }
    (rig, fake)
}

fn stale(mut s: InputSnapshot) -> InputSnapshot {
    if let Some(Reading::Value { freshness, .. }) = &mut s.macros {
        *freshness = dc_core::Freshness::Stale { since: at("14:05") };
    }
    s
}

#[test]
fn what_is_uncertain_now_is_no_lack_of_memory() {
    let mut s = list();
    s.macros = Some(Reading::Error(dc_core::ReadError::NotReported));
    let (mut rig, fake) = open_uncertain(&s, InputSub::Macros, ThemeMode::Dark);
    assert!(says(&rig, "The macros of this mouse could not be read."));
    assert!(says(
        &rig,
        "Not everything in the memory of the mouse could be read"
    ));
    assert!(!says(&rig, "no memory for macros"));
    let reads = fake.0.lock().unwrap().macro_reads;
    rig.click("Try again");
    rig.advance_ms(100);
    assert_eq!(fake.0.lock().unwrap().macro_reads, reads + 1);
    // On the page of the buttons the kind stays.
    let (mut rig, _) = open_uncertain(&s, InputSub::Keys, ThemeMode::Dark);
    rig.click("Thumb button, in the drawing");
    rig.click("Macros");
    assert!(says(&rig, "The page Macros says why."));
    // What was read before stays, with its time.
    let (mut rig, fake) = open_uncertain(&stale(list()), InputSub::Macros, ThemeMode::Dark);
    assert!(says(&rig, "Copy and paste") && says(&rig, "Values from "));
    assert!(says(
        &rig,
        "Not everything in the memory of the mouse could be read"
    ));
    assert!(!says(&rig, "Asking the mouse"));
    let reads = fake.0.lock().unwrap().macro_reads;
    rig.click("Try again");
    rig.advance_ms(100);
    assert_eq!(fake.0.lock().unwrap().macro_reads, reads + 1);
}

fn gone(there: MacroThere) -> InputSnapshot {
    let mut all = two();
    if let Some(last) = all.last_mut() {
        (last.there, last.can_delete) = (there, false);
        last.can_hide = there != MacroThere::Unsure;
    }
    with(InputMacros::made_up((98, 100), 1, all))
}

#[test]
fn an_entry_whose_macro_is_not_there_can_be_hidden() {
    for (there, line) in [
        (MacroThere::Gone, "It is not in this mouse any more."),
        (MacroThere::Other, "Something else is in its place now."),
        (MacroThere::Damaged, "Its place in the mouse is damaged."),
    ] {
        let (mut rig, fake) = open(&gone(there), InputSub::Macros);
        assert!(says(&rig, line));
        rig.click("Rapid fire V");
        assert!(
            says(&rig, line)
                && says(
                    &rig,
                    "If the macro turns up in this mouse again, it is shown again."
                )
        );
        hides(
            "gone",
            &rig,
            &["Delete\u{2026}", "It can be over in a moment."],
        );
        hides(
            "gone",
            &rig,
            &["Stored in the mouse. Some games forbid macros."],
        );
        rig.click("Hide this entry");
        assert_eq!(asked(&fake), [AskedMacro::Hide(id(2))]);
        ends(&fake, &mut rig, Ok(MacroEnd::Done));
        assert!(matches!(rig.route(), Route::Input(_, InputSub::Macros)));
        assert!(says(&rig, "Entry hidden.") && !says(&rig, line));
    }
}

#[test]
fn what_could_not_be_read_now_is_read_again_and_not_hidden() {
    let (mut rig, fake) = open(&gone(MacroThere::Unsure), InputSub::Macro(id(2)));
    assert!(says(&rig, "It could not be read now."));
    hides("unsure", &rig, &["Hide this entry", "Delete\u{2026}"]);
    let reads = fake.0.lock().unwrap().macro_reads;
    rig.click("Try again");
    rig.advance_ms(100);
    assert_eq!(fake.0.lock().unwrap().macro_reads, reads + 1);
}

#[test]
fn a_mouse_is_called_full_only_when_it_is() {
    let mut macros = InputMacros::made_up((0, 100), 1, two());
    macros.unsure = Some(UNCERTAIN);
    let (mut rig, fake) = open(&with(macros), InputSub::Macros);
    shows("not known", &rig, &["Not known now"]);
    assert!(says(&rig, "Nothing can be stored now."));
    assert!(says(
        &rig,
        "Not everything in the memory of the mouse could be read"
    ));
    assert!(!says(&rig, "takes no more macros"));
    let reads = fake.0.lock().unwrap().macro_reads;
    rig.click("Try again");
    rig.advance_ms(100);
    assert_eq!(fake.0.lock().unwrap().macro_reads, reads + 1);
}

#[test]
fn an_original_that_is_not_known_is_not_offered() {
    let mut s = list();
    s.keys.as_mut().unwrap().no_original = vec![THUMB];
    let (mut rig, fake) = open(&s, InputSub::Keys);
    rig.click("Thumb button: Copy and paste, changed");
    assert!(says(&rig, "What it did before can't be put back."));
    assert!(rig.disabled("Put the original back"));
    // Everything else is possible.
    fake.0.lock().unwrap().set_ends = Some(Ok(WriteOutcome::Confirmed));
    rig.click("Nothing");
    rig.click("Thumb button: Does nothing");
    let off = dc_api::input_devices::KeyChange::Off;
    assert_eq!(fake.key_sets(), [KeyRequest::One(THUMB, off)]);
}

#[test]
fn the_page_of_a_new_macro_names_what_can_go_back() {
    let begun = |s: &InputSnapshot| {
        let (mut rig, _) = open(s, InputSub::Macro(id(1)));
        rig.click("Make a new one from it");
        rig
    };
    // It plays a macro now, and that is not what goes back.
    let rig = begun(&list());
    assert!(says(
        &rig,
        "Does now: the macro Copy and paste. You can put its original back at any time: "
    ));
    assert!(!says(&rig, "put that back"));
    let mut s = list();
    s.keys.as_mut().unwrap().no_original = vec![THUMB];
    let rig = begun(&s);
    assert!(says(&rig, "Does now: the macro Copy and paste."));
    assert!(!says(&rig, "at any time"));
    // The original is what it does now.
    assert!(says(
        &new_in(&free(), ThemeMode::Dark).0,
        "You can put that back at any time."
    ));
}

#[test]
fn a_macro_that_fails_after_its_page_was_left_is_told_behind_the_bell() {
    let refused = |reason| ApiError::Refused { reason };
    for (end, title, sub) in [
        (Ok(MacroEnd::CutOff), "was not stored", "It was cut off."),
        (
            Ok(MacroEnd::NotKept),
            "was not stored",
            "gave something else back",
        ),
        (Err(refused(UNCERTAIN)), "was not stored", "Not everything"),
        (
            Ok(MacroEnd::ButtonRefused(refused(UNCERTAIN))),
            "is stored in",
            "Not everything",
        ),
    ] {
        let (mut rig, fake) = new_in(&free(), ThemeMode::Dark);
        record(&mut rig, &[(Key::A, Modifiers::NONE)]);
        rig.click("Store in the mouse");
        rig.go(Route::Home);
        rig.advance_ms(100);
        assert_eq!(rig.core().notices(), []);
        ends(&fake, &mut rig, end);
        let told = rig.core().notices();
        let [one] = &told[..] else {
            panic!("one notice: {told:?}");
        };
        assert!(one.title.contains(title), "{}", one.title);
        assert!(format!("{:?}", one.sub).contains(sub), "{:?}", one.sub);
        assert!(matches!(
            one.target,
            Some(Route::Input(_, InputSub::Macros))
        ));
    }
    // The same of a delete.
    let (mut rig, fake) = open(&list(), InputSub::Macro(id(2)));
    rig.click("Delete\u{2026}");
    rig.click("Delete");
    rig.go(Route::Home);
    rig.advance_ms(100);
    ends(&fake, &mut rig, Err(refused(UNCERTAIN)));
    let told = rig.core().notices();
    let [one] = &told[..] else {
        panic!("one notice: {told:?}");
    };
    assert!(
        one.title.contains("Rapid fire V was not deleted"),
        "{}",
        one.title
    );
    // Seen on its page, or without a failure, there is nothing to tell.
    for (leaves, end) in [(false, MacroEnd::CutOff), (true, MacroEnd::Done)] {
        let (mut rig, fake) = new_in(&free(), ThemeMode::Dark);
        record(&mut rig, &[(Key::A, Modifiers::NONE)]);
        rig.click("Store in the mouse");
        if leaves {
            rig.go(Route::Home);
        }
        rig.advance_ms(100);
        ends(&fake, &mut rig, Ok(end));
        assert_eq!(rig.core().notices(), []);
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures() {
    let mut results = egui_kittest::SnapshotResults::new();
    let mut take = |rig: &mut Rig, name: &str, height: f32, theme: &str| {
        rig.resize(1140.0, height, 1.0);
        rig.snapshot(&format!("input_macros_{name}_{theme}"));
        results.extend(rig.take_snapshot_results());
    };
    let more = |mut all: Vec<StoredMacro>| {
        all.push(half());
        all
    };
    let made = |mode, held: bool| {
        let (mut rig, fake) = new_in(&free(), mode);
        record(
            &mut rig,
            &[
                (Key::B, Modifiers::CTRL),
                (Key::Tab, Modifiers::ALT),
                (Key::G, Modifiers::NONE),
            ],
        );
        if held {
            rig.click("While the button is held");
        }
        (rig, fake)
    };
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let mut rig = page_in(&Fake::with(vec![list()]), mode);
        take(&mut rig, "row", 1500.0, theme);
        for (name, s, sub) in [
            (
                "list",
                with(InputMacros::made_up((96, 100), 1, more(two()))),
                InputSub::Macros,
            ),
            ("none", free(), InputSub::Macros),
            (
                "full",
                with(InputMacros::made_up((0, 100), 98, two())),
                InputSub::Macros,
            ),
            ("one", list(), InputSub::Macro(id(1))),
            (
                "half",
                with(InputMacros::made_up((99, 100), 0, vec![half()])),
                InputSub::Macro(id(3)),
            ),
        ] {
            take(&mut open_in(&s, sub, mode).0, name, 800.0, theme);
        }
        let (mut rig, _) = open_in(&list(), InputSub::Macro(id(2)), mode);
        rig.click("Delete\u{2026}");
        take(&mut rig, "delete", 800.0, theme);
        take(&mut new_in(&free(), mode).0, "new_none", 800.0, theme);
        take(&mut made(mode, false).0, "new", 960.0, theme);
        take(&mut made(mode, true).0, "new_held", 960.0, theme);
        let (mut rig, _) = open_in(&list(), InputSub::Macro(id(1)), mode);
        rig.click("Make a new one from it");
        take(&mut rig, "again", 1060.0, theme);
        let (mut rig, _) = made(mode, false);
        rig.click("Record");
        rig.press_keys(Modifiers::NONE, Key::A);
        take(&mut rig, "record", 800.0, theme);
        let (mut rig, fake) = made(mode, false);
        rig.click("Store in the mouse");
        take(&mut rig, "store", 960.0, theme);
        ends(&fake, &mut rig, Ok(MacroEnd::NotKept));
        take(&mut rig, "not_kept", 1000.0, theme);
        let (mut rig, _) = open_in(&list(), InputSub::Keys, mode);
        rig.click("Thumb button: Copy and paste, changed");
        take(&mut rig, "button", 1180.0, theme);
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn pictures_of_what_is_not_there_or_not_known() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let one = |there| open_in(&gone(there), InputSub::Macro(id(2)), mode).0;
        let mut macros = InputMacros::made_up((0, 100), 1, two());
        macros.unsure = Some(UNCERTAIN);
        for (name, mut rig) in [
            ("gone", one(MacroThere::Gone)),
            ("unsure", one(MacroThere::Unsure)),
            ("damaged", one(MacroThere::Damaged)),
            (
                "room_unknown",
                open_in(&with(macros), InputSub::Macros, mode).0,
            ),
            (
                "uncertain",
                open_uncertain(&stale(list()), InputSub::Macros, mode).0,
            ),
        ] {
            rig.resize(1140.0, 900.0, 1.0);
            rig.snapshot(&format!("input_macros_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
