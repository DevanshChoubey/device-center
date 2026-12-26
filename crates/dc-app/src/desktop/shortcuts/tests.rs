use std::collections::BTreeMap;

use dc_api::desktop::fake;
use dc_api::{ListeningMode, Setting};

use super::*;
use crate::view::fixtures::{setting, studio_cans};
use crate::view::microphone::TrayMic;

fn keys(text: &str) -> Keys {
    Keys::from_text(text).unwrap()
}

fn own(pairs: &[(Action, &str)]) -> Bound {
    Bound {
        style: Style::Own,
        triggers: pairs
            .iter()
            .map(|(a, t)| (*a, Trigger::Keys(keys(t))))
            .collect(),
        action_keys: std::collections::BTreeSet::new(),
        may_forget: false,
    }
}

fn sent_requests(remote: &fake::Remote) -> Vec<ShortcutRequest> {
    remote
        .commands()
        .into_iter()
        .filter_map(|c| match c {
            Command::Shortcuts(r) => Some(r),
            Command::Notify(_)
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

fn row(view: &KeysView, action: Action) -> OwnRow {
    match view {
        KeysView::Own { rows, .. } => rows.iter().find(|(a, _)| *a == action).unwrap().1.clone(),
        other @ (KeysView::NotOffered | KeysView::Desktop { .. }) => {
            panic!("not own keys: {other:?}")
        }
    }
}

// derived-doc: design/mock/index.html `fSettings` (`keys-own`, `keys-record`, `keys-set`,
// `keys-used`), G122(c): Settings shows what the system accepted.
#[test]
fn own_keys_show_what_the_system_accepted_and_keep_it() {
    let (desktop, remote) = fake::desktop();
    let mut s = Shortcuts::default();
    assert!(s.take(ShortcutEvent::Ready(Ok(Bound::none(Style::Own)))));
    assert!(s.ready_own());
    assert_eq!(row(&s.view(true), Action::Mute), OwnRow::NotSet);
    s.record(Action::Mute);
    assert_eq!(row(&s.view(true), Action::Mute), OwnRow::Recording);
    s.set(&desktop, Action::Mute, Some(keys("ctrl+alt+m")));
    let [ShortcutRequest::Set { request, .. }] = sent_requests(&remote)[..] else {
        panic!("one set")
    };
    // Waiting: the row does not claim the keys yet (rule A5).
    assert_eq!(row(&s.view(true), Action::Mute), OwnRow::Waiting);
    assert_eq!(s.take_to_save(), None);
    s.take(ShortcutEvent::Answer {
        request,
        result: Ok(own(&[(Action::Mute, "ctrl+alt+m")])),
    });
    assert_eq!(
        row(&s.view(true), Action::Mute),
        OwnRow::Set(keys("ctrl+alt+m"))
    );
    assert_eq!(
        s.take_to_save(),
        Some([None, Some(keys("ctrl+alt+m")), None, None, None, None])
    );
    assert_eq!(s.take_to_save(), None);
}

#[test]
fn refused_keys_say_why_and_the_row_keeps_what_it_had() {
    let (desktop, remote) = fake::desktop();
    let mut s = Shortcuts::default();
    s.take(ShortcutEvent::Ready(Ok(own(&[(
        Action::Mute,
        "ctrl+alt+m",
    )]))));
    s.set(&desktop, Action::Mute, Some(keys("ctrl+alt+u")));
    let request = sent_requests(&remote)[0].request();
    s.take(ShortcutEvent::Answer {
        request,
        result: Err(ShortcutError::Used),
    });
    assert_eq!(
        row(&s.view(true), Action::Mute),
        OwnRow::Refused {
            keys: keys("ctrl+alt+u"),
            why: Refusal::Used,
            had: Some(keys("ctrl+alt+m")),
        }
    );
    assert_eq!(s.take_to_save(), None);
}

#[test]
fn saved_keys_are_put_back_without_being_saved_again() {
    let (desktop, remote) = fake::desktop();
    let mut s = Shortcuts::default();
    s.take(ShortcutEvent::Ready(Ok(Bound::none(Style::Own))));
    s.restore(
        &desktop,
        [
            Some(keys("ctrl+alt+n")),
            None,
            Some(keys("ctrl+alt+h")),
            None,
            None,
            None,
        ],
    );
    let sent = sent_requests(&remote);
    assert_eq!(sent.len(), 2);
    s.take(ShortcutEvent::Answer {
        request: sent[0].request(),
        result: Ok(own(&[(Action::NextMode, "ctrl+alt+n")])),
    });
    // A restore that is refused at start says why on its row; the system has nothing for it.
    s.take(ShortcutEvent::Answer {
        request: sent[1].request(),
        result: Err(ShortcutError::Used),
    });
    assert_eq!(s.take_to_save(), None);
    assert_eq!(
        row(&s.view(true), Action::NextMode),
        OwnRow::Set(keys("ctrl+alt+n"))
    );
    assert_eq!(
        row(&s.view(true), Action::Connect),
        OwnRow::Refused {
            keys: keys("ctrl+alt+h"),
            why: Refusal::Used,
            had: None,
        }
    );
    // A later change of another shortcut keeps the refused keys in the file for next time.
    s.set(&desktop, Action::Mute, Some(keys("ctrl+alt+m")));
    let request = sent_requests(&remote)[0].request();
    s.take(ShortcutEvent::Answer {
        request,
        result: Ok(own(&[
            (Action::NextMode, "ctrl+alt+n"),
            (Action::Mute, "ctrl+alt+m"),
        ])),
    });
    assert_eq!(
        s.take_to_save(),
        Some([
            Some(keys("ctrl+alt+n")),
            Some(keys("ctrl+alt+m")),
            Some(keys("ctrl+alt+h")),
            None,
            None,
            None
        ])
    );
    assert_eq!(
        row(&s.view(true), Action::Connect),
        OwnRow::Refused {
            keys: keys("ctrl+alt+h"),
            why: Refusal::Used,
            had: None,
        }
    );
}

// Windows and macOS take a registered combination before the window sees it: pressed while a row
// records, it comes as that shortcut's press. It is not acted on; for another row it is keys
// already set for another shortcut (`keys-twice`, G122).
#[test]
fn a_shortcut_pressed_while_recording_changes_no_device_and_is_named_as_set_twice() {
    let (desktop, remote) = fake::desktop();
    let mut s = Shortcuts::default();
    s.take(ShortcutEvent::Ready(Ok(own(&[(
        Action::NextMode,
        "ctrl+alt+n",
    )]))));
    s.record(Action::Mute);
    assert!(s.take(ShortcutEvent::Pressed(Action::NextMode)));
    assert_eq!(
        row(&s.view(true), Action::Mute),
        OwnRow::Refused {
            keys: keys("ctrl+alt+n"),
            why: Refusal::Twice,
            had: None,
        }
    );
    // Its own keys again: recording ends, nothing changes.
    s.record(Action::NextMode);
    s.take(ShortcutEvent::Pressed(Action::NextMode));
    assert_eq!(
        row(&s.view(true), Action::NextMode),
        OwnRow::Set(keys("ctrl+alt+n"))
    );
    // Neither press reached a device: no output was asked for.
    let devices = [];
    let facts = Facts {
        devices: &devices,
        write_pending: NO,
        link_request: NONE,
        mic: NO_MIC,
    };
    let world = World {
        facts: &facts,
        last: None,
        writes: &[],
        links: &[],
    };
    assert_eq!(
        s.step(&desktop, &world, &|_, _| None, Instant::now()),
        Step::default()
    );
    assert_eq!(remote.commands(), Vec::new());
}

// derived-doc: design/mock/index.html `fSettings` (`keys-wait`, `keys-refused`, `keys-set`), G122
// (`keys-forget`): the desktop's own words, and whether it may forget them.
#[test]
fn the_desktop_chooses_on_linux_and_its_words_are_shown() {
    let (desktop, remote) = fake::desktop();
    let mut s = Shortcuts::default();
    s.take(ShortcutEvent::Ready(Ok(Bound {
        style: Style::Desktop,
        triggers: BTreeMap::new(),
        action_keys: std::collections::BTreeSet::new(),
        may_forget: true,
    })));
    s.choose(&desktop);
    s.choose(&desktop);
    let sent = sent_requests(&remote);
    assert_eq!(sent.len(), 1, "one change at a time");
    let KeysView::Desktop { waiting, .. } = s.view(true) else {
        panic!()
    };
    assert!(waiting);
    s.take(ShortcutEvent::Answer {
        request: sent[0].request(),
        result: Err(ShortcutError::Dismissed),
    });
    let KeysView::Desktop {
        refused,
        waiting,
        may_forget,
        ..
    } = s.view(true)
    else {
        panic!()
    };
    assert!(refused && !waiting && may_forget);
    s.choose(&desktop);
    let request = sent_requests(&remote)[0].request();
    s.take(ShortcutEvent::Answer {
        request,
        result: Ok(Bound {
            style: Style::Desktop,
            triggers: BTreeMap::from([(Action::Mute, Trigger::Desktop("Ctrl+Alt+M".to_owned()))]),
            action_keys: std::collections::BTreeSet::new(),
            may_forget: true,
        }),
    });
    let KeysView::Desktop {
        triggers, refused, ..
    } = s.view(true)
    else {
        panic!()
    };
    assert!(!refused);
    assert_eq!(
        triggers,
        [
            (Action::NextMode, None),
            (Action::Mute, Some("Ctrl+Alt+M".to_owned())),
            (Action::Connect, None),
            (Action::Scene1, None),
            (Action::Scene2, None),
            (Action::Scene3, None)
        ]
    );
    // The desktop keeps them: nothing for the settings file.
    assert_eq!(s.take_to_save(), None);
}

#[test]
fn no_portal_or_no_desktop_is_not_offered() {
    let mut s = Shortcuts::default();
    assert_eq!(s.view(false), KeysView::NotOffered);
    s.take(ShortcutEvent::Ready(Err(ShortcutError::NotOffered)));
    assert_eq!(s.view(true), KeysView::NotOffered);
}

const NO: &dyn Fn(DeviceId) -> bool = &|_| false;
const NONE: &dyn Fn(DeviceId) -> Option<LinkRequest> = &|_| None;
const NO_MIC: &dyn Fn(DeviceId) -> Option<TrayMic> = &|_| None;

fn output_request(remote: &fake::Remote) -> u64 {
    remote
        .commands()
        .into_iter()
        .find_map(|c| match c {
            Command::Output { request } => Some(request),
            Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::SoundFix(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Shortcuts(_) => None,
        })
        .unwrap()
}

#[test]
fn a_press_reads_the_output_asks_the_device_and_says_what_it_confirmed() {
    let (desktop, remote) = fake::desktop();
    let mut s = Shortcuts::default();
    let cans = studio_cans(80);
    let id = cans.id;
    let now = Instant::now();
    let no_answer = |_, _| None;
    s.take(ShortcutEvent::Pressed(Action::NextMode));
    // A second press while the first is carried through is dropped.
    s.take(ShortcutEvent::Pressed(Action::NextMode));
    let devices = [cans.clone()];
    let facts = Facts {
        devices: &devices,
        write_pending: NO,
        link_request: NONE,
        mic: NO_MIC,
    };
    let world = World {
        facts: &facts,
        last: None,
        writes: &[],
        links: &[],
    };
    assert_eq!(s.step(&desktop, &world, &no_answer, now), Step::default());
    let request = output_request(&remote);
    assert_eq!(remote.commands(), Vec::new());
    s.output(request, Ok(Output::Bluetooth(id)));
    let step = s.step(&desktop, &world, &no_answer, now);
    let wind = Setting::Listening(setting(ListeningMode::Wind));
    assert_eq!(step.act, Some(Act::Write(id, wind)));
    assert_eq!(step.notice, None);
    // The device confirmed Wind Noise Reduction.
    let mut wind_now = cans.clone();
    wind_now.listening = dc_core::Reading::Value {
        value: dc_core::WriteState::Confirmed(setting(ListeningMode::Wind)),
        freshness: crate::view::fixtures::live_at("2026-11-25T14:33:00Z"),
    };
    let devices = [wind_now];
    let facts = Facts {
        devices: &devices,
        ..facts
    };
    let answered = [(id, Ok(WriteOutcome::Confirmed))];
    let world = World {
        facts: &facts,
        last: None,
        writes: &answered,
        links: &[],
    };
    let step = s.step(&desktop, &world, &no_answer, now);
    let notice = step.notice.unwrap();
    assert_eq!(notice.summary, "Studio Cans: Wind Noise Reduction");
    assert_eq!(notice.body, "Confirmed by the headphones.");
    // Done: the next press is carried through again.
    s.take(ShortcutEvent::Pressed(Action::Mute));
    s.step(&desktop, &world, &no_answer, now);
    output_request(&remote);
}

#[test]
fn a_press_whose_output_never_comes_changes_nothing_and_says_so() {
    let (desktop, remote) = fake::desktop();
    let mut s = Shortcuts::default();
    let devices = [studio_cans(80)];
    let facts = Facts {
        devices: &devices,
        write_pending: NO,
        link_request: NONE,
        mic: NO_MIC,
    };
    let world = World {
        facts: &facts,
        last: None,
        writes: &[],
        links: &[],
    };
    let now = Instant::now();
    let no_answer = |_, _| None;
    s.take(ShortcutEvent::Pressed(Action::NextMode));
    s.step(&desktop, &world, &no_answer, now);
    let request = output_request(&remote);
    let later = now.checked_add(ANSWER_WAIT).unwrap();
    let step = s.step(&desktop, &world, &no_answer, later);
    assert_eq!(step.notice, Some(press::unclear()));
    // A late answer is not used.
    s.output(request, Ok(Output::Bluetooth(devices[0].id)));
    assert_eq!(s.step(&desktop, &world, &no_answer, later), Step::default());
}

#[test]
fn a_mute_press_reads_the_microphone_first_and_says_what_the_sound_system_confirmed() {
    let (desktop, remote) = fake::desktop();
    let mut s = Shortcuts::default();
    let cans = studio_cans(80);
    let id = cans.id;
    let devices = [cans];
    let unknown = |_| {
        Some(TrayMic {
            muted: false,
            enabled: false,
        })
    };
    let facts = Facts {
        devices: &devices,
        write_pending: NO,
        link_request: NONE,
        mic: &unknown,
    };
    let world = World {
        facts: &facts,
        last: None,
        writes: &[],
        links: &[],
    };
    let now = Instant::now();
    let no_answer = |_, _| None;
    s.take(ShortcutEvent::Pressed(Action::Mute));
    s.step(&desktop, &world, &no_answer, now);
    s.output(output_request(&remote), Ok(Output::Bluetooth(id)));
    let step = s.step(&desktop, &world, &no_answer, now);
    assert!(step.read_mic);
    assert_eq!(step.mute, None);
    let read = |_| {
        Some(TrayMic {
            muted: false,
            enabled: true,
        })
    };
    let facts = Facts {
        mic: &read,
        ..facts
    };
    let world = World {
        facts: &facts,
        ..world
    };
    let step = s.step(&desktop, &world, &no_answer, now);
    assert_eq!(step.mute, Some((id, true)));
    let confirmed = |_, muted: bool| Some(muted);
    let step = s.step(&desktop, &world, &confirmed, now);
    assert_eq!(
        step.notice.map(|n| n.summary),
        Some("Studio Cans: microphone muted".to_owned())
    );
}

/// Carries a Connect press to the change it asks for; returns the device and whether it connects.
fn connect_press(
    s: &mut Shortcuts,
    desktop: &Desktop,
    remote: &fake::Remote,
    world: &World<'_>,
    output: Output,
    now: Instant,
) -> Option<Act> {
    s.take(ShortcutEvent::Pressed(Action::Connect));
    s.step(desktop, world, &|_, _| None, now);
    s.output(output_request(remote), Ok(output));
    s.step(desktop, world, &|_, _| None, now).act
}

// derived-doc: the coordinator's rulings of 2026-12-06 (5): "Confirmed by the system." only after
// the OS event; failures follow `keys-failed` (G122 `keys-connected`, `keys-connectfail`).
#[test]
fn connect_and_disconnect_say_confirmed_only_when_the_system_answered_that_way() {
    use crate::view::fixtures::gym_buds;
    let cans = studio_cans(80);
    let buds = gym_buds();
    let devices = [cans.clone(), buds.clone()];
    let now = Instant::now();
    let cases = [
        // Sound plays elsewhere: the buds, used last, are connected.
        (
            Output::NotBluetooth,
            true,
            &buds,
            None,
            press::link_done(&buds, true),
        ),
        (
            Output::NotBluetooth,
            true,
            &buds,
            Some(LinkRequest::ConnectFailed),
            press::link_failed(&buds, true),
        ),
        // Sound plays to the cans: they are disconnected.
        (
            Output::Bluetooth(cans.id),
            false,
            &cans,
            Some(LinkRequest::Disconnected),
            press::link_done(&cans, false),
        ),
        (
            Output::Bluetooth(cans.id),
            false,
            &cans,
            Some(LinkRequest::DisconnectFailed),
            press::link_failed(&cans, false),
        ),
        // Not connected by the time the system looked: it is disconnected, as asked.
        (
            Output::Bluetooth(cans.id),
            false,
            &cans,
            None,
            press::link_done(&cans, false),
        ),
    ];
    for (output, connect, target, ended, wanted) in cases {
        let (desktop, remote) = fake::desktop();
        let mut s = Shortcuts::default();
        let facts = Facts {
            devices: &devices,
            write_pending: NO,
            link_request: NONE,
            mic: NO_MIC,
        };
        let world = World {
            facts: &facts,
            last: Some(buds.id),
            writes: &[],
            links: &[],
        };
        let act = connect_press(&mut s, &desktop, &remote, &world, output, now);
        assert_eq!(act, Some(Act::Link(target.id, connect)));
        // Waiting for the OS: nothing said yet.
        assert_eq!(s.step(&desktop, &world, &|_, _| None, now), Step::default());
        let answered = move |_| ended;
        let facts = Facts {
            link_request: &answered,
            ..facts
        };
        let links = [target.id];
        let world = World {
            facts: &facts,
            links: &links,
            ..world
        };
        let step = s.step(&desktop, &world, &|_, _| None, now);
        assert_eq!(step.notice, Some(wanted), "{ended:?}");
    }
}
