//! Tray, alerts and open at login on Settings (design/mock/index.html `fGeneral`; NOTES.md "New
//! features", approved by the owner 2026-12-05; the "on this system yet" lines approved by the
//! coordinator 2026-12-05, gap G111).
//!
//! The desktop is a fake (`dc_api::desktop::fake`): nothing here reaches the session bus, shows a
//! tray icon or a notification, or writes an autostart file on this machine. Each Settings scene
//! of the mock has one test and one snapshot (`tray_<scene>_dark.png`); `alerts-blocked` has
//! neither, because Linux does not say when notifications are turned off for an app (gap G111).

mod rig;

use dc_api::desktop::DesktopError;
use dc_api::desktop::login::LoginState;
use dc_api::desktop::mic::{Headset, Keep, MicReading, Quality};
use dc_api::desktop::service::{Command, Event, MicCommand, TrayStatus};
use dc_api::desktop::tray::{TrayEvent, TrayItem};
use dc_app::route::Route;
use dc_app::screens::settings::{
    ALERTS, ALERTS_NONE, ALERTS_OS, ALERTS_SUB, LOGIN, LOGIN_BLOCKED, LOGIN_OS, LOGIN_SUB,
    LOGIN_WAIT, TRAY, TRAY_CLICK, TRAY_CLICK_SUB, TRAY_MARK, TRAY_MARK_SUB, TRAY_NONE, TRAY_OS,
    TRAY_SUB, login_refused,
};
use dc_app::view::tray_batteries::{TrayBattery, TrayList};
use rig::Rig;

fn settings() -> Rig {
    Rig::state("settings.dark")
}

fn login(read: Result<LoginState, DesktopError>) -> Event {
    Event::Login {
        asked: None,
        change: Ok(()),
        read,
    }
}

/// The menu of the last `ShowTray` the app sent.
fn last_menu(commands: &[Command]) -> Option<Vec<TrayItem>> {
    commands.iter().rev().find_map(|c| match c {
        Command::ShowTray(model) => Some(model.items.clone()),
        Command::Notify(_)
        | Command::HideTray
        | Command::SetLogin(_)
        | Command::Players(_)
        | Command::Mic(_)
        | Command::Codec(_)
        | Command::Shortcuts(_)
        | Command::Output { .. }
        | Command::SoundFix(_) => None,
    })
}

fn labels(items: &[TrayItem]) -> Vec<String> {
    items
        .iter()
        .filter_map(|i| match i {
            TrayItem::Action { label, .. } => Some(label.clone()),
            TrayItem::Choice { options, .. } => Some(options.join(" | ")),
            TrayItem::Separator => None,
        })
        .collect()
}

// derived-doc: design/mock/index.html `fGeneral`, scene `settings`: the three rows after
// Appearance, each with its switch on.
#[test]
fn settings_the_three_rows_follow_appearance_with_their_switches() {
    let mut rig = settings();
    let _desktop = rig.mock_desktop();
    assert_eq!(rig.sub_of(TRAY).as_deref(), Some(TRAY_SUB));
    assert_eq!(rig.sub_of(LOGIN).as_deref(), Some(LOGIN_SUB));
    assert_eq!(rig.sub_of(ALERTS).as_deref(), Some(ALERTS_SUB));
    assert_eq!(TRAY, "Show in menu bar / system tray");
    assert_eq!(
        TRAY_SUB,
        "Closing the window keeps Device Center running there."
    );
    assert_eq!(LOGIN, "Open at login");
    assert_eq!(LOGIN_SUB, "Starts in the tray, with no window.");
    assert_eq!(ALERTS, "Low-battery alerts");
    assert_eq!(ALERTS_SUB, "At 20%, 10% and 5%");
    assert!(rig.switch_on(TRAY));
    assert!(rig.switch_on(LOGIN));
    assert!(rig.switch_on(ALERTS));
    let tops: Vec<f32> = ["Appearance", TRAY, LOGIN, ALERTS, "Privacy"]
        .iter()
        .map(|l| rig.text_top(l))
        .collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
}

#[test]
fn tray_os_login_os_alerts_os_with_no_desktop_backend() {
    // The rig's own core has no desktop: this system's case on Windows and macOS (ruling C).
    let rig = settings();
    assert_eq!(rig.sub_of(TRAY).as_deref(), Some(TRAY_OS));
    assert_eq!(rig.sub_of(LOGIN).as_deref(), Some(LOGIN_OS));
    assert_eq!(rig.sub_of(ALERTS).as_deref(), Some(ALERTS_OS));
    assert_eq!(
        TRAY_OS,
        "Device Center cannot show a tray icon on this system yet."
    );
    assert_eq!(
        LOGIN_OS,
        "Device Center cannot open at login on this system yet."
    );
    assert_eq!(
        ALERTS_OS,
        "Device Center cannot show notifications on this system yet."
    );
    // A dash and no switch.
    for title in [TRAY, LOGIN, ALERTS] {
        assert_eq!(
            rig.count_with_role(egui::accesskit::Role::CheckBox, title),
            0,
            "{title}"
        );
    }
}

#[test]
fn tray_none_a_desktop_with_no_tray_says_so_once_it_stops_looking() {
    let mut rig = settings();
    let remote = rig.use_desktop(vec![Event::Notifier(Ok(()))], false);
    assert!(matches!(&remote.commands()[..], [Command::ShowTray(_)]));
    rig.desktop_says(
        &remote,
        Event::Tray(TrayStatus::Failed(DesktopError::NoService)),
    );
    assert_eq!(rig.sub_of(TRAY).as_deref(), Some(TRAY_NONE));
    assert_eq!(
        TRAY_NONE,
        "This desktop has no tray. On GNOME, the AppIndicator extension adds one."
    );
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::CheckBox, TRAY),
        0
    );
    // With no tray to come back from, closing the window quits.
    assert!(!rig.core().close_keeps_running());
}

#[test]
fn login_wait_the_old_value_stays_until_the_system_answers() {
    let mut rig = settings();
    let remote = rig.use_desktop(
        vec![Event::Notifier(Ok(())), login(Ok(LoginState::Off))],
        true,
    );
    remote.commands();
    assert!(!rig.switch_on(LOGIN));
    rig.click(LOGIN);
    assert_eq!(remote.commands(), [Command::SetLogin(true)]);
    assert!(!rig.switch_on(LOGIN), "not on before the system says so");
    assert!(rig.has(LOGIN_WAIT));
    assert_eq!(LOGIN_WAIT, "Waiting for the system to confirm\u{2026}");
    // A second click sends nothing while it waits.
    rig.click(LOGIN);
    assert_eq!(remote.commands(), []);
    rig.desktop_says(
        &remote,
        Event::Login {
            asked: Some(true),
            change: Ok(()),
            read: Ok(LoginState::On),
        },
    );
    assert!(rig.switch_on(LOGIN));
    assert!(!rig.has(LOGIN_WAIT));
}

#[test]
fn login_failed_says_what_is_still_set_and_tries_again() {
    let mut rig = settings();
    let remote = rig.use_desktop(vec![login(Ok(LoginState::Off))], true);
    rig.click(LOGIN);
    remote.commands();
    rig.desktop_says(
        &remote,
        Event::Login {
            asked: Some(true),
            change: Ok(()),
            read: Ok(LoginState::Off),
        },
    );
    let refused = login_refused(false);
    assert_eq!(refused, "The system did not accept the change. Still off.");
    assert!(rig.has(&refused));
    assert!(!rig.switch_on(LOGIN));
    rig.click("Try again");
    assert_eq!(remote.commands(), [Command::SetLogin(true)]);
    assert!(rig.has(LOGIN_WAIT));
    assert!(!rig.has(&refused));
}

#[test]
fn login_blocked_by_the_systems_startup_settings() {
    let mut rig = settings();
    let _remote = rig.use_desktop(vec![login(Ok(LoginState::Blocked))], true);
    assert_eq!(rig.sub_of(LOGIN).as_deref(), Some(LOGIN_BLOCKED));
    assert_eq!(
        LOGIN_BLOCKED,
        "Turned off in your system's startup settings. Turn it on there."
    );
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::CheckBox, LOGIN),
        0
    );
}

#[test]
fn alerts_none_a_desktop_with_no_notification_service() {
    let mut rig = settings();
    let _remote = rig.use_desktop(vec![Event::Notifier(Err(DesktopError::NoService))], true);
    assert_eq!(rig.sub_of(ALERTS).as_deref(), Some(ALERTS_NONE));
    assert_eq!(ALERTS_NONE, "This desktop has no notification service.");
    assert_eq!(
        rig.count_with_role(egui::accesskit::Role::CheckBox, ALERTS),
        0
    );
}

#[test]
fn the_tray_and_alerts_switches_apply_at_once() {
    let mut rig = settings();
    let remote = rig.mock_desktop();
    remote.commands();
    rig.click(TRAY);
    assert!(!rig.switch_on(TRAY));
    assert_eq!(remote.commands(), [Command::HideTray]);
    assert!(
        !rig.core().close_keeps_running(),
        "closing quits with the tray off"
    );
    rig.click(ALERTS);
    assert!(!rig.switch_on(ALERTS));
    rig.click(TRAY);
    assert!(rig.switch_on(TRAY));
    assert!(matches!(&remote.commands()[..], [Command::ShowTray(_)]));
}

#[test]
fn the_tray_menu_follows_the_device_and_its_mode_click_asks_the_device() {
    let mut rig = Rig::state("home.dark");
    let remote = rig.mock_desktop();
    let commands = remote.commands();
    let menu = last_menu(&commands).expect("the menu was sent");
    // derived-doc: design/mock/tray-batteries.js `menu` and the fixture's values (the mock's xm4:
    // battery 72, Noise Cancelling).
    assert_eq!(
        labels(&menu),
        [
            "Studio Cans: 72%",
            "All batteries",
            "Studio Cans",
            "Noise Cancelling | Wind Noise Reduction | Ambient Sound | Off",
            // `fMenuMic` (G118): greyed out until the sound system answers.
            "Mute microphone",
            "Disconnect",
            "Open Device Center",
            "Settings\u{2026}",
            "Quit",
        ]
    );
    let modes = menu
        .iter()
        .find_map(|i| match i {
            TrayItem::Choice {
                action, selected, ..
            } => {
                assert_eq!(*selected, Some(0), "Noise Cancelling is confirmed");
                Some(*action)
            }
            TrayItem::Action { .. } | TrayItem::Separator => None,
        })
        .unwrap();
    // Ambient Sound: the write goes to the device; nothing is shown as applied until it says so.
    rig.desktop_says(&remote, Event::TrayEvent(TrayEvent::Choose(modes, 2)));
    assert!(rig.core().write_pending(rig.device().id));
    let menu = last_menu(&remote.commands()).expect("the menu changed");
    assert!(menu.iter().any(|i| matches!(
        i,
        TrayItem::Choice {
            selected: Some(0),
            enabled: false,
            ..
        }
    )));
}

fn mic_line(menu: &[TrayItem]) -> Option<(String, bool, dc_api::desktop::tray::ActionId)> {
    menu.iter().find_map(|i| match i {
        TrayItem::Action {
            label,
            action,
            enabled,
        } if label.ends_with("microphone") => Some((label.clone(), *enabled, *action)),
        TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => None,
    })
}

fn mic_reading(rig: &Rig, muted: bool) -> MicReading {
    MicReading {
        headsets: std::collections::BTreeMap::from([(
            rig.device().id,
            Headset {
                muted,
                quality: Quality::Call,
            },
        )]),
        keep: Keep::Off,
        other_mic: true,
    }
}

// derived-doc: design/mock/index.html `fMenuMic`, scenes tray-menu, tray-menu-mic-wait,
// tray-menu-muted (proposed 2026-12-06, G118). The sound system is a fake: it is read while the
// tray is shown, a click asks it, and the line changes only when it confirms (rule A5).
#[test]
fn the_tray_mutes_the_microphone_once_the_sound_system_confirms() {
    let mut rig = Rig::state("home.dark");
    let remote = rig.mock_desktop();
    let commands = remote.commands();
    assert!(
        commands.contains(&Command::Mic(MicCommand::Read)),
        "read while the tray is shown: {commands:?}"
    );
    let menu = last_menu(&commands).unwrap();
    let (label, enabled, _) = mic_line(&menu).unwrap();
    assert_eq!(
        (label.as_str(), enabled),
        ("Mute microphone", false),
        "not read yet"
    );
    let reading = mic_reading(&rig, false);
    rig.desktop_says(
        &remote,
        Event::Mic {
            request: None,
            result: Ok(reading),
        },
    );
    let menu = last_menu(&remote.commands()).unwrap();
    let (label, enabled, action) = mic_line(&menu).unwrap();
    assert_eq!((label.as_str(), enabled), ("Mute microphone", true));
    rig.desktop_says(&remote, Event::TrayEvent(TrayEvent::Action(action)));
    let commands = remote.commands();
    let request = commands
        .iter()
        .find_map(|c| match c {
            Command::Mic(MicCommand::SetMute {
                request,
                device,
                mute: true,
            }) if *device == rig.device().id => Some(*request),
            Command::Mic(_)
            | Command::Codec(_)
            | Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Shortcuts(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .unwrap();
    let menu = last_menu(&commands).unwrap();
    assert_eq!(
        mic_line(&menu).map(|(l, e, _)| (l, e)),
        Some(("Mute microphone".to_owned(), false)),
        "greyed out, the old value, while it waits"
    );
    let reading = mic_reading(&rig, true);
    rig.desktop_says(
        &remote,
        Event::Mic {
            request: Some(request),
            result: Ok(reading),
        },
    );
    let menu = last_menu(&remote.commands()).unwrap();
    assert_eq!(
        mic_line(&menu).map(|(l, e, _)| (l, e)),
        Some(("Unmute microphone".to_owned(), true))
    );
}

// derived-doc: `fMenuMic`, scene tray-menu-nomic: left out while music quality is kept.
#[test]
fn the_tray_leaves_the_microphone_out_while_music_quality_is_kept() {
    let mut rig = Rig::state("home.dark");
    let remote = rig.mock_desktop();
    let mut reading = mic_reading(&rig, false);
    reading.keep = Keep::On;
    rig.desktop_says(
        &remote,
        Event::Mic {
            request: None,
            result: Ok(reading),
        },
    );
    let menu = last_menu(&remote.commands()).unwrap();
    assert_eq!(mic_line(&menu), None);
    assert!(labels(&menu).contains(&"Disconnect".to_owned()));
}

// G118(c), coordinator ruling 2026-12-06: the tray reads every 4 s only while it is shown and a
// headset with the line is connected; a page on screen reads every 2 s.
#[test]
fn the_microphone_is_read_only_while_the_tray_or_a_page_shows_it() {
    use dc_app::desktop::mic::{READ_EVERY, TRAY_READ_EVERY};
    let mut rig = Rig::state("home.dark");
    assert_eq!(rig.core().mic_read_every(), None, "no tray yet, on Home");
    let remote = rig.mock_desktop();
    assert_eq!(rig.core().mic_read_every(), Some(TRAY_READ_EVERY));
    rig.show(rig::Screen::Device);
    assert_eq!(rig.core().mic_read_every(), Some(READ_EVERY));
    rig.show(rig::Screen::Home);
    // The tray goes away: the reads stop.
    rig.desktop_says(&remote, Event::TrayEvent(TrayEvent::HostGone));
    assert_eq!(rig.core().mic_read_every(), None);
    // A headset that is not connected is not read for the tray.
    let mut lost = Rig::state("home.dark.stale");
    let _remote = lost.mock_desktop();
    assert_eq!(lost.core().mic_read_every(), None);
}

#[test]
fn the_tray_opens_settings_and_a_device_page() {
    let mut rig = Rig::state("home.dark");
    let remote = rig.mock_desktop();
    let menu = last_menu(&remote.commands()).unwrap();
    let action = |wanted: &str| {
        menu.iter()
            .find_map(|i| match i {
                TrayItem::Action { label, action, .. } if label == wanted => Some(*action),
                TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => None,
            })
            .unwrap()
    };
    rig.desktop_says(
        &remote,
        Event::TrayEvent(TrayEvent::Action(action("Settings\u{2026}"))),
    );
    assert_eq!(rig.route(), Route::Settings);
    rig.desktop_says(
        &remote,
        Event::TrayEvent(TrayEvent::Action(action("Studio Cans: 72%"))),
    );
    assert_eq!(rig.route(), Route::Device(rig.device().id));
}

/// The tray's list of a state of the Batteries mock.
fn list(id: &str) -> TrayList {
    let state = rig::batteries::state(id);
    TrayList::new(&state.own, &state.others, &rig::batteries::now())
}

fn menu_text(list: &TrayList) -> Vec<String> {
    list.shown().iter().map(TrayBattery::line).collect()
}

// derived-doc: design/mock/tray-batteries.js `line` and `LISTS` (approved by the coordinator 2026-12-24),
// over the devices of the Batteries mock: our own first, by name, then the others by name. A low one
// stays in its place.
#[test]
fn the_battery_lines_say_what_the_mock_says() {
    let lines = |id: &str| menu_text(&list(id));
    let (buds, cans) = ("Commute Buds: L 64% \u{b7} R 61%", "Studio Cans: 72%");
    let (pad, game) = ("Sofa Controller: 35%, charging", "Game Headset: 90%");
    let (keys, mouse) = ("Desk Keyboard: Normal", "Desk Mouse: 62%");
    assert_eq!(lines("bat"), [buds, cans, keys, mouse, game, pad]);
    let low = ["Desk Keyboard: Low", "Desk Mouse: 9%, low"];
    assert_eq!(lines("bat-low"), [buds, cans, low[0], low[1], game, pad]);
    assert_eq!(
        lines("bat-many"),
        [
            cans,
            "Den Keyboard: High",
            keys,
            mouse,
            "Drawing Pen: \u{2014}",
            game,
            pad,
            "Travel Mouse: 12%, low"
        ]
    );
    assert_eq!(
        lines("bat-unknown"),
        [
            buds,
            cans,
            "Desk Keyboard: \u{2014}",
            "Drawing Pen: \u{2014}"
        ]
    );
    // Rule A2: the last known values say from when they are.
    assert_eq!(
        lines("bat-silent"),
        [
            buds,
            cans,
            "Desk Keyboard: Normal (14:29)",
            "Desk Mouse: 62% (14:29)"
        ]
    );
    // One that is not connected has no line.
    assert_eq!(lines("bat-stale"), [cans, mouse]);
    assert_eq!(lines("bat-none"), Vec::<String>::new());
}

// derived-doc: design/mock/tray-batteries.js `tip`: the lowest first, three at most, each with its part;
// nothing that is not known now.
#[test]
fn the_hover_text_names_the_lowest_first() {
    let hover = |id: &str| list(id).hover();
    let buds = "Commute Buds: right 61%";
    assert_eq!(
        hover("bat"),
        [
            "Sofa Controller: 35%, charging",
            buds,
            "Desk Mouse: 62%",
            "3 more"
        ]
    );
    // A word is no percentage: it stands after the low percentages, not among them.
    assert_eq!(
        hover("bat-low")[..3],
        [
            "Desk Mouse: 9%",
            "Desk Keyboard: Low",
            "Sofa Controller: 35%, charging"
        ]
    );
    assert_eq!(hover("bat-silent"), [buds, "Studio Cans: 72%"]);
    assert_eq!(hover("bat-none"), Vec::<String>::new());
    assert!(list("bat-low").any_low());
    assert!(!list("bat-silent").any_low());
}

#[test]
fn more_than_eight_are_counted_and_a_low_one_among_them_is_told_of() {
    let state = rig::batteries::state("bat-many");
    let mut others = state.others;
    let mut spare = rig::batteries::mouse(rig::batteries::pct(48));
    spare.id = dc_core::DeviceId::from_bytes([30; 16]);
    spare.name = Some("Spare Mouse".to_owned());
    others.push(spare);
    let list = TrayList::new(&state.own, &others, &rig::batteries::now());
    assert_eq!(list.shown().len(), 8);
    assert_eq!(list.more().as_deref(), Some("1 more, 1 low"));
    assert_eq!(list.head(), "9 connected \u{b7} 1 low");
}

// Off by default; with it on the icon has the mark only while something is low.
#[test]
fn the_icon_is_marked_only_when_it_was_asked_for_and_something_is_low() {
    use dc_api::peripherals::SystemStatus;
    use rig::batteries::{mouse, pct, system};
    let mut rig = settings();
    rig.use_batteries(system(SystemStatus::Listed, vec![mouse(pct(9))]));
    let remote = rig.mock_desktop();
    let model = |remote: &dc_api::desktop::fake::Remote| {
        let commands = remote.commands();
        let mut shown = commands.into_iter().filter_map(|c| match c {
            Command::ShowTray(model) => Some(model),
            Command::Notify(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Shortcuts(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        });
        shown.next_back()
    };
    let plain = model(&remote).unwrap();
    assert!(!plain.marked);
    assert_eq!(plain.hover, ["Desk Mouse: 9%", "Studio Cans: 72%"]);
    assert_eq!(rig.sub_of(TRAY_MARK).as_deref(), Some(TRAY_MARK_SUB));
    assert!(!rig.switch_on(TRAY_MARK));
    rig.click(TRAY_MARK);
    assert!(rig.switch_on(TRAY_MARK));
    let marked = model(&remote).unwrap();
    assert!(marked.marked);
    assert_ne!(marked.icons, plain.icons);
    rig.use_batteries(system(SystemStatus::Listed, vec![mouse(pct(62))]));
    assert_eq!(model(&remote).map(|m| m.marked), Some(false));
    // Nothing to mark without the icon.
    rig.click(TRAY);
    assert!(!rig.has(TRAY_MARK));
}

// A menu that is sent again closes while it is open, so it is sent only for something new to see.
#[test]
fn the_tray_lists_the_other_devices_and_is_sent_only_when_they_change() {
    use dc_api::peripherals::SystemStatus;
    use dc_core::{Freshness, Reading};
    use rig::batteries::{at, mouse, pct, system};
    let mut rig = Rig::state("home.dark");
    let remote = rig.mock_desktop();
    let first = last_menu(&remote.commands()).unwrap();
    assert!(!labels(&first).iter().any(|l| l.contains("Mouse")));

    rig.use_batteries(system(SystemStatus::Listed, vec![mouse(pct(62))]));
    let menu = last_menu(&remote.commands()).expect("a device to list");
    let section = ["Studio Cans: 72%", "Desk Mouse: 62%", "All batteries"];
    assert!(labels(&menu).windows(3).any(|w| w == section), "{menu:?}");

    // The same level, read again a minute later, and the clock moving on.
    let mut again = mouse(pct(62));
    if let Reading::Value { freshness, .. } = &mut again.batteries[0].reading {
        *freshness = Freshness::Snapshot {
            read_at: at("14:32"),
        };
    }
    rig.use_batteries(system(SystemStatus::Listed, vec![again]));
    assert_eq!(last_menu(&remote.commands()), None, "nothing new to see");

    rig.use_batteries(system(SystemStatus::Listed, vec![mouse(pct(61))]));
    let menu = last_menu(&remote.commands()).expect("a new level");
    assert!(labels(&menu).contains(&"Desk Mouse: 61%".to_owned()));

    let all = menu
        .iter()
        .find_map(|i| match i {
            TrayItem::Action { label, action, .. } if label == "All batteries" => Some(*action),
            TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => None,
        })
        .unwrap();
    rig.desktop_says(&remote, Event::TrayEvent(TrayEvent::Action(all)));
    assert_eq!(rig.route(), Route::Batteries);
}

// ---- Windows and macOS: the batteries beside the icon, behind a switch that is off ----

/// Settings as on Windows and macOS, with the tray icon shown.
fn beside_the_icon() -> (Rig, dc_api::desktop::fake::Remote) {
    let mut rig = settings();
    rig.core_mut().set_knows_icon_place(true);
    let remote = rig.mock_desktop();
    rig.set_close_mode(dc_app::CloseMode::Hide, false);
    (rig, remote)
}

fn click_on_the_icon(rig: &mut Rig, remote: &dc_api::desktop::fake::Remote) -> bool {
    let place = dc_api::desktop::tray::IconPlace {
        x: 1600,
        y: 1040,
        width: 24,
        height: 40,
    };
    assert!(remote.emit(Event::TrayEvent(TrayEvent::ActivateAt(place))));
    shows(&rig.step_commands())
}

#[test]
fn while_the_switch_is_off_there_is_no_second_window_and_a_click_opens_the_app() {
    let (mut rig, remote) = beside_the_icon();
    assert_eq!(rig.sub_of(TRAY_CLICK).as_deref(), Some(TRAY_CLICK_SUB));
    assert!(!rig.switch_on(TRAY_CLICK));
    assert!(!rig.keeps_tray_batteries());
    rig.close_window();
    assert!(!rig.keeps_tray_batteries());
    assert!(rig.is_hidden());
    assert!(
        click_on_the_icon(&mut rig, &remote),
        "the app's window comes up"
    );
    assert!(!rig.keeps_tray_batteries());
}

#[test]
fn the_switch_makes_the_second_window_at_once_and_takes_it_away() {
    let (mut rig, remote) = beside_the_icon();
    rig.click(TRAY_CLICK);
    assert!(rig.switch_on(TRAY_CLICK));
    assert!(rig.keeps_tray_batteries());
    rig.close_window();
    assert!(rig.is_hidden());
    assert!(
        !click_on_the_icon(&mut rig, &remote),
        "the app's window stays away"
    );
    assert!(rig.is_hidden());
    // Back on Settings, off again.
    assert!(remote.emit(Event::TrayEvent(TrayEvent::Activate)));
    rig.step();
    rig.click(TRAY_CLICK);
    assert!(!rig.keeps_tray_batteries());
    // Without the icon there is nothing to click.
    rig.click(TRAY_CLICK);
    rig.click(TRAY);
    assert!(!rig.has(TRAY_CLICK));
    assert!(!rig.keeps_tray_batteries());
}

#[test]
fn linux_has_no_switch_for_what_it_cannot_show() {
    let mut rig = settings();
    rig.core_mut().set_knows_icon_place(false);
    let _desktop = rig.mock_desktop();
    assert!(rig.has(TRAY_MARK) && !rig.has(TRAY_CLICK));
}

// ---- Windows and macOS: the window hides in the tray (its event loop runs the tray) ----

fn hides(commands: &[egui::ViewportCommand]) -> bool {
    commands.contains(&egui::ViewportCommand::Visible(false))
}

fn shows(commands: &[egui::ViewportCommand]) -> bool {
    commands.contains(&egui::ViewportCommand::Visible(true))
}

#[test]
fn closing_hides_the_window_in_the_tray_and_the_tray_brings_it_back() {
    let mut rig = Rig::state("home.dark");
    let remote = rig.mock_desktop();
    rig.set_close_mode(dc_app::CloseMode::Hide, false);
    // The fake's queue is bounded: take what the frames so far sent.
    drop(remote.commands());
    let commands = rig.close_window();
    assert!(
        commands.contains(&egui::ViewportCommand::CancelClose),
        "{commands:?}"
    );
    assert!(hides(&commands), "{commands:?}");
    assert!(rig.is_hidden());
    assert!(rig.core().close_keeps_running(), "the links stay up");
    rig.step();
    // The one-time notice, as on Linux.
    let notices = |r: &dc_api::desktop::fake::Remote| {
        r.commands()
            .iter()
            .filter(|c| matches!(c, Command::Notify(_)))
            .count()
    };
    let mut sent = notices(&remote);
    assert_eq!(sent, 1);
    // Hidden again later: no second notice.
    assert!(remote.emit(Event::TrayEvent(TrayEvent::Activate)));
    let commands = rig.step_commands();
    assert!(shows(&commands), "{commands:?}");
    assert!(!rig.is_hidden());
    rig.close_window();
    assert!(rig.is_hidden());
    rig.step();
    sent += notices(&remote);
    assert_eq!(sent, 1);
}

#[test]
fn a_hidden_window_comes_back_when_the_tray_fails() {
    let mut rig = Rig::state("home.dark");
    let remote = rig.use_desktop(
        vec![Event::Notifier(Ok(())), Event::Tray(TrayStatus::Shown)],
        false,
    );
    rig.set_close_mode(dc_app::CloseMode::Hide, false);
    rig.close_window();
    assert!(rig.is_hidden());
    assert!(remote.emit(Event::TrayEvent(TrayEvent::HostGone)));
    let commands = rig.step_commands();
    assert!(shows(&commands), "{commands:?}");
    assert!(!rig.is_hidden());
}

#[test]
fn a_window_that_starts_in_the_tray_hides_unless_the_tray_cannot_show() {
    let mut rig = Rig::state("home.dark");
    drop(rig.mock_desktop());
    rig.set_close_mode(dc_app::CloseMode::Hide, true);
    assert!(hides(&rig.step_commands()));
    assert!(rig.is_hidden());

    // With no tray (here: none at all) the window stays up.
    let mut rig = Rig::state("home.dark");
    rig.set_close_mode(dc_app::CloseMode::Hide, true);
    let commands = rig.step_commands();
    assert!(!hides(&commands), "{commands:?}");
    assert!(!rig.is_hidden());
}

#[test]
fn quit_from_the_tray_closes_a_hidden_window() {
    let mut rig = Rig::state("home.dark");
    let remote = rig.mock_desktop();
    rig.set_close_mode(dc_app::CloseMode::Hide, false);
    rig.close_window();
    let menu = last_menu(&remote.commands()).unwrap();
    let quit = menu
        .iter()
        .find_map(|i| match i {
            TrayItem::Action { label, action, .. } if label == "Quit" => Some(*action),
            TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => None,
        })
        .unwrap();
    assert!(remote.emit(Event::TrayEvent(TrayEvent::Action(quit))));
    let mut closed = false;
    for _ in 0..200 {
        rig.drive_ms(50);
        if rig.step_commands().contains(&egui::ViewportCommand::Close) {
            closed = true;
            break;
        }
    }
    assert!(closed, "Quit closes the window once the links are closed");
    assert!(!rig.core().close_keeps_running());
}

#[test]
fn on_linux_closing_lets_the_window_close_and_hides_nothing() {
    let mut rig = Rig::state("home.dark");
    drop(rig.mock_desktop());
    let commands = rig.close_window();
    assert!(
        !commands.contains(&egui::ViewportCommand::CancelClose),
        "{commands:?}"
    );
    assert!(!hides(&commands));
    assert!(!rig.is_hidden());
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use dc_api::desktop::fake::Remote;

    use super::*;

    /// One picture per scene, `tray_<scene>_dark.png`.
    fn scene(name: &str, build: impl FnOnce() -> (Rig, Option<Remote>)) {
        let mut results = egui_kittest::SnapshotResults::new();
        let (mut rig, _remote) = build();
        rig.snapshot(&format!("tray_{name}_dark"));
        results.extend(rig.take_snapshot_results());
    }

    // Windows and macOS: the switch for the batteries beside the icon.
    #[test]
    fn tray_settings_click() {
        scene("settings_click", || {
            let (rig, remote) = beside_the_icon();
            (rig, Some(remote))
        });
    }

    #[test]
    fn tray_settings() {
        scene("settings", || {
            let mut rig = settings();
            let remote = rig.mock_desktop();
            (rig, Some(remote))
        });
    }

    #[test]
    fn tray_os() {
        scene("os", || (settings(), None));
    }

    #[test]
    fn tray_none() {
        scene("none", || {
            let mut rig = settings();
            let remote = rig.use_desktop(
                vec![Event::Notifier(Ok(())), login(Ok(LoginState::On))],
                false,
            );
            rig.desktop_says(
                &remote,
                Event::Tray(TrayStatus::Failed(DesktopError::NoService)),
            );
            (rig, Some(remote))
        });
    }

    #[test]
    fn tray_login_wait() {
        scene("login_wait", || {
            let mut rig = settings();
            let remote = rig.mock_desktop();
            rig.click(LOGIN);
            (rig, Some(remote))
        });
    }

    #[test]
    fn tray_login_failed() {
        scene("login_failed", || {
            let mut rig = settings();
            let remote = rig.mock_desktop();
            rig.click(LOGIN);
            rig.desktop_says(
                &remote,
                Event::Login {
                    asked: Some(false),
                    change: Ok(()),
                    read: Ok(LoginState::On),
                },
            );
            (rig, Some(remote))
        });
    }

    #[test]
    fn tray_login_blocked() {
        scene("login_blocked", || {
            let mut rig = settings();
            let remote = rig.mock_desktop();
            rig.desktop_says(&remote, login(Ok(LoginState::Blocked)));
            (rig, Some(remote))
        });
    }

    #[test]
    fn tray_alerts_none() {
        scene("alerts_none", || {
            let mut rig = settings();
            let remote = rig.mock_desktop();
            rig.desktop_says(&remote, Event::Notifier(Err(DesktopError::NoService)));
            (rig, Some(remote))
        });
    }
}

#[test]
fn a_second_start_shows_the_window_hidden_in_the_tray() {
    let mut rig = Rig::state("home.dark");
    drop(rig.mock_desktop());
    rig.set_close_mode(dc_app::CloseMode::Hide, false);
    rig.close_window();
    assert!(rig.is_hidden());
    let _answer = rig.start_again();
    let commands = rig.step_commands();
    assert!(shows(&commands), "{commands:?}");
    assert!(commands.contains(&egui::ViewportCommand::Focus));
    assert!(!rig.is_hidden());
}
