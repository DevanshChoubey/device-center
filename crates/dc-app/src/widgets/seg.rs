//! The segmented control (mock `.seg`, design/mock/index.html:315-317).

use egui::{
    Color32, CornerRadius, Rect, Sense, Shape, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

use super::modes::outline_points;
use super::{black_shadow, count, faded, galley, radius};
use crate::theme::effect::{DISABLED_OPACITY, SEG_ON_SHADOW};
use crate::theme::size::{
    MODE_OUTLINE, MODE_OUTLINE_DASH, MODE_OUTLINE_DASH_GAP, SEG_BTN_PAD_X, SEG_BTN_PAD_Y,
    SEG_OUTLINE_OFFSET, SEG_PAD, SEG_WRAP_RADIUS,
};
use crate::theme::text::{SEG_BUTTON, SEG_BUTTON_ON};
use crate::theme::tokens::Palette;

/// The Galaxy pages' form of the control (mock `.seg.g`, `.seg.wrap`, design/mock/index.html
/// :371-373, :381, commit ad7aa27): each segment is dimmed on its own when it is disabled, the
/// pending one draws a dashed outline in the device's tone and keeps full opacity, and a `wrap`
/// control breaks into lines that end at the right.
#[derive(Clone, Copy, Debug)]
pub struct GalaxySeg {
    /// The option whose write waits for the device, if any (`.seg button.pending`).
    pub pending: Option<usize>,
    /// The device's tone, the pending outline's colour (`var(--tone)`).
    pub tone: Color32,
    /// Whether the options break into lines (`.seg.wrap`).
    pub wrap: bool,
}

/// Draws the control with `on` selected (what the device confirmed; `None` selects nothing) and
/// returns the index of the option clicked this frame. A control that is not `enabled` is dimmed
/// and reports nothing; the mock draws none, so it takes the dimming of its disabled controls
/// (design/mock/index.html:185).
pub fn seg(
    ui: &mut Ui,
    options: &[&str],
    on: Option<usize>,
    enabled: bool,
    pal: &Palette,
) -> Option<usize> {
    draw(ui, options, on, enabled, None, None, pal)
}

/// As [`seg`], for one of several that offer the same: `of` stands before each option for assistive tools, as
/// "Works" alone does not say what does.
pub fn seg_of(
    ui: &mut Ui,
    of: &str,
    options: &[&str],
    on: Option<usize>,
    pal: &Palette,
) -> Option<usize> {
    draw(ui, options, on, true, None, Some(of), pal)
}

/// As [`seg`] in the Galaxy form: a control that is not `enabled` dims its segments one by one
/// and the pending one stays at full opacity (design/mock/index.html:372-373).
pub fn seg_galaxy(
    ui: &mut Ui,
    options: &[&str],
    on: Option<usize>,
    enabled: bool,
    galaxy: GalaxySeg,
    pal: &Palette,
) -> Option<usize> {
    draw(ui, options, on, enabled, Some(galaxy), None, pal)
}

/// The lines the segments fall on: the index ranges, each as wide as `max` allows. One line when
/// the control does not wrap.
fn lines(widths: &[f32], max: f32, wrap: bool) -> Vec<std::ops::Range<usize>> {
    if !wrap {
        return std::iter::once(0..widths.len()).collect();
    }
    let mut out = Vec::new();
    let (mut start, mut used) = (0, 0.0);
    for (i, w) in widths.iter().enumerate() {
        if i > start && used + w > max {
            out.push(start..i);
            start = i;
            used = 0.0;
        }
        used += w;
    }
    out.push(start..widths.len());
    out
}

/// The dashed outline of the pending segment: `outline: 2px dashed var(--tone); outline-offset:
/// -2px` (design/mock/index.html:371), so the band lies inside the edge and its centre line is
/// 1 px in.
fn paint_pending(painter: &egui::Painter, rect: Rect, tone: Color32) {
    let band = rect.shrink(-SEG_OUTLINE_OFFSET - MODE_OUTLINE / 2.0);
    painter.extend(Shape::dashed_line(
        &outline_points(band, band.height() / 2.0),
        Stroke::new(MODE_OUTLINE, tone),
        MODE_OUTLINE_DASH,
        MODE_OUTLINE_DASH_GAP,
    ));
}

/// How one segment is drawn.
struct Look {
    selected: bool,
    opacity: f32,
    /// The tone of the dashed outline of a pending segment.
    pending: Option<Color32>,
}

/// One segment: the lifted pill of the one that is on, the outline of the pending one, the text.
fn paint_button(
    painter: &egui::Painter,
    rect: Rect,
    galley: std::sync::Arc<egui::Galley>,
    look: &Look,
    pal: &Palette,
) {
    let round = CornerRadius::same(u8::MAX);
    if look.selected {
        painter.add(black_shadow(SEG_ON_SHADOW, look.opacity).as_shape(rect, round));
        painter.rect_filled(rect, round, faded(pal.card, look.opacity));
    }
    if let Some(tone) = look.pending {
        paint_pending(painter, rect, tone);
    }
    painter.galley(rect.center() - galley.size() / 2.0, galley, pal.text);
}

/// The text of every segment, its width and the height of a segment.
fn measure(
    ui: &Ui,
    options: &[&str],
    on: Option<usize>,
    opacity_of: &dyn Fn(usize) -> f32,
    pal: &Palette,
) -> (Vec<std::sync::Arc<egui::Galley>>, Vec<f32>, f32) {
    let galleys: Vec<_> = options
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let spec = if on == Some(i) {
                SEG_BUTTON_ON
            } else {
                SEG_BUTTON
            };
            galley(
                ui,
                text,
                spec,
                faded(pal.text, opacity_of(i)),
                f32::INFINITY,
            )
        })
        .collect();
    let text_height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
    let button_height = text_height + 2.0 * SEG_BTN_PAD_Y;
    let widths: Vec<f32> = galleys
        .iter()
        .map(|g| g.size().x + 2.0 * SEG_BTN_PAD_X)
        .collect();
    (galleys, widths, button_height)
}

fn draw(
    ui: &mut Ui,
    options: &[&str],
    on: Option<usize>,
    enabled: bool,
    galaxy: Option<GalaxySeg>,
    of: Option<&str>,
    pal: &Palette,
) -> Option<usize> {
    // `.seg.g button:disabled` dims the segment, not the pill (:372); the plain control dims
    // as a whole.
    let pill_opacity = if enabled || galaxy.is_some() {
        1.0
    } else {
        DISABLED_OPACITY
    };
    let opacity_of = |i: usize| {
        let pending = galaxy.is_some_and(|g| g.pending == Some(i));
        if enabled || pending {
            1.0
        } else {
            DISABLED_OPACITY
        }
    };
    let (galleys, widths, button_height) = measure(ui, options, on, &opacity_of, pal);
    let wrap = galaxy.is_some_and(|g| g.wrap);
    let rows = lines(&widths, ui.available_width() - 2.0 * SEG_PAD, wrap);
    let row_width =
        |r: &std::ops::Range<usize>| widths.get(r.clone()).map_or(0.0, |w| w.iter().sum::<f32>());
    let widest = rows.iter().map(row_width).fold(0.0, f32::max);
    let total = vec2(
        widest + 2.0 * SEG_PAD,
        button_height * count(rows.len()) + 2.0 * SEG_PAD,
    );
    let base = ui.auto_id_with("seg");
    let (outer, _) = ui.allocate_exact_size(total, Sense::hover());
    let pill = if wrap {
        radius(SEG_WRAP_RADIUS)
    } else {
        CornerRadius::same(u8::MAX)
    };
    ui.painter()
        .rect_filled(outer, pill, faded(pal.fill, pill_opacity));
    let mut galleys: Vec<_> = galleys.into_iter().map(Some).collect();
    let mut clicked = None;
    for (line, range) in rows.iter().enumerate() {
        // `justify-content: flex-end`: a short line ends at the right.
        let mut x = if wrap {
            outer.right() - SEG_PAD - row_width(range)
        } else {
            outer.left() + SEG_PAD
        };
        let top = outer.top() + SEG_PAD + button_height * count(line);
        for i in range.clone() {
            let (Some(width), Some(galley)) = (widths.get(i).copied(), galleys.get_mut(i)) else {
                continue;
            };
            let Some(galley) = galley.take() else {
                continue;
            };
            let rect = Rect::from_min_size(pos2(x, top), vec2(width, button_height));
            x += width;
            let opacity = opacity_of(i);
            let sense = if enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(rect, base.with(i), sense);
            super::focus::register(&response, rect.height() / 2.0);
            let selected = on == Some(i);
            let label = options.get(i).copied().unwrap_or_default();
            let label = of.map_or_else(|| label.to_owned(), |of| format!("{of}: {label}"));
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::RadioButton, enabled, selected, &label)
            });
            let look = Look {
                selected,
                opacity,
                pending: galaxy.filter(|g| g.pending == Some(i)).map(|g| g.tone),
            };
            paint_button(ui.painter(), rect, galley, &look, pal);
            if enabled && response.clicked() {
                clicked = Some(i);
            }
        }
    }
    clicked
}
