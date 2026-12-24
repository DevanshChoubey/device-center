use dc_api::{ListeningMode, Silence};
use dc_core::{PartReading, Timestamp, WriteState};

use super::*;
use crate::view::fixtures::{
    at, commute_buds, gym_buds, live_at, lost, percent, setting, studio_cans,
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

// derived-doc: design/mock/index.html `fMenu` (scene `tray-menu`), coordinator ruling B
// 2026-12-05; the mute line is left out until the Microphone feature.
#[test]
fn connected_audio_devices_then_connect_lines_then_the_app() {
    // The fixture's earbuds list no modes (a model whose listening control is not ported shows
    // none); give them the XM4's four, as the mock's earbuds have.
    let mut buds = commute_buds();
    buds.listening_modes = studio_cans(0).listening_modes;
    let devices = vec![studio_cans(80), buds, gym_buds()];
    let mut actions = Actions::default();
    let items = items(&facts(&devices, NO, NONE), Vec::new(), &mut actions);
    assert_eq!(
        text(&items),
        [
            "Studio Cans \u{b7} 80%",
            "[Noise Cancelling] | Wind Noise Reduction | Ambient Sound | Off",
            "Disconnect",
            "-",
            "Commute Buds \u{b7} L 64% \u{b7} R 61%",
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
    let items = items(&facts(&devices, NO, NONE), Vec::new(), &mut actions);
    assert_eq!(
        text(&items)[..2],
        ["Commute Buds \u{b7} L 64% \u{b7} R 61%", "Disconnect"]
    );
}

#[test]
fn with_no_devices_only_the_app_lines_are_left() {
    let mut actions = Actions::default();
    let items = items(&facts(&[], NO, NONE), Vec::new(), &mut actions);
    assert_eq!(
        text(&items),
        ["Open Device Center", "Settings\u{2026}", "Quit"]
    );
}

#[test]
fn a_lost_device_shows_no_old_values_only_connect() {
    let devices = [lost(studio_cans(80))];
    let mut actions = Actions::default();
    let items = items(&facts(&devices, NO, NONE), Vec::new(), &mut actions);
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
fn a_silent_link_shows_a_dash_and_no_modes() {
    let mut cans = studio_cans(80);
    cans.silence = Silence::Silent {
        last_frame: at("2026-11-25T14:31:00Z"),
    };
    let devices = [cans];
    let mut actions = Actions::default();
    let items = items(&facts(&devices, NO, NONE), Vec::new(), &mut actions);
    assert_eq!(
        text(&items)[..2],
        ["Studio Cans \u{b7} \u{2014}", "Disconnect"]
    );
}

#[test]
fn a_stale_or_unread_battery_is_left_out_and_none_is_a_dash() {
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
    let lines = text(&items(&facts(&devices, NO, NONE), Vec::new(), &mut actions));
    assert!(
        lines.contains(&"Commute Buds \u{b7} L 64%".to_owned()),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"Studio Cans \u{b7} \u{2014}".to_owned()),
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
    let lines = text(&items(&facts(&devices, NO, NONE), Vec::new(), &mut actions));
    assert_eq!(
        lines[1],
        "([Noise Cancelling] | Wind Noise Reduction | Ambient Sound | Off)"
    );
    // A request the core has not seen answered greys it out too.
    let devices = [studio_cans(80)];
    let lines = text(&items(
        &facts(&devices, &|_| true, NONE),
        Vec::new(),
        &mut actions,
    ));
    assert!(lines[1].starts_with('('), "{lines:?}");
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
    let items = items(&facts(&devices, NO, NONE), Vec::new(), &mut actions);
    assert_eq!(text(&items)[1], "Noise Cancelling | Off");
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
    let lines = text(&items(
        &facts(&devices, NO, waiting),
        Vec::new(),
        &mut actions,
    ));
    assert!(lines.contains(&"(Disconnect)".to_owned()), "{lines:?}");
    assert!(
        lines.contains(&"(Connect Gym Buds)".to_owned()),
        "{lines:?}"
    );
    // A finished one does not.
    let done: &dyn Fn(DeviceId) -> Option<LinkRequest> = &|_| Some(LinkRequest::ConnectFailed);
    let lines = text(&items(&facts(&devices, NO, done), Vec::new(), &mut actions));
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
    let items = items(&f, Vec::new(), &mut actions);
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
            TrayEvent::Action(action_of(&items, "Studio Cans \u{b7} 80%")),
            &actions,
            &f
        ),
        Some(Click::Device(id))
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
    let items = items(&facts(&devices, NO, NONE), Vec::new(), &mut actions);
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
    let a = items(
        &facts(&[studio_cans(80)], NO, NONE),
        Vec::new(),
        &mut actions,
    );
    let b = items(
        &facts(&[gym_buds(), studio_cans(70)], NO, NONE),
        Vec::new(),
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
    let menu = text(&items(&f, Vec::new(), &mut actions));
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
    assert!(text(&items(&f, Vec::new(), &mut actions)).contains(&"Unmute microphone".to_owned()));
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
    assert!(text(&items(&f, Vec::new(), &mut actions)).contains(&"(Mute microphone)".to_owned()));
    assert_eq!(click(TrayEvent::Action(mic), &actions, &f), None);
    // Left out: no line, and a click on an old menu asks nothing.
    let f = facts(&devices, NO, NONE);
    assert!(
        !text(&items(&f, Vec::new(), &mut actions))
            .iter()
            .any(|l| l.contains("microphone"))
    );
    assert_eq!(click(TrayEvent::Action(mic), &actions, &f), None);
}

// derived-doc: design/mock/batteries.js `menu`, scene `menu-bat-low` (approved by the coordinator
// 2026-12-22): after the app's own devices, a greyed-out heading, the devices, "All batteries".
#[test]
fn the_other_devices_come_after_our_own() {
    let mut actions = Actions::default();
    let mouse = DeviceId::from_bytes([10; 16]);
    let others = vec![(mouse, "Desk Mouse: 9%".to_owned())];
    let devices = [gym_buds()];
    let items = items(&facts(&devices, NO, NONE), others, &mut actions);
    assert_eq!(
        text(&items),
        [
            "Connect Gym Buds",
            "-",
            "(Other devices)",
            "Desk Mouse: 9%",
            "All batteries",
            "-",
            "Open Device Center",
            "Settings\u{2026}",
            "Quit",
        ]
    );
    let asks = |label: &str| {
        let id = items.iter().find_map(|i| match i {
            TrayItem::Action {
                label: l, action, ..
            } if l == label => Some(*action),
            TrayItem::Action { .. } | TrayItem::Choice { .. } | TrayItem::Separator => None,
        });
        click(
            TrayEvent::Action(id.unwrap()),
            &actions,
            &facts(&devices, NO, NONE),
        )
    };
    assert_eq!(asks("All batteries"), Some(Click::Batteries));
    assert!(matches!(asks("Desk Mouse: 9%"), Some(Click::Battery(_))));
    assert_eq!(asks("Other devices"), None);
}

// derived-doc: design/mock/profiles.js `menu` (approved 2026-12-24 by the coordinator, under the owner's delegation).
#[test]
fn scenes_stand_over_the_lines_of_the_app_and_are_grey_while_one_is_put_on() {
    let devices = [gym_buds()];
    let mut actions = Actions::default();
    let plain = items(&facts(&devices, NO, NONE), Vec::new(), &mut actions);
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
