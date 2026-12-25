//! The Shortcuts group of Settings (feature 8). On Linux the desktop chooses the keys in its own
//! window; on Windows and macOS the window records them. Expected copy and layout come from the
//! mock (`design/mock/index.html` `fSettings`; `keys`, `keys-wait`, `keys-refused`, `keys-set`,
//! `keys-own`, `keys-record`, `keys-used` approved 2026-12-05, `keys-forget` and `keys-ownset`
//! proposed in G122), never from the app's own output.

#![allow(
    clippy::unwrap_used,
    reason = "test support: keys that do not parse must fail the test"
)]

mod rig;

use dc_api::desktop::service::{Command, Event};
use dc_api::desktop::shortcuts::{
    Action, Bound, Keys, ShortcutError, ShortcutEvent, ShortcutRequest, Style, Trigger,
};
use rig::Rig;

fn keys(text: &str) -> Keys {
    Keys::from_text(text).unwrap()
}

/// Next listening mode and Connect set, the microphone's not set: one "Set…" on the page.
fn two_set() -> Bound {
    Bound {
        style: Style::Own,
        action_keys: std::collections::BTreeSet::new(),
        triggers: [
            (Action::NextMode, Trigger::Keys(keys("ctrl+alt+n"))),
            (Action::Connect, Trigger::Keys(keys("ctrl+alt+h"))),
        ]
        .into_iter()
        .collect(),
        may_forget: false,
    }
}

fn sets(remote: &dc_api::desktop::fake::Remote) -> Vec<ShortcutRequest> {
    remote
        .commands()
        .into_iter()
        .filter_map(|c| match c {
            Command::Shortcuts(r @ ShortcutRequest::Set { .. }) => Some(r),
            Command::Shortcuts(
                ShortcutRequest::Choose { .. }
                | ShortcutRequest::Actions { .. }
                | ShortcutRequest::Restore { .. },
            )
            | Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .collect()
}

fn chooses(remote: &dc_api::desktop::fake::Remote) -> Vec<u64> {
    remote
        .commands()
        .into_iter()
        .filter_map(|c| match c {
            Command::Shortcuts(ShortcutRequest::Choose { request }) => Some(request),
            Command::Shortcuts(
                ShortcutRequest::Set { .. }
                | ShortcutRequest::Actions { .. }
                | ShortcutRequest::Restore { .. },
            )
            | Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .collect()
}

/// What the desktop was asked to have again.
fn restores(remote: &dc_api::desktop::fake::Remote) -> Vec<Vec<Action>> {
    let commands = remote.commands().into_iter();
    commands
        .filter_map(|c| match c {
            Command::Shortcuts(ShortcutRequest::Restore { actions, .. }) => Some(actions),
            Command::Shortcuts(
                ShortcutRequest::Set { .. }
                | ShortcutRequest::Actions { .. }
                | ShortcutRequest::Choose { .. },
            )
            | Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .collect()
}

/// The desktop's answer: the three shortcuts set, in its own words.
fn chosen(may_forget: bool) -> Bound {
    Bound {
        style: Style::Desktop,
        action_keys: std::collections::BTreeSet::new(),
        triggers: [
            (Action::NextMode, Trigger::Desktop("Ctrl+Alt+N".to_owned())),
            (Action::Mute, Trigger::Desktop("Ctrl+Alt+M".to_owned())),
            (Action::Connect, Trigger::Desktop("Ctrl+Alt+H".to_owned())),
        ]
        .into_iter()
        .collect(),
        may_forget,
    }
}

// derived-doc: `keys-wait` and `keys-refused` draw no Keys row; `keys-refused` offers "Try
// again"; `keys-set` offers "Change…".
#[test]
fn the_desktop_chooses_and_the_keys_row_waits_for_it() {
    let mut rig = Rig::state("settings.dark");
    let remote = rig.mock_desktop();
    rig.click("Choose keys\u{2026}");
    let [request] = chooses(&remote)[..] else {
        panic!("one choose")
    };
    assert_eq!(
        rig.count("Choose keys\u{2026}"),
        0,
        "keys-wait: no Keys row"
    );
    rig.desktop_says(
        &remote,
        Event::Shortcuts(ShortcutEvent::Answer {
            request,
            result: Err(ShortcutError::Dismissed),
        }),
    );
    assert_eq!(
        rig.count("Choose keys\u{2026}"),
        0,
        "keys-refused: no Keys row"
    );
    rig.click("Try again");
    let [request] = chooses(&remote)[..] else {
        panic!("one choose again")
    };
    rig.desktop_says(
        &remote,
        Event::Shortcuts(ShortcutEvent::Answer {
            request,
            result: Ok(chosen(false)),
        }),
    );
    assert_eq!(rig.count("Change\u{2026}"), 1);
}

fn own_rig() -> (Rig, dc_api::desktop::fake::Remote) {
    let mut rig = Rig::state("settings.dark");
    let remote = rig.mock_desktop();
    rig.desktop_says(
        &remote,
        Event::Shortcuts(ShortcutEvent::Ready(Ok(two_set()))),
    );
    (rig, remote)
}

#[test]
fn recorded_keys_are_asked_of_the_system_and_escape_sets_nothing() {
    let (mut rig, remote) = own_rig();
    assert_eq!(rig.count("Change\u{2026}"), 2);
    rig.click("Set\u{2026}");
    assert_eq!(rig.count("Cancel"), 1, "recording: the row offers Cancel");
    // A letter alone makes no shortcut: still recording, nothing asked.
    rig.press_keys(egui::Modifiers::NONE, egui::Key::M);
    assert_eq!(rig.count("Cancel"), 1);
    rig.press_escape();
    assert_eq!(rig.count("Cancel"), 0);
    assert_eq!(sets(&remote), Vec::new());
    rig.click("Set\u{2026}");
    let ctrl_alt = egui::Modifiers {
        ctrl: true,
        alt: true,
        ..egui::Modifiers::NONE
    };
    rig.press_keys(ctrl_alt, egui::Key::M);
    let sent = sets(&remote);
    let [
        ShortcutRequest::Set {
            request,
            action,
            keys: Some(asked),
        },
    ] = sent[..]
    else {
        panic!("one set: {sent:?}")
    };
    assert_eq!((action, asked), (Action::Mute, keys("ctrl+alt+m")));
    // derived-doc: `keys-used`: another app holds them; nothing was set.
    rig.desktop_says(
        &remote,
        Event::Shortcuts(ShortcutEvent::Answer {
            request,
            result: Err(ShortcutError::Used),
        }),
    );
    assert_eq!(
        rig.count("Set\u{2026}"),
        1,
        "the row keeps what it had: nothing"
    );
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    #[test]
    fn desktop_keys_waiting_refused_set_and_may_forget() {
        let mut results = egui_kittest::SnapshotResults::new();
        let mut rig = Rig::state("settings.dark");
        let remote = rig.mock_desktop();
        rig.click("Choose keys\u{2026}");
        rig.snapshot("shortcuts_desktop_wait_dark");
        let request = chooses(&remote)[0];
        rig.desktop_says(
            &remote,
            Event::Shortcuts(ShortcutEvent::Answer {
                request,
                result: Err(ShortcutError::Dismissed),
            }),
        );
        rig.snapshot("shortcuts_desktop_refused_dark");
        rig.click("Try again");
        let request = chooses(&remote)[0];
        rig.desktop_says(
            &remote,
            Event::Shortcuts(ShortcutEvent::Answer {
                request,
                result: Ok(chosen(false)),
            }),
        );
        rig.snapshot("shortcuts_desktop_set_dark");
        results.extend(rig.take_snapshot_results());
        let mut rig = Rig::state("settings.dark");
        let remote = rig.mock_desktop();
        rig.desktop_says(
            &remote,
            Event::Shortcuts(ShortcutEvent::Ready(Ok(Bound {
                may_forget: true,
                ..Bound::none(Style::Desktop)
            }))),
        );
        rig.snapshot("shortcuts_desktop_forget_dark");
        results.extend(rig.take_snapshot_results());
    }

    #[test]
    fn own_keys_set_recording_and_refused() {
        let mut results = egui_kittest::SnapshotResults::new();
        let (mut rig, remote) = own_rig();
        rig.snapshot("shortcuts_own_set_dark");
        rig.click("Set\u{2026}");
        rig.snapshot("shortcuts_own_record_dark");
        let ctrl_alt = egui::Modifiers {
            ctrl: true,
            alt: true,
            ..egui::Modifiers::NONE
        };
        rig.press_keys(ctrl_alt, egui::Key::M);
        let request = sets(&remote)[0].request();
        rig.desktop_says(
            &remote,
            Event::Shortcuts(ShortcutEvent::Answer {
                request,
                result: Err(ShortcutError::Used),
            }),
        );
        rig.snapshot("shortcuts_own_used_dark");
        results.extend(rig.take_snapshot_results());
    }
}

// observed: GNOME 51 (Ubuntu 26.10), 2026-12-25: after a start none of the shortcuts work until the app asks for them again,
// and then no window comes up.
#[test]
fn what_was_chosen_is_asked_for_again_at_the_next_start() {
    let mut rig = Rig::state("settings.dark");
    let remote = rig.mock_desktop();
    // Nothing was chosen yet, so nothing is asked for.
    let none: [Vec<Action>; 0] = [];
    assert_eq!(restores(&remote), none);
    rig.click("Choose keys\u{2026}");
    let [request] = chooses(&remote)[..] else {
        panic!("one choose")
    };
    let result = Ok(chosen(false));
    rig.desktop_says(
        &remote,
        Event::Shortcuts(ShortcutEvent::Answer { request, result }),
    );
    // The desktop starts again under the same settings, as at the next start of the app.
    let remote = rig.mock_desktop();
    let asked = restores(&remote);
    // Also those that have no key now: the desktop remembers that, and the person can give them one there.
    assert_eq!(asked, [Action::ALL.to_vec()]);
}
