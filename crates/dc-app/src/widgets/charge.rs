//! One battery as a line shows it: the part, a bolt, the bar and the value (mock `.bt-v`,
//! design/mock/index.html:449-468; design/mock/batteries.js `value`).
//!
//! The bar is only for a percentage: a word has none (rule A1).

use std::sync::Arc;

use egui::{
    Color32, Galley, Rect, Response, Sense, TextureHandle, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

use super::battery::paint_bar;
use super::{count, galley, square};
use crate::paint::svg::{Icon, Svgs};
use crate::theme::size::{MB_BAR_HEIGHT, MB_BAR_WIDTH};
use crate::theme::text::TextSpec;
use crate::theme::tokens::Palette;
use crate::view::batteries::{ChargeView, Tone};

/// `.bt-part` (:455).
const PART: TextSpec = spec(12.0, 400);
/// `.bt-bolt` (:456).
const BOLT: f32 = 13.0;

const fn spec(size: f32, weight: u16) -> TextSpec {
    TextSpec {
        size,
        weight,
        letter_spacing_em: 0.0,
        line_height: None,
    }
}

/// Where the batteries are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChargePlace {
    /// A row of the page. In a group at most [`ROW_NARROW`] wide the bars are left out.
    Row {
        /// Whether the group is wide enough for the bars.
        bars: bool,
    },
    /// A line of the tray, which has no room for the parts' names.
    Tray,
}

/// `@container grp (max-width: 560px)` (:468).
pub const ROW_NARROW: f32 = 560.0;

/// The measures of a place.
struct Measures {
    /// The value's size.
    size: f32,
    /// Between the parts of one battery.
    gap: f32,
    /// The value's least width.
    value: f32,
    /// Between two batteries.
    between: f32,
    bars: bool,
    parts: bool,
}

impl ChargePlace {
    fn measures(self) -> Measures {
        match self {
            // `.bt-vs`, `.bt-v`, `.bt-v > b` (:449-451, :468).
            Self::Row { bars } => Measures {
                size: 13.0,
                gap: 7.0,
                value: 34.0,
                between: if bars { 16.0 } else { 10.0 },
                bars,
                parts: true,
            },
            // `.bt-line`, `.bt-line .bt-v` (:459-460).
            Self::Tray => Measures {
                size: 12.0,
                gap: 5.0,
                value: 0.0,
                between: 9.0,
                bars: true,
                parts: false,
            },
        }
    }
}

/// One battery, measured.
struct Item<'a> {
    charge: &'a ChargeView,
    part: Option<Arc<Galley>>,
    bar: bool,
    value: Arc<Galley>,
    ink: Color32,
    width: f32,
}

/// A device's batteries, measured, to be drawn in one line.
pub struct Charges<'a> {
    items: Vec<Item<'a>>,
    measures: Measures,
    bolt: TextureHandle,
}

impl<'a> Charges<'a> {
    /// Measures `charges` for `place`.
    pub fn new(
        ui: &Ui,
        charges: &'a [ChargeView],
        place: ChargePlace,
        svgs: &mut Svgs,
        pal: &Palette,
    ) -> Self {
        let measures = place.measures();
        let items = charges
            .iter()
            .map(|c| item(ui, c, &measures, pal))
            .collect();
        Self {
            items,
            measures,
            bolt: svgs.icon(ui.ctx(), Icon::Bolt, pal.green, BOLT),
        }
    }

    /// The width they take.
    pub fn width(&self) -> f32 {
        let gaps = count(self.items.len().saturating_sub(1)) * self.measures.between;
        self.items.iter().map(|i| i.width).sum::<f32>() + gaps
    }

    /// The height they take.
    pub fn height(&self) -> f32 {
        let texts = self.items.iter().map(|i| i.value.size().y);
        texts.fold(BOLT, f32::max)
    }

    /// Draws them from `rect`'s left edge, centred on it. Each has its own name and tooltip.
    pub fn paint(self, ui: &mut Ui, rect: Rect, pal: &Palette) {
        let mut x = rect.left();
        for (index, item) in self.items.into_iter().enumerate() {
            let area = Rect::from_min_size(pos2(x, rect.top()), vec2(item.width, rect.height()));
            x += item.width + self.measures.between;
            let id = ui.id().with(("dc-charge", rect.min.y.to_bits(), index));
            let response = ui.interact(area, id, Sense::hover());
            paint_item(ui, &item, area, &self.measures, &self.bolt, pal);
            named(response, &item.charge.name);
        }
    }
}

fn named(response: Response, name: &str) {
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name));
    response.on_hover_text(name);
}

fn item<'a>(ui: &Ui, charge: &'a ChargeView, m: &Measures, pal: &Palette) -> Item<'a> {
    // `.bt-v > b` and its `none`, `low` and `old` (:451-455).
    let (weight, ink) = match charge.tone {
        Tone::Plain | Tone::Mid => (600, pal.text),
        Tone::Low => (600, pal.red_text),
        Tone::Old => (500, pal.text_2a),
        Tone::Unknown => (600, pal.text_3a),
    };
    let value = galley(ui, &charge.text, spec(m.size, weight), ink, f32::INFINITY);
    let part = charge
        .part
        .filter(|_| m.parts)
        .map(|part| galley(ui, part, PART, pal.text_2a, f32::INFINITY));
    let bar = m.bars && charge.percent.is_some();
    let mut width = value.size().x.max(m.value);
    if let Some(part) = &part {
        width += part.size().x + m.gap;
    }
    if charge.charging {
        width += BOLT + m.gap;
    }
    if bar {
        width += MB_BAR_WIDTH + m.gap;
    }
    Item {
        charge,
        part,
        bar,
        value,
        ink,
        width,
    }
}

fn paint_item(
    ui: &Ui,
    item: &Item<'_>,
    area: Rect,
    m: &Measures,
    bolt: &TextureHandle,
    pal: &Palette,
) {
    let middle = area.center().y;
    let mut x = area.left();
    if let Some(part) = &item.part {
        let at = pos2(x, middle - part.size().y / 2.0);
        ui.painter().galley(at, Arc::clone(part), pal.text_2a);
        x += part.size().x + m.gap;
    }
    if item.charge.charging {
        let rect = Rect::from_center_size(pos2(x + BOLT / 2.0, middle), square(BOLT));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(bolt.id(), rect, uv, Color32::WHITE);
        x += BOLT + m.gap;
    }
    if item.bar {
        let bar = Rect::from_min_size(
            pos2(x, middle - MB_BAR_HEIGHT / 2.0),
            vec2(MB_BAR_WIDTH, MB_BAR_HEIGHT),
        );
        let fill = item
            .charge
            .percent
            .map(|p| (p, bar_color(item.charge.tone, pal)));
        paint_bar(ui, bar, fill, pal);
    }
    let at = pos2(
        area.right() - item.value.size().x,
        middle - item.value.size().y / 2.0,
    );
    ui.painter().galley(at, Arc::clone(&item.value), item.ink);
}

/// `.mb-bar b` and its `low`, `mid` and `old` (:344-349).
fn bar_color(tone: Tone, pal: &Palette) -> Color32 {
    match tone {
        Tone::Plain => pal.green,
        Tone::Mid => pal.orange,
        Tone::Low => pal.red,
        Tone::Old | Tone::Unknown => pal.text_3,
    }
}
