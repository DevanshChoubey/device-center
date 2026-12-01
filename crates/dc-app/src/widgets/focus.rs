//! The keyboard focus ring (design/mock/index.html:90-94, review P0-4): one ring for every
//! focusable control, drawn from one place.
//!
//! The ring is 2 pt wide, 2 pt away from the control, in the `--focus` colour (the accent: the
//! palette has no `--focus` token yet, so this uses [`Palette::accent`]; the colour-token change adds
//! it) and follows the control's corner radius. It shows for keyboard focus only (CSS
//! `:focus-visible`): it appears when Tab or an arrow key moves focus, and goes when the pointer
//! presses. Widgets do not draw it; they only tell it their radius with [`register`], and the
//! shell calls [`track_input`] before the frame is drawn and [`paint`] after, so even a control
//! that forgets to register gets a ring (with a default radius, and no scrolling into view).

use egui::{Context, Event, Id, Key, Rect, Response, Stroke, StrokeKind};

use crate::theme::frame::{FOCUS_RING_OFFSET, FOCUS_RING_WIDTH};
use crate::theme::tokens::Palette;

/// Where the last input's kind is kept: `true` when the keyboard moved focus last.
const KEYBOARD: &str = "dc-focus-keyboard";
/// A row's corner radius when focused (`.row:focus-visible { border-radius: 16px }`,
/// design/mock/index.html:94).
pub const ROW_RADIUS: f32 = 16.0;
/// The corner radius used for a control that did not say its own, capped at half its height.
const DEFAULT_RADIUS: f32 = 12.0;

fn radius_key(id: Id) -> Id {
    id.with("dc-focus-radius")
}

/// Tells the ring the corner radius of the control `response` belongs to (points), and brings
/// the control into view when the keyboard has just moved focus to it (egui does not scroll to
/// a focused control by itself, so Tab would end on one below the fold). Every focusable
/// control calls this once when it is drawn.
pub fn register(response: &Response, radius: f32) {
    response
        .ctx
        .data_mut(|d| d.insert_temp(radius_key(response.id), radius));
    if response.gained_focus() && keyboard_focus(&response.ctx) {
        response.scroll_to_me(None);
    }
}

/// Reads this frame's input: Tab or an arrow key makes focus visible, a press of any pointer
/// button (or a touch) hides it. Call once at the start of the frame.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "egui's event enum is not a domain enum and grows with egui: only these events matter"
)]
pub fn track_input(ctx: &Context) {
    let last = ctx.input(|i| {
        i.events.iter().fold(None, |last, event| match event {
            Event::Key {
                key: Key::Tab | Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight,
                pressed: true,
                ..
            } => Some(true),
            Event::PointerButton { pressed: true, .. } | Event::Touch { .. } => Some(false),
            // egui's own event enum, not a domain one: every other event leaves it as it was.
            _ => last,
        })
    });
    if let Some(keyboard) = last {
        ctx.data_mut(|d| d.insert_temp(Id::new(KEYBOARD), keyboard));
    }
}

/// Whether the focus ring is showing: focus was last moved by the keyboard.
pub fn keyboard_focus(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::new(KEYBOARD)))
        .unwrap_or(false)
}

/// The ring's rectangle for a control at `rect`: the stroke's centre line, so its inner edge is
/// [`FOCUS_RING_OFFSET`] from the control (`outline-offset`).
pub fn ring_rect(rect: Rect) -> Rect {
    rect.expand(FOCUS_RING_OFFSET + FOCUS_RING_WIDTH / 2.0)
}

/// The corner radius of the ring around a control of `rect` whose own corners are `radius`
/// (`None`: it did not say).
pub fn ring_radius(rect: Rect, radius: Option<f32>) -> f32 {
    let own = radius.unwrap_or_else(|| DEFAULT_RADIUS.min(rect.height().min(rect.width()) / 2.0));
    own + FOCUS_RING_OFFSET + FOCUS_RING_WIDTH / 2.0
}

/// Paints the ring around the focused control, in its own layer so a dialog stays over a
/// control it covers. Call once at the end of the frame.
pub fn paint(ctx: &Context, pal: &Palette) {
    if !keyboard_focus(ctx) {
        return;
    }
    let Some(id) = ctx.memory(egui::Memory::focused) else {
        return;
    };
    let Some(response) = ctx.read_response(id) else {
        return;
    };
    let rect = response.rect;
    if !(rect.is_positive() && rect.is_finite() && response.interact_rect.is_positive()) {
        return;
    }
    let radius = ctx.data(|d| d.get_temp::<f32>(radius_key(id)));
    let mut painter = ctx.layer_painter(response.layer_id);
    if response.interact_rect != rect {
        // Partly scrolled out of its area: the ring is cut where the control is.
        painter.set_clip_rect(
            response
                .interact_rect
                .expand(FOCUS_RING_OFFSET + FOCUS_RING_WIDTH),
        );
    }
    painter.rect_stroke(
        ring_rect(rect),
        super::radius(ring_radius(rect, radius)),
        Stroke::new(FOCUS_RING_WIDTH, pal.accent),
        StrokeKind::Middle,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    #[test]
    fn the_ring_is_two_points_wide_and_two_points_out() {
        // derived-doc: design/mock/index.html:92 (`outline: 2px solid var(--focus)`,
        // `outline-offset: 2px`): the outline's inner edge is 2 away from the control, so the
        // stroke's centre line is 2 + 1 away.
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(100.0, 40.0));
        let ring = ring_rect(rect);
        assert_eq!(ring.min, pos2(7.0, 17.0));
        assert_eq!(ring.max, pos2(113.0, 63.0));
    }

    #[test]
    fn the_ring_follows_the_controls_radius() {
        // derived-doc: design/mock/index.html:94 (`.row:focus-visible { border-radius: 16px }`),
        // and an outline follows the border radius plus its offset (CSS Basic UI 4).
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 60.0));
        assert_eq!(ring_radius(rect, Some(16.0)), 19.0);
        // No radius given: 12, but never more than half the control.
        assert_eq!(ring_radius(rect, None), 15.0);
        let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(12.0, 12.0));
        assert_eq!(ring_radius(small, None), 9.0);
    }
}
