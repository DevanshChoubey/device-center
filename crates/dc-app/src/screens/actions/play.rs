//! "Try it" on the page of an action (mock `ac-try*`): the countdown, what is being done, and how it ended.

use dc_api::input_devices::NOT_STORED;
use std::time::{Duration, Instant};

use dc_api::actions::{Action, Ended, Leave, Now, Use};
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
/// The same for the mouse.
const POINT_THERE: &str =
    "Go to the window it is meant for, and put the pointer where it should be.";
/// `.acn-count b`.
const SECONDS: TextSpec = TextSpec {
    size: 34.0,
    weight: 300,
    ..ROW_TITLE
};
const PAD: egui::Vec2 = vec2(20.0, 12.0);

/// Whether it needs a leave to type, or to use the mouse, that is not there.
pub(super) fn cannot(core: &AppCore, action: &Action) -> bool {
    let leave = action.does.uses().and_then(|of| core.actions.leave_of(of));
    matches!(leave, Some(Leave::ToAsk | Leave::NotOffered))
}

/// What stands before the words of a [`strip`].
pub(super) enum Lead {
    /// The seconds that are left.
    Seconds(u64),
    /// It is being done.
    Spinner,
    /// It records.
    Dot,
}

fn words(stage: Now, at: Instant, mouse: bool) -> (Lead, &'static str) {
    match stage {
        Now::Soon(starts) => {
            let left = starts.saturating_duration_since(at);
            let begun = u64::from(left.subsec_nanos() > 0);
            let whole = left.as_secs().saturating_add(begun).max(1);
            (
                Lead::Seconds(whole),
                if mouse { POINT_THERE } else { GO_THERE },
            )
        }
        Now::Starting => (Lead::Spinner, "Starting\u{2026}"),
        Now::LetGo => (
            Lead::Spinner,
            "Waiting: let go of Shift, Ctrl, Alt and Win first.",
        ),
        Now::Typing if mouse => (Lead::Spinner, "Using the mouse\u{2026}"),
        Now::Typing => (Lead::Spinner, "Typing\u{2026}"),
    }
}

/// What is being done, with "Stop".
pub(super) fn now(
    ui: &mut Ui,
    stage: Now,
    at: Instant,
    mouse: bool,
    pal: &Palette,
) -> Option<Intent> {
    let (lead, text) = words(stage, at, mouse);
    if let Now::Soon(starts) = stage {
        // Drawn again when the number changes.
        let left = starts.saturating_duration_since(at).subsec_nanos();
        let next = Duration::from_nanos(left.into()).max(Duration::from_millis(20));
        ui.ctx().request_repaint_after(next);
    }
    let mut stopped = false;
    block(ui, pal, |ui| stopped = strip(ui, &lead, text, STOP, pal));
    stopped.then(|| ask(ActionIntent::Stop))
}

/// A line of a group with something before the words and a button at its end; whether that was clicked.
pub(super) fn strip(ui: &mut Ui, lead: &Lead, text: &str, button: &str, pal: &Palette) -> bool {
    let number = match lead {
        Lead::Seconds(left) => {
            let text = left.to_string();
            Some(galley(ui, &text, SECONDS, pal.text, f32::INFINITY))
        }
        Lead::Spinner | Lead::Dot => None,
    };
    let room = ui.available_width() - 200.0;
    let line = galley(ui, text, ROW_SUB, pal.text, room);
    let high = number
        .as_ref()
        .map_or(28.0, |n| n.size().y)
        .max(line.size().y);
    let size = vec2(ui.available_width(), high + 2.0 * PAD.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let said = match lead {
        Lead::Seconds(left) => format!("{left} {text}"),
        Lead::Spinner | Lead::Dot => text.to_owned(),
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, said.clone()));
    let middle = rect.center().y;
    let mut x = rect.left() + PAD.x;
    match (lead, number) {
        (Lead::Seconds(_), Some(number)) => {
            let place = pos2(x, middle - number.size().y / 2.0);
            ui.painter().galley(place, number, pal.text);
            x += 40.0;
        }
        (Lead::Dot, _) => {
            ui.painter()
                .circle_filled(pos2(x + 5.0, middle), 5.0, pal.red);
            x += 22.0;
        }
        (Lead::Spinner | Lead::Seconds(_), _) => {
            spinner(ui.painter(), pos2(x + 7.0, middle), pal.accent);
            x += 26.0;
        }
    }
    let place = pos2(x, middle - line.size().y / 2.0);
    ui.painter().galley(place, line, pal.text);
    let inside = UiBuilder::new()
        .max_rect(rect.shrink2(vec2(PAD.x - 4.0, 0.0)))
        .layout(Layout::right_to_left(Align::Center));
    ui.scope_builder(inside, |ui| {
        btn(ui, button, BtnKind::Plain, true, true, pal).clicked()
    })
    .inner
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
    if let Deleting::NotStored(place) = core.actions.deleting() {
        let bold = format!("{} was not deleted.", action.name);
        let rest = format!("{}: {NOT_STORED}", place.device_name);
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
        let rest = if core.asks_in_a_window() {
            "The key was taken away or changed in the settings of your desktop."
        } else {
            "Another program has its key. Close that program and ask again, or give the action to the button again: it then gets \
             another key."
        };
        if act("Its button does nothing now.", rest, ASK_AGAIN) {
            intent = Some(ask(ActionIntent::AskKeyAgain));
        }
    }
    if cannot(core, action) {
        let of = action.does.uses().unwrap_or(Use::Keys);
        let not_offered = core.actions.leave_of(of) == Some(Leave::NotOffered);
        let bold = match (of, not_offered) {
            (Use::Keys, true) => "This desktop does not let apps type.",
            (Use::Keys, false) => "Your system has not allowed typing yet.",
            (Use::Pointer, true) => "This desktop does not let apps use the mouse.",
            (Use::Pointer, false) => "Your system has not allowed using the mouse yet.",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seconds_are_counted_down_to_one() {
        let now = Instant::now();
        for (ms, shown) in [
            (3_000, 3),
            (2_999, 3),
            (2_000, 2),
            (1_001, 2),
            (1, 1),
            (0, 1),
        ] {
            let at = now.checked_add(Duration::from_millis(ms)).unwrap();
            let (lead, _) = words(Now::Soon(at), now, false);
            assert!(matches!(lead, Lead::Seconds(n) if n == shown), "{ms} ms");
        }
    }
}
