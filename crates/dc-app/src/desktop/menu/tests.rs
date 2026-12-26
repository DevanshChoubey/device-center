use dc_api::{ListeningMode, Silence};
use dc_core::{Freshness, Part, PartReading, Reading, Timestamp, WriteState};

use super::*;
use crate::view::fixtures::{
    at, commute_buds, gym_buds, live_at, lost, now, percent, setting, studio_cans,
};

fn facts<'a>(
    devices: &'a [DeviceSnapshot],
    write_pending: &'a dyn Fn(DeviceId) -> bool,
    link_request: &'a dyn Fn(DeviceId) -> Option<LinkRequest>,
) -> Facts<'a> {
    Facts {
        devices,
        write_pending,
        link_request,
        mic: &|_| None,
    }
}

const NO: &dyn Fn(DeviceId) -> bool = &|_| false;
const NONE: &dyn Fn(DeviceId) -> Option<LinkRequest> = &|_| None;

/// The menu with the batteries of the app's own devices on top.
fn items(facts: &Facts<'_>, actions: &mut Actions) -> Vec<TrayItem> {
    super::items(facts, &TrayList::new(facts.devices, &[], &now()), actions)
}

/// The menu as text: one line per item, "-" for a separator, "(x)" for a greyed-out line, and a
/// choice as "[Mode] Other" with the ticked one in brackets.
fn text(items: &[TrayItem]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            TrayItem::Action { label, enabled, .. } => {
                if *enabled {
                    label.clone()
                } else {
                    format!("({label})")
                }
            }
            TrayItem::Choice {
                options,
                selected,
                enabled,
                ..
            } => {
                let line = options
                    .iter()
                    .enumerate()
                    .map(|(i, o)| {
                        if Some(i) == *selected {
                            format!("[{o}]")
                        } else {
                            o.clone()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" | ");
                if *enabled { line } else { format!("({line})") }
            }
            TrayItem::Separator => "-".to_owned(),
        })
        .collect()
}

fn action_of(items: &[TrayItem], wanted: &str) -> ActionId {
    items
        .iter()
        .find_map(|i| match i {
            TrayItem::Action { label, action, .. } if label == wanted => Some(*action),
            TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => None,
        })
        .unwrap()
}

fn modes_of(items: &[TrayItem]) -> ActionId {
    items
        .iter()
        .find_map(|i| match i {
            TrayItem::Choice { action, .. } => Some(*action),
            TrayItem::Action { .. } | TrayItem::Separator => None,
        })
        .unwrap()
}

// derived-doc: design/mock/tray-batteries.js `menu` (scene `tb-menu-three`; approved 2026-12-24), which moved the
// levels of index.html's `fMenu` (scene `tray-menu`) to the top; the mute line needs the sound system.
#[test]
fn connected_audio_devices_then_connect_lines_then_the_app() {
    // The fixture's earbuds list no modes (a model whose listening control is not ported shows
    // none); give them the XM4's four, as the mock's earbuds have.
    let mut buds = commute_buds();
    buds.listening_modes = studio_cans(0).listening_modes;
    let devices = vec![studio_cans(80), buds, gym_buds()];
    let mut actions = Actions::default();
    let items = self::items(&facts(&devices, NO, NONE), &mut actions);
    assert_eq!(
        text(&items),
        [
            "Commute Buds: L 64% \u{b7} R 61%",
            "Studio Cans: 80%",
            "All batteries",
            "-",
            "(Studio Cans)",
            "[Noise Cancelling] | Wind Noise Reduction | Ambient Sound | Off",
            "Disconnect",
            "-",
            "(Commute Buds)",
            "Noise Cancelling | Wind Noise Reduction | [Ambient Sound] | Off",
            "Disconnect",
            "-",
            "Connect Gym Buds",
            "-",
            "Open Device Center",
            "Settings\u{2026}",
            "Quit",
        ]
    );
}

#[test]
fn a_model_with_no_modes_has_no_mode_line() {
    let devices = [commute_buds()];
    let mut actions = Actions::default();
    let items = self::items(&facts(&devices, NO, NONE), &mut actions);
    assert_eq!(
        text(&items)[..5],
        [
            "Commute Buds: L 64% \u{b7} R 61%",
            "All batteries",
            "-",
            "(Commute Buds)",
            "Disconnect"
        ]
    );
}

#[test]
fn with_no_devices_only_the_app_lines_are_left() {
    let mut actions = Actions::default();
    let items = self::items(&facts(&[], NO, NONE), &mut actions);
    assert_eq!(
        text(&items),
        ["Open Device Center", "Settings\u{2026}", "Quit"]
    );
}

#[test]
fn a_lost_device_shows_no_old_values_only_connect() {
    let devices = [lost(studio_cans(80))];
    let mut actions = Actions::default();
    let items = self::items(&facts(&devices, NO, NONE), &mut actions);
    assert_eq!(
        text(&items),
        [
            "Connect Studio Cans",
            "-",
            "Open Device Center",
            "Settings\u{2026}",
            "Quit"
        ]
    );
}

#[test]
fn a_silent_link_shows_from_when_its_level_is_and_no_modes() {
    let mut cans = studio_cans(80);
    cans.silence = Silence::Silent {
        last_frame: at("2026-11-25T14:31:00Z"),
    };
    let devices = [cans];
    let mut actions = Actions::default();
    let items = self::items(&facts(&devices, NO, NONE), &mut actions);
    assert_eq!(
        text(&items)[..5],
        [
            "Studio Cans: 80% (14:31)",
            "All batteries",
            "-",
            "(Studio Cans)",
            "Disconnect"
        ]
    );
}

#[test]
fn a_stale_battery_says_from_when_it_is_and_an_unread_one_is_a_dash() {
    let mut buds = commute_buds();
    buds.battery[1] = PartReading {
        part: Part::Right,
        reading: Reading::Value {
            value: percent(61, None),
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        },
    };
    let mut cans = studio_cans(80);
    cans.battery.clear();
    let devices = [buds, cans];
    let mut actions = Actions::default();
    let lines = text(&items(&facts(&devices, NO, NONE), &mut actions));
    assert!(
        lines.contains(&"Commute Buds: L 64% \u{b7} R 61% (14:29)".to_owned()),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"Studio Cans: \u{2014}".to_owned()),
        "{lines:?}"
    );
}

#[test]
fn a_mode_change_waiting_keeps_the_confirmed_mode_ticked_and_greys_the_choice() {
    let mut cans = studio_cans(80);
    cans.listening = Reading::Value {
        value: WriteState::Pending {
            requested: setting(ListeningMode::Off),
            last_confirmed: setting(ListeningMode::NoiseCancelling),
            since: Timestamp::from_millis(0),
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let devices = [cans];
    let mut actions = Actions::default();
    let lines = text(&items(&facts(&devices, NO, NONE), &mut actions));
    assert_eq!(
        lines[4],
        "([Noise Cancelling] | Wind Noise Reduction | Ambient Sound | Off)"
    );
    // A request the core has not seen answered greys it out too.
    let devices = [studio_cans(80)];
    let lines = text(&items(&facts(&devices, &|_| true, NONE), &mut actions));
    assert!(lines[4].starts_with('('), "{lines:?}");
}

#[test]
fn a_mode_not_known_ticks_nothing() {
    let mut cans = studio_cans(80);
    cans.listening = Reading::Value {
        value: WriteState::Confirmed(setting(ListeningMode::Wind)),
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    cans.listening_modes = &[ListeningMode::NoiseCancelling, ListeningMode::Off];
    let devices = [cans];
    let mut actions = Actions::default();
    let items = self::items(&facts(&devices, NO, NONE), &mut actions);
    assert_eq!(text(&items)[4], "Noise Cancelling | Off");
}

#[test]
fn a_waiting_connect_or_disconnect_greys_its_line() {
    let devices = [studio_cans(80), gym_buds()];
    let waiting: &dyn Fn(DeviceId) -> Option<LinkRequest> = &|id| {
        Some(if id == studio_cans(0).id {
            LinkRequest::Disconnecting
        } else {
            LinkRequest::Connecting
        })
    };
    let mut actions = Actions::default();
    let lines = text(&items(&facts(&devices, NO, waiting), &mut actions));
    assert!(lines.contains(&"(Disconnect)".to_owned()), "{lines:?}");
    assert!(
        lines.contains(&"(Connect Gym Buds)".to_owned()),
        "{lines:?}"
    );
    // A finished one does not.
    let done: &dyn Fn(DeviceId) -> Option<LinkRequest> = &|_| Some(LinkRequest::ConnectFailed);
    let lines = text(&items(&facts(&devices, NO, done), &mut actions));
    assert!(lines.contains(&"Disconnect".to_owned()), "{lines:?}");
    assert!(lines.contains(&"Connect Gym Buds".to_owned()), "{lines:?}");
}

#[test]
fn clicks_ask_for_the_change_from_the_confirmed_value() {
    let cans = studio_cans(80);
    let id = cans.id;
    let devices = [cans, gym_buds()];
    let f = facts(&devices, NO, NONE);
    let mut actions = Actions::default();
    let items = self::items(&f, &mut actions);
    let modes = modes_of(&items);
    // Ambient Sound is the third mode.
    assert_eq!(
        click(TrayEvent::Choose(modes, 2), &actions, &f),
        Some(Click::Write(
            id,
            Setting::Listening(setting(ListeningMode::Ambient))
        ))
    );
    // The confirmed mode asks for nothing; nor does an index past the end.
    assert_eq!(click(TrayEvent::Choose(modes, 0), &actions, &f), None);
    assert_eq!(click(TrayEvent::Choose(modes, 9), &actions, &f), None);
    assert_eq!(
        click(
            TrayEvent::Action(action_of(&items, "Disconnect")),
            &actions,
            &f
        ),
        Some(Click::Link(id, false))
    );
    assert_eq!(
        click(
            TrayEvent::Action(action_of(&items, "Connect Gym Buds")),
            &actions,
            &f
        ),
        Some(Click::Link(gym_buds().id, true))
    );
    assert_eq!(
        click(
            TrayEvent::Action(action_of(&items, "Studio Cans: 80%")),
            &actions,
            &f
        ),
        Some(Click::Battery(id))
    );
    assert_eq!(click(TrayEvent::Activate, &actions, &f), Some(Click::Open));
    assert_eq!(
        click(
            TrayEvent::Action(action_of(&items, "Open Device Center")),
            &actions,
            &f
        ),
        Some(Click::Open)
    );
    assert_eq!(
        click(
            TrayEvent::Action(action_of(&items, "Settings\u{2026}")),
            &actions,
            &f
        ),
        Some(Click::Settings)
    );
    assert_eq!(
        click(TrayEvent::Action(action_of(&items, "Quit")), &actions, &f),
        Some(Click::Quit)
    );
    assert_eq!(click(TrayEvent::HostGone, &actions, &f), None);
    assert_eq!(click(TrayEvent::Action(ActionId(999)), &actions, &f), None);
}

#[test]
fn a_click_on_a_menu_drawn_before_a_change_asks_for_nothing_that_no_longer_applies() {
    let devices = [studio_cans(80)];
    let mut actions = Actions::default();
    let items = self::items(&facts(&devices, NO, NONE), &mut actions);
    let modes = modes_of(&items);
    let disconnect = action_of(&items, "Disconnect");
    // The link dropped since the menu was drawn.
    let gone = [lost(studio_cans(80))];
    let f = facts(&gone, NO, NONE);
    assert_eq!(click(TrayEvent::Choose(modes, 2), &actions, &f), None);
    assert_eq!(click(TrayEvent::Action(disconnect), &actions, &f), None);
    // A change is waiting.
    let f = facts(&devices, &|_| true, NONE);
    assert_eq!(click(TrayEvent::Choose(modes, 2), &actions, &f), None);
    // The device is no longer listed.
    let f = facts(&[], NO, NONE);
    assert_eq!(click(TrayEvent::Choose(modes, 2), &actions, &f), None);
}

#[test]
fn numbers_are_kept_for_an_action_and_never_given_to_another() {
    let mut actions = Actions::default();
    let a = self::items(&facts(&[studio_cans(80)], NO, NONE), &mut actions);
    let b = self::items(
        &facts(&[gym_buds(), studio_cans(70)], NO, NONE),
        &mut actions,
    );
    assert_eq!(action_of(&a, "Quit"), action_of(&b, "Quit"));
    assert_eq!(action_of(&a, "Disconnect"), action_of(&b, "Disconnect"));
    assert_ne!(
        action_of(&b, "Connect Gym Buds"),
        action_of(&a, "Disconnect")
    );
}

// derived-doc: design/mock/index.html `fMenuMic` and scenes tray-menu, tray-menu-muted,
// tray-menu-mic-wait (proposed 2026-12-06, G118): after the modes, before Disconnect.
#[test]
fn the_microphone_line_says_what_a_click_does_and_asks_for_the_other_value() {
    let devices = [studio_cans(72)];
    let id = devices[0].id;
    let line = |muted, enabled| move |_: DeviceId| Some(TrayMic { muted, enabled });
    let mut actions = Actions::default();
    let unmuted = line(false, true);
    let f = Facts {
        mic: &unmuted,
        ..facts(&devices, NO, NONE)
    };
    let menu = text(&items(&f, &mut actions));
    let at = menu.iter().position(|l| l == "Mute microphone").unwrap();
    assert_eq!(menu.get(at + 1).map(String::as_str), Some("Disconnect"));
    assert!(
        menu.get(at - 1)
            .is_some_and(|l| l.contains("Noise Cancelling"))
    );
    let mic = actions.id(TrayAction::Mic(id));
    assert_eq!(
        click(TrayEvent::Action(mic), &actions, &f),
        Some(Click::Mute(id, true))
    );
    let muted = line(true, true);
    let f = Facts {
        mic: &muted,
        ..facts(&devices, NO, NONE)
    };
    assert!(text(&items(&f, &mut actions)).contains(&"Unmute microphone".to_owned()));
    assert_eq!(
        click(TrayEvent::Action(mic), &actions, &f),
        Some(Click::Mute(id, false))
    );
    // Greyed out while a change waits or nothing is read: the click asks nothing.
    let waiting = line(false, false);
    let f = Facts {
        mic: &waiting,
        ..facts(&devices, NO, NONE)
    };
    assert!(text(&items(&f, &mut actions)).contains(&"(Mute microphone)".to_owned()));
    assert_eq!(click(TrayEvent::Action(mic), &actions, &f), None);
    // Left out: no line, and a click on an old menu asks nothing.
    let f = facts(&devices, NO, NONE);
    assert!(
        !text(&items(&f, &mut actions))
            .iter()
            .any(|l| l.contains("microphone"))
    );
    assert_eq!(click(TrayEvent::Action(mic), &actions, &f), None);
}

// derived-doc: design/mock/tray-batteries.js `menu` (approved by the coordinator 2026-12-24): every
// battery first, then the rest of the menu.
#[test]
fn the_batteries_come_first_and_a_heading_does_nothing() {
    use dc_api::peripherals::{Charge, Kind, Peripheral, PeripheralBattery, Source};
    let mouse = Peripheral {
        presence: dc_api::peripherals::Presence::Told,
        id: DeviceId::from_bytes([10; 16]),
        name: Some("Desk Mouse".to_owned()),
        kind: Kind::Mouse,
        source: Source::System,
        link: LinkState::Connected {
            since: at("2026-11-25T14:00:00Z"),
        },
        batteries: vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: PeripheralBattery {
                    charge: Charge::Percent(percent(9, None).percent),
                    charging: None,
                },
                freshness: live_at("2026-11-25T14:32:00Z"),
            },
        }],
    };
    let mut actions = Actions::default();
    let devices = [gym_buds(), studio_cans(80)];
    let list = TrayList::new(&devices, &[mouse], &now());
    let items = super::items(&facts(&devices, NO, NONE), &list, &mut actions);
    let lines = text(&items);
    assert_eq!(
        lines[..5],
        [
            "Studio Cans: 80%",
            "Desk Mouse: 9%, low",
            "All batteries",
            "-",
            "(Studio Cans)",
        ]
    );
    assert_eq!(
        lines[lines.len() - 5..],
        [
            "Connect Gym Buds",
            "-",
            "Open Device Center",
            "Settings\u{2026}",
            "Quit"
        ]
    );
    let asks = |label: &str| {
        let id = action_of(&items, label);
        click(TrayEvent::Action(id), &actions, &facts(&devices, NO, NONE))
    };
    assert_eq!(asks("All batteries"), Some(Click::Batteries));
    assert!(matches!(
        asks("Desk Mouse: 9%, low"),
        Some(Click::Battery(_))
    ));
    assert_eq!(asks("Studio Cans"), None);
}

// Connected headphones the battery list does not have (their model is not known) keep a way to their
// page: their name.
#[test]
fn headphones_without_a_line_among_the_batteries_open_their_page_by_their_name() {
    let mut cans = studio_cans(80);
    cans.model = None;
    let id = cans.id;
    let devices = [cans];
    let mut actions = Actions::default();
    let items = items(&facts(&devices, NO, NONE), &mut actions);
    assert_eq!(text(&items)[0], "Studio Cans");
    let name = TrayEvent::Action(action_of(&items, "Studio Cans"));
    let f = facts(&devices, NO, NONE);
    assert_eq!(click(name, &actions, &f), Some(Click::Device(id)));
}

// A time after the last part must not be read as the time of all of them, nor the other way round.
#[test]
fn one_time_for_every_part_stands_after_the_name() {
    let mut buds = commute_buds();
    for reading in &mut buds.battery {
        if let Reading::Value { freshness, .. } = &mut reading.reading {
            *freshness = Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            };
        }
    }
    let devices = [buds];
    let mut actions = Actions::default();
    let lines = text(&items(&facts(&devices, NO, NONE), &mut actions));
    assert_eq!(lines[0], "Commute Buds (14:29): L 64% \u{b7} R 61%");
}

// derived-doc: design/mock/profiles.js `menu` (approved 2026-12-24 by the coordinator, under the owner's delegation).
#[test]
fn scenes_stand_over_the_lines_of_the_app_and_are_grey_while_one_is_put_on() {
    let devices = [gym_buds()];
    let mut actions = Actions::default();
    let plain = items(&facts(&devices, NO, NONE), &mut actions);
    let mut none = plain.clone();
    with_scenes(&mut none, Vec::new(), true, &mut actions);
    assert_eq!(none, plain, "no scene, no heading");

    let scenes = vec![(1, "Office".to_owned()), (2, "Game".to_owned())];
    let mut free = plain.clone();
    with_scenes(&mut free, scenes.clone(), true, &mut actions);
    assert_eq!(
        text(&free),
        [
            "Connect Gym Buds",
            "-",
            "(Scenes)",
            "Office",
            "Game",
            "-",
            "Open Device Center",
            "Settings\u{2026}",
            "Quit",
        ]
    );
    let game = action_of(&free, "Game");
    let now = facts(&devices, NO, NONE);
    assert_eq!(
        click(TrayEvent::Action(game), &actions, &now),
        Some(Click::Scene(2))
    );
    let mut busy = plain;
    with_scenes(&mut busy, scenes, false, &mut actions);
    assert_eq!(text(&busy)[2..5], ["(Scenes)", "(Office)", "(Game)"]);
}

// derived-doc: design/mock/actions.js `menu` (approved 2026-12-25 by the coordinator, under the owner's delegation).
#[test]
fn an_action_that_is_being_done_can_be_stopped_from_the_menu() {
    let devices = [gym_buds()];
    let mut actions = Actions::default();
    let plain = items(&facts(&devices, NO, NONE), &mut actions);
    let mut idle = plain.clone();
    with_stop(&mut idle, None, &mut actions);
    assert_eq!(idle, plain);
    let mut playing = plain;
    with_stop(&mut playing, Some("Sign-off"), &mut actions);
    assert_eq!(
        text(&playing)[..5],
        [
            "Connect Gym Buds",
            "-",
            "Stop Sign-off",
            "-",
            "Open Device Center"
        ]
    );
    let stop = action_of(&playing, "Stop Sign-off");
    let now = facts(&devices, NO, NONE);
    assert_eq!(
        click(TrayEvent::Action(stop), &actions, &now),
        Some(Click::StopAction)
    );
}
