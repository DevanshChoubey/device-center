//! "Try it" on the page of an action (mock `ac-try*`): the countdown, what is being done, and how it ended.

use std::time::{Duration, Instant};

use dc_api::actions::{Action, Ended, Leave, Now};
use egui::{Align, Layout, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};

use super::{ASK_AGAIN, ask, block};
use crate::actions::{ActionIntent, ActionsPage, Deleting};
use crate::core::AppCore;
use crate::paint::spinner::spinner;
use crate::paint::svg::Svgs;
use crate::route::Route;
use crate::screens::Intent;
use crate::theme::text::{ROW_SUB, ROW_TITLE, TextSpec};
use crate::theme::tokens::Palette;
use crate::widgets::banner::{BannerButton, BannerKind, banner, banner_with_actions};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::galley;

/// Ends what is being done.
pub(super) const STOP: &str = "Stop";
/// Beside the seconds.
const GO_THERE: &str = "Go to the window it is meant for, and click where it should type.";
/// `.acn-count b`.
const SECONDS: TextSpec = TextSpec {
    size: 34.0,
    weight: 300,
    ..ROW_TITLE
};
const PAD: egui::Vec2 = vec2(20.0, 12.0);
/// How often the countdown is drawn again.
const AGAIN: Duration = Duration::from_millis(100);

/// Whether it needs a leave to type that is not there.
pub(super) fn cannot(core: &AppCore, action: &Action) -> bool {
    let missing = matches!(core.actions.leave(), Some(Leave::ToAsk | Leave::NotOffered));
    action.does.types() && missing
}

fn words(stage: Now, at: Instant) -> (Option<String>, &'static str) {
    match stage {
        Now::Soon(starts) => {
            let left = starts.saturating_duration_since(at);
            let begun = u64::from(left.subsec_nanos() > 0);
            let whole = left.as_secs().saturating_add(begun).max(1);
            (Some(whole.to_string()), GO_THERE)
        }
        Now::Starting => (None, "Starting\u{2026}"),
        Now::LetGo => (None, "Waiting: let go of Shift, Ctrl, Alt and Win first."),
        Now::Typing => (None, "Typing\u{2026}"),
    }
}

/// What is being done, with "Stop".
pub(super) fn now(ui: &mut Ui, stage: Now, at: Instant, pal: &Palette) -> Option<Intent> {
    let (left, text) = words(stage, at);
    if left.is_some() {
        ui.ctx().request_repaint_after(AGAIN);
    }
    let mut intent = None;
    block(ui, pal, |ui| {
        let number = left
            .as_ref()
            .map(|n| galley(ui, n, SECONDS, pal.text, f32::INFINITY));
        let room = ui.available_width() - 180.0;
        let line = galley(ui, text, ROW_SUB, pal.text, room);
        let high = number.as_ref().map_or(20.0, |n| n.size().y).max(28.0);
        let size = vec2(ui.available_width(), high + 2.0 * PAD.y);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        response.widget_info(|| {
            let said = format!("{} {text}", left.as_deref().unwrap_or_default());
            WidgetInfo::labeled(WidgetType::Label, true, said.trim())
        });
        let middle = rect.center().y;
        let mut x = rect.left() + PAD.x;
        if let Some(number) = number {
            let place = pos2(x, middle - number.size().y / 2.0);
            ui.painter().galley(place, number, pal.text);
            x += 40.0;
        } else {
            spinner(ui.painter(), pos2(x + 7.0, middle), pal.accent);
            x += 26.0;
        }
        let place = pos2(x, middle - line.size().y / 2.0);
        ui.painter().galley(place, line, pal.text);
        let inside = UiBuilder::new()
            .max_rect(rect.shrink2(vec2(PAD.x, 0.0)))
            .layout(Layout::right_to_left(Align::Center));
        ui.scope_builder(inside, |ui| {
            if btn(ui, STOP, BtnKind::Plain, true, true, pal).clicked() {
                intent = Some(ask(ActionIntent::Stop));
            }
        });
    });
    intent
}

/// How the last try ended, and what keeps its button from working.
pub(super) fn ended(
    ui: &mut Ui,
    core: &AppCore,
    action: &Action,
    lost: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let mut intent = None;
    if let Deleting::NotBack(place) = core.actions.deleting() {
        let bold = format!("{} was not deleted.", action.name);
        let (device, button) = (&place.device_name, place.button.to_lowercase());
        let rest = format!("{device} did not confirm the original of the {button}.");
        banner(ui, BannerKind::Warn, &bold, &rest, svgs, pal);
    }
    let mut act = |bold: &str, rest: &str, label: &str| {
        let button = BannerButton {
            label,
            kind: BtnKind::Plain,
            name: None,
        };
        let (_, clicked) =
            banner_with_actions(ui, BannerKind::Warn, bold, rest, &[button], svgs, pal);
        clicked.is_some()
    };
    if lost && !core.actions.asks_key() {
        let rest = "The key was taken away or changed in the settings of your desktop.";
        if act("Its button does nothing now.", rest, ASK_AGAIN) {
            intent = Some(ask(ActionIntent::AskKeyAgain));
        }
    }
    if cannot(core, action) {
        let bold = if core.actions.leave() == Some(Leave::NotOffered) {
            "This desktop does not let apps type."
        } else {
            "Your system has not allowed typing yet."
        };
        if act(bold, "More is on the page of the actions.", "Go there") {
            intent = Some(Intent::Go(Route::Actions(ActionsPage::List)));
        }
    }
    if let Some(tried) = core.actions.tried().filter(|t| t.name == action.name) {
        let (bold, rest) = tried.ended.words(&tried.does);
        let kind = match tried.ended {
            Ended::Opened | Ended::Typed(_) | Ended::Stopped(_) => BannerKind::Info,
            Ended::NotOpened(_) | Ended::NotTyped(_) | Ended::Busy => BannerKind::Warn,
        };
        banner(ui, kind, bold, &rest, svgs, pal);
    }
    intent
}
