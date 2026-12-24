//! A Galaxy device's sub pages. Task 3 holds the dispatch; Task 16 adds the frame helpers and
//! Tasks 6 to 8 own one page each.

use dc_api::DeviceSnapshot;
use egui::Ui;

use super::headphones::footnote_of;
use super::{Intent, bluetooth_error, note_banner};
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::route::SubPage;
use crate::screens::columns;
use crate::theme::tokens::Palette;
use crate::view::device::{LinkView, Scope, fresh_line, link_view_for, model_label};
use crate::view::galaxy::find::find_banner;
use crate::view::galaxy::page::gs_banner;
use crate::view::galaxy::{GalaxyStatus, WriteLine, about_firmware_sub, status};
use crate::view::headphones::{hero_tone, link_banner};
use crate::view::sub::stale_since;
use crate::view::time::{Now, day_time};
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowLoading, RowSpec, row, row_loading};
use crate::widgets::status_line::{Retry, StatusLine, status_line};

/// The width of the firmware version's block (`sk(64, 12, 6)`, design/mock/index.html:1117).
const FIRMWARE_WIDTH: f32 = 64.0;

pub mod about;
pub mod ambient;
pub mod controls;
pub mod ear;
pub mod noise;
pub mod sound;

/// Draws `page` of a Galaxy `device` into the page's column (see [`super`]). The shell calls it
/// for the four Galaxy pages, and for About once `is_galaxy` the device.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    page: SubPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    // A state that replaces the settings (the mock's `gs`) opens every page with its banner
    // (mock :913 `gBanner(d) + pageGSub(d)`, :997-1001) and then shows only the About group
    // (mock :1076), so no page can forget either.
    let (at, tz) = core.now();
    let now = Now { at, tz };
    columns::begin(ui, columns::Sheet::Groups(groups_of(device, page)));
    let mut above = columns::top(ui);
    let stop = find_banner_of(&mut above, core, device, svgs, pal);
    let open = status(device)
        .and_then(|st| gs_banner(device, st, &now, core.link_request(device.id)))
        .and_then(|n| note_banner(&mut above, core, device.id, &n, svgs, pal));
    let open = stop.or(open);
    bluetooth_error(&mut above, core, svgs, pal);
    drop(above);
    // Sound correction is this computer's: a state that replaces the device's settings does not
    // replace it.
    if page == SubPage::SoundCorrection {
        return open.or(crate::screens::soundfix::show(ui, core, device, svgs, pal));
    }
    if gs_about(ui, device, false, svgs, pal) {
        return open;
    }
    // The link's banner opens every Galaxy sub page, once, here (mock :914, `linkBanner`;
    // :997-1002), so no page has to remember to draw it.
    let open = open.or(link_banner_of(
        &mut columns::top(ui),
        core,
        device,
        page,
        svgs,
        pal,
    ));
    let intent = match page {
        SubPage::GalaxyNoise => noise::show(ui, core, device, svgs, pal),
        SubPage::GalaxySound => sound::show(ui, core, device, svgs, pal),
        SubPage::GalaxyAmbient => ambient::show(ui, core, device, svgs, pal),
        SubPage::GalaxyControls => controls::show(ui, core, device, svgs, pal),
        SubPage::GalaxyEar => ear::show(ui, core, device, svgs, pal),
        SubPage::About => about::show(ui, core, device, svgs, pal),
        SubPage::Microphone => crate::screens::microphone::show(ui, core, device, svgs, pal),
        SubPage::Connection => crate::screens::connection::show(ui, core, device, svgs, pal),
        // The Sony and OPPO pages: the shell draws them with `screens::sub` and redirects them on a
        // Galaxy device that `is_galaxy`, so this is never asked to draw them.
        SubPage::Sound
        | SubPage::Controls
        | SubPage::Battery
        | SubPage::SoundCorrection
        | SubPage::SonyTouch
        | SubPage::OppoTouch => None,
    };
    open.or(intent)
}

/// How many groups `page` has at most, for its columns. In a state that replaces the settings there is only
/// About.
fn groups_of(device: &DeviceSnapshot, page: SubPage) -> usize {
    let settings = status(device) == Some(GalaxyStatus::Ready);
    match page {
        SubPage::SoundCorrection => 2,
        SubPage::GalaxyControls | SubPage::Connection if settings => 3,
        SubPage::GalaxySound if settings => sound::groups(device),
        SubPage::GalaxyNoise | SubPage::GalaxyAmbient | SubPage::Microphone if settings => 2,
        SubPage::GalaxyNoise
        | SubPage::GalaxySound
        | SubPage::GalaxyAmbient
        | SubPage::GalaxyControls
        | SubPage::GalaxyEar
        | SubPage::Connection
        | SubPage::Microphone
        | SubPage::About
        | SubPage::Sound
        | SubPage::Controls
        | SubPage::Battery
        | SubPage::SonyTouch
        | SubPage::OppoTouch => 1,
    }
}

/// The banner of find my earbuds (mock `gxBanner`, G129), first on every page of the device, so Stop
/// is always there while the earbuds may ring.
pub(crate) fn find_banner_of(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    find_banner(device, &core.find_ask(device.id))
        .and_then(|n| note_banner(ui, core, device.id, &n, svgs, pal))
}

/// The tone of a Galaxy sub page: the device's, grey while it is not live (mock :911, `--tone`
/// is `#7d8293` when `!isLiveish(d)`, on every page). The rule of the device page's hero
/// ([`hero_tone`]), so every Galaxy page turns grey in the same states.
pub(crate) fn page_tone(core: &AppCore, device: &DeviceSnapshot) -> egui::Color32 {
    hero_tone(core.devices(), device)
}

/// The banners of the device's link (mock `linkBanner`, and the old-values line of G8, G40) over
/// the values the page draws, if the link has them.
fn link_banner_of(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    page: SubPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let open = link_banner(device, &now, Scope::Sub(page), core.link_request(device.id))
        .and_then(|n| note_banner(ui, core, device.id, &n, svgs, pal));
    // G8, G40, as a Sony sub page draws them (`screens::sub`): a sub page has no capsule, so on a
    // live link over values from an earlier one it draws the device page's line, and on a current
    // link a reading it draws that is still from an earlier link is marked the same way. A
    // connection attempt over old values is marked by `link_banner` above (G41).
    let link = link_view_for(device, Scope::Sub(page));
    match link {
        LinkView::Earlier { .. } => {
            let text = fresh_line(&link, &now, false);
            banner(ui, BannerKind::Warn, "", &text.text, svgs, pal);
        }
        LinkView::Live { .. } | LinkView::Snapshot { .. } => {
            if let Some(since) = stale_since(page, device) {
                let text = format!("Values from {}", day_time(since, &now));
                banner(ui, BannerKind::Warn, "", &text, svgs, pal);
            }
        }
        LinkView::Lost { .. }
        | LinkView::Reconnecting { .. }
        | LinkView::NotResponding { .. }
        | LinkView::NotConnected { .. }
        | LinkView::Busy
        | LinkView::NoValues
        | LinkView::Connecting { .. } => {}
    }
    open
}

/// A row with a switch of the app's own (not a device's): nothing waits, so it is never pending.
/// Returns whether it was clicked while `enabled`.
pub(crate) fn switch_row_of(
    ui: &mut Ui,
    svgs: &mut Svgs,
    (title, sub): (&str, Option<&str>),
    on: bool,
    enabled: bool,
    pal: &Palette,
) -> bool {
    let spec = RowSpec {
        icon: None,
        title,
        sub,
        value: None,
        chevron: false,
        danger: false,
    };
    let state = if on {
        crate::widgets::switch::SwitchState::On
    } else {
        crate::widgets::switch::SwitchState::Off
    };
    #[cfg(feature = "test-seams")]
    crate::testing::record_switch(
        ui.ctx(),
        crate::testing::DrawnSwitch {
            title: title.to_owned(),
            on,
            pending: false,
            enabled,
        },
    );
    let mut clicked = false;
    crate::widgets::row::row_with(ui, svgs, &spec, pal, |ui| {
        clicked = crate::widgets::switch::switch(ui, state, false, enabled, pal).clicked();
    });
    clicked && enabled
}

/// The line under a group about the write of one of its fields (mock `gMsg`, :1019-1027). Returns
/// whether "Try again" was clicked. `can_change` is [`crate::view::galaxy::can_change`] for the
/// field: while it is false "Try again" is drawn disabled and is never clicked (plan :727).
pub(crate) fn write_line(ui: &mut Ui, line: &WriteLine, can_change: bool, pal: &Palette) -> bool {
    status_of(line, can_change).is_some_and(|line| status_line(ui, &line, pal))
}

/// What [`write_line`] draws, for a page that draws the line inside its card.
pub(crate) fn status_of(line: &WriteLine, can_change: bool) -> Option<StatusLine<'_>> {
    let (text, error, spinning, retry) = match line {
        WriteLine::None => return None,
        WriteLine::Waiting(text) => (text, false, true, false),
        WriteLine::NotOffered(text) => (text, false, false, false),
        WriteLine::NotConfirmed { text } => (text, true, false, true),
        WriteLine::Refused(text) => (text, true, false, false),
    };
    Some(StatusLine {
        text,
        error,
        spinning,
        retry: match (retry, can_change) {
            (false, _) => Retry::None,
            (true, false) => Retry::Off,
            (true, true) => Retry::On,
        },
    })
}

/// A titled group with its write line and footnote (mock `grp`, :1070), for a group whose
/// controls write nothing (About): any "Try again" of `line` is drawn disabled. A group with
/// writes uses [`grp_gated`].
pub(crate) fn grp(
    ui: &mut Ui,
    title: &str,
    pal: &Palette,
    rows: impl FnOnce(&mut Ui),
    line: &WriteLine,
    note: Option<&str>,
) -> bool {
    grp_gated(ui, title, pal, rows, (line, false), note)
}

/// A titled group with its write line and footnote (mock `grp`, :1070). `rows` draws the rows.
/// `can_change` gates the line's "Try again" (see [`write_line`]). Returns whether "Try again"
/// was clicked.
pub(crate) fn grp_gated(
    ui: &mut Ui,
    title: &str,
    pal: &Palette,
    rows: impl FnOnce(&mut Ui),
    (line, can_change): (&WriteLine, bool),
    note: Option<&str>,
) -> bool {
    let ui = &mut *columns::next(ui);
    group_title(ui, title, pal);
    group(ui, pal, rows);
    let retry = write_line(ui, line, can_change, pal);
    if let Some(note) = note {
        footnote_of(ui, note, pal);
    }
    retry
}

/// For a device whose page replaces its settings (the mock's `gs`, :976-986) draws the About
/// group of the device page (mock :1042, :1076) and returns `true`: every sub page then draws
/// nothing else. Returns `false` for a device whose settings are drawn.
pub(crate) fn gs_about(
    ui: &mut Ui,
    device: &DeviceSnapshot,
    loading: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> bool {
    let Some(st) = status(device).filter(|st| *st != GalaxyStatus::Ready) else {
        return false;
    };
    let sub = about_firmware_sub(st);
    let ui = &mut *columns::at(ui, "About");
    group_title(ui, "About", pal);
    group(ui, pal, |ui| {
        let model = model_label(device);
        let plain = |title, value| RowSpec {
            icon: None,
            title,
            sub: None,
            value,
            chevron: false,
            danger: false,
        };
        row(ui, svgs, &plain("Model", Some(&model)), pal);
        let firmware = RowSpec {
            sub: sub.as_deref(),
            ..plain("Firmware", Some("\u{2014}"))
        };
        // design/mock/index.html:1117: the first read in flight, the version is a block.
        if loading {
            row_loading(ui, svgs, &firmware, RowLoading::Value(FIRMWARE_WIDTH), pal);
        } else {
            row(ui, svgs, &firmware, pal);
        }
    });
    true
}
