//! The app's settings (Task 19): the head, the General group (Appearance, and feature 2's tray,
//! open at login and low-battery alerts, design/mock/index.html `fGeneral`) and the Privacy group.
//!
//! The Privacy rows are facts about this build (what the network is used for, what the log never
//! holds), so they are drawn as they are, with no chevron. The last row
//! opens "Check my device".

use egui::{Rect, Sense, Ui, WidgetInfo, WidgetType, vec2};

use super::Intent;
use super::check::{CheckIntent, check_row};
use crate::core::AppCore;
use crate::core::dark::Stand;
use crate::desktop::{AlertsRow, LoginRow, TrayRow};
use crate::paint::svg::Svgs;
use crate::prefs::Appearance;
use crate::theme::text::HOME_TITLE;
use crate::theme::tokens::Palette;
use crate::view::time::Now;
use crate::view::updates::{self as view, Section};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::galley;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::seg::seg;
use crate::widgets::status_line::{Retry, StatusLine, status_line_in_card};
use crate::widgets::switch::{SwitchState, switch};

/// The page head (`.home-head h1`).
pub const HEAD: &str = "Settings";
/// The title of the General group.
pub const GENERAL: &str = "General";
/// The title of the Appearance row.
pub const APPEARANCE: &str = "Appearance";
/// The title of the group.
pub const PRIVACY: &str = "Privacy";

// derived-doc: design/mock/index.html `fGeneral` (approved by the owner 2026-12-05; the "on this
// system yet" lines approved by the coordinator 2026-12-05, gap G111).
/// The tray row's title.
pub const TRAY: &str = "Show in menu bar / system tray";
/// Its line under the title.
pub const TRAY_SUB: &str = "Closing the window keeps Device Center running there.";
/// Its line on a desktop with no tray (`tray-none`).
pub const TRAY_NONE: &str =
    "This desktop has no tray. On GNOME, the AppIndicator extension adds one.";
/// Its line on a system with no backend yet (`tray-os`).
pub const TRAY_OS: &str = "Device Center cannot show a tray icon on this system yet.";
/// The open-at-login row's title.
pub const LOGIN: &str = "Open at login";
/// Its line under the title.
pub const LOGIN_SUB: &str = "Starts in the tray, with no window.";
/// Its line when the system's startup settings turned it off (`login-blocked`).
pub const LOGIN_BLOCKED: &str = "Turned off in your system's startup settings. Turn it on there.";
/// Its line on a system with no backend yet (`login-os`).
pub const LOGIN_OS: &str = "Device Center cannot open at login on this system yet.";
/// The line while a change waits for the system (`login-wait`).
pub const LOGIN_WAIT: &str = "Waiting for the system to confirm\u{2026}";
/// The title of the row for the batteries at a click on the tray icon, on Windows and macOS
/// (design/mock/tray-batteries.js `click`).
pub const TRAY_CLICK: &str = "Show the batteries when I click the tray icon";
/// Its line.
pub const TRAY_CLICK_SUB: &str =
    "New, and not tried on many computers yet. While off, a click opens this window.";
/// The title of the row for the mark on the tray icon (design/mock/tray-batteries.js `setting`).
pub const TRAY_MARK: &str = "Mark the tray icon when a battery is low";
/// Its line.
pub const TRAY_MARK_SUB: &str = "A red dot on the icon, until no connected device is low.";
/// The alerts row's title.
pub const ALERTS: &str = "Low-battery alerts";
/// Its line under the title.
pub const ALERTS_SUB: &str = "At 20%, 10% and 5%";
/// Its line on a desktop with no notification service (`alerts-none`).
pub const ALERTS_NONE: &str = "This desktop has no notification service.";
/// Its line on a system with no backend yet (`alerts-os`).
pub const ALERTS_OS: &str = "Device Center cannot show notifications on this system yet.";
/// The group of the next two (design/mock/key-notes.js, approved 2026-12-29 by the coordinator, under the owner's delegation).
pub const KEYS: &str = "Keyboards and lights";
/// The row of the note about Caps Lock.
pub const CAPS: &str = "Say when Caps Lock goes on or off";
/// Its line.
pub const CAPS_SUB: &str = "A short note at the bottom of the screen. Only the state of Caps Lock is looked at, never what you type.";
/// Its line on Linux, where the app has no window while it is in the tray.
pub const CAPS_SUB_LINUX: &str = "A short note at the bottom of the screen, while this window is open. Only the state of Caps Lock is looked at, never what you type.";
/// Its line where the desktop has no such windows.
pub const CAPS_NOT_HERE: &str = "This desktop does not let an app show such a note.";
/// Its line on Windows.
pub const CAPS_NOT_SAID: &str = "Windows says it only to a program that listens to what you type, and Device Center never does.";
/// The row of the lights.
pub const DARK: &str = "Lights go off with the screen";
/// Its line where the system does not say it.
pub const DARK_NOT_HERE: &str = "This desktop does not say when the screen goes off.";
/// What such a row shows in the place of a switch.
pub const NOT_HERE: &str = "Not here";

/// The line under [`DARK`]: how many devices it is for.
#[must_use]
pub fn dark_sub((can, lit): (usize, usize)) -> String {
    let how = "They come back when the screen does. Only on devices that do not store it";
    match lit {
        0 => format!("{how}: none is here now."),
        _ => format!("{how}: {can} of {lit} now."),
    }
}

/// What a row with no switch shows at the right.
const DASH: &str = "\u{2014}";

/// The line after a change the system did not take (`login-failed`): "Still on." or "Still off."
pub fn login_refused(on: bool) -> String {
    format!(
        "The system did not accept the change. Still {}.",
        if on { "on" } else { "off" }
    )
}

/// One row of the Privacy group: its title and the value or the line under the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrivacyRow {
    /// The row's title.
    pub title: &'static str,
    /// The value at the right.
    pub value: Option<&'static str>,
    /// The line under the title.
    pub sub: Option<&'static str>,
}

/// The Privacy rows, in the mock's order. The value of "Network" is the one of a run with no
/// updater; [`crate::view::updates::network`] says what it is otherwise.
// derived-doc: design/mock/index.html `pageSettings` (approved 2026-12-23 by the coordinator, under
// the owner's delegation)
pub const PRIVACY_ROWS: [PrivacyRow; 1] = [PrivacyRow {
    title: "Network",
    value: Some("None · works fully offline"),
    sub: None,
}];

/// `.home-head`: padding 26 px 4 px 0, then the h1.
// derived-doc: design/mock/index.html:278-279, commit 2428585
const HEAD_PAD_TOP: f32 = 26.0;
const HEAD_PAD_SIDE: f32 = 4.0;

/// Draws the screen into the page's column (see [`super`]). It shows no state of a device; it
/// reads the theme choice from `core` and returns it again when another one is clicked.
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    ui.add_space(HEAD_PAD_TOP);
    let available = ui.available_width();
    let head = galley(
        ui,
        HEAD,
        HOME_TITLE,
        pal.text,
        available - 2.0 * HEAD_PAD_SIDE,
    );
    let (outer, _) = ui.allocate_exact_size(vec2(available, head.size().y), Sense::hover());
    let rect = Rect::from_min_size(outer.min + vec2(HEAD_PAD_SIDE, 0.0), head.size());
    let response = ui.interact(rect, ui.id().with("dc-settings-head"), Sense::hover());
    // A heading for assistive tools: egui has no heading widget type, so its node is set directly.
    // Its name is the gear's too; the role tells them apart (G34).
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, HEAD));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::Heading);
        // The mock's `<h1>` (design/mock/index.html:751, commit 2428585).
        node.set_level(1);
        node.set_label(HEAD);
    });
    ui.painter().galley(rect.min, head, pal.text);

    let mut intent = general(ui, core, svgs, pal);
    if let Some(keys) = super::settings_keys::show(ui, &core.keys_view(), svgs, pal) {
        intent = Some(keys);
    }
    if let Some(scenes) = super::scenes::settings_group(ui, svgs, pal) {
        intent = Some(scenes);
    }
    if let Some(games) = super::games::settings_group(ui, svgs, pal) {
        intent = Some(games);
    }
    if let Some(actions) = super::actions::settings_group(ui, svgs, pal) {
        intent = Some(actions);
    }
    if let Some(keys) = keys_and_lights(ui, core, svgs, pal) {
        intent = Some(keys);
    }
    if let Some(update) = updates(ui, core, svgs, pal) {
        intent = Some(update);
    }
    group_title(ui, PRIVACY, pal);
    let network = view::network(core.updates.status(), core.automatic_updates());
    group(ui, pal, |ui| {
        let [first] = PRIVACY_ROWS;
        let spec = RowSpec {
            icon: None,
            title: first.title,
            sub: first.sub,
            value: Some(network),
            chevron: false,
            danger: false,
        };
        row(ui, svgs, &spec, pal);
        // design/mock/check.js: in the place of the "Diagnostics log" row, which opened nothing.
        intent = check_row(ui, CheckIntent::Choose, svgs, pal).or(intent.take());
    });
    intent
}

/// The group "Keyboards and lights" (`kn-*`).
fn keys_and_lights(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let caps = if cfg!(target_os = "linux") {
        CAPS_SUB_LINUX
    } else {
        CAPS_SUB
    };
    let caps_not = if cfg!(windows) {
        CAPS_NOT_SAID
    } else {
        CAPS_NOT_HERE
    };
    let dark = dark_sub(core.dark_count());
    let rows = [
        (CAPS, caps, caps_not, core.caps_note()),
        (DARK, dark.as_str(), DARK_NOT_HERE, core.dark_lights()),
    ];
    let mut intent = None;
    group_title(ui, KEYS, pal);
    group(ui, pal, |ui| {
        for (title, sub, not_here, stands) in rows {
            match stands {
                Stand::NotHere => {
                    let spec = RowSpec {
                        value: Some(NOT_HERE),
                        ..plain(title, Some(not_here))
                    };
                    row(ui, svgs, &spec, pal);
                }
                Stand::Switch(on) => {
                    if switch_row(ui, svgs, (title, sub), (on, false), pal) {
                        intent = Some(if title == CAPS {
                            Intent::SetCapsNote(!on)
                        } else {
                            Intent::SetDarkWithScreen(!on)
                        });
                    }
                }
            }
        }
    });
    intent
}

/// The "Updates" group (`fUpdates`): none when this run has no updater.
fn updates(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let status = core.updates.status()?;
    let (at, tz) = core.now();
    let section = view::section(status, &Now { at, tz });
    let automatic = core.automatic_updates();
    let mut intent = None;
    group_title(ui, view::GROUP, pal);
    group(ui, pal, |ui| match &section {
        Section::SoftwareCentre => {
            let spec = plain(view::SOFTWARE_CENTRE, None);
            row(ui, svgs, &spec, pal);
        }
        Section::Check(state) => {
            let words = (view::SWITCH, view::SWITCH_SUB);
            if switch_row(ui, svgs, words, (automatic, false), pal) {
                intent = Some(Intent::SetUpdates(!automatic));
            }
            let spec = plain(&state.title, state.sub.as_deref());
            row_with(ui, svgs, &spec, pal, |ui| {
                // The row lays out from the right.
                for button in state.buttons.iter().rev() {
                    if btn(ui, button.label, BtnKind::Plain, true, true, pal).clicked() {
                        intent = Some(Intent::Update(button.command));
                    }
                }
            });
        }
    });
    intent
}

/// A row with no icon, value or chevron.
fn plain<'a>(title: &'a str, sub: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        icon: None,
        title,
        sub,
        value: None,
        chevron: false,
        danger: false,
    }
}

/// The General group: Appearance, a title and its line at the left and the System / Light / Dark
/// control at the right, System first and the default.
// derived-doc: design/mock/index.html:814-817, commit ae45a25 (`.row.noicon`, `.seg`)
fn general(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let now = core.appearance();
    let mut picked = None;
    let mut intent = None;
    group_title(ui, GENERAL, pal);
    group(ui, pal, |ui| {
        let spec = RowSpec {
            icon: None,
            title: APPEARANCE,
            sub: Some(now.sub()),
            value: None,
            chevron: false,
            danger: false,
        };
        row_with(ui, svgs, &spec, pal, |ui| {
            let labels = Appearance::ALL.map(Appearance::label);
            let on = Appearance::ALL.iter().position(|a| *a == now);
            let clicked = seg(ui, &labels, on, true, pal);
            picked = clicked.and_then(|i| Appearance::ALL.get(i).copied());
        });
        intent = desktop_rows(ui, core, svgs, pal);
    });
    picked
        .filter(|a| *a != now)
        .map(Intent::SetAppearance)
        .or(intent)
}

/// A row with a title, the line under it and a dash at the right: nothing to change here.
fn dash_row(ui: &mut Ui, svgs: &mut Svgs, title: &str, sub: &str, pal: &Palette) {
    row(
        ui,
        svgs,
        &RowSpec {
            icon: None,
            title,
            sub: Some(sub),
            value: Some(DASH),
            chevron: false,
            danger: false,
        },
        pal,
    );
}

/// A row with a switch at what is confirmed; returns whether it was clicked.
fn switch_row(
    ui: &mut Ui,
    svgs: &mut Svgs,
    (title, sub): (&str, &str),
    (on, pending): (bool, bool),
    pal: &Palette,
) -> bool {
    let spec = RowSpec {
        icon: None,
        title,
        sub: Some(sub),
        value: None,
        chevron: false,
        danger: false,
    };
    let state = if on {
        SwitchState::On
    } else {
        SwitchState::Off
    };
    let mut clicked = false;
    row_with(ui, svgs, &spec, pal, |ui| {
        clicked = switch(ui, state, pending, true, pal).clicked();
    });
    clicked && !pending
}

/// The tray, open-at-login and alerts rows (`fGeneral`), each as the desktop reports it.
fn desktop_rows(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let (tray, login, alerts) = core.desktop_rows();
    let mut intent = None;
    match tray {
        TrayRow::Switch(on) => {
            if switch_row(ui, svgs, (TRAY, TRAY_SUB), (on, false), pal) {
                intent = Some(Intent::SetTray(!on));
            }
            // Neither has a meaning without the icon.
            if let Some(click) = core.tray_click().filter(|_| on)
                && switch_row(ui, svgs, (TRAY_CLICK, TRAY_CLICK_SUB), (click, false), pal)
            {
                intent = Some(Intent::SetTrayClick(!click));
            }
            let mark = core.tray_mark();
            if on && switch_row(ui, svgs, (TRAY_MARK, TRAY_MARK_SUB), (mark, false), pal) {
                intent = Some(Intent::SetTrayMark(!mark));
            }
        }
        TrayRow::NoTray => dash_row(ui, svgs, TRAY, TRAY_NONE, pal),
        TrayRow::NotOnThisSystem => dash_row(ui, svgs, TRAY, TRAY_OS, pal),
    }
    match login {
        LoginRow::Unknown => dash_row(ui, svgs, LOGIN, LOGIN_SUB, pal),
        LoginRow::Switch {
            on,
            waiting,
            refused,
        } => {
            if switch_row(ui, svgs, (LOGIN, LOGIN_SUB), (on, waiting), pal) {
                intent = Some(Intent::SetLogin(!on));
            }
            if waiting {
                let line = StatusLine {
                    text: LOGIN_WAIT,
                    error: false,
                    spinning: true,
                    retry: Retry::None,
                };
                status_line_in_card(ui, &line, pal);
            } else if refused {
                let text = login_refused(on);
                let line = StatusLine {
                    text: &text,
                    error: true,
                    spinning: false,
                    retry: Retry::On,
                };
                if status_line_in_card(ui, &line, pal) {
                    intent = Some(Intent::SetLogin(!on));
                }
            }
        }
        LoginRow::Blocked => dash_row(ui, svgs, LOGIN, LOGIN_BLOCKED, pal),
        LoginRow::NotOnThisSystem => dash_row(ui, svgs, LOGIN, LOGIN_OS, pal),
    }
    match alerts {
        AlertsRow::Switch(on) => {
            if switch_row(ui, svgs, (ALERTS, ALERTS_SUB), (on, false), pal) {
                intent = Some(Intent::SetAlerts(!on));
            }
        }
        AlertsRow::NoService => dash_row(ui, svgs, ALERTS, ALERTS_NONE, pal),
        AlertsRow::NotOnThisSystem => dash_row(ui, svgs, ALERTS, ALERTS_OS, pal),
    }
    intent
}
