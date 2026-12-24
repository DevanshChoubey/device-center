//! The hero of a device's page: its art, name, model, freshness and batteries (design/mock/index.html
//! `hero`, :623; its two forms in a wide window: NOTES.md, "Wide windows").

use egui::{
    Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
    WidgetType, pos2, vec2,
};

use super::columns::{HeroForm, hero_form};
use crate::paint::gradient::Radial;
use crate::paint::svg::{Art, ArtStyle, Icon, Svgs, shadow_margin};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    BATT_MARGIN_TOP, FRESH_CAPSULE_HEIGHT, HERO_ART_SIZE, HERO_BORDER_RADIUS,
};
use crate::theme::text::{HERO_MODEL, HERO_NAME};
use crate::theme::tokens::Palette;
use crate::view::device::{BatteryView, FreshLine};
use crate::widgets::battery::batteries_with;
use crate::widgets::fresh::fresh;
use crate::widgets::{faded, galley, half_leading_lift, radius};

/// `.hero margin-top` (design/mock/index.html:208).
const HERO_MARGIN_TOP: f32 = 4.0;
/// `.hero` padding: top, sides, bottom (:208).
const HERO_PAD: (f32, f32, f32) = (30.0, 32.0, 28.0);
/// `.hero` border (:210).
const HERO_BORDER: f32 = 1.0;
/// The grid's column gap between the art and the text (:209).
const HERO_COLUMN_GAP: f32 = 30.0;
/// The grid's row gap (:209).
const HERO_ROW_GAP: f32 = 10.0;
/// `.hero-model margin-top` (:222).
const HERO_MODEL_MARGIN_TOP: f32 = -4.0;
/// `.hero.off .hero-art opacity` (:220).
const HERO_ART_OFF_OPACITY: f32 = 0.55;
/// `.hero-art` drop shadow `0 18px 30px` at 28% (:217).
const HERO_ART_SHADOW: (f32, f32, f32) = (18.0, 30.0, 0.28);
/// The dark art's card, mixed with the tone: `#0c0e16` (:217).
const HERO_ART_DARK_CARD: Color32 = Color32::from_rgb(0x0c, 0x0e, 0x16);
/// The light art's ink, mixed with the tone: `#10121a` (:218).
const HERO_ART_LIGHT_INK: Color32 = Color32::from_rgb(0x10, 0x12, 0x1a);
/// Across two columns (`.w-page > .hero`): how much narrower than half the hero the batteries are.
const ACROSS_SHIFT: f32 = 44.0;
/// A column of its own (`.w-side .hero`): the padding, the art and the space under it.
const TALL_PAD: (f32, f32, f32) = (34.0, 32.0, 32.0);
const TALL_ART: f32 = 220.0;
const TALL_ART_GAP: f32 = 24.0;
/// The icon of the line in the batteries' place.
const BATTERY_LINE_ICON: f32 = 16.0;

/// What the hero shows.
pub(super) struct Hero<'a> {
    pub(super) name: &'a str,
    /// The line under the name.
    pub(super) model: &'a str,
    pub(super) fresh: &'a FreshLine,
    pub(super) batteries: &'a [BatteryView],
    /// A plain line in place of the batteries, for one that cannot be read.
    pub(super) battery_line: Option<&'a str>,
    /// Which batteries are still being read.
    pub(super) loading: &'a [bool],
    pub(super) art: Art,
    pub(super) tone: Color32,
    /// Its values are not current: the art is dim.
    pub(super) off: bool,
}

/// The hero: the art, the name, the model, the freshness capsule and the batteries on a card
/// tinted with the device's tone (:210-235).
pub(super) fn hero_card(ui: &mut Ui, hero: &Hero<'_>, svgs: &mut Svgs, pal: &Palette) {
    ui.add_space(HERO_MARGIN_TOP);
    let (off, tone) = (hero.off, hero.tone);
    let form = hero_form(ui);
    let outer_min = ui.cursor().min;
    let width = ui.available_width();
    let (pad_top, pad_x, pad_bottom) = match form {
        HeroForm::Row | HeroForm::Across => HERO_PAD,
        HeroForm::Tall => TALL_PAD,
    };
    let inset = HERO_BORDER + pad_x;
    let content = Rect::from_min_size(
        outer_min + vec2(inset, HERO_BORDER + pad_top),
        vec2((width - 2.0 * inset).max(0.0), f32::INFINITY),
    );
    let backdrop = ui.painter().add(Shape::Noop);
    let (content_height, art_centre, art_size) = contents(ui, hero, form, content, svgs, pal);
    let hero_rect = Rect::from_min_max(
        outer_min,
        pos2(
            outer_min.x + width,
            content.top() + content_height + pad_bottom + HERO_BORDER,
        ),
    );
    ui.allocate_rect(hero_rect, Sense::hover());
    ui.painter()
        .set(backdrop, backdrop_shape(hero_rect, tone, pal));

    let art_rect = Rect::from_center_size(content.min + art_centre, vec2(art_size, art_size));
    let (ink, card) = if pal.is_dark() {
        (
            Color32::WHITE,
            mix(tone, 55, Mix::Color(HERO_ART_DARK_CARD)),
        )
    } else {
        (
            mix(tone, 30, Mix::Color(HERO_ART_LIGHT_INK)),
            Color32::WHITE,
        )
    };
    let style = ArtStyle::Stage {
        drop_shadow: HERO_ART_SHADOW,
    };
    let texture = svgs.art(ui.ctx(), hero.art, style, ink, card, art_size);
    let tint = if off {
        faded(Color32::WHITE, HERO_ART_OFF_OPACITY)
    } else {
        Color32::WHITE
    };
    // `overflow: hidden`: the shadow stops at the hero's edge.
    ui.painter().with_clip_rect(hero_rect).image(
        texture.id(),
        art_rect.expand(shadow_margin(style)),
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        tint,
    );
}

/// Draws all but the art. Returns the height it all takes, and the art's centre in it and size.
fn contents(
    ui: &mut Ui,
    hero: &Hero<'_>,
    form: HeroForm,
    content: Rect,
    svgs: &mut Svgs,
    pal: &Palette,
) -> (f32, Vec2, f32) {
    let beside = HERO_ART_SIZE + HERO_COLUMN_GAP;
    match form {
        HeroForm::Row => {
            let mut text = column(ui, content, (beside, 0.0), None);
            hero_words(&mut text, hero, pal);
            text.add_space(HERO_ROW_GAP);
            hero_batteries(&mut text, hero, svgs, pal);
            let height = text.min_rect().height().max(HERO_ART_SIZE);
            let centre = vec2(HERO_ART_SIZE / 2.0, height / 2.0);
            (height, centre, HERO_ART_SIZE)
        }
        HeroForm::Across => {
            // The batteries stand over the page's second column.
            let right = content.width() / 2.0 - ACROSS_SHIFT;
            let words = (content.width() - beside - HERO_COLUMN_GAP - right).max(0.0);
            let words_height = words_height(ui, hero, words, pal);
            let batteries = batteries_height(ui, hero, right, pal);
            let height = HERO_ART_SIZE.max(words_height).max(batteries);
            let middle = |own: f32| (height - own) / 2.0;
            let at = (beside, middle(words_height));
            hero_words(&mut column(ui, content, at, Some(words)), hero, pal);
            let at = (content.width() - right, middle(batteries) - BATT_MARGIN_TOP);
            hero_batteries(&mut column(ui, content, at, Some(right)), hero, svgs, pal);
            (
                height,
                vec2(HERO_ART_SIZE / 2.0, height / 2.0),
                HERO_ART_SIZE,
            )
        }
        HeroForm::Tall => {
            let below = TALL_ART + TALL_ART_GAP;
            let mut text = column(ui, content, (0.0, below), None);
            hero_words(&mut text, hero, pal);
            text.add_space(HERO_ROW_GAP);
            hero_batteries(&mut text, hero, svgs, pal);
            let centre = vec2(content.width() / 2.0, TALL_ART / 2.0);
            (below + text.min_rect().height(), centre, TALL_ART)
        }
    }
}

/// A column of the hero at `(x, y)` of its content: `width` wide, or as wide as the rest.
fn column(ui: &mut Ui, content: Rect, (x, y): (f32, f32), width: Option<f32>) -> Ui {
    let width = width.unwrap_or((content.width() - x).max(0.0));
    ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                content.min + vec2(x, y),
                vec2(width, f32::INFINITY),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    )
}

/// The name, the model and the freshness capsule.
fn hero_words(ui: &mut Ui, hero: &Hero<'_>, pal: &Palette) {
    let text_width = ui.available_width();
    let name = galley(&*ui, hero.name, HERO_NAME, pal.text, text_width);
    let (name_rect, name_response) = ui.allocate_exact_size(name.size(), Sense::hover());
    name_response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name.text()));
    let lift = half_leading_lift(&*ui, hero.name, HERO_NAME, &name);
    ui.painter()
        .galley(name_rect.min - vec2(0.0, lift), name, pal.text);
    ui.add_space(HERO_ROW_GAP + HERO_MODEL_MARGIN_TOP);
    let model = galley(&*ui, hero.model, HERO_MODEL, pal.text_2a, text_width);
    let (model_rect, model_response) = ui.allocate_exact_size(model.size(), Sense::hover());
    model_response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, model.text()));
    ui.painter().galley(model_rect.min, model, pal.text_2a);
    ui.add_space(HERO_ROW_GAP);
    fresh(ui, hero.fresh, true, pal);
}

/// The height of [`hero_words`] in `width`, with the capsule on one line.
fn words_height(ui: &Ui, hero: &Hero<'_>, width: f32, pal: &Palette) -> f32 {
    let name = galley(ui, hero.name, HERO_NAME, pal.text, width);
    let model = galley(ui, hero.model, HERO_MODEL, pal.text_2a, width);
    let gaps = 2.0 * HERO_ROW_GAP + HERO_MODEL_MARGIN_TOP;
    name.size().y + model.size().y + gaps + FRESH_CAPSULE_HEIGHT
}

/// The batteries, or the line in their place.
fn hero_batteries(ui: &mut Ui, hero: &Hero<'_>, svgs: &mut Svgs, pal: &Palette) {
    batteries_with(ui, hero.batteries, hero.loading, svgs, pal);
    if let Some(line) = hero.battery_line {
        battery_line(ui, line, svgs, pal);
    }
}

/// The height of [`hero_batteries`] in `width`, without the space above them.
fn batteries_height(ui: &Ui, hero: &Hero<'_>, width: f32, pal: &Palette) -> f32 {
    match hero.battery_line {
        Some(_) => BATTERY_LINE_ICON,
        None => crate::widgets::battery::height(ui, hero.batteries, hero.loading, width, pal),
    }
}

/// `.in-battline` (design/mock/inputs.js): the battery's icon and why there is no number.
fn battery_line(ui: &mut Ui, line: &str, svgs: &mut Svgs, pal: &Palette) {
    const ICON: f32 = BATTERY_LINE_ICON;
    const GAP: f32 = 8.0;
    let width = ui.available_width();
    let text = galley(
        ui,
        line,
        crate::theme::text::ROW_TITLE,
        pal.text_2a,
        width - ICON - GAP,
    );
    let height = text.size().y.max(ICON);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, line));
    let icon = Rect::from_center_size(
        pos2(rect.left() + ICON / 2.0, rect.center().y),
        vec2(ICON, ICON),
    );
    crate::widgets::paint_icon(ui, svgs, Icon::Battery, pal.text_2a, icon);
    let at = pos2(icon.right() + GAP, rect.center().y - text.size().y / 2.0);
    ui.painter().galley(at, text, pal.text_2a);
}

/// The hero's background: the tone's 14% over the card, two radial glows and a border
/// (design/mock/index.html:210-214).
fn backdrop_shape(rect: Rect, tone: Color32, pal: &Palette) -> Shape {
    let clear = Color32::TRANSPARENT;
    let inner = rect.shrink(HERO_BORDER);
    let inner_radius = HERO_BORDER_RADIUS - HERO_BORDER;
    let top_left = Radial {
        w_pct: 90.0,
        h_pct: 120.0,
        at_x_pct: 0.0,
        at_y_pct: 0.0,
        stops: vec![(0.0, mix(tone, 70, Mix::Transparent)), (0.62, clear)],
    };
    let bottom_right = Radial {
        w_pct: 70.0,
        h_pct: 90.0,
        at_x_pct: 100.0,
        at_y_pct: 100.0,
        stops: vec![(0.0, mix(tone, 35, Mix::Transparent)), (0.70, clear)],
    };
    Shape::Vec(vec![
        Shape::rect_filled(
            rect,
            radius(HERO_BORDER_RADIUS),
            mix(tone, 14, Mix::Color(pal.card)),
        ),
        bottom_right.shape(inner, inner_radius),
        top_left.shape(inner, inner_radius),
        Shape::rect_stroke(
            rect,
            radius(HERO_BORDER_RADIUS),
            Stroke::new(HERO_BORDER, mix(tone, 35, Mix::Color(pal.line))),
            StrokeKind::Inside,
        ),
    ])
}
