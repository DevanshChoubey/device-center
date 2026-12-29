//! The main bar over the content's top edge: the back pill and the page's title
//! (design/mock/index.html:845-853, and `devBar` on a device page).

use dc_core::DeviceId;
use egui::{Color32, CursorIcon, Pos2, Rect, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};

use super::shell::{device, float_panel};
use crate::actions::ActionsPage;
use crate::core::AppCore;
use crate::paint::glass::GlassSpec;
use crate::paint::svg::{Icon, Svgs};
use crate::route::{InputSub, Route};
use crate::scenes::ScenesPage;
use crate::theme::size::{
    BACK_GAP, BACK_HEIGHT, BACK_ICON, BACK_PAD_LEFT, CAPSULE_BORDER_WIDTH, CAPSULE_PAD_X,
    MAIN_BAR_GAP,
};
use crate::theme::text::{BACK, MAIN_TITLE};
use crate::theme::tokens::Palette;
use crate::view::device::display_name;
use crate::view::input;
use crate::view::labels::sub_title;
use crate::widgets::{focus, galley, galley_ellipsized, paint_icon, square};

/// Where the back capsule of a device page goes.
const HOME: &str = "Home";

/// What the main bar shows (design/mock/index.html:845-853).
pub(super) enum Bar {
    /// Nothing: the bar is empty and the content starts at its normal padding.
    Empty,
    /// The back capsule, and the page's title beside it: a sub page goes back to its device; a
    /// device page goes Home, and has a title (the device's name) once scrolled past 150 px.
    Back {
        to: Route,
        name: String,
        title: Option<String>,
    },
    /// A page about the keys of a mouse or keyboard: Home and the device, then the title.
    Input {
        id: DeviceId,
        name: String,
        title: String,
    },
    /// A page under the macros of a mouse: Home, and the page it was opened on.
    Under { to: Route, name: &'static str },
    /// Two back capsules, Home first: "Check my device" is a page of a device or of Settings.
    Both { to: Route, name: String },
}

/// The bar of a device page (gap G154).
fn to_home(title: Option<String>) -> Bar {
    Bar::Back {
        to: Route::Home,
        name: HOME.to_owned(),
        title,
    }
}

/// The bar of a page under the games.
fn games() -> Bar {
    Bar::Both {
        to: Route::Scenes(ScenesPage::Games),
        name: super::games::HEAD.to_owned(),
    }
}

/// What the page of a mouse or keyboard is called in the bar.
fn title_of(page: InputSub, s: &input::Shown) -> &'static str {
    match page {
        InputSub::Depth => "Key depth",
        InputSub::Access => input::access::ACCESS,
        InputSub::Jobs => input::JOBS_ROW,
        InputSub::Screen => crate::view::input::screen::SCREEN,
        InputSub::Ready(_) => input::READY,
        InputSub::Try(_) => crate::view::input::trial::TRY,
        InputSub::Knobs => crate::view::input::extras::KNOBS,
        InputSub::Keys if input::part(s) == "button" => "Buttons",
        InputSub::Keys | InputSub::OwnKeys => "Keys",
        InputSub::Macros | InputSub::Macro(_) | InputSub::NewMacro => {
            crate::view::input::macros::HEAD
        }
    }
}

pub(super) fn bar_of(core: &AppCore) -> Bar {
    match *core.route() {
        Route::Home => Bar::Empty,
        // Every page but Home has the way back (the owner, 2026-12-23).
        Route::Batteries
        | Route::Settings
        | Route::AddDevice
        | Route::OneColour
        | Route::Scenes(ScenesPage::List | ScenesPage::Games) => to_home(None),
        Route::Device(id) => {
            let name = core.name_of(id);
            name.map_or(Bar::Empty, |name| to_home(core.scrolled().then_some(name)))
        }
        Route::Input(id, page @ (InputSub::Macro(_) | InputSub::NewMacro)) => {
            let to = super::shell::back_of(core, Route::Input(id, page));
            let name = if to == Route::Input(id, InputSub::Keys) {
                "Buttons"
            } else {
                crate::view::input::macros::HEAD
            };
            Bar::Under { to, name }
        }
        // Their titles stand on the page.
        Route::Input(id, page @ InputSub::Ready(set)) => Bar::Under {
            to: super::shell::back_of(core, Route::Input(id, page)),
            name: if set.is_some() {
                "Ready sets"
            } else {
                "Key depth"
            },
        },
        Route::Input(id, InputSub::Screen) => {
            core.name_of(id).map_or(Bar::Empty, |name| Bar::Both {
                to: Route::Device(id),
                name,
            })
        }
        Route::Input(id, page) => core
            .input_devices
            .get(id)
            .map_or(Bar::Empty, |s| Bar::Input {
                id,
                name: input::name(s),
                title: title_of(page, s).to_owned(),
            }),
        // The device may be gone from the list since; the check keeps what it was called.
        Route::Check(Some(id)) => Bar::Both {
            to: Route::Device(id),
            name: core
                .name_of(id)
                .or_else(|| core.checks.name().map(str::to_owned))
                .unwrap_or_else(|| "Device".to_owned()),
        },
        Route::Scenes(ScenesPage::PickGame | ScenesPage::StartGame | ScenesPage::Game) => games(),
        Route::Scenes(ScenesPage::New) if super::games::is_new(core) => games(),
        Route::Scenes(ScenesPage::One | ScenesPage::New | ScenesPage::Import) => Bar::Both {
            to: Route::Scenes(ScenesPage::List),
            name: super::scenes::HEAD.to_owned(),
        },
        Route::Actions(ActionsPage::One | ActionsPage::Edit | ActionsPage::Import) => Bar::Both {
            to: Route::Actions(ActionsPage::List),
            name: super::actions::HEAD.to_owned(),
        },
        Route::Check(None) | Route::Actions(ActionsPage::List) => Bar::Both {
            to: Route::Settings,
            name: super::settings::HEAD.to_owned(),
        },
        // A headset with a dongle has one such page.
        Route::Sub(id, _) if let Some(headset) = core.headsets.get(id) => Bar::Both {
            to: Route::Device(id),
            name: crate::view::headset::name(headset),
        },
        Route::Sub(id, page) => device(core, id).map_or(Bar::Empty, |d| Bar::Back {
            to: Route::Device(id),
            name: display_name(d),
            title: Some(sub_title(page).to_owned()),
        }),
    }
}

/// `.main-bar`: the capsules, left to right, centred on the bar's 40 px. A name or title wider
/// than the bar is cut with an ellipsis (the full text is on hover): the title keeps half
/// of the bar, or all the back pill leaves; the back pill the rest.
pub(super) fn main_bar(
    ui: &mut Ui,
    rect: Rect,
    bar: &Bar,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Route> {
    let centre = rect.center().y;
    match bar {
        Bar::Empty => None,
        Bar::Under { to, name } => {
            let both = Bar::Both {
                to: *to,
                name: (*name).to_owned(),
            };
            main_bar(ui, rect, &both, svgs, pal)
        }
        Bar::Both { to, name } => {
            let left = pos2(rect.left(), centre);
            let (width, home) = back_capsule(ui, left, HOME, back_width(ui, HOME), svgs, pal);
            let x = rect.left() + width + MAIN_BAR_GAP;
            let room = (rect.right() - x).max(0.0).min(back_width(ui, name));
            let (_, up) = back_capsule(ui, pos2(x, centre), name, room, svgs, pal);
            home.then_some(Route::Home).or(up.then_some(*to))
        }
        Bar::Back { to, name, title } => {
            let room = (rect.width() - MAIN_BAR_GAP).max(0.0);
            let back_wants = back_width(ui, name);
            let title_max = title.as_ref().map_or(0.0, |title| {
                title_width(ui, title).min((room - back_wants).max(room / 2.0))
            });
            let back_max = back_wants.min((room - title_max).max(0.0));
            let (width, clicked) =
                back_capsule(ui, pos2(rect.left(), centre), name, back_max, svgs, pal);
            if let Some(title) = title {
                let x = rect.left() + width + MAIN_BAR_GAP;
                title_capsule(ui, pos2(x, centre), title, title_max, pal);
            }
            clicked.then_some(*to)
        }
        Bar::Input { id, name, title } => {
            // Home and the title are whole; a long device name takes what they leave.
            let home = back_width(ui, HOME);
            let title_max = title_width(ui, title);
            let room = rect.width() - home - title_max - 2.0 * MAIN_BAR_GAP;
            let mut x = rect.left();
            let (width, to_home) = back_capsule(ui, pos2(x, centre), HOME, home, svgs, pal);
            x += width + MAIN_BAR_GAP;
            let device_max = back_width(ui, name).min(room.max(BACK_CHROME));
            let (width, up) = back_capsule(ui, pos2(x, centre), name, device_max, svgs, pal);
            x += width + MAIN_BAR_GAP;
            title_capsule(ui, pos2(x, centre), title, title_max, pal);
            if to_home {
                Some(Route::Home)
            } else {
                up.then_some(Route::Device(*id))
            }
        }
    }
}

/// What a title capsule takes besides its text.
const TITLE_CHROME: f32 = 2.0 * (CAPSULE_PAD_X + CAPSULE_BORDER_WIDTH);
/// What a back capsule takes besides its text.
const BACK_CHROME: f32 =
    BACK_PAD_LEFT + BACK_ICON + BACK_GAP + CAPSULE_PAD_X + 2.0 * CAPSULE_BORDER_WIDTH;

/// The width a title capsule wants for `text`, all on one line.
fn title_width(ui: &Ui, text: &str) -> f32 {
    let label = galley(ui, text, MAIN_TITLE, Color32::WHITE, f32::INFINITY);
    label.size().x + TITLE_CHROME
}

/// The width a back capsule wants for `name`, all on one line.
fn back_width(ui: &Ui, name: &str) -> f32 {
    galley(ui, name, BACK, Color32::WHITE, f32::INFINITY)
        .size()
        .x
        + BACK_CHROME
}

/// The glass pill behind a capsule: the float shadow, a base so the page does not read through
/// (the mock blurs it; no blur, gaps G36 and G20), the glass, the border and the lit top edge.
fn capsule_frame(ui: &Ui, rect: Rect, pal: &Palette) {
    float_panel(ui, rect, pal.window, &GlassSpec::main_bar(pal), pal);
}

/// `.main-title`: a pill with the title, `left` its left edge and `centre` its middle.
fn title_capsule(ui: &mut Ui, at: Pos2, text: &str, max_width: f32, pal: &Palette) -> f32 {
    let label = galley_ellipsized(ui, text, MAIN_TITLE, pal.text, max_width - TITLE_CHROME);
    let width = label.size().x + TITLE_CHROME;
    let rect = Rect::from_min_size(
        pos2(at.x, at.y - BACK_HEIGHT / 2.0),
        vec2(width, BACK_HEIGHT),
    );
    let mut response = ui.interact(rect, ui.id().with(("dc-title", text)), Sense::hover());
    if label.elided {
        response = response.on_hover_text(text);
    }
    // Named apart from the page's own headings, so a page that draws the same words is not
    // mistaken for the bar (and assistive tools hear where the words are).
    response.widget_info(|| {
        WidgetInfo::labeled(WidgetType::Label, true, format!("Page title: {text}"))
    });
    capsule_frame(ui, rect, pal);
    let at = pos2(
        rect.left() + CAPSULE_BORDER_WIDTH + CAPSULE_PAD_X,
        rect.center().y - label.size().y / 2.0,
    );
    ui.painter().galley(at, label, pal.text);
    width
}

/// `.back`: the pill with the back chevron and where it goes; its width and whether it was
/// clicked.
fn back_capsule(
    ui: &mut Ui,
    at: Pos2,
    name: &str,
    max_width: f32,
    svgs: &mut Svgs,
    pal: &Palette,
) -> (f32, bool) {
    let label = galley_ellipsized(ui, name, BACK, pal.text, max_width - BACK_CHROME);
    let width = label.size().x + BACK_CHROME;
    let rect = Rect::from_min_size(
        pos2(at.x, at.y - BACK_HEIGHT / 2.0),
        vec2(width, BACK_HEIGHT),
    );
    let mut response = ui
        .interact(rect, ui.id().with(("dc-back", name)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if label.elided {
        response = response.on_hover_text(name);
    }
    response
        .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Back to {name}")));
    focus::register(&response, BACK_HEIGHT / 2.0);
    capsule_frame(ui, rect, pal);
    let icon_left = rect.left() + CAPSULE_BORDER_WIDTH + BACK_PAD_LEFT;
    paint_icon(
        ui,
        svgs,
        Icon::Back,
        pal.text,
        Rect::from_center_size(
            pos2(icon_left + BACK_ICON / 2.0, rect.center().y),
            square(BACK_ICON),
        ),
    );
    let text_at = pos2(
        icon_left + BACK_ICON + BACK_GAP,
        rect.center().y - label.size().y / 2.0,
    );
    ui.painter().galley(text_at, label, pal.text);
    (width, response.clicked())
}
