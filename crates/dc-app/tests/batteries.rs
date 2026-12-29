//! The Batteries page, its sidebar entry and its alerts (design/mock/batteries.js, gap G151; approved
//! by the owner 2026-12-22). Every expected text is derived-doc: what that file draws for the
//! state named, with its names and times (`rig::batteries`).

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test support: a missing node must stop the test"
)]

mod rig;

use dc_api::desktop::service::Command;
use dc_api::peripherals::{Charge, Level, SystemStatus};
use dc_app::route::Route;
use dc_app::view::batteries::{BatteriesPage, Tone, batteries_page};
use dc_core::{Freshness, LinkState, ReadError, Reading};
use egui_kittest::kittest::Queryable as _;
use rig::Rig;
use rig::batteries::{
    STATES, at, buds, cans, charging, keys, mouse, now, other, pct, state, system,
};

/// The page as lines: the head, then each group's title and rows with their values.
fn lines(page: &BatteriesPage) -> Vec<String> {
    let mut lines = vec![page.head.clone()];
    lines.extend(page.note.map(|n| format!("! {} {}", n.bold, n.rest)));
    for group in &page.groups {
        lines.push(format!("# {}", group.title));
        lines.extend(group.rows.iter().map(|row| {
            let values: Vec<String> = row
                .charges
                .iter()
                .map(|c| match c.part {
                    Some(part) => format!("{part} {}", c.text),
                    None => c.text.clone(),
                })
                .collect();
            format!("{} | {} | {}", row.name, row.sub, values.join(" "))
        }));
        lines.extend(
            group
                .looking
                .then(|| "Looking for other devices…".to_owned()),
        );
    }
    lines.extend(page.empty.map(str::to_owned));
    lines
}

const CANS: &str = "Studio Cans | Headphones · live | 72%";
const BUDS: &str = "Commute Buds | Earbuds · live · case not reported | Left 64% Right 61% Case —";
const MOUSE: &str = "Desk Mouse | Mouse · read 1 min ago | 62%";
const KEYS: &str = "Desk Keyboard | Keyboard · read 1 min ago | Normal";
const PAD: &str = "Sofa Controller | Game controller · read 1 min ago · charging | 35%";
const GAME: &str = "Game Headset | Headset · USB dongle · read 1 min ago | 90%";
const OWN: &str = "# Headphones and earbuds";
const OTHERS: &str = "# Other devices";

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table of the mock's states, as long as the mock is"
)]
fn every_state_says_what_the_mock_says() {
    let expect = |id: &str| -> Vec<&str> {
        match id {
            "bat" => vec![
                "6 connected",
                OWN,
                CANS,
                BUDS,
                OTHERS,
                MOUSE,
                KEYS,
                PAD,
                GAME,
            ],
            "bat-low" => vec![
                "6 connected · 2 low",
                OWN,
                CANS,
                BUDS,
                OTHERS,
                "Desk Mouse | Mouse · read 1 min ago | 9%",
                "Desk Keyboard | Keyboard · read 1 min ago | Low",
                PAD,
                GAME,
            ],
            "bat-coarse" => vec![
                "5 connected · 2 low",
                OTHERS,
                "Travel Mouse | Mouse · read 1 min ago | Critical",
                "Den Keyboard | Keyboard · read 1 min ago | Low",
                "Desk Mouse | Mouse · read 1 min ago · charging | Normal",
                "Desk Keyboard | Keyboard · read 1 min ago | High",
                "Spare Mouse | Mouse · read 1 min ago | Full",
            ],
            "bat-unknown" => vec![
                "4 connected",
                OWN,
                CANS,
                BUDS,
                OTHERS,
                "Drawing Pen | Stylus · battery level not reported | —",
                "Desk Keyboard | Keyboard · battery level not reported | —",
            ],
            "bat-stale" => vec![
                "2 connected · 3 not connected",
                OWN,
                CANS,
                OTHERS,
                MOUSE,
                "# Not connected",
                "Desk Keyboard | Keyboard · not connected · values from 14:29 | Normal",
                "Sofa Controller | Game controller · not connected · values from 14:29 | 35%",
                "Drawing Pen | Stylus · not connected · last seen 14:29 | —",
            ],
            "bat-many" => vec![
                "8 connected · 1 low",
                OWN,
                CANS,
                OTHERS,
                MOUSE,
                KEYS,
                PAD,
                GAME,
                "Drawing Pen | Stylus · battery level not reported | —",
                "Travel Mouse | Mouse · read 1 min ago | 12%",
                "Den Keyboard | Keyboard · read 1 min ago | High",
            ],
            "bat-reading" => vec![
                "2 connected",
                OWN,
                CANS,
                BUDS,
                OTHERS,
                "Looking for other devices…",
            ],
            "bat-none" => vec![
                "",
                "Headphones, mice, keyboards and game controllers appear here when they are \
                 connected.",
            ],
            "bat-partly" => vec![
                "4 connected",
                "! Some Bluetooth devices may be missing here. The system's battery service \
                 (UPower) is not running.",
                OWN,
                CANS,
                BUDS,
                OTHERS,
                MOUSE,
                KEYS,
            ],
            "bat-missing" => vec!["2 connected", MISSING, OWN, CANS, BUDS],
            "bat-missing-none" => vec![
                "",
                MISSING,
                "Headphones and earbuds appear here once they are paired.",
            ],
            "bat-silent" => vec![
                "2 connected",
                "! The batteries of other wireless devices are not current. The system's battery \
                 service (UPower) did not answer.",
                OWN,
                CANS,
                BUDS,
                "# Last known",
                "Desk Mouse | Mouse · values from 14:29 | 62%",
                "Desk Keyboard | Keyboard · values from 14:29 | Normal",
            ],
            "bat-os" => vec![
                "2 connected",
                if cfg!(windows) {
                    "! Not every wireless device is listed. The system's own list of batteries is not \
                     read on this system yet, only on Linux. Game controllers and some mice, keyboards \
                     and gaming headsets on USB are read directly."
                } else {
                    "! Only headphones, earbuds and game controllers are listed. The batteries of \
                     other wireless devices are not available on this system yet, only on Linux."
                },
                OWN,
                CANS,
                BUDS,
            ],
            _ => vec!["no expectation"],
        }
    };
    for id in STATES {
        assert_eq!(lines(&state(id).page()), expect(id), "{id}");
    }
}

const MISSING: &str = "! The batteries of other wireless devices cannot be read. The system's \
                       battery service (UPower) is not installed or not running.";

// derived-doc: design/mock/batteries.js `value` (the tooltip) and `isLow`.
#[test]
fn a_battery_is_named_and_coloured_as_the_mock_does() {
    let word = |level| Some(Charge::Level(level));
    let of = |p: dc_api::peripherals::Peripheral| {
        let page = batteries_page(&[], &[p], SystemStatus::Listed, true, &now());
        let charge = page.groups[0].rows[0].charges[0].clone();
        (charge.name, charge.tone, page.low)
    };
    let expect = |name: &str, tone, low| (name.to_owned(), tone, low);
    assert_eq!(of(mouse(pct(31))), expect("Battery 31%", Tone::Plain, 0));
    assert_eq!(of(mouse(pct(30))), expect("Battery 30%", Tone::Mid, 0));
    assert_eq!(of(mouse(pct(16))), expect("Battery 16%", Tone::Mid, 0));
    assert_eq!(of(mouse(pct(15))), expect("Battery 15%", Tone::Low, 1));
    assert_eq!(
        of(charging(mouse(pct(15)))),
        expect("Battery 15%, charging", Tone::Plain, 0)
    );
    assert_eq!(
        of(mouse(pct(9)).gone(at("14:29"))),
        expect("Battery 9%, from 14:29", Tone::Old, 0)
    );
    assert_eq!(
        of(keys(word(Level::Critical))),
        expect(
            "Battery critical; the device gives no percentage",
            Tone::Low,
            1
        )
    );
    assert_eq!(
        of(keys(None)),
        expect("Battery not reported", Tone::Unknown, 0)
    );
}

// Rules A1 and A2: an own device that is not there, or not read, never looks current.
#[test]
fn an_own_device_that_is_not_current_says_so() {
    let row = |device: dc_api::DeviceSnapshot| {
        let page = batteries_page(&[device], &[], SystemStatus::Listed, true, &now());
        let group = &page.groups[0];
        let row = &group.rows[0];
        let value = &row.charges[0];
        (group.title, row.sub.clone(), value.text.clone(), value.tone)
    };
    let mut lost = cans();
    lost.link = LinkState::Lost { at: at("14:29") };
    lost.make_stale(at("14:29"));
    assert_eq!(
        row(lost),
        (
            "Not connected",
            "Headphones · not connected · values from 14:29".to_owned(),
            "72%".to_owned(),
            Tone::Old
        )
    );
    let mut unread = buds();
    unread.battery.clear();
    assert_eq!(
        row(unread),
        (
            "Headphones and earbuds",
            "Earbuds · left not read yet · right not read yet · case not read yet".to_owned(),
            "—".to_owned(),
            Tone::Unknown
        )
    );
    let mut refused = cans();
    refused.battery[0].reading = Reading::Error(ReadError::ConnectionRefused);
    assert_eq!(
        row(refused),
        (
            "Headphones and earbuds",
            "Headphones · battery level could not be read".to_owned(),
            "—".to_owned(),
            Tone::Unknown
        )
    );
}

// A device that is still listed with a value too old to be current (the kernel's list reads some
// levels rarely) dates it and is not counted as low.
#[test]
fn an_old_level_of_a_listed_device_is_not_low() {
    let mut p = mouse(pct(9));
    if let Reading::Value { freshness, .. } = &mut p.batteries[0].reading {
        *freshness = Freshness::Stale { since: at("14:10") };
    }
    let page = batteries_page(&[], &[p], SystemStatus::Listed, true, &now());
    assert_eq!(
        lines(&page),
        [
            "1 connected",
            OTHERS,
            "Desk Mouse | Mouse · values from 14:10 | 9%"
        ]
    );
}

// While the manager starts, or after it failed, "No wireless devices" would be a guess.
#[test]
fn nothing_listed_yet_is_not_no_devices() {
    let page = batteries_page(&[], &[], SystemStatus::Listed, false, &now());
    assert_eq!((page.head.as_str(), page.empty), ("", None));
}

#[test]
fn a_device_without_a_name_is_named_by_its_kind() {
    let mut p = mouse(pct(62));
    p.name = None;
    let page = batteries_page(&[], &[p], SystemStatus::Listed, true, &now());
    assert_eq!(page.groups[0].rows[0].name, "Mouse");
}

/// The app on Studio Cans (a replayed session) and `others`.
fn app(id: &str, status: SystemStatus, others: Vec<dc_api::peripherals::Peripheral>) -> Rig {
    let mut rig = Rig::state(id);
    rig.use_batteries(system(status, others));
    rig
}

#[test]
fn the_sidebar_entry_opens_the_page_and_counts_the_low_ones() {
    let low = vec![
        mouse(pct(9)),
        keys(Some(Charge::Level(Level::Low))),
        other(
            12,
            "Sofa Controller",
            dc_api::peripherals::Kind::GameController,
            pct(35),
        ),
    ];
    let mut rig = app("home.dark", SystemStatus::Listed, low);
    assert_eq!(rig.count("Low"), 1, "the badge");
    rig.click("Batteries");
    assert_eq!(*rig.core().route(), Route::Batteries);
    assert!(rig.has("4 connected · 2 low"));
    // The app's own device leads to its page; the others have none.
    let id = rig.device().id;
    rig.click_first("Studio Cans");
    assert_eq!(*rig.core().route(), Route::Device(id));
}

#[test]
fn the_empty_page_leads_to_the_add_page() {
    let mut rig = Rig::state("home.dark");
    rig.use_batteries(system(SystemStatus::ServiceMissing, vec![]));
    rig.click("Batteries");
    assert!(rig.has("cannot be read"), "the banner");
    assert!(!rig.has("Add headphones or earbuds"), "a device is listed");

    let mut h = bare(state("bat-missing-none").page());
    h.get_by_label("Add headphones or earbuds").click();
    h.run();
    assert_eq!(
        *h.state(),
        Some(dc_app::screens::Intent::Go(Route::AddDevice))
    );
}

/// `page` alone, with the last intent kept.
fn bare(page: BatteriesPage) -> egui_kittest::Harness<'static, Option<dc_app::screens::Intent>> {
    use dc_app::theme::tokens::{Material, ThemeMode, palette};
    let pal = palette(ThemeMode::Dark, Material::Solid);
    let mut svgs = dc_app::paint::svg::Svgs::default();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(700.0, 700.0))
        .build_ui_state(
            move |ui, intent: &mut Option<dc_app::screens::Intent>| {
                if let Some(got) = dc_app::screens::batteries::draw(ui, &page, &mut svgs, &pal) {
                    *intent = Some(got);
                }
            },
            None,
        );
    dc_app::theme::fonts::install(&h.ctx);
    h.run();
    h
}

// The words are the owner's decision of 2026-12-22 (docs/m2-mock-gaps.md G151): a device that gives
// only a word has no number. A percentage has the approved words (`TOASTS.low`, `alert-read`).
#[test]
fn a_low_device_is_alerted_once_and_the_switch_covers_it() {
    let notices = |alerts_on: bool| {
        let mut rig = Rig::state("home.dark");
        let remote = rig.mock_desktop();
        rig.inject_intent(dc_app::screens::Intent::SetAlerts(alerts_on));
        let _ = remote.commands();
        let low = || vec![mouse(pct(9)), keys(Some(Charge::Level(Level::Low)))];
        rig.use_batteries(system(SystemStatus::Listed, low()));
        rig.use_batteries(system(SystemStatus::Listed, low()));
        remote
            .commands()
            .into_iter()
            .filter_map(|c| match c {
                Command::Notify(n) => Some((n.summary, n.body)),
                Command::ShowTray(_)
                | Command::HideTray
                | Command::SetLogin(_)
                | Command::Players(_)
                | Command::Mic(_)
                | Command::Codec(_)
                | Command::Shortcuts(_)
                | Command::SoundFix(_)
                | Command::Output { .. } => None,
            })
            .collect::<Vec<_>>()
    };
    let expect = [
        ("Desk Keyboard battery is low", "Read at 14:31."),
        ("Desk Mouse battery is low", "9% left, read at 14:31."),
    ];
    assert_eq!(
        notices(true),
        expect.map(|(s, b)| (s.to_owned(), b.to_owned()))
    );
    assert_eq!(notices(false), []);
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    fn shot(id: &str, height: f32) {
        let page = state(id).page();
        let name = id.replace("bat", "batteries").replace('-', "_");
        rig::snapshot_screen(&name, height, |ui, svgs, pal| {
            dc_app::testing::freeze_skeleton(ui.ctx(), 7.0);
            dc_app::screens::batteries::draw(ui, &page, svgs, pal);
        });
    }

    // Every state of the mock, dark and light.
    macro_rules! states {
        ($($name:ident: $id:literal, $height:literal;)*) => {
            $(#[test]
            fn $name() {
                shot($id, $height);
            })*
            #[test]
            fn no_state_is_left_out() {
                assert_eq!([$($id),*], STATES);
            }
        };
    }
    states! {
        batteries: "bat", 580.0;
        batteries_low: "bat-low", 580.0;
        batteries_coarse: "bat-coarse", 450.0;
        batteries_unknown: "bat-unknown", 470.0;
        batteries_stale: "bat-stale", 640.0;
        batteries_many: "bat-many", 720.0;
        batteries_reading: "bat-reading", 420.0;
        batteries_none: "bat-none", 420.0;
        batteries_partly: "bat-partly", 540.0;
        batteries_missing: "bat-missing", 370.0;
        batteries_missing_none: "bat-missing-none", 500.0;
        batteries_silent: "bat-silent", 560.0;
        batteries_os: "bat-os", 370.0;
    }

    // `@container grp (max-width: 560px)`: no bars.
    #[test]
    fn batteries_narrow() {
        let page = state("bat").page();
        rig::snapshot_screen("batteries_narrow", 600.0, |ui, svgs, pal| {
            ui.set_width(500.0);
            dc_app::screens::batteries::draw(ui, &page, svgs, pal);
        });
    }

    // The whole window: the entry and its badge in the sidebar, and in the rail.
    fn window(id: &str) {
        let mut rig = app(id, SystemStatus::Listed, state("bat-low").others);
        rig.click("Batteries");
        rig.snapshot(&id.replace("home", "batteries.window"));
    }

    #[test]
    fn batteries_window_dark() {
        window("home.dark");
    }

    #[test]
    fn batteries_window_light() {
        window("home.light");
    }

    #[test]
    fn batteries_rail_760() {
        let mut rig = app("home.dark", SystemStatus::Listed, state("bat-low").others);
        rig.resize(760.0, 640.0, 1.0);
        rig.click("Batteries");
        rig.snapshot("batteries.rail_760.dark");
    }
}

/// The app at 14:32 with a low headset played from its dongle, which the system lists too, and a mouse.
fn with_a_headset_the_system_lists_too() -> (Rig, dc_api::desktop::fake::Remote) {
    use dc_api::headsets::Headsets;
    use dc_api::peripherals::{Kind, Source, peripheral_id};
    use dc_app::headsets::HeadsetHub;

    let recording = "dongle 1038 227e\nentry x 4087-00\nout 00 b0\nin b0 03 0a 03 64 3c 00 00 00 00\n\
                     out 00 20\nin 20 07 01 00\nout 00 a0\nin a0 1e 03 00\n\
                     out 00 32 00\nout 00 32 01\nout 00 32 02\n";
    let clock = dc_core::Clock::fixed(at("14:31"));
    let headsets = Headsets::replay(recording, [0; 32], clock, std::sync::Arc::new(|| {})).unwrap();
    headsets.listed().wait().unwrap();
    // The system's own entry, low as well.
    let mut entry = other(9, "Arctis Nova 7", Kind::Headset, pct(11));
    entry.id = peripheral_id(&[0; 32], Source::System, b"serial 4087-00");

    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        dc_api::testing::ReplayOptions::default(),
        rig::ThemeMode::Dark,
    );
    rig.at("14:32:00");
    let remote = rig.mock_desktop();
    let _ = remote.commands();
    rig.use_headsets(HeadsetHub::on(headsets));
    rig.use_batteries(system(SystemStatus::Listed, vec![entry, mouse(pct(62))]));
    rig.advance_ms(100);
    (rig, remote)
}

// The kernel lists a headset's dongle too (G152): the page, the badge, the tray and the alerts have it
// once, as the headset this app reads. derived-upstream: the frames of docs/headset-id-audit.md: 10 %.
#[test]
fn a_headset_dongle_is_there_once() {
    use dc_api::desktop::tray::TrayItem;

    let (mut rig, remote) = with_a_headset_the_system_lists_too();
    let name = "SteelSeries Arctis Nova 7 Gen 2";
    let row = format!("{name} | Headset · USB dongle · read 1 min ago | 10%");
    let shown = lines(&rig.core().batteries_page());
    assert_eq!(shown[0], "3 connected · 1 low");
    assert_eq!(shown[shown.len() - 3..], [OTHERS, MOUSE, row.as_str()]);
    let tray: Vec<String> = rig
        .core()
        .tray_others()
        .unwrap()
        .rows
        .into_iter()
        .map(|r| r.name)
        .collect();
    assert_eq!(tray, [name, "Desk Mouse"], "the low one first");
    let commands = remote.commands();
    let menu = commands.iter().rev().find_map(|c| match c {
        Command::ShowTray(tray) => Some(tray.items.clone()),
        Command::Notify(_)
        | Command::HideTray
        | Command::SetLogin(_)
        | Command::Players(_)
        | Command::Mic(_)
        | Command::Codec(_)
        | Command::Shortcuts(_)
        | Command::SoundFix(_)
        | Command::Output { .. } => None,
    });
    let (menu, actions): (Vec<String>, Vec<_>) = menu
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            TrayItem::Action { label, action, .. } => Some((label, action)),
            TrayItem::Choice { .. } | TrayItem::Separator => None,
        })
        .unzip();
    let headset = format!("{name}: 10%");
    let low = format!("{headset}, low");
    // By name: the low one does not move up.
    let section = ["Desk Mouse: 62%", low.as_str(), "All batteries"];
    assert!(menu.windows(3).any(|w| w == section), "{menu:?}");
    let told: Vec<String> = commands
        .into_iter()
        .filter_map(|c| match c {
            Command::Notify(notice) => Some(notice.summary),
            Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Mic(_)
            | Command::Codec(_)
            | Command::Shortcuts(_)
            | Command::SoundFix(_)
            | Command::Output { .. } => None,
        })
        .collect();
    assert_eq!(told, [format!("{name} battery is low")]);

    // Its row and its line in the menu open its page; the mouse's line opens the Batteries page.
    let id = rig.core().headsets.list()[0].peripheral.id;
    let mut open = |line: &str| {
        let at = menu.iter().position(|l| l == line).unwrap();
        let event = dc_api::desktop::tray::TrayEvent::Action(actions[at]);
        rig.desktop_says(&remote, dc_api::desktop::service::Event::TrayEvent(event));
        rig.route()
    };
    assert_eq!(open(&low), Route::Device(id));
    assert_eq!(open("Desk Mouse: 62%"), Route::Batteries);
    rig.click(name);
    assert_eq!(rig.route(), Route::Device(id));
}

// Mice and keyboards on USB are read by this app, also where the system's own list is not.
#[test]
fn the_note_does_not_deny_a_usb_mouse_that_is_listed() {
    let mut mouse = other(
        9,
        "Razer Basilisk V3 Pro",
        dc_api::peripherals::Kind::Mouse,
        pct(40),
    );
    let bold = |p: &dc_api::peripherals::Peripheral| {
        let list = [p.clone()];
        let page = batteries_page(&[], &list, SystemStatus::NotOnThisSystem, true, &now());
        page.note.unwrap().bold
    };
    // Windows has one sentence for both, which names the devices on USB in what follows it.
    let on_windows = "Not every wireless device is listed.";
    let (without, with) = if cfg!(windows) {
        (on_windows, on_windows)
    } else {
        (
            "Only headphones, earbuds and game controllers are listed.",
            "Only headphones, earbuds, game controllers and some mice and keyboards on USB are listed.",
        )
    };
    assert_eq!(bold(&mouse), without);
    mouse.source = dc_api::peripherals::Source::InputDevice;
    assert_eq!(bold(&mouse), with);
}

// A controller that is there and does not tell its level is listed with the words of every unknown battery, and says why.
#[test]
fn a_controller_that_does_not_tell_its_level_says_why() {
    use dc_api::peripherals::{Kind, Source};
    let mut pad = other(9, "Sony DualSense", Kind::GameController, pct(40));
    pad.source = Source::GameController;
    pad.batteries[0].reading = dc_core::Reading::Unsupported {
        reason: "it tells its battery only while a game runs".to_owned(),
    };
    let list = [pad];
    let page = batteries_page(&[], &list, SystemStatus::NotOnThisSystem, true, &now());
    let row = page
        .groups
        .iter()
        .flat_map(|g| &g.rows)
        .find(|r| r.name == "Sony DualSense")
        .unwrap();
    assert_eq!(row.sub, "Game controller · battery level not reported");
    assert_eq!(row.charges[0].text, "—");
    assert_eq!(
        row.charges[0].name,
        "Battery: it tells its battery only while a game runs"
    );
}
