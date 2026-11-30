//! The Forget flow (Task 20 part 2): the dialog's copy against the mock, Cancel sends nothing,
//! Confirm sends exactly one forget, and a device the snapshot does not back cannot open or
//! confirm it (design/mock/index.html:647, :827-831; rule A4).

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::Route;
use dc_app::screens::Intent;
use dc_core::LinkState;
use rig::{Rig, Screen, ThemeMode};

/// The mock, as approved (the tree's copy differs from commit 2428585 only by a tray line).
const MOCK: &str = include_str!("../../../design/mock/index.html");

const ROW: &str = "Forget This Device\u{2026}";
const TITLE: &str = "Forget Studio Cans?";
const DEVICE_FACT: &str = "Device Studio Cans";

fn dialog_is_open(rig: &Rig) -> bool {
    rig.has(TITLE)
}

fn listed(rig: &Rig) -> bool {
    !rig.core().devices().is_empty()
}

// derived-doc: design/mock/index.html:827-831, commit 2428585 (the Forget dialog: h2 "Forget
// ${d.name}?", the paragraph, the facts Device, Model and Effect, the buttons Cancel and Forget
// Device), :647 (the row). Each string is read back from the mock itself, so a change to the mock
// fails here, and from the dialog the app draws.
#[test]
fn the_dialog_copy_is_the_mocks() {
    for literal in [
        "Forget ${d.name}?",
        "This unpairs it from this computer. To use it again you will have to pair it again.",
        "<span>Device</span><b>${d.name}</b>",
        "<span>Model</span><b>${d.model}</b>",
        "<span>Effect</span><b>Unpaired from this computer only</b>",
        ">Cancel</button>",
        ">Forget Device</button>",
        "Forget This Device\u{2026}",
    ] {
        assert!(
            MOCK.contains(literal),
            "the mock no longer says {literal:?}"
        );
    }
    for theme in ["dark", "light"] {
        let rig = Rig::state(&format!("forget.{theme}"));
        for text in [
            TITLE,
            "This unpairs it from this computer. To use it again you will have to pair it again.",
            DEVICE_FACT,
            // G1: the model reads "{brand} {model}".
            "Model Sony WH-1000XM4",
            "Effect Unpaired from this computer only",
            "Cancel",
            "Forget Device",
        ] {
            assert!(rig.has(text), "forget.{theme} does not say {text:?}");
        }
    }
}

// derived-doc: design/mock/index.html:893, commit ad7aa27 (the Forget facts: Device, Model, Part
// "Whole device", Effect "Unpaired from this computer only"), owner ruling q10. The order is read
// from where each fact is drawn.
#[test]
fn forget_dialog_names_the_part() {
    assert!(
        MOCK.contains("<span>Part</span><b>Whole device</b>"),
        "the mock no longer says the Part fact"
    );
    for theme in ["dark", "light"] {
        let rig = Rig::state(&format!("forget.{theme}"));
        let tops: Vec<f32> = [
            DEVICE_FACT,
            "Model Sony WH-1000XM4",
            "Part Whole device",
            "Effect Unpaired from this computer only",
        ]
        .iter()
        .map(|label| rig.rect_of(label).min.y)
        .collect();
        assert!(
            tops.windows(2).all(|w| w[0] < w[1]),
            "forget.{theme}: the facts are not Device, Model, Part, Effect top to bottom: {tops:?}"
        );
    }
}

#[test]
fn the_row_is_in_its_own_group_under_more_and_enabled_while_connected() {
    // derived-doc: design/mock/index.html:646-648, commit 2428585 (the row alone in a group after "More", then
    // the footnote); not a link, so no chevron.
    let rig = Rig::state("headphones.dark");
    assert!(rig.has(ROW));
    assert!(!rig.disabled(ROW));
    assert_eq!(rig.role_of(ROW), egui::accesskit::Role::Button);
    assert!(!dialog_is_open(&rig), "the dialog opens on a click only");
    let (row, about) = (rig.rect_of(ROW), rig.rect_of("About"));
    assert!(row.top() > about.bottom(), "{row:?} is under {about:?}");
    let footnote = rig.rect_of("Every setting shows what the headphones last confirmed.");
    assert!(footnote.top() > row.bottom());
}

#[test]
fn cancel_sends_nothing() {
    for how in ["button", "escape"] {
        let mut rig = Rig::state_probed("forget.dark");
        assert!(dialog_is_open(&rig));
        if how == "button" {
            rig.click("Cancel");
        } else {
            rig.press_escape();
        }
        assert!(!dialog_is_open(&rig), "{how}: the dialog closed");
        rig.advance_ms(5_000);
        assert_eq!(rig.forget_calls(), 0, "{how}: nothing was sent");
        assert!(listed(&rig), "{how}: the device is still listed");
        assert!(!rig.core().forget_pending(rig.device().id), "{how}");
        assert!(!rig.disabled(ROW), "{how}: the row is as it was");
    }
}

#[test]
fn a_click_outside_the_dialog_sends_nothing_and_leaves_it_open() {
    // The scrim takes the click (rule A4: only a button decides). The click lands on the
    // sidebar's Home item, which is a live control under the scrim: without the scrim it would
    // leave the page.
    let mut rig = Rig::state_probed("forget.dark");
    let home = rig.rect_of("Home").center();
    let page = rig.route();
    rig.click_at(home);
    assert!(dialog_is_open(&rig));
    assert_eq!(rig.route(), page, "the click did not reach the sidebar");
    assert_eq!(rig.forget_calls(), 0);
}

#[test]
fn confirm_sends_exactly_one_forget_and_the_device_leaves_when_the_manager_says() {
    let mut rig = Rig::state_probed("forget.dark");
    let id = rig.device().id;
    rig.click("Forget Device");
    assert!(!dialog_is_open(&rig), "Confirm closes the dialog");
    // The request is out but the manager has not answered: pending, from the ticket. Nothing
    // has been removed, and the row is not offered again.
    assert!(rig.core().forget_pending(id));
    assert!(
        listed(&rig),
        "the device is listed until the manager says otherwise"
    );
    assert_eq!(
        rig.description_of(ROW).as_deref(),
        Some("Unpairing\u{2026}")
    );
    assert!(rig.disabled(ROW));
    rig.advance_ms(5_000);
    assert_eq!(rig.forget_calls(), 1, "exactly one forget");
    assert!(!listed(&rig), "the manager reports it gone");
    assert!(!rig.core().forget_pending(id));
    assert_eq!(
        rig.route(),
        Route::Home,
        "a page of a device that is gone goes Home"
    );
    rig.advance_ms(60_000);
    assert_eq!(rig.forget_calls(), 1, "nothing is sent again");
}

#[test]
fn the_dialog_names_the_device_of_the_snapshot_it_was_opened_on() {
    // Two devices are listed. The dialog opened on the second names that one, and the forget it
    // sends is for that one: the other stays listed.
    let mut rig = Rig::new_two_devices("xm4_mock_base_derived.txt", ThemeMode::Dark);
    rig.at("14:28:02");
    let named = |rig: &Rig, name: &str| {
        rig.core()
            .devices()
            .iter()
            .find(|d| d.name.as_deref() == Some(name))
            .map(|d| d.id)
    };
    let (Some(studio), Some(desk)) = (named(&rig, "Studio Cans"), named(&rig, "Desk Buds")) else {
        panic!("both devices are listed: {:?}", rig.core().devices());
    };
    assert_ne!(studio, desk);
    rig.go(Route::Device(desk));
    rig.open_forget();
    assert_eq!(rig.core().forget_dialog().map(|d| d.id), Some(desk));
    assert!(rig.has("Forget Desk Buds?"));
    assert!(!rig.has("Forget Studio Cans?"));
    rig.click("Forget Device");
    rig.advance_ms(5_000);
    let left: Vec<_> = rig.core().devices().iter().map(|d| d.id).collect();
    assert_eq!(left, vec![studio], "only the device the dialog named left");
}

#[test]
fn a_device_that_is_not_connected_can_open_and_confirm_forget() {
    // The mock keeps the row active in every state and an unpair needs no link (G7, M5). The
    // dialog still names the device and model from the snapshot only.
    for state in ["headphones.dark.stale", "headphones.dark.reconnecting"] {
        let mut rig = Rig::state_probed(state);
        assert!(
            !matches!(rig.device().link, LinkState::Connected { .. }),
            "{state}"
        );
        assert!(!rig.disabled(ROW), "{state}: the row is on");
        rig.open_forget();
        assert!(dialog_is_open(&rig), "{state}: the dialog opened");
        assert!(
            rig.has("Sony WH-1000XM4"),
            "{state}: the model of the snapshot"
        );
        rig.click("Forget Device");
        rig.advance_ms(5_000);
        assert_eq!(rig.forget_calls(), 1, "{state}: exactly one forget");
    }
}

#[test]
fn a_forgotten_device_is_not_offered_forget_again_before_it_leaves_the_list() {
    // The OS answered Ok but the device is still listed (the manager has not listed again, or
    // that listing failed): the frame between the answer and the device leaving. The row stays
    // off, no second dialog opens and nothing more is sent.
    let mut rig = Rig::state_probed("forget.dark");
    let id = rig.device().id;
    rig.keep_listed_after_forget();
    rig.click("Forget Device");
    rig.advance_ms(5_000);
    assert_eq!(rig.forget_calls(), 1);
    assert!(listed(&rig), "the device is still listed");
    assert!(rig.core().forget_pending(id), "marked forgotten");
    assert!(rig.disabled(ROW), "the row is off");
    assert_eq!(
        rig.description_of(ROW).as_deref(),
        Some("Unpairing\u{2026}")
    );
    rig.inject_intent(Intent::OpenForget(id));
    assert!(!dialog_is_open(&rig), "no second dialog");
    rig.inject_intent(Intent::ConfirmDialog);
    rig.advance_ms(60_000);
    assert_eq!(rig.forget_calls(), 1, "nothing is sent again");
}

#[test]
fn the_forgotten_mark_survives_the_link_dropping_and_ends_with_a_new_link() {
    // BlueZ drops the link before it removes the device, so the drop comes with the Ok. The
    // link drops at 14:28:05, right after the forget; the device is still listed. A drop to
    // not-connected must not offer Forget again; a new connected link ends the mark.
    let opts = ReplayOptions {
        disconnect_at_ms: Some(5_000),
        ..ReplayOptions::default()
    };
    let mut rig = Rig::new_probed(
        "xm4_mock_base_derived.txt",
        opts,
        Some(vec![3_000]),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig.keep_listed_after_forget();
    rig.open_forget();
    rig.click("Forget Device");
    rig.at("14:28:04");
    assert!(rig.disabled(ROW), "forgotten, still listed");
    rig.at("14:28:06");
    assert!(
        !matches!(rig.device().link, LinkState::Connected { .. }),
        "the link dropped"
    );
    assert!(listed(&rig));
    assert!(rig.disabled(ROW), "a drop does not offer Forget again");
    rig.at("14:28:10");
    assert!(
        matches!(rig.device().link, LinkState::Connected { .. }),
        "{:?}: a new link",
        rig.device().link
    );
    assert!(!rig.disabled(ROW), "a new connected link ends the mark");
}

#[test]
fn a_dialog_stays_open_when_the_link_drops_and_confirm_sends_one_forget() {
    // Forget needs no link (M5): a drop while the dialog is open leaves the device listed, so
    // the dialog still names it and Confirm sends exactly one forget.
    let opts = ReplayOptions {
        disconnect_at_ms: Some(5_000),
        ..ReplayOptions::default()
    };
    let mut rig = Rig::new_probed(
        "xm4_mock_base_derived.txt",
        opts,
        Some(vec![600_000]),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig.open_forget();
    assert!(dialog_is_open(&rig));
    rig.at("14:28:06");
    assert!(!matches!(rig.device().link, LinkState::Connected { .. }));
    assert!(dialog_is_open(&rig), "the device is still listed");
    rig.click("Forget Device");
    rig.at("14:28:12");
    assert_eq!(rig.forget_calls(), 1);
    assert!(!listed(&rig));
}

#[test]
fn a_forget_the_os_refuses_leaves_the_device_listed_and_says_so_until_the_link_changes() {
    let opts = ReplayOptions {
        disconnect_at_ms: Some(10_000),
        ..ReplayOptions::default()
    };
    let mut rig = Rig::new_probed(
        "xm4_mock_base_derived.txt",
        opts,
        Some(vec![600_000]),
        ThemeMode::Dark,
    );
    rig.at("14:28:02");
    rig.show(Screen::Device);
    rig.refuse_forgets();
    rig.open_forget();
    rig.click("Forget Device");
    rig.at("14:28:04");
    assert_eq!(rig.forget_calls(), 1);
    assert!(listed(&rig), "a refused unpair leaves the device paired");
    let said = rig.description_of(ROW).unwrap_or_default();
    assert!(
        said.starts_with("Could not unpair:"),
        "the page says so: {said:?}"
    );
    assert!(
        !rig.disabled(ROW),
        "the user may ask again by their own click"
    );
    assert!(!rig.core().forget_pending(rig.device().id));
    // Nothing is retried.
    rig.at("14:28:08");
    assert_eq!(rig.forget_calls(), 1);
    // The refusal belongs to the link it was made on (the link drops at 14:28:10).
    rig.at("14:28:12");
    assert_eq!(
        rig.description_of(ROW),
        None,
        "a refusal does not outlive its link"
    );
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// `forget.<theme>`: the Forget dialog over the headphones page, in both themes, against
    /// `tests/snapshots/forget_<theme>.png`.
    #[test]
    fn forget_dialog() {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state(&format!("forget.{theme}"));
            rig.snapshot(&format!("forget_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    /// The row while the forget waits for the manager (`pending`) and after the OS refused it.
    #[test]
    fn forget_row_states() {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state_probed(&format!("forget.{theme}"));
            rig.click("Forget Device");
            rig.snapshot(&format!("forget_pending_{theme}"));
            results.extend(rig.take_snapshot_results());
            let rig = Rig::state_probed(&format!("headphones.{theme}"));
            let mut rig = rig;
            rig.refuse_forgets();
            rig.open_forget();
            rig.click("Forget Device");
            rig.advance_ms(2_000);
            rig.snapshot(&format!("forget_refused_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}
