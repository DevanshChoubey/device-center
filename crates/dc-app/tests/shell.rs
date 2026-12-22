//! The shell: window, sidebar, main bar and routing, on the XM4 session of the rig.
//!
//! Expected positions, copy and behaviour come from the mock (`derived-doc:
//! design/mock/index.html:<line>, commit 2428585`), never from the app's own output.

#![expect(
    clippy::float_arithmetic,
    reason = "test code: layout maths in points against the mock's CSS"
)]

mod rig;

use dc_app::route::{Route, SubPage};
use dc_app::screens::Intent;
use dc_app::view::device::display_name;
use dc_core::DeviceId;
use egui::{Rect, ViewportCommand, pos2};
use rig::{Rig, Screen};

/// The XM4's name as the sidebar lists it.
fn name(rig: &Rig) -> String {
    display_name(rig.device())
}

/// The XM4's sidebar row: its label starts with the name and goes on with the charge and mode.
fn row_label(rig: &Rig) -> String {
    format!("{}, ", name(rig))
}

/// The mock's window: the sidebar's rectangle, its border included (`.sidebar margin: 10px 0 10px
/// 10px`, `border: 1px`, in a 272 px first column of a 1140 x 780 window).
fn sidebar_inner() -> Rect {
    Rect::from_min_max(
        pos2(10.0 + 1.0, 10.0 + 1.0),
        pos2(272.0 - 1.0, 780.0 - 10.0 - 1.0),
    )
}

#[test]
fn clicking_device_opens_its_page() {
    // derived-doc: design/mock/index.html:783, :875, commit 2428585 (`active = S.view ===
    // "device" && S.dev === d.id`; a click on a row sets the view to the device).
    let mut rig = Rig::state("home.dark");
    assert_eq!(rig.route(), Route::Home);
    assert_eq!(rig.selected("Home"), Some(true));
    rig.click_containing(&row_label(&rig));
    assert_eq!(rig.route(), Route::Device(rig.device().id));
    // derived-doc: design/mock/index.html:795, commit 2428585 (`nav-home` is active only on the home view).
    assert_eq!(rig.selected("Home"), Some(false));
}

#[test]
fn nav_groups_are_listed_with_their_counts_and_an_empty_one_is_not_drawn() {
    // derived-doc: design/mock/index.html:1056-1057, commit 49b3c2b (UX review P0-2): a group
    // heading with no devices is not drawn, and its count follows the group.
    let rig = Rig::state("home.dark");
    assert!(rig.has("Connected 1"), "one device is connected");
    assert!(!rig.has("Not connected"), "no empty Not connected group");
    // A lost link is not connected (`linkUp`, :815): the device is under Not connected alone.
    let rig = Rig::state("home.dark.stale");
    assert!(rig.has("Not connected 1"));
    assert!(!rig.has("Connected 1"), "no empty Connected group");
}

#[test]
fn gear_opens_settings_and_marks_it_active() {
    // derived-doc: design/mock/index.html:398, :839, :880, commit 2428585 (the gear is
    // `aria-label="Settings"`, goes to the settings view and is `active` there).
    let mut rig = Rig::state("home.dark");
    // On the Settings page the page head has the gear's name too (G34), so the gear is asked for
    // by its role.
    let gear = egui::accesskit::Role::Button;
    assert_eq!(rig.selected_with_role(gear, "Settings"), Some(false));
    rig.click("Settings");
    assert_eq!(rig.route(), Route::Settings);
    assert_eq!(rig.selected_with_role(gear, "Settings"), Some(true));
    assert_eq!(rig.selected("Home"), Some(false));
}

#[test]
fn back_capsule_returns_to_device() {
    // derived-doc: design/mock/index.html:849, commit 2428585 (on a sub page the bar holds
    // `.back` with the device's name and `.main-title` with the page's title).
    let mut rig = Rig::state("sound.dark");
    assert_eq!(rig.route(), Route::Sub(rig.device().id, SubPage::Sound));
    let back = rig.rect_of(&format!("Back to {}", name(&rig)));
    let title = rig.rect_of("Page title: Sound");
    // derived-doc: design/mock/index.html:142-143, :147, :152, commit 2428585 (`.main-bar`
    // `top: 12px; left: 20px; gap: 10px; height: 40px`, capsules 36 px high, centred in it;
    // `.main` starts after the 272 px column).
    assert_eq!(back.left(), 272.0 + 20.0);
    assert_eq!(back.top(), 12.0 + (40.0 - 36.0) / 2.0);
    assert_eq!(back.height(), 36.0);
    assert_eq!(title.height(), 36.0);
    assert_eq!(title.top(), back.top());
    assert_eq!(title.left(), back.right() + 10.0);
    rig.click(&format!("Back to {}", name(&rig)));
    assert_eq!(rig.route(), Route::Device(rig.device().id));
    // The device page has no title until it is scrolled; its back capsule goes Home.
    assert_eq!(rig.count("Page title: Sound"), 0);
    assert_eq!(rig.count(&format!("Back to {}", name(&rig))), 0);
    assert_eq!(rig.count("Back to Home"), 1);
}

#[test]
fn a_device_page_has_a_back_capsule_to_home() {
    // derived-doc: design/mock/index.html `devBar` (`.back` with "Home" on every device page, asked
    // for by the owner 2026-12-22, gap G154); `.main-bar` places it as on a sub page, and
    // `.main-bar:not(:empty) + .content` starts the page at 64 px, scrolled or not.
    let mut rig = Rig::state("headphones.dark.ambient");
    let back = rig.rect_of("Back to Home");
    assert_eq!(back.left(), 272.0 + 20.0);
    assert_eq!(back.top(), 14.0);
    assert_eq!(back.height(), 36.0);
    let (start, _) = rig.screen_probe().expect("the page was drawn");
    assert_eq!(start.top(), 64.0);
    rig.scroll(151.0);
    assert_eq!(rig.rect_of("Back to Home"), back, "it stays when scrolled");
    rig.click("Back to Home");
    assert_eq!(rig.route(), Route::Home);
    assert!(!rig.has("Back to"), "Home has no back capsule");
}

#[test]
fn title_capsule_after_150px() {
    // derived-doc: design/mock/index.html:852, :899-900, commit 2428585 (`scrollTop > 150` on a
    // device page puts the device's name in the bar).
    // Ambient Sound confirmed makes the real page tall enough to scroll 206 px (the default one
    // scrolls 122, G39).
    let mut rig = Rig::state("headphones.dark.ambient");
    let title = format!("Page title: {}", name(&rig));
    assert_eq!(rig.count(&title), 0, "not scrolled");
    rig.scroll(100.0);
    assert_eq!(rig.count(&title), 0, "100 px is not past 150");
    rig.scroll(51.0);
    assert_eq!(rig.count(&title), 1, "151 px is past 150");
    let capsule = rig.rect_of(&title);
    // derived-doc: design/mock/index.html:142, commit 2428585, :147 (12 px from the top of `.main`; the
    // capsule is 36 px high in the 40 px bar) and `devBar` (after the back capsule, `gap: 10px`).
    assert_eq!(capsule.left(), rig.rect_of("Back to Home").right() + 10.0);
    assert_eq!(capsule.top(), 14.0);
    assert_eq!(capsule.height(), 36.0);
    rig.scroll(-100.0);
    assert_eq!(rig.count(&title), 0, "back above 150 px");
    // derived-doc: design/mock/index.html:880-881, commit 2428585 (a page change resets the scroll and the bar).
    rig.scroll(200.0);
    assert_eq!(rig.count(&title), 1);
    rig.show(Screen::Home);
    rig.show(Screen::Device);
    assert_eq!(rig.count(&title), 0, "a page starts at the top");
}

#[test]
fn page_column_is_700_wide_centred_and_padded() {
    // derived-doc: design/mock/index.html:155-156, commit 2428585 (`.content` padding 22px
    // 28px 48px; `.content-inner` max-width 700px, margin 0 auto), in the 868 px `.main`
    // (1140 - the 272 px column): 868 - 56 = 812, so 56 px spare on each side of the column. A page
    // with no bar starts at the 22 px, a device page below its bar at 64 (`devBar`, gap G154).
    let home = Rig::state("home.dark");
    let (start, _) = home.screen_probe().expect("the screen was drawn");
    assert_eq!(start.top(), 22.0);
    let mut rig = Rig::state("headphones.dark");
    let (start, _) = rig.screen_probe().expect("the screen was drawn");
    assert_eq!(start.left(), 272.0 + 28.0 + 56.0);
    assert_eq!(start.width(), 700.0);
    assert_eq!(start.top(), 64.0);
    // Scrolled to the end, 48 px of padding are left under the content.
    rig.scroll(5000.0);
    let (_, end) = rig.screen_probe().expect("the screen was drawn");
    assert_eq!(end.bottom(), 780.0 - 48.0);
}

#[test]
fn page_column_starts_at_64_below_a_bar() {
    // derived-doc: design/mock/index.html:157, commit 2428585 (`.main-bar:not(:empty) +
    // .content { padding-top: 64px }`).
    let rig = Rig::state("sound.dark");
    let (start, _) = rig.screen_probe().expect("the screen was drawn");
    assert_eq!(start.top(), 64.0);
    assert_eq!(start.left(), 272.0 + 28.0 + 56.0);
    assert_eq!(start.width(), 700.0);
}

#[test]
fn close_dot_starts_close_flow() {
    // derived-doc: design/mock/index.html:393, commit 2428585 (the window's three dots); the
    // close dot asks the window to close, which `DcApp` answers by closing the links first.
    let mut rig = Rig::state("home.dark");
    let sent = rig.click_and_collect("Close");
    assert!(
        sent.iter().any(|c| matches!(c, ViewportCommand::Close)),
        "{sent:?}"
    );
    assert!(!sent.iter().any(|c| matches!(
        c,
        ViewportCommand::Minimized(_) | ViewportCommand::Maximized(_)
    )));
}

#[test]
fn minimize_and_maximize_dots_send_their_commands() {
    // derived-doc: design/mock/index.html:393, :90, commit 2428585 (yellow and green dots).
    let mut rig = Rig::state("home.dark");
    let sent = rig.click_and_collect("Minimize");
    assert!(
        sent.iter()
            .any(|c| matches!(c, ViewportCommand::Minimized(true)))
    );
    let sent = rig.click_and_collect("Maximize");
    assert!(
        sent.iter()
            .any(|c| matches!(c, ViewportCommand::Maximized(true)))
    );
}

#[test]
fn titlebar_dots_sit_where_the_mock_puts_them() {
    // derived-doc: design/mock/index.html:83, :87-89, commit 2428585 (46 px titlebar with 16 px
    // padding, 12 px dots 8 px apart, inside the sidebar's 1 px border).
    let rig = Rig::state("home.dark");
    let inner = sidebar_inner();
    for (label, step) in [("Close", 0.0), ("Minimize", 20.0), ("Maximize", 40.0)] {
        let dot = rig.rect_of(label);
        let x = inner.left() + 16.0 + step;
        assert_eq!(dot.min, pos2(x, inner.top() + 23.0 - 6.0), "{label}");
        assert_eq!(dot.size(), egui::vec2(12.0, 12.0), "{label}");
    }
}

#[test]
fn sidebar_rows_sit_where_the_mock_puts_them() {
    // derived-doc: design/mock/index.html:87, :92, :96, :125, :129, :136, commit 2428585: the
    // titlebar is 46 px, the search margin 2 + 32 + 8, `.nav` pads 8 px, Home is 40 px high;
    // the foot pads 10 px around a 38 px gear, which is the last item on the right.
    let rig = Rig::state("home.dark");
    let inner = sidebar_inner();
    let home = rig.rect_of("Home");
    assert_eq!(
        home,
        Rect::from_min_max(
            pos2(inner.left() + 8.0, inner.top() + 46.0 + 2.0 + 32.0 + 8.0),
            pos2(inner.right() - 8.0, inner.top() + 46.0 + 42.0 + 40.0)
        )
    );
    let search = rig.rect_of("Search");
    assert_eq!(search.height(), 32.0);
    assert_eq!(search.left(), inner.left() + 12.0);
    assert_eq!(search.top(), inner.top() + 46.0 + 2.0);
    let gear = rig.rect_of("Settings");
    assert_eq!(gear.size(), egui::vec2(38.0, 38.0));
    assert_eq!(gear.right(), inner.right() - 10.0);
    assert_eq!(gear.bottom(), inner.bottom() - 10.0);
    let add = rig.rect_of("Add device");
    assert_eq!(add.height(), 38.0);
    assert_eq!(add.left(), inner.left() + 10.0);
    assert_eq!(add.right(), gear.left() - 8.0);
}

#[test]
fn search_is_drawn_and_inactive() {
    // Gap G12: the mock draws Search; M2 has nothing behind it.
    let mut rig = Rig::state("home.dark");
    assert!(rig.disabled("Search"));
    let before = rig.route();
    rig.click("Search");
    assert_eq!(rig.route(), before);
}

#[test]
fn add_device_is_active_and_opens_the_add_page() {
    // derived-doc: design/mock/index.html:138, :438, commit ad7aa27 (`.add-btn.active`; the
    // button goes to the add view).
    let mut rig = Rig::state("home.dark");
    let button = egui::accesskit::Role::Button;
    assert!(!rig.disabled("Add device"), "drawn and takes a click");
    assert_eq!(rig.selected_with_role(button, "Add device"), Some(false));
    rig.add_click("Add device");
    assert_eq!(rig.route(), Route::AddDevice);
    assert_eq!(rig.selected_with_role(button, "Add device"), Some(true));
}

#[test]
fn a_page_of_a_device_that_is_gone_goes_home() {
    // Gap G30: no device by a guessed name.
    let mut rig = Rig::state("home.dark");
    let gone = DeviceId::from_bytes([0x77; 16]);
    rig.go(Route::Device(gone));
    assert_eq!(rig.route(), Route::Home);
    rig.go(Route::Sub(gone, SubPage::About));
    assert_eq!(rig.route(), Route::Home);
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// The state `id` of the rig, shown as it is, checked against `tests/snapshots/<name>_<theme>.png`.
    fn shot(name: &str, prepare: impl Fn(&mut Rig)) {
        shot_of(name, |theme| format!("home.{theme}"), prepare);
    }

    /// As [`shot`], from the state `id_of(theme)`.
    fn shot_of(name: &str, id_of: impl Fn(&str) -> String, prepare: impl Fn(&mut Rig)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for theme in ["dark", "light"] {
            let mut rig = Rig::state(&id_of(theme));
            prepare(&mut rig);
            rig.snapshot(&format!("shell_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn home() {
        shot("home", |_| {});
    }

    #[test]
    fn device() {
        shot("device", |rig| rig.show(Screen::Device));
    }

    #[test]
    fn sub_page() {
        shot("sub", |rig| rig.show(Screen::Sub(SubPage::Sound)));
    }

    #[test]
    fn scrolled_device() {
        // The real page with Ambient Sound confirmed (the default one scrolls 122 px, short of
        // the capsule's 150, G39), scrolled 200 px.
        shot_of(
            "scrolled",
            |theme| format!("headphones.{theme}.ambient"),
            |rig| rig.scroll(200.0),
        );
    }

    #[test]
    fn settings() {
        shot("settings", |rig| {
            rig.show(Screen::Settings);
            // The desktop of the mock's `settings` scene. The fake's other end is dropped: the
            // picture needs only what it reported.
            drop(rig.mock_desktop());
        });
    }
}

#[test]
fn each_page_draws_with_ids_of_its_own() {
    // CLAUDE.md rule 1: a widget on this page must not animate from another page's state, and
    // egui keys animations by id. A page of the same kind (Sound after Controls) must not share
    // ids with the last one. (Two devices' pages differ by the `DeviceId` in the route's hash,
    // tested in the shell's unit tests; the rig lists one device.)
    let mut rig = Rig::state("headphones.dark");
    let id = rig.device().id;
    let mut seen = Vec::new();
    for route in [
        Route::Device(id),
        Route::Sub(id, SubPage::Sound),
        Route::Sub(id, SubPage::Controls),
        Route::Sub(id, SubPage::Battery),
        Route::Sub(id, SubPage::About),
        Route::Home,
        Route::Settings,
    ] {
        rig.go(route);
        let page = rig.screen_id().expect("the screen was drawn");
        assert!(
            !seen.contains(&page),
            "{route:?} shares ids with another page"
        );
        seen.push(page);
    }
}

#[test]
fn an_intent_from_a_screen_is_applied_after_drawing() {
    // The shell, not the screen, changes the route (the contract in `screens/mod.rs`): Back from
    // a sub page leads to its device, from the device page Home, and Go goes where it says.
    let mut rig = Rig::state("sound.dark");
    let id = rig.device().id;
    assert_eq!(rig.route(), Route::Sub(id, SubPage::Sound));
    rig.inject_intent(Intent::Back);
    assert_eq!(rig.route(), Route::Device(id));
    rig.inject_intent(Intent::Back);
    assert_eq!(rig.route(), Route::Home);
    rig.inject_intent(Intent::Go(Route::Sub(id, SubPage::About)));
    assert_eq!(rig.route(), Route::Sub(id, SubPage::About));
}

// derived-doc: design/mock/index.html:96-98, :795-797, commit 2428585. Layout observed in Google
// Chrome 142 (Linux) on 2026-11-30, `getBoundingClientRect` in the 1140 x 780 `#window`: Home
// 99..139, the "Connected" `.nav-label` 139..178, the first device row 178..230, the
// "Not connected" label 230+ (one device connected here: the XM4's row). Batteries is under Home
// since 2026-12-22 (gap G151, approved by the owner): in design/mock/batteries.js scene `bat`,
// measured the same way in Chromium 159 that day, Home 99..139, Batteries 139..179, "Connected" 179.
#[test]
fn sidebar_labels_follow_the_rows_above_them() {
    let rig = Rig::state("headphones.dark");
    let home = rig.rect_of("Home");
    assert_eq!((home.top(), home.bottom()), (99.0, 139.0));
    let batteries = rig.rect_of("Batteries");
    assert_eq!((batteries.top(), batteries.bottom()), (139.0, 179.0));
    let connected = rig.rect_of("Connected 1");
    assert_eq!(
        connected.top(),
        179.0,
        "Connected starts where Batteries ends"
    );
    // derived-doc: design/mock/index.html:1057, commit 49b3c2b: an empty group is not drawn, so
    // the Not connected heading of a device whose link was lost starts where Batteries ends.
    assert!(!rig.has("Not connected"));
    let stale = Rig::state("headphones.dark.stale");
    let batteries = stale.rect_of("Batteries");
    assert_eq!(
        stale.rect_of("Not connected 1").top(),
        batteries.bottom(),
        "the first group starts where Batteries ends"
    );
}
