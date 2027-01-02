//! The shell: the rounded window, the sidebar, the main bar and the scrolling content that the
//! screens are drawn into (design/mock/index.html:76-157, :390-405, :828-858).
//!
//! Geometry is explicit rectangles, as the mock's absolute positions are: the window, the sidebar
//! (a panel inset by its margin), the main area, and the main bar over the content's top edge.
//! Nothing here knows what a screen draws; the screens get a column and the page's route.

use dc_api::DeviceSnapshot;
use dc_api::headsets::HeadsetTrial;
use dc_core::DeviceId;
use egui::{
    Align, Color32, Layout, Margin, Rect, ScrollArea, Stroke, Ui, UiBuilder, pos2, scroll_area,
    vec2,
};

use super::bar::{Bar, bar_of, main_bar};
use super::check::CheckIntent;
use super::report::ReportIntent;
use super::sidebar::sidebar;
use super::{
    FindIntent, Intent, KeysIntent, add, add_dialogs, batteries, check, chrome, confirm, galaxy,
    galaxy_sub, games, headphones, headset, home, notices, one_colour, scenes, settings, sub,
};
use crate::actions::ActionsPage;
use crate::core::AppCore;
use crate::input_macros::From;
use crate::paint::glass::{GlassSpec, glass};
use crate::paint::shadow::css_shadow_shapes;
use crate::paint::svg::Svgs;
use crate::route::{InputSub, Route, SubPage};
use crate::scenes::ScenesPage;
use crate::theme::effect::{FLOAT_SHADOW_DARK, FLOAT_SHADOW_LIGHT, RgbaShadow};
use crate::theme::frame::{RAIL_COL, RAIL_CONTENT_PAD_X};
use crate::theme::size::{
    COLUMN_SHARE, CONTENT_MAX, CONTENT_PAD_BOTTOM, CONTENT_PAD_TOP, CONTENT_PAD_TOP_WITH_BAR,
    CONTENT_PAD_X, CONTENT_WIDEST, MAIN_BAR_HEIGHT, MAIN_BAR_SIDE, MAIN_BAR_TOP, SCROLLBAR_INSET_X,
    SCROLLED_AFTER, SIDEBAR_BORDER_WIDTH, SIDEBAR_COL, SIDEBAR_MARGIN_BOTTOM, SIDEBAR_MARGIN_LEFT,
    SIDEBAR_MARGIN_TOP, WINDOW_BORDER_RADIUS,
};
use crate::theme::tokens::Palette;
use crate::view::galaxy::is_galaxy;
use crate::view::time::Now;
use crate::view::{input, nav};
use crate::widgets;
use crate::widgets::{focus, radius, to_u8};
use crate::window::{Chrome, is_rail};

/// Draws the whole window into `ui`'s rectangle and the screen of the current route.
///
/// Takes the `Ui` eframe gives the app rather than a `Context`: the window is one rectangle of
/// it, drawn with explicit geometry.
pub fn shell(ui: &mut Ui, core: &mut AppCore, svgs: &mut Svgs, pal: &Palette, chrome: Chrome) {
    leave_a_device_that_is_gone(core);
    follow_macros(ui, core);
    redirect_a_mismatched_route(core);
    focus::track_input(ui.ctx());
    let window = ui.max_rect();
    ui.painter()
        .rect_filled(window, radius(WINDOW_BORDER_RADIUS), pal.window);
    // Below 900 pt the sidebar is the rail (design/mock/NOTES.md, "P0-1 Window").
    let rail = is_rail(window.width());
    let column = if rail { RAIL_COL } else { SIDEBAR_COL };
    let (at, tz) = core.now();
    let sidebar_rect = Rect::from_min_max(
        window.min + vec2(SIDEBAR_MARGIN_LEFT, SIDEBAR_MARGIN_TOP),
        pos2(window.min.x + column, window.max.y - SIDEBAR_MARGIN_BOTTOM),
    );
    let main_rect = Rect::from_min_max(pos2(window.min.x + column, window.min.y), window.max);
    let nav = {
        let now = Now { at, tz };
        nav::nav(core.devices(), &now)
            .with_headsets(core.headsets.list(), &now)
            .with_inputs(
                core.input_devices.each(),
                |id| core.input_devices.read_ended(id),
                &now,
            )
            .with_find_notes(|id| core.find_note(id))
            .with_low(core.batteries_page().low)
    };
    let route = *core.route();
    // Under every control, so a control wins where they overlap.
    chrome::drag_region(ui, window, chrome);
    let frame = Frame { chrome, rail };
    // What was clicked is applied once both halves are drawn, so one frame shows one page.
    let notices = core.notices();
    let bell = (notices.len(), core.notices_open());
    let (went, bell) = sidebar(ui, sidebar_rect, (&nav, bell), route, svgs, pal, rail);
    let (back, intent) = main_area(ui, main_rect, core, svgs, pal, frame);
    let opened = notices::show(ui.ctx(), core, bell, &notices, svgs, pal);
    // An open dialog is over everything, so only it can be clicked this frame.
    let intent = confirm::show(ui.ctx(), core, svgs, pal)
        .or_else(|| super::oppo::find::dialog(ui.ctx(), core, svgs, pal))
        .or(intent);
    // The Add flow's dialogs are over the Add page the same way.
    let intent = if route == Route::AddDevice {
        add_dialogs::show(ui.ctx(), core, svgs, pal).or(intent)
    } else {
        intent
    };
    let screen = apply(ui, core, route, intent);
    if let Some(route) = went.or(back).or(opened).or(screen) {
        core.go(route);
        ui.ctx().request_repaint();
    }
    // Last, so the window's buttons are the last tab stops and sit over everything, and the
    // resize zones win at the edges.
    chrome::window_buttons(ui, window, chrome, pal);
    chrome::resize_zones_of(ui, window, chrome);
    focus::paint(ui.ctx(), pal);
}

/// Applies a change of the shortcuts' keys; it asks for no page.
fn apply_keys(ui: &Ui, core: &mut AppCore, keys: KeysIntent) -> Option<Route> {
    match keys {
        KeysIntent::Choose => core.choose_keys(),
        KeysIntent::Record(action) => core.record_keys(action),
        KeysIntent::CancelRecord => core.cancel_record(),
        KeysIntent::Set(action, keys) => core.set_keys(action, Some(keys)),
    }
    ui.ctx().request_repaint();
    None
}

/// Applies a find-my-earbuds step; it asks for no page.
fn apply_find(ui: &Ui, core: &mut AppCore, find: FindIntent) -> Option<Route> {
    match find {
        FindIntent::Open(id) => core.open_find(id),
        FindIntent::Confirm => core.confirm_find(),
        FindIntent::Stop(id) => core.stop_find(id),
    };
    ui.ctx().request_repaint();
    None
}

/// Applies a step of "Check my device".
fn apply_check(ui: &Ui, core: &mut AppCore, step: CheckIntent) -> Option<Route> {
    match step {
        CheckIntent::Open(id) => core.open_check(id),
        CheckIntent::Choose => return Some(Route::Check(None)),
        CheckIntent::Start(target) => core.start_check(target),
        CheckIntent::Again => core.checks.again(),
        CheckIntent::Copy => {
            if let Some(text) = core.checks.copy() {
                ui.ctx().copy_text(text);
            }
        }
        CheckIntent::Save => core.save_check(),
    }
    ui.ctx().request_repaint();
    None
}

/// Applies a step of "Report that it works"; it asks for no page.
fn apply_report(ui: &Ui, core: &mut AppCore, step: ReportIntent) -> Option<Route> {
    match step {
        ReportIntent::Open(id) => core.open_report(id),
        ReportIntent::Form => core.show_report(true),
        ReportIntent::Check => core.show_report(false),
        ReportIntent::Say(group, answer) => core.checks.say(group, answer),
        ReportIntent::Browser => core.checks.open_form(),
        ReportIntent::Copy => {
            if let Some(text) = core.checks.copy_form() {
                ui.ctx().copy_text(text);
            }
        }
    }
    ui.ctx().request_repaint();
    None
}

/// Asks the OS to connect (`true`) or disconnect device `id`; it asks for no page.
fn apply_link(ui: &Ui, core: &mut AppCore, id: DeviceId, connect: bool) -> Option<Route> {
    core.request_link(id, connect);
    ui.ctx().request_repaint();
    None
}

/// Applies what a screen or dialog asked for; returns the page it asks for, if it asks for one.
#[expect(
    clippy::too_many_lines,
    reason = "one short arm per intent, each a call into the core; splitting it would scatter them"
)]
fn apply(ui: &Ui, core: &mut AppCore, route: Route, intent: Option<Intent>) -> Option<Route> {
    match intent {
        Some(Intent::Go(route)) => Some(route),
        Some(Intent::Back) => Some(back_of(core, route)),
        Some(Intent::Write(id, setting)) => {
            // The device's answer comes through the snapshot; a refusal is not woken by one, so
            // draw again to show it.
            core.request_write(id, setting);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::AppleLink(id, on)) => {
            core.set_apple_link(id, on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SendHeadset(id, step)) => {
            core.headsets.send(id, step);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Virtuoso(step)) => {
            core.headsets.apply_virtuoso(step);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::WriteHeadset(id, setting)) => {
            core.changed_by_hand(id, &dc_api::scenes::Item::Headset(setting));
            core.headsets.request(id, setting);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::WriteInput(id, setting)) => {
            core.changed_by_hand(id, &dc_api::scenes::Item::Input(setting.clone()));
            core.input_devices.request(id, setting);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::KeyColours(id, step)) => {
            core.colours_by_hand(id, &step);
            core.input_devices.apply_colours(id, step);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Extra(id, ask)) => {
            core.input_devices.ask_extra(id, ask);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Leave(id, step)) => {
            core.input_devices.apply_leave(id, step);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Screen(id, step)) => {
            let ctx = ui.ctx().clone();
            core.input_devices.apply_screen(
                id,
                step,
                std::sync::Arc::new(move || ctx.request_repaint()),
            );
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::PutSettingsBack(id)) => {
            core.input_devices.request_put_settings_back(id);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::KeepSettings(id)) => {
            core.input_devices.request_keep_settings(id);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Unread(id, step)) => {
            core.input_devices.apply_unread(id, step);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::ChangeKeys(id, requested)) => {
            core.input_devices.request_keys(id, requested);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Macro(id, step)) => {
            ui.ctx().request_repaint();
            core.input_devices.apply_macro(id, step)
        }
        Some(Intent::ChooseKeyCopy(id, choice)) => {
            core.input_devices.choose_copy(id, choice);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::PutKeysBack) => {
            core.input_devices.put_back();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::OpenForget(id)) => {
            core.open_forget(id);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::ConfirmDialog) => {
            core.confirm_forget();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::CancelDialog) => {
            core.cancel_dialog();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Find(find)) => apply_find(ui, core, find),
        Some(Intent::SetAppearance(appearance)) => {
            core.set_appearance(appearance);
            crate::prefs::apply(ui.ctx(), appearance);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetTray(on)) => {
            core.set_tray(on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetTrayClick(on)) => {
            core.set_tray_click(on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetCapsNote(on)) => {
            core.set_caps_note(on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetDarkWithScreen(on)) => {
            core.set_dark_with_screen(on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetTrayMark(on)) => {
            core.set_tray_mark(on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetAlerts(on)) => {
            core.set_alerts(on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetUpdates(on)) => {
            core.set_updates(on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Update(command)) => {
            core.updates.send(command);
            None
        }
        Some(Intent::SetEar(ear)) => {
            core.set_ear(ear);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetMic(device, control, to)) => {
            core.set_mic(device, control, to);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::ConfirmKeep) => {
            core.confirm_keep();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::ConfirmTwoDevices) => {
            core.confirm_two_devices();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetSoundFix(device, on)) => {
            core.set_soundfix(device, on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SoundPreset(device, ask)) => {
            core.sound_preset(device, ask);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::ImportProfile(device)) => {
            core.import_profile(device);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::UseProfile(device, name)) => {
            core.use_profile(device, name);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SwitchCodec(device, to)) => {
            core.switch_codec(device, to);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::ShowAddress(id)) => {
            core.show_address(id);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::HideAddress) => {
            core.hide_address();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::SetLogin(on)) => {
            core.set_login(on);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Check(step)) => apply_check(ui, core, step),
        Some(Intent::Scene(step)) => {
            ui.ctx().request_repaint();
            core.apply_scene(step)
        }
        Some(Intent::OneColour(step)) => {
            ui.ctx().request_repaint();
            core.apply_one_colour(step)
        }
        Some(Intent::Live(step)) => {
            core.apply_live_lights(step);
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Buttons(step)) => {
            let to = core.apply_mouse_buttons(step);
            ui.ctx().request_repaint();
            to
        }
        Some(Intent::Action(step)) => {
            ui.ctx().request_repaint();
            core.apply_action(step)
        }
        Some(Intent::Trial(step)) => {
            ui.ctx().request_repaint();
            let (route, copied) = core.apply_trial(step);
            if let Some(text) = copied {
                ui.ctx().copy_text(text);
            }
            route
        }
        Some(Intent::BudsTrial(step)) => {
            ui.ctx().request_repaint();
            let (route, copied) = core.apply_buds_trial(step);
            if let Some(text) = copied {
                ui.ctx().copy_text(text);
            }
            route
        }
        Some(Intent::HeadsetTrial(step)) => {
            ui.ctx().request_repaint();
            let (route, copied) = core.apply_headset_trial(step);
            if let Some(text) = copied {
                ui.ctx().copy_text(text);
            }
            route
        }
        Some(Intent::SetOpened(id, value)) => {
            ui.ctx().request_repaint();
            core.set_opened(id, value);
            None
        }
        Some(Intent::Report(step)) => apply_report(ui, core, step),
        Some(Intent::Keys(keys)) => apply_keys(ui, core, keys),
        Some(Intent::Connect(id)) => apply_link(ui, core, id, true),
        Some(Intent::Disconnect(id)) => apply_link(ui, core, id, false),
        Some(Intent::OpenBluetoothSettings) => {
            // A worker starts the panel; its answer is read by `tick`.
            core.open_bluetooth_settings();
            ui.ctx().request_repaint();
            None
        }
        Some(Intent::Add(add_intent)) => {
            // The flow's state changes on a worker's schedule, so draw again.
            ui.ctx().request_repaint();
            core.apply_add(add_intent)
        }
        None => None,
    }
}

/// How the window is framed this frame: the OS's buttons and whether the sidebar is the rail.
#[derive(Clone, Copy)]
struct Frame {
    chrome: Chrome,
    rail: bool,
}

/// Where Back leads: a sub page to its device, anything else Home (the mock's `.back` is on device
/// pages and sub pages; the rule keeps every route answerable).
pub(super) fn back_of(core: &AppCore, route: Route) -> Route {
    match route {
        Route::Input(id, InputSub::NewMacro) => {
            // Back to where it was begun: the button, or the macros.
            let from = core.input_devices.draft(id).map(|d| d.from);
            Route::Input(
                id,
                match from {
                    Some(From::Macros) => InputSub::Macros,
                    Some(From::Buttons) | None => InputSub::Keys,
                },
            )
        }
        Route::Input(id, InputSub::Macro(_)) => Route::Input(id, InputSub::Macros),
        Route::Input(id, InputSub::AppButton(_)) => Route::Input(id, InputSub::AppButtons),
        Route::Input(id, InputSub::Ready(Some(_))) => Route::Input(id, InputSub::Ready(None)),
        Route::Input(id, InputSub::Ready(None)) => Route::Input(id, InputSub::Depth),
        Route::Sub(id, _) | Route::Input(id, _) | Route::Check(Some(id)) => Route::Device(id),
        Route::Check(None) | Route::Actions(ActionsPage::List) => Route::Settings,
        Route::Scenes(page) => match page {
            ScenesPage::List | ScenesPage::Games => Route::Home,
            ScenesPage::New if games::is_new(core) => Route::Scenes(ScenesPage::Games),
            ScenesPage::PickGame | ScenesPage::StartGame | ScenesPage::Game => {
                Route::Scenes(ScenesPage::Games)
            }
            ScenesPage::One | ScenesPage::New | ScenesPage::Import => {
                Route::Scenes(ScenesPage::List)
            }
        },
        Route::Actions(_) => Route::Actions(ActionsPage::List),
        Route::Home
        | Route::Batteries
        | Route::Device(_)
        | Route::Settings
        | Route::OneColour
        | Route::AddDevice => Route::Home,
    }
}

/// A page of a device that is not listed any more (it was forgotten or the manager shut down)
/// has nothing to show: go Home rather than draw a device by a guessed name (gap G30).
fn leave_a_device_that_is_gone(core: &mut AppCore) {
    let id = match *core.route() {
        Route::Device(id) if core.headsets.get(id).is_some() => return,
        Route::Sub(id, SubPage::TryIt) if let Some(headset) = core.headsets.get(id) => {
            // How it ended is shown also when there is nothing to try any more.
            let over = core.headsets.trials.view_of(id).is_none();
            if over && headset.trial != HeadsetTrial::Can {
                core.go(Route::Device(id));
            }
            return;
        }
        // Its cable was put in or pulled out: the page follows the device to its other way.
        Route::Device(id) if let Some(now) = core.input_devices.stand_in(id) => {
            if now != id {
                core.go(Route::Device(now));
            }
            return;
        }
        Route::Input(id, page) => {
            let now = core.input_devices.stand_in(id);
            let there = now.filter(|now| {
                let read = core.input_devices.keys_read_ended(*now);
                core.input_devices.get(*now).is_some_and(|s| match page {
                    InputSub::Keys => input::has_keys(s, read),
                    InputSub::AppButtons | InputSub::AppButton(_) => input::is_app_mouse(s),
                    InputSub::FollowLights => dc_api::live_lights::can_follow(s),
                    InputSub::Depth | InputSub::Ready(_) => input::has_depths(s, read),
                    InputSub::Jobs => input::has_jobs(s, read),
                    InputSub::Access => input::access::access_page(s).is_some(),
                    InputSub::Macros | InputSub::Macro(_) => s.stores_macros,
                    InputSub::NewMacro => core.input_devices.draft(*now).is_some(),
                    // How it ended is shown also when there is nothing to try any more.
                    InputSub::Colours => dc_api::input_devices::has_key_colours(s),
                    InputSub::Try(_) | InputSub::Knobs | InputSub::OwnKeys => true,
                })
            });
            match (now, there) {
                (_, Some(there)) if there == id => {}
                (_, Some(there)) => core.go(Route::Input(there, page)),
                (Some(now), None) => core.go(Route::Device(now)),
                (None, None) => core.go(Route::Home),
            }
            return;
        }
        Route::Device(id) | Route::Sub(id, _) => id,
        // The report about a device that is gone is still the person's.
        Route::Scenes(page) if !core.scenes_page_fits(page) => {
            core.go(Route::Scenes(if page == ScenesPage::Game {
                ScenesPage::Games
            } else {
                ScenesPage::List
            }));
            return;
        }
        Route::Actions(page) if !core.actions_page_fits(page) => {
            core.go(Route::Actions(ActionsPage::List));
            return;
        }
        Route::Check(_)
        | Route::Home
        | Route::Batteries
        | Route::Settings
        | Route::Scenes(_)
        | Route::OneColour
        | Route::Actions(_)
        | Route::AddDevice => {
            return;
        }
    };
    if device(core, id).is_none() {
        core.go(Route::Home);
    }
}

/// A page about a macro whose work is done goes on: a new one to its button, a deleted one to the others.
fn follow_macros(ui: &Ui, core: &mut AppCore) {
    let route = *core.route();
    let begun = if let Route::Input(id, InputSub::NewMacro) = route {
        let draft = core.input_devices.draft(id);
        draft.and_then(|d| Some((id, d.position?)))
    } else {
        None
    };
    if let Some(to) = core.input_devices.follow_macros(route) {
        if let Some((id, position)) = begun {
            super::input::opened_key(ui.ctx(), id, position);
        }
        core.go(to);
        ui.ctx().request_repaint();
    }
}

/// A page that does not belong to its device goes to the device's own page. A relist can change
/// a device's family under an open page (`manager::upsert`): a Galaxy page of a device that is
/// not Galaxy, or a Sony page (Sound, Controls, Battery) of a device `is_galaxy` or one whose
/// settings are all on its device page (`view::brands`).
fn redirect_a_mismatched_route(core: &mut AppCore) {
    let (id, page) = match *core.route() {
        Route::Sub(id, page) => (id, page),
        Route::Home
        | Route::Batteries
        | Route::Device(_)
        | Route::Input(..)
        | Route::Check(_)
        | Route::Settings
        | Route::Scenes(_)
        | Route::OneColour
        | Route::Actions(_)
        | Route::AddDevice => return,
    };
    let Some(device) = device(core, id) else {
        return;
    };
    let mismatched = match page {
        SubPage::GalaxyNoise
        | SubPage::GalaxySound
        | SubPage::GalaxyAmbient
        | SubPage::GalaxyControls => !is_galaxy(device),
        // AirPods that say where their earbuds are have it too.
        SubPage::GalaxyEar => !is_galaxy(device) && !crate::view::galaxy::ear::reports_wear(device),
        SubPage::Sound | SubPage::Controls | SubPage::Battery => {
            is_galaxy(device) || crate::view::brands::has_page(device)
        }
        // Only a device whose page lists it (a Sony protocol v2 model with touch controls).
        SubPage::SonyTouch => !crate::view::sony_touch::has_page(device),
        // Only an OPPO-family model whose gestures this app reads.
        SubPage::OppoTouch => !crate::view::oppo::touch::has_page(device),
        SubPage::SoundPresets => !crate::view::sound_presets::has_page(device),
        // Shared: the screen is chosen by family when it is drawn; the microphone is this
        // computer's, the same for every family, and so is the codec.
        SubPage::SoundCorrection => !crate::view::soundfix::has_row(device),
        SubPage::About | SubPage::Microphone | SubPage::Connection => false,
        // One whose trial is over, or was closed again, has the page too.
        SubPage::TryIt => {
            is_galaxy(device)
                || (core.buds_trials.trials(id).can.is_none()
                    && core.buds_trials.view_of(id).is_none())
        }
    };
    if mismatched {
        core.go(Route::Device(id));
    }
}

/// The listed device with this id.
pub(super) fn device(core: &AppCore, id: DeviceId) -> Option<&DeviceSnapshot> {
    core.devices().iter().find(|d| d.id == id)
}

/// The colour of a `--float` shadow.
pub(super) fn shadow_color(spec: RgbaShadow) -> Color32 {
    let [r, g, b] = spec.rgb;
    Color32::from_rgba_unmultiplied(r, g, b, to_u8(spec.alpha * 255.0))
}

/// `box-shadow: var(--float)` under `rect`: the drop shadow, then `base` over it so the shadow
/// shows only outside the panel (CSS clips an outer shadow to outside the border box).
pub(super) fn float_panel(
    ui: &Ui,
    rect: Rect,
    base: Color32,
    glass_spec: &GlassSpec,
    pal: &Palette,
) {
    let corner = radius(glass_spec.radius);
    let spec = if pal.is_dark() {
        FLOAT_SHADOW_DARK
    } else {
        FLOAT_SHADOW_LIGHT
    };
    let painter = ui.painter();
    for shape in css_shadow_shapes(rect, corner, spec.x, spec.y, spec.blur, shadow_color(spec)) {
        painter.add(shape);
    }
    painter.rect_filled(rect, corner, base);
    glass(ui, rect, glass_spec);
    // `inset 0 1px 0 var(--glass-hi)`: the lit top edge, inside the corners (gap G27).
    let inset = f32::from(corner.nw.max(corner.ne)).min(rect.height() / 2.0);
    let y = rect.top() + SIDEBAR_BORDER_WIDTH + 0.5;
    painter.line_segment(
        [pos2(rect.left() + inset, y), pos2(rect.right() - inset, y)],
        Stroke::new(1.0, pal.glass_hi),
    );
}

/// A whole number of points as a margin (egui's margins are `i8`).
pub(super) fn margin(px: f32) -> i8 {
    px.round().clamp(0.0, 127.0) as i8
}

// ---- The main area ----

/// Draws the content and then the bar over it; returns the page the bar asks for.
fn main_area(
    ui: &mut Ui,
    rect: Rect,
    core: &mut AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
    frame: Frame,
) -> (Option<Route>, Option<Intent>) {
    let bar = bar_of(core);
    let with_bar = !matches!(bar, Bar::Empty);
    let base = if with_bar {
        CONTENT_PAD_TOP_WITH_BAR
    } else {
        CONTENT_PAD_TOP
    };
    let top = chrome::content_pad_top(frame.chrome, base, with_bar);
    let intent = content(ui, rect, top, frame.rail, core, svgs, pal);
    let right = chrome::bar_inset_right(frame.chrome, MAIN_BAR_SIDE);
    let bar_rect = Rect::from_min_size(
        rect.min + vec2(MAIN_BAR_SIDE, MAIN_BAR_TOP),
        vec2(
            (rect.width() - MAIN_BAR_SIDE - right).max(0.0),
            MAIN_BAR_HEIGHT,
        ),
    );
    (main_bar(ui, bar_rect, &bar, svgs, pal), intent)
}

/// `.content`: the scrolling page, its padding, and the centred column of at most 700 px. Returns
/// what the screen asked for.
fn content(
    ui: &mut Ui,
    rect: Rect,
    top: f32,
    rail: bool,
    core: &mut AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let route = *core.route();
    // The rail narrows the page's side padding (`body[data-rail] .content`, :461).
    let pad_x = if rail {
        RAIL_CONTENT_PAD_X
    } else {
        CONTENT_PAD_X
    };
    let mut area = ui.new_child(
        UiBuilder::new()
            .id_salt("dc-content")
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    area.set_clip_rect(rect.intersect(ui.clip_rect()));
    // One scroll area per kind of page; a new page starts at the top (design/mock/index.html:881).
    let salt = ("dc-content", route_kind(route));
    let entered = core.take_scroll_reset();
    // The first frame of a page: its widgets draw what they hold, with no animation from the
    // state they had when the page was left.
    widgets::set_page_entered(ui.ctx(), entered);
    if entered {
        // The offset and any scroll animation in flight start afresh.
        scroll_area::State::default()
            .store(ui.ctx(), area.make_persistent_id(egui::IdSalt::new(salt)));
    }
    // The bar sits 4 px in from the window's edge and stays clear of its rounded corners.
    let outer_margin = area.spacing().scroll.bar_outer_margin;
    area.spacing_mut().scroll.bar_outer_margin = SCROLLBAR_INSET_X;
    let scroll = ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, false])
        .scroll_bar_rect(rect.shrink2(vec2(0.0, WINDOW_BORDER_RADIUS)));
    let mut intent = None;
    let output = scroll.show(&mut area, |ui| {
        // The inset is for this page's own bar; a scroll area inside the page keeps the default.
        ui.spacing_mut().scroll.bar_outer_margin = outer_margin;
        egui::Frame::NONE
            .inner_margin(Margin {
                left: margin(pad_x),
                right: margin(pad_x),
                top: margin(top),
                bottom: margin(CONTENT_PAD_BOTTOM),
            })
            .show(ui, |ui| {
                intent = page_column(ui, route, core, svgs, pal);
            });
    });
    // The device page names itself in the bar once scrolled past 150 px (design/mock/index.html:
    // 898-901); no other page does.
    let scrolled = matches!(route, Route::Device(_)) && output.state.offset.y > SCROLLED_AFTER;
    if scrolled != core.scrolled() {
        core.set_scrolled(scrolled);
        ui.ctx().request_repaint();
    }
    intent
}

/// The centred column of the page, and the screen in it. Returns what the screen asked for.
fn page_column(
    ui: &mut Ui,
    route: Route,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let available = ui.available_width();
    let column = column_width(route, available);
    ui.horizontal_top(|ui| {
        ui.add_space((available - column) / 2.0);
        ui.vertical(|ui| {
            ui.set_width(column);
            #[cfg(feature = "test-seams")]
            let given = ui.max_rect();
            // Each page has ids of its own, so no widget animates from another
            // page's state (a switch would slide from another device's value).
            ui.push_id(page_id(route), |ui| {
                #[cfg(feature = "test-seams")]
                crate::testing::record_screen_id(ui.ctx(), ui.id());
                intent = screen(ui, route, core, svgs, pal);
                #[cfg(feature = "test-seams")]
                {
                    intent = intent.take().or(crate::testing::take_intent(ui.ctx()));
                }
            });
            #[cfg(feature = "test-seams")]
            crate::testing::record_screen(ui.ctx(), given, ui.min_rect());
        });
    });
    intent
}

/// The width of the page's column in `available`. It grows with the window (design/mock/NOTES.md, "Wide
/// windows"). The pages that are mostly text do not: their lines would be too long to read.
fn column_width(route: Route, available: f32) -> f32 {
    let wide = match route {
        Route::Home => home::column_width(available),
        Route::AddDevice | Route::Check(_) => CONTENT_MAX,
        Route::Batteries
        | Route::Device(_)
        | Route::Sub(..)
        | Route::Input(..)
        | Route::Scenes(_)
        | Route::OneColour
        | Route::Actions(_)
        | Route::Settings => (available * COLUMN_SHARE).clamp(CONTENT_MAX, CONTENT_WIDEST),
    };
    available.min(wide)
}

/// The id the widgets of a page hang from: one per route, so per device and sub page.
fn page_id(route: Route) -> egui::Id {
    egui::Id::new(("dc-page", route))
}

/// Which scroll area a route uses: one per kind of page.
fn route_kind(route: Route) -> u8 {
    match route {
        Route::Home => 0,
        Route::Device(_) => 1,
        Route::Sub(..) => 2,
        Route::Settings => 3,
        Route::AddDevice => 4,
        Route::Batteries => 5,
        Route::Input(..) => 6,
        Route::Check(_) => 7,
        Route::Scenes(_) => 8,
        Route::OneColour => 10,
        Route::Actions(_) => 9,
    }
}

/// The screen of a route, given what it needs of the route (design/mock/index.html:841-856).
fn screen(
    ui: &mut Ui,
    route: Route,
    core: &AppCore,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    match route {
        Route::Home => home::show(ui, core, svgs, pal),
        Route::Batteries => batteries::show(ui, core, svgs, pal),
        // A device that is not listed has no page (`leave_a_device_that_is_gone` sends the
        // window Home); nothing is drawn rather than a guess.
        Route::Device(id) if let Some(headset) = core.headsets.get(id) => {
            headset::show(ui, core, headset, svgs, pal)
        }
        Route::Device(id) if let Some(input) = core.input_devices.get(id) => {
            super::input::show(ui, core, input, svgs, pal)
        }
        Route::Device(id) => device(core, id).and_then(|d| {
            if is_galaxy(d) {
                galaxy::show(ui, core, d, svgs, pal)
            } else {
                headphones::show(ui, core, d, svgs, pal)
            }
        }),
        Route::Sub(id, SubPage::TryIt) if let Some(headset) = core.headsets.get(id) => {
            headset::trial::show(ui, core, headset, svgs, pal)
        }
        Route::Sub(id, page) => {
            device(core, id).and_then(|d| sub_screen(ui, core, d, page, svgs, pal))
        }
        Route::Input(id, page) => core.input_devices.get(id).and_then(|s| match page {
            InputSub::Keys => super::input::keys(ui, core, s, svgs, pal),
            InputSub::AppButtons => super::mouse_buttons::mouse(ui, core, id, svgs, pal),
            InputSub::FollowLights => super::live_lights::show(ui, core, svgs, pal),
            InputSub::AppButton(button) => {
                super::mouse_buttons::one_button(ui, core, id, button, pal)
            }
            InputSub::Depth => super::input::depth(ui, core, s, svgs, pal),
            InputSub::Access => super::input::access::show(ui, s, svgs, pal),
            InputSub::Jobs => super::input::jobs(ui, core, s, svgs, pal),
            InputSub::Ready(set) => super::input::ready::show(ui, core, s, set, svgs, pal),
            InputSub::Macros => super::input::macros::all(ui, core, s, svgs, pal),
            InputSub::Macro(which) => super::input::macros::one(ui, core, s, which, svgs, pal),
            InputSub::NewMacro => super::input::macros::new(ui, core, s, svgs, pal),
            InputSub::Knobs | InputSub::OwnKeys => {
                let own = page == InputSub::OwnKeys;
                super::input::extras::knobs(ui, core, s, own, svgs, pal)
            }
            InputSub::Colours => super::input::key_colours::show(ui, core, s, svgs, pal),
            InputSub::Try(trial) => super::input::trial::show(ui, core, s, trial, svgs, pal),
        }),
        Route::Settings => settings::show(ui, core, svgs, pal),
        Route::Check(_) => check::show(ui, core, svgs, pal),
        Route::Scenes(page) => scenes::show(ui, core, page, svgs, pal),
        Route::OneColour => one_colour::show(ui, core, svgs, pal),
        Route::Actions(page) => super::actions::show(ui, core, page, svgs, pal),
        Route::AddDevice => add::show(ui, core, svgs, pal),
    }
}

/// The screen of a sub page, by family: a Galaxy device's four own pages and its About are
/// `galaxy_sub`'s; the rest are `sub`'s (a Sony page on a Galaxy device is redirected to the
/// device page before it gets here).
fn sub_screen(
    ui: &mut Ui,
    core: &AppCore,
    device: &DeviceSnapshot,
    page: SubPage,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    match page {
        SubPage::GalaxyNoise
        | SubPage::GalaxySound
        | SubPage::GalaxyAmbient
        | SubPage::GalaxyControls => galaxy_sub::show(ui, core, device, page, svgs, pal),
        SubPage::GalaxyEar
        | SubPage::About
        | SubPage::Microphone
        | SubPage::Connection
        | SubPage::SoundCorrection
            if is_galaxy(device) =>
        {
            galaxy_sub::show(ui, core, device, page, svgs, pal)
        }
        SubPage::Sound
        | SubPage::Controls
        | SubPage::Battery
        | SubPage::GalaxyEar
        | SubPage::About
        | SubPage::Microphone
        | SubPage::Connection
        | SubPage::SoundCorrection
        | SubPage::SoundPresets
        | SubPage::SonyTouch
        | SubPage::OppoTouch
        | SubPage::TryIt => sub::show(ui, core, device, page, svgs, pal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::SubPage;

    #[test]
    fn two_devices_have_pages_with_ids_of_their_own() {
        let (a, b) = (DeviceId::from_bytes([1; 16]), DeviceId::from_bytes([2; 16]));
        assert_ne!(page_id(Route::Device(a)), page_id(Route::Device(b)));
        assert_ne!(
            page_id(Route::Sub(a, SubPage::Sound)),
            page_id(Route::Sub(b, SubPage::Sound))
        );
        assert_ne!(
            page_id(Route::Sub(a, SubPage::Sound)),
            page_id(Route::Sub(a, SubPage::Controls))
        );
    }
}
