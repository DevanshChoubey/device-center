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

#[test]
fn the_row_is_in_its_own_group_under_more_and_enabled_while_connected() {
    // derived-doc: design/mock/index.html:646-648 (the row alone in a group after "More", then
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
    // The scrim takes the click (rule A4: only a button decides).
    let mut rig = Rig::state_probed("forget.dark");
    rig.click_at(egui::pos2(10.0, 10.0));
    assert!(dialog_is_open(&rig));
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
    // The token is made when the dialog opens: the dialog is the one the user was shown, and
    // the forget it sends is for that device (the manager refuses a token for another).
    let mut rig = Rig::state_probed("headphones.dark");
    rig.open_forget();
    assert!(dialog_is_open(&rig));
    assert_eq!(
        rig.core().forget_dialog().map(|d| d.id),
        Some(rig.device().id)
    );
}

#[test]
fn a_device_that_is_not_connected_cannot_open_forget() {
    for state in ["headphones.dark.stale", "headphones.dark.reconnecting"] {
        let mut rig = Rig::state_probed(state);
        assert!(
            !matches!(rig.device().link, LinkState::Connected { .. }),
            "{state}"
        );
        assert!(rig.disabled(ROW), "{state}: the row is off");
        // Not by its row, and not by an intent a screen could return.
        rig.inject_intent(Intent::OpenForget(rig.device().id));
        assert!(!dialog_is_open(&rig), "{state}: no dialog");
        assert!(rig.core().forget_dialog().is_none(), "{state}");
        rig.inject_intent(Intent::ConfirmDialog);
        rig.advance_ms(5_000);
        assert_eq!(rig.forget_calls(), 0, "{state}: nothing was sent");
    }
}

#[test]
fn a_dialog_whose_link_drops_while_it_is_open_closes_for_good_and_sends_nothing() {
    // The link opens at 14:28:00 and drops 5 s later; the dialog was opened before that. The
    // app reconnects after 3 s (14:28:08), and that is a new link: the dialog opened on the old
    // one does not come back with it.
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
    rig.open_forget();
    assert!(dialog_is_open(&rig));
    rig.at("14:28:06");
    assert!(!matches!(rig.device().link, LinkState::Connected { .. }));
    assert!(
        !dialog_is_open(&rig),
        "the dialog no longer names a device the snapshot backs"
    );
    rig.at("14:28:10");
    assert!(
        matches!(rig.device().link, LinkState::Connected { .. }),
        "{:?}: the link is back",
        rig.device().link
    );
    assert!(
        !dialog_is_open(&rig),
        "a dialog of the old link is not shown again"
    );
    // A Confirm that reaches the shell anyway sends nothing either.
    rig.inject_intent(Intent::ConfirmDialog);
    rig.advance_ms(5_000);
    assert_eq!(rig.forget_calls(), 0);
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
