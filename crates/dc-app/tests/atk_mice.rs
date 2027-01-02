//! What the pages of ATK, VXE and VGN mice have beyond the others: a lift-off distance in tenths of a millimetre, the
//! colours of the DPI stages, a list of stages whose number stays, and what is said of the helper program on Linux.
//!
//! derived-doc: the texts are the mock's (design/mock/atk-mice.js). The values are made up. The service is a fake one that
//! keeps what it was asked. Not tested on hardware.

#![expect(
    clippy::unwrap_used,
    reason = "test support: a scene that cannot be built must stop the test"
)]

mod rig;

use dc_api::input_devices::{
    Colour, InputField, InputSetting, InputSnapshot, InputState, KeptCopy, LiftOff, Limits,
    WHOLE_BLOCK, WHOLE_BLOCK_TITLE, kept_file,
};
use dc_api::peripherals::Kind;
#[cfg(feature = "snapshots")]
use rig::ThemeMode;
use rig::inputs::*;

const SUB: &str =
    "The light shows the colour of the stage in use. Choose a stage to change its colour.";

const fn rgb(r: u8, g: u8, b: u8) -> Colour {
    Colour { r, g, b }
}

/// Red and green by name, and two that have none.
const FOUR: [Colour; 4] = [
    rgb(0xFF, 0x3B, 0x30),
    GREEN,
    rgb(0xFF, 0, 0xFF),
    rgb(0xFF, 0xC3, 0x5C),
];

fn stages_offer(fewest: u8, stages: u8) -> Limits {
    Limits::Dpi {
        min: 100,
        max: 26_000,
        step: 50,
        stages,
        fewest,
    }
}

fn atk(name: &str, more: Vec<(dc_api::input_devices::Offer, InputSetting)>) -> InputSnapshot {
    let mut s = charged(device(9, name, Kind::Mouse, false), 80);
    let rates = Limits::Choices(vec![125, 250, 500, 1000]);
    let straight = can(InputField::StraightLines, Limits::Fixed);
    let mut all = more;
    all.push((straight, InputSetting::StraightLines(false)));
    all.push((
        can(InputField::PollingRate, rates),
        InputSetting::PollingRate(1000),
    ));
    s.settings = Some(settings(&all));
    s
}

fn coloured() -> InputSnapshot {
    let list = can(InputField::DpiStages, stages_offer(1, 8));
    let colours = can(InputField::StageColours, Limits::Fixed);
    let both = vec![
        (list, stages(&[400, 800, 1600, 3200], 1)),
        (colours, InputSetting::StageColours(FOUR.to_vec())),
    ];
    atk("VXE R1 PRO", both)
}

fn high() -> InputSnapshot {
    let scale = Limits::Range {
        min: 7,
        max: 17,
        step: 1,
    };
    let height = InputSetting::LiftOff(LiftOff::Height(12));
    atk(
        "ATK A9 Ultimate",
        vec![(can(InputField::LiftOff, scale), height)],
    )
}

fn fixed() -> InputSnapshot {
    let list = can(InputField::DpiStages, stages_offer(4, 4));
    atk(
        "VXE R1 S NK",
        vec![(list, stages(&[400, 800, 1600, 3200], 1))],
    )
}

/// `FOUR` with another colour for one stage.
fn with_colour(stage: usize, colour: Colour) -> InputSetting {
    let mut all = FOUR.to_vec();
    *all.get_mut(stage).unwrap() = colour;
    InputSetting::StageColours(all)
}

#[test]
fn a_stage_is_opened_without_a_write_and_gets_a_colour_with_one() {
    let (mut rig, fake) = page(coloured());
    shows(
        "in use",
        &rig,
        &["Colours of the stages", SUB, "Stage 2 \u{b7} Green"],
    );
    rig.click("Colour of stage 4: #ffc35c");
    rig.advance_ms(50);
    shows("opened", &rig, &["Stage 4 \u{b7} #ffc35c"]);
    assert_eq!(fake.sets(), []);
    rig.click("Colour: Blue");
    assert_eq!(fake.sets(), [with_colour(3, BLUE)]);
}

#[test]
fn a_colour_that_waits_or_was_not_confirmed_names_its_stage() {
    let blue = with_colour(1, BLUE);
    let (rig, _) = page(pending(coloured(), blue.clone()));
    let says = |rig: &rig::Rig, what: &str| painted(rig).iter().any(|t| t.contains(what));
    assert!(says(&rig, "Waiting for VXE R1 PRO to confirm stage 2 Blue"));
    assert!(rig.disabled("Colour: Red"));
    let (rig, _) = page(failed(coloured(), blue));
    let text = "VXE R1 PRO did not confirm stage 2 Blue. Still stage 2 Green.";
    assert!(says(&rig, text), "{:#?}", painted(&rig));
    // Asleep: what it had is there, and nothing can be sent.
    let (rig, _) = page(away(coloured(), InputState::Off));
    assert!(rig.disabled("Colour: Red"));
}

#[test]
fn a_height_on_a_scale_is_a_slider_in_millimetres() {
    let (mut rig, fake) = page(high());
    shows("height", &rig, &["Movement", "Lift-off distance", "1.2 mm"]);
    assert_eq!(rig.slider_words(), ["1.2 mm"]);
    let end = rig.drag_nth_slider_to_max(0);
    assert_eq!(fake.sets(), [], "not while it is held");
    rig.release_at(end);
    assert_eq!(fake.sets(), [InputSetting::LiftOff(LiftOff::Height(17))]);
    let (rig, _) = page(failed(high(), InputSetting::LiftOff(LiftOff::Height(8))));
    let text = "ATK A9 Ultimate did not confirm the change. Still 1.2 mm.";
    assert!(painted(&rig).iter().any(|t| t.contains(text)));
}

// A button that is always refused must not be there.
#[test]
fn where_the_number_of_stages_stays_nothing_adds_or_removes_one() {
    let (mut rig, _) = page(fixed());
    assert!(!rig.has("Add or change\u{2026}"));
    rig.click("Change\u{2026}");
    rig.advance_ms(50);
    shows(
        "editing",
        &rig,
        &[
            "The DPI button goes through these. Their values can be changed, and their number stays 4.",
        ],
    );
    for gone in ["Add a stage", "Remove stage"] {
        assert!(!rig.has(gone), "{gone}");
    }
    // Where it was seen, both are there.
    let (mut rig, _) = page(coloured());
    rig.click("Add or change\u{2026}");
    rig.advance_ms(50);
    assert!(rig.has("Add a stage") && rig.has("Remove stage 1"));
}

// No source says that every such mouse has a button for the stages, so the page does not speak of one.
#[test]
fn a_mouse_that_does_not_tell_its_stage_marks_none_and_chooses_none() {
    let mut mouse = fixed();
    mouse.settings.as_mut().unwrap().stage_unknown = true;
    let (mut rig, fake) = page(mouse);
    shows(
        "unmarked",
        &rig,
        &["This mouse does not tell which one is in use."],
    );
    assert!(rig.disabled("Stage 1, 400 DPI"));
    assert!(!painted(&rig).iter().any(|t| t.contains("DPI button goes")));
    rig.click("Change\u{2026}");
    rig.advance_ms(50);
    assert_eq!(fake.sets(), []);
}

#[test]
fn each_state_of_the_kept_settings_offers_what_can_be_done_with_it() {
    let all = [
        (KeptCopy::PutBack, vec!["Put settings back"]),
        (KeptCopy::CutOff, vec!["Put settings back", "Keep as it is"]),
        (KeptCopy::CutOffUnknown, vec!["Keep as it is"]),
        (KeptCopy::OthersChanged, vec!["Dismiss"]),
        (KeptCopy::Damaged, vec!["Set the file aside"]),
    ];
    for (kept, buttons) in all {
        let mut mouse = fixed();
        mouse.settings.as_mut().unwrap().kept_copy = Some(kept);
        let id = mouse.peripheral.id;
        let (rig, _) = page(mouse.clone());
        let mut said = format!("{} {}", kept.title(), kept.words());
        if kept == KeptCopy::Damaged {
            said = format!("{said} {}", kept_file(id));
        }
        shows("kept", &rig, &[said.as_str()]);
        let labels = [
            "Put settings back",
            "Keep as it is",
            "Set the file aside",
            "Dismiss",
        ];
        for label in labels {
            assert_eq!(rig.has(label), buttons.contains(&label), "{kept:?} {label}");
        }
        // One at a time: while the mouse is asked, nothing else is offered.
        for label in buttons {
            let (mut rig, fake) = page(mouse.clone());
            rig.click(label);
            rig.advance_ms(50);
            let now = fake.0.lock().unwrap();
            let back = label == "Put settings back";
            let asked = (now.put_backs, now.keeps);
            assert_eq!(asked, (usize::from(back), usize::from(!back)), "{kept:?}");
        }
    }
    let (rig, _) = page(fixed());
    assert!(!rig.has("Put settings back"));
}

#[test]
fn a_keep_that_failed_says_so() {
    let mut mouse = fixed();
    mouse.settings.as_mut().unwrap().kept_copy = Some(KeptCopy::CutOff);
    let (mut rig, fake) = page(mouse);
    let reason = "Device Center could not move a file.";
    fake.0.lock().unwrap().set_ends = Some(Err(dc_api::ApiError::Refused { reason }));
    rig.click_and_step("Keep as it is");
    rig.advance_ms(200);
    let said = painted(&rig);
    let text = "The saved copy was not set aside.";
    assert!(
        said.iter().any(|t| t.contains(text) && t.contains(reason)),
        "{said:#?}"
    );
}

// A mouse that takes all its settings in one block says so before anything is changed, and that nobody tried it.
#[test]
fn a_mouse_with_one_block_of_settings_says_so_before_the_first_change() {
    let mut mouse = fixed();
    mouse.settings.as_mut().unwrap().by_hand_only = true;
    let (rig, _) = page(mouse);
    let said = format!("{WHOLE_BLOCK_TITLE} {WHOLE_BLOCK}");
    shows("before", &rig, &[said.as_str()]);
    assert!(WHOLE_BLOCK.contains("whole block") && WHOLE_BLOCK.contains("Nobody is known"));
    assert!(!rig.has("Put settings back"));
    let (rig, _) = page(fixed());
    assert!(!painted(&rig).iter().any(|t| t.contains(WHOLE_BLOCK_TITLE)));
}

/// One whose settings come with its keys (`atk-helper`).
#[cfg(target_os = "linux")]
fn shared() -> InputSnapshot {
    let mut s = atk("VXE R1 SE+", Vec::new());
    s.ids = (0x373B, 0x1085);
    s
}

// `atk-helper`: what happens to the keys is said on the page of each such mouse, and of no other.
#[cfg(target_os = "linux")]
#[test]
fn the_page_says_who_asks_the_mouse_and_what_happens_to_its_keys() {
    use dc_api::input_devices::THROUGH_HELPER;
    let said = |s: InputSnapshot| {
        let (rig, _) = page(s);
        painted(&rig).iter().any(|t| t.contains(THROUGH_HELPER))
    };
    assert!(said(shared()));
    // The one that has its settings alone, another maker's, and a keyboard.
    let mut alone = shared();
    alone.ids = (0x373B, 0x124C);
    assert!(!said(alone));
    assert!(!said(mouse()));
    assert!(!said(rig::inputs::fun60()));
}

#[cfg(feature = "snapshots")]
#[test]
fn the_pages_match_their_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let mut save = |mut rig: rig::Rig, name: &str, height: f32| {
            rig.resize(1140.0, height, 1.0);
            rig.snapshot(&format!("{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        };
        save(
            page_in(&Fake::with(vec![high()]), mode),
            "atk_height",
            900.0,
        );
        let mut rig = page_in(&Fake::with(vec![coloured()]), mode);
        save(rig, "atk_colours", 1100.0);
        rig = page_in(&Fake::with(vec![coloured()]), mode);
        rig.click("Colour of stage 4: #ffc35c");
        rig.advance_ms(50);
        rig.click("Other colour\u{2026}");
        rig.advance_ms(50);
        save(rig, "atk_colours_own", 1100.0);
        rig = page_in(&Fake::with(vec![fixed()]), mode);
        rig.click("Change\u{2026}");
        rig.advance_ms(50);
        save(rig, "atk_stages_fixed", 1000.0);
        #[cfg(target_os = "linux")]
        {
            save(
                page_in(&Fake::with(vec![shared()]), mode),
                "atk_helper",
                900.0,
            );
            let mut s = unread(shared(), InputState::NoAccess);
            s.peripheral.batteries[0].reading = dc_core::Reading::Unsupported {
                reason: dc_api::input_devices::SENDS_KEYS_TOO.to_owned(),
            };
            rig = page_in(&Fake::with(vec![s]), mode);
            save(rig, "atk_helper_missing", 700.0);
        }
    }
}
