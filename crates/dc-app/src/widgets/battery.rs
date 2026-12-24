//! Batteries: the hero's numerals with a bar and label (mock `.batteries`, design/mock/index.html:
//! 228-240, :551-560) and the card's small battery (`.minibatt`, :298-307, :561-569).
//!
//! A part with no charge draws "—", an empty bar and its note; it never draws 0 (rule A1). The
//! note, the level and the charging flag come from the [`BatteryView`]; nothing is worded here.

use std::sync::Arc;

use egui::epaint::RectShape;
use egui::{
    Color32, CornerRadius, Galley, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType,
    pos2, vec2,
};

use super::{baseline, count, galley, half_leading_lift, paint_icon, radius, square};
use crate::paint::skeleton;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::size::{
    BATT_BAR_HEIGHT, BATT_BAR_MARGIN_BOTTOM, BATT_BAR_MARGIN_TOP, BATT_BAR_RADIUS, BATT_BOLT,
    BATT_GAP, BATT_MARGIN_TOP, BATT_MAX_WIDTH, BATT_NUM_GAP, MB_BAR_BORDER, MB_BAR_HEIGHT,
    MB_BAR_PAD, MB_BAR_RADIUS, MB_BAR_WIDTH, MB_CAP_HEIGHT, MB_CAP_OVERHANG, MB_CAP_RADIUS,
    MB_CAP_TOP, MB_CAP_WIDTH, MB_FILL_RADIUS, MB_GAP, MB_ITEM_GAP, MB_MARGIN_TOP, MB_ROW_GAP,
};
use crate::theme::text::{
    BATT_LABEL, BATT_NUM, BATT_NUM_UNIT, BATT_WORD, MINIBATT, MINIBATT_BOLD, MINIBATT_BOLD_STALE,
};
use crate::theme::tokens::Palette;
use crate::view::device::{BatteryView, Level};
use crate::view::skeleton::BATTERY_NOT_READ_YET;

/// The numeral skeleton's width as a share of the column (`sk("72%", 34, 10)`, mock :679).
const LOADING_NUMBER_SHARE: f32 = 0.72;
/// Its height and corner radius (mock :679).
const LOADING_NUMBER_HEIGHT: f32 = 34.0;
const LOADING_NUMBER_RADIUS: f32 = 10.0;

/// The bar's fill colour for a level (`.batt-bar b`, `.mb-bar b`).
fn level_color(level: Level, pal: &Palette) -> Color32 {
    match level {
        Level::Ok => pal.green,
        Level::Mid => pal.orange,
        Level::Low => pal.red,
        Level::Old => pal.text_3,
    }
}

/// The name of a small battery, for its tooltip and its accessible name (design/mock/index.html
/// `mini()`, commit 49b3c2b): "Case 82%", "Right battery not reported", "Battery 72%". A part is
/// named by its label only when the card has several; the visible text keeps the short letter.
fn mini_name(part: &BatteryView, several: bool) -> String {
    let who = if several {
        part.label.as_str()
    } else {
        "Battery"
    };
    if let Some(word) = part.word {
        return format!("{who}: {}", word.to_lowercase());
    }
    match part.percent {
        Some(percent) => format!("{who} {percent}%"),
        None if several => format!("{who} battery not reported"),
        None => "Battery not reported".to_owned(),
    }
}

/// The accessible text of a part: its label, the charge or a dash, and the note.
fn spoken(part: &BatteryView) -> String {
    let value = match (part.percent, part.word) {
        (Some(percent), _) => format!("{percent}%"),
        (None, Some(word)) => word.to_owned(),
        (None, None) => "—".to_owned(),
    };
    match &part.note {
        Some(note) => format!("{} {value} · {note}", part.label),
        None => format!("{} {value}", part.label),
    }
}

/// Whether no level is known, neither a percentage nor a word.
fn unknown(part: &BatteryView) -> bool {
    part.percent.is_none() && part.word.is_none()
}

/// What is between the numeral and the label: the bar and its margins, or nothing where every level is
/// a word, which has no bar.
fn bar_room(parts: &[BatteryView]) -> f32 {
    if parts.iter().all(|p| p.word.is_some()) {
        0.0
    } else {
        BATT_BAR_MARGIN_TOP + BATT_BAR_HEIGHT + BATT_BAR_MARGIN_BOTTOM
    }
}

/// One part's text, measured.
struct Column {
    number: Arc<Galley>,
    /// How far the numeral is drawn above its line box ([`half_leading_lift`]).
    lift: f32,
    unit: Option<Arc<Galley>>,
    label: Arc<Galley>,
}

/// Measures one part's text: the numeral (`--text-2` when the value is old, `--text-3` when
/// there is none; `.batt.stale .batt-num` follows `.batt-num.unknown` in the mock's CSS), the
/// unit, and the label with its note.
fn measure(ui: &Ui, part: &BatteryView, loading: bool, width: f32, pal: &Palette) -> Column {
    let ink = if part.level == Level::Old {
        pal.text_2a
    } else if part.word.is_some() && part.level == Level::Low {
        // `.word-low`, the colour of a low word on the Batteries page.
        pal.red_text
    } else if unknown(part) {
        pal.text_3a
    } else {
        pal.text
    };
    let (number, spec) = match (part.percent, part.word) {
        (Some(percent), _) => (percent.to_string(), BATT_NUM),
        (None, Some(word)) => (word.to_owned(), BATT_WORD),
        (None, None) => ("—".to_owned(), BATT_NUM),
    };
    // A part being read keeps its name; the words after it are the skeleton's (mock :679).
    let label = match (&part.note, loading) {
        (Some(note), false) => format!("{} · {note}", part.label),
        (Some(_) | None, true) | (None, false) => part.label.clone(),
    };
    // An unknown part is spelled out on one line, "Case · not reported" (NOTES.md, unknown parts):
    // the label is not wrapped to the column, the row reflows to make room for it instead.
    let width = if unknown(part) && !loading {
        f32::INFINITY
    } else {
        width
    };
    let numeral = galley(ui, &number, spec, ink, f32::INFINITY);
    Column {
        lift: half_leading_lift(ui, &number, spec, &numeral),
        number: numeral,
        unit: part
            .percent
            .map(|_| galley(ui, "%", BATT_NUM_UNIT, pal.text_2a, f32::INFINITY)),
        label: galley(ui, &label, BATT_LABEL, pal.text_2a, width),
    }
}

/// Draws the hero's batteries: one column per part, each at most 150 px wide and sharing the
/// width equally when there is less (`flex: 1; max-width: 150px`), 14 px apart, under a 10 px
/// margin.
pub fn batteries(ui: &mut Ui, parts: &[BatteryView], svgs: &mut Svgs, pal: &Palette) {
    batteries_with(ui, parts, &[], svgs, pal);
}

/// As [`batteries`], where the part at index `i` is a skeleton while `loading[i]` (a read of it
/// is in flight: mock `.batt` with `sk()`, design/mock/index.html:679). A part with no entry is
/// drawn as it is.
pub fn batteries_with(
    ui: &mut Ui,
    parts: &[BatteryView],
    loading: &[bool],
    svgs: &mut Svgs,
    pal: &Palette,
) {
    ui.add_space(BATT_MARGIN_TOP);
    if parts.is_empty() {
        return;
    }
    let available = ui.available_width();
    let is_loading = |index: usize| loading.get(index).copied().unwrap_or(false);
    let Lines {
        per_row,
        width,
        number_height,
        height,
        columns,
    } = lines(ui, parts, loading, available, pal);
    let rows = parts.len().div_ceil(per_row);
    let across = count(per_row.min(parts.len()));
    let (area, _) = ui.allocate_exact_size(
        vec2(
            width * across + BATT_GAP * (across - 1.0),
            height * count(rows) + BATT_GAP * (count(rows) - 1.0),
        ),
        Sense::hover(),
    );
    for (index, (part, column)) in parts.iter().zip(columns).enumerate() {
        let (line, slot) = (index.div_euclid(per_row), index.rem_euclid(per_row));
        let rect = Rect::from_min_size(
            pos2(
                area.left() + (width + BATT_GAP) * count(slot),
                area.top() + (height + BATT_GAP) * count(line),
            ),
            vec2(width, height),
        );
        let response = ui.interact(rect, ui.id().with(("dc-battery", index)), Sense::hover());
        if is_loading(index) {
            let text = format!("{} battery: not read yet", part.label);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text.clone()));
            paint_loading_column(ui, rect, number_height, column, pal);
            continue;
        }
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, spoken(part)));
        paint_column(ui, svgs, rect, number_height, (part, column), pal);
    }
}

/// The batteries, measured for the width they have.
struct Lines {
    /// How many are in a row, and how wide and how tall each is.
    per_row: usize,
    width: f32,
    number_height: f32,
    height: f32,
    columns: Vec<Column>,
}

fn lines(ui: &Ui, parts: &[BatteryView], loading: &[bool], available: f32, pal: &Palette) -> Lines {
    let mut per_row = parts.len();
    let mut width = column_width(available, per_row);
    let is_loading = |index: usize| loading.get(index).copied().unwrap_or(false);
    let measure_all = |ui: &Ui, width: f32| -> Vec<Column> {
        parts
            .iter()
            .enumerate()
            .map(|(i, p)| measure(ui, p, is_loading(i), width, pal))
            .collect()
    };
    let mut columns = measure_all(ui, width);
    // The mock's row never wraps (its columns are 150 px or the share of a wide enough hero);
    // when a column is too narrow for its numeral, the parts that do not fit start the next row.
    let needed = parts
        .iter()
        .zip(&columns)
        .map(|(part, column)| numeral_width(part, column).max(spelled_width(part, column)))
        .fold(0.0, f32::max);
    while per_row > 1 && width < needed {
        per_row = per_row.saturating_sub(1);
        width = column_width(available, per_row);
    }
    if per_row < parts.len() {
        columns = measure_all(ui, width);
    }
    let number_height = columns
        .iter()
        .map(|c| c.number.size().y)
        .fold(0.0, f32::max);
    let label_height = columns.iter().map(|c| c.label.size().y).fold(0.0, f32::max);
    let height = number_height + bar_room(parts) + label_height;
    Lines {
        per_row,
        width,
        number_height,
        height,
        columns,
    }
}

/// The height [`batteries_with`] takes in `available`, without the margin above them.
pub(crate) fn height(
    ui: &Ui,
    parts: &[BatteryView],
    loading: &[bool],
    available: f32,
    pal: &Palette,
) -> f32 {
    if parts.is_empty() {
        return 0.0;
    }
    let lines = lines(ui, parts, loading, available, pal);
    let rows = count(parts.len().div_ceil(lines.per_row));
    lines.height * rows + BATT_GAP * (rows - 1.0)
}

/// The skeleton of one column (mock :679): a block 72% of the column wide and 34 px tall where the
/// numeral is, a bar-high block for the bar, and the part's label.
fn paint_loading_column(ui: &Ui, rect: Rect, number_height: f32, column: Column, pal: &Palette) {
    let number = Rect::from_center_size(
        pos2(
            rect.left() + rect.width() * LOADING_NUMBER_SHARE / 2.0,
            rect.top() + number_height / 2.0,
        ),
        vec2(rect.width() * LOADING_NUMBER_SHARE, LOADING_NUMBER_HEIGHT),
    );
    skeleton::paint_block(ui.painter(), number, LOADING_NUMBER_RADIUS, pal);
    let bar = Rect::from_min_size(
        pos2(
            rect.left(),
            rect.top() + number_height + BATT_BAR_MARGIN_TOP,
        ),
        vec2(rect.width(), BATT_BAR_HEIGHT),
    );
    skeleton::paint_block(ui.painter(), bar, BATT_BAR_RADIUS, pal);
    ui.painter().galley(
        pos2(rect.left(), bar.bottom() + BATT_BAR_MARGIN_BOTTOM),
        column.label,
        pal.text_2a,
    );
}

/// The width of each of `per_row` columns in `available`: an equal share, at most 150 px.
fn column_width(available: f32, per_row: usize) -> f32 {
    let n = count(per_row);
    ((available - BATT_GAP * (n - 1.0)) / n).clamp(0.0, BATT_MAX_WIDTH)
}

/// The width the one-line label of an unknown part needs; nothing for a part with a value, whose
/// label may wrap as the mock's does.
fn spelled_width(part: &BatteryView, column: &Column) -> f32 {
    if unknown(part) {
        column.label.size().x
    } else {
        0.0
    }
}

/// The width a part's numeral needs: the digits, the unit and the bolt, each 4 px from the one
/// before.
fn numeral_width(part: &BatteryView, column: &Column) -> f32 {
    let mut width = column.number.size().x;
    if let Some(unit) = &column.unit {
        width += BATT_NUM_GAP + unit.size().x;
    }
    if part.charging {
        width += BATT_NUM_GAP + BATT_BOLT;
    }
    width
}

/// One column: the numeral, the unit on its baseline (`align-items: baseline`), the bolt centred
/// on the line (`align-self: center`), each 4 px from the one before; then the bar and the label.
fn paint_column(
    ui: &Ui,
    svgs: &mut Svgs,
    rect: Rect,
    number_height: f32,
    (part, column): (&BatteryView, Column),
    pal: &Palette,
) {
    let base = baseline(&column.number);
    let mut x = rect.left() + column.number.size().x;
    let lift = column.lift;
    ui.painter()
        .galley(rect.min - vec2(0.0, lift), column.number, pal.text);
    if let Some(unit) = column.unit {
        x += BATT_NUM_GAP;
        let origin = pos2(x, rect.top() + base - lift - baseline(&unit));
        x += unit.size().x;
        ui.painter().galley(origin, unit, pal.text_2a);
    }
    if part.charging {
        x += BATT_NUM_GAP;
        let center = pos2(x + BATT_BOLT / 2.0, rect.top() + number_height / 2.0);
        paint_icon(
            ui,
            svgs,
            Icon::Bolt,
            pal.green,
            Rect::from_center_size(center, square(BATT_BOLT)),
        );
    }
    if part.word.is_some() {
        let at = pos2(rect.left(), rect.top() + number_height);
        ui.painter().galley(at, column.label, pal.text_2a);
        return;
    }
    let bar = Rect::from_min_size(
        pos2(
            rect.left(),
            rect.top() + number_height + BATT_BAR_MARGIN_TOP,
        ),
        vec2(rect.width(), BATT_BAR_HEIGHT),
    );
    ui.painter()
        .rect_filled(bar, radius(BATT_BAR_RADIUS), pal.fill_2);
    if let Some(percent) = part.percent {
        let fill = Rect::from_min_size(
            bar.min,
            vec2(
                rect.width() * f32::from(percent.min(100)) / 100.0,
                BATT_BAR_HEIGHT,
            ),
        );
        ui.painter()
            .rect_filled(fill, radius(BATT_BAR_RADIUS), level_color(part.level, pal));
    }
    ui.painter().galley(
        pos2(rect.left(), bar.bottom() + BATT_BAR_MARGIN_BOTTOM),
        column.label,
        pal.text_2a,
    );
}

/// Draws the card's small batteries in a row, 12 px apart, under a 9 px margin: a 24 x 11 bar
/// with a cap, the first letter of the part when there are several, and the charge or "—".
///
/// `stale` is the device's (`.minibatt.stale`): fills are `--text-3` and the charge `--text-2`.
/// A part whose own level is old is drawn the same, whatever `stale` says, so an old value is
/// never drawn as current.
pub fn mini_batteries(ui: &mut Ui, parts: &[BatteryView], stale: bool, pal: &Palette) {
    mini_batteries_of(ui, parts, parts.len() > 1, stale, pal);
}

/// As [`mini_batteries`], where `several` says whether the device has several battery parts. A
/// card that leaves an unknown case out still has several: its pills keep their letters, so "R"
/// never turns into a bare percentage.
///
/// An unknown part draws no bar, only its muted letter and a dash on the same line as the other
/// pills ("R —", or "Battery —" for a single part). Every pill has a tooltip and an accessible
/// name (`mini_name`).
pub fn mini_batteries_of(
    ui: &mut Ui,
    parts: &[BatteryView],
    several: bool,
    stale: bool,
    pal: &Palette,
) {
    mini_batteries_below(ui, parts, (several, stale), MB_MARGIN_TOP, pal);
}

/// As [`mini_batteries_of`], `top` below what is above it: the tray's pills sit 6 px under the
/// name (`.tray .minibatt { margin: 6px 0 0 44px }`, design/mock/index.html:398), a card's 9 px.
pub fn mini_batteries_below(
    ui: &mut Ui,
    parts: &[BatteryView],
    (several, stale): (bool, bool),
    top: f32,
    pal: &Palette,
) {
    ui.add_space(top);
    // The pieces of each part, measured: the letter, the value, and the whole as one text for a
    // part with no charge.
    let items: Vec<(Option<Arc<Galley>>, Arc<Galley>)> = parts
        .iter()
        .map(|part| mini_text(ui, part, several, stale, pal))
        .collect();
    let row_height = items
        .iter()
        .map(|(_, value)| value.size().y)
        .fold(MB_BAR_HEIGHT, f32::max);
    let mut widths = Vec::new();
    for ((letter, value), part) in items.iter().zip(parts) {
        let known = part.percent.is_some();
        // An unknown part has no bar: its text starts at the pill's left edge.
        let mut w = if known {
            MB_BAR_WIDTH + MB_ITEM_GAP + value.size().x
        } else {
            value.size().x
        };
        if let Some(letter) = letter {
            w += letter.size().x + MB_ITEM_GAP;
        }
        widths.push(w);
    }
    // `.minibatt` is a row; when the parts do not fit it (three 100% batteries in a card's text
    // column), the one that does not fit starts the next row. Nothing is clipped or shrunk.
    let available = ui.available_width();
    let mut places: Vec<(f32, f32)> = Vec::with_capacity(widths.len());
    let (mut x, mut row, mut in_row, mut widest) = (0.0_f32, 0.0_f32, 0_usize, 0.0_f32);
    for width in &widths {
        if in_row > 0 && x + width > available {
            row += 1.0;
            x = 0.0;
            in_row = 0;
        }
        places.push((x, row));
        widest = widest.max(x + width);
        x += width + MB_GAP;
        in_row = in_row.saturating_add(1);
    }
    let height = (row + 1.0) * row_height + row * MB_ROW_GAP;
    let (area, _) = ui.allocate_exact_size(vec2(widest, height), Sense::hover());
    for (index, ((part, (letter, value)), (width, (dx, line)))) in parts
        .iter()
        .zip(items)
        .zip(widths.into_iter().zip(places))
        .enumerate()
    {
        let rect = Rect::from_min_size(
            pos2(
                area.left() + dx,
                area.top() + line * (row_height + MB_ROW_GAP),
            ),
            vec2(width, row_height),
        );
        let response = ui.interact(
            rect,
            ui.id().with(("dc-mini-battery", index)),
            Sense::hover(),
        );
        let name = mini_name(part, several);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name.clone()));
        response.on_hover_text(name);
        let old = stale || part.level == Level::Old;
        let bar = Rect::from_min_size(
            pos2(rect.left(), rect.center().y - MB_BAR_HEIGHT / 2.0),
            vec2(MB_BAR_WIDTH, MB_BAR_HEIGHT),
        );
        let mut text_x = if part.percent.is_some() {
            paint_mini_bar(ui, bar, part, old, pal);
            bar.right() + MB_ITEM_GAP
        } else {
            rect.left()
        };
        if let Some(letter) = letter {
            let origin = pos2(text_x, rect.center().y - letter.size().y / 2.0);
            text_x += letter.size().x + MB_ITEM_GAP;
            ui.painter().galley(origin, letter, pal.text_2a);
        }
        let origin = pos2(text_x, rect.center().y - value.size().y / 2.0);
        ui.painter().galley(origin, value, pal.text_2a);
    }
}

/// The width and height of the charge block of a loading mini battery (`sk(26, 10, 5)`).
const MB_VALUE_BLOCK: (f32, f32, f32) = (26.0, 10.0, 5.0);

/// As [`mini_batteries`], while every part is still being read: per part a 24 x 11 block for the
/// bar, the letter when there are several, and a 26 x 10 block for the charge (mock `mini` with
/// `sk(24, 11, 4)` and `sk(26, 10, 5)`, design/mock/index.html:688, commit c447411).
pub fn mini_batteries_loading(ui: &mut Ui, parts: &[BatteryView], pal: &Palette) {
    ui.add_space(MB_MARGIN_TOP);
    let several = parts.len() > 1;
    let letters: Vec<Option<Arc<Galley>>> = parts
        .iter()
        .map(|part| {
            let letter: String = part.label.chars().take(1).collect();
            several.then(|| galley(ui, &letter, MINIBATT, pal.text_2a, f32::INFINITY))
        })
        .collect();
    let row_height = letters
        .iter()
        .flatten()
        .map(|g| g.size().y)
        .fold(MB_BAR_HEIGHT, f32::max);
    let widths: Vec<f32> = letters
        .iter()
        .map(|letter| {
            let letter_width = letter.as_ref().map_or(0.0, |g| g.size().x + MB_ITEM_GAP);
            MB_BAR_WIDTH + MB_ITEM_GAP + letter_width + MB_VALUE_BLOCK.0
        })
        .collect();
    let total = widths.iter().sum::<f32>() + MB_GAP * (count(parts.len()) - 1.0).max(0.0);
    let (area, _) = ui.allocate_exact_size(vec2(total, row_height), Sense::hover());
    let mut x = area.left();
    for (index, (letter, width)) in letters.into_iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(pos2(x, area.top()), vec2(width, row_height));
        x += width + MB_GAP;
        let response = ui.interact(
            rect,
            ui.id().with(("dc-mini-battery", index)),
            Sense::hover(),
        );
        response.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Label, true, BATTERY_NOT_READ_YET.to_owned())
        });
        let bar = Rect::from_min_size(
            pos2(rect.left(), rect.center().y - MB_BAR_HEIGHT / 2.0),
            vec2(MB_BAR_WIDTH, MB_BAR_HEIGHT),
        );
        skeleton::paint_block(ui.painter(), bar, 4.0, pal);
        let mut text_x = bar.right() + MB_ITEM_GAP;
        if let Some(letter) = letter {
            let origin = pos2(text_x, rect.center().y - letter.size().y / 2.0);
            text_x += letter.size().x + MB_ITEM_GAP;
            ui.painter().galley(origin, letter, pal.text_2a);
        }
        let value = Rect::from_min_size(
            pos2(text_x, rect.center().y - MB_VALUE_BLOCK.1 / 2.0),
            vec2(MB_VALUE_BLOCK.0, MB_VALUE_BLOCK.1),
        );
        skeleton::paint_block(ui.painter(), value, MB_VALUE_BLOCK.2, pal);
    }
}

/// The small bar of `part`, grey when `old`.
fn paint_mini_bar(ui: &Ui, bar: Rect, part: &BatteryView, old: bool, pal: &Palette) {
    let color = if old {
        pal.text_3
    } else {
        level_color(part.level, pal)
    };
    paint_bar(ui, bar, part.percent.map(|p| (p, color)), pal);
}

/// The 24 x 11 bar: a 1.5 px `--text-3` border (inside the box), 1 px of padding, the fill, and
/// the cap 4 px past the padding box.
pub(crate) fn paint_bar(ui: &Ui, bar: Rect, fill: Option<(u8, Color32)>, pal: &Palette) {
    let painter = ui.painter();
    painter.add(RectShape::new(
        bar,
        radius(MB_BAR_RADIUS),
        Color32::TRANSPARENT,
        Stroke::new(MB_BAR_BORDER, pal.text_3),
        StrokeKind::Inside,
    ));
    if let Some((percent, color)) = fill {
        let inner = bar.shrink(MB_BAR_BORDER + MB_BAR_PAD);
        let fill = Rect::from_min_size(
            inner.min,
            vec2(
                inner.width() * f32::from(percent.min(100)) / 100.0,
                inner.height(),
            ),
        );
        painter.rect_filled(fill, radius(MB_FILL_RADIUS), color);
    }
    // `right: -4px` of the padding box, which is the border's width in from the bar's edge.
    let right = bar.right() - MB_BAR_BORDER + MB_CAP_OVERHANG;
    let top = bar.top() + MB_BAR_BORDER + MB_CAP_TOP;
    let cap = Rect::from_min_size(
        pos2(right - MB_CAP_WIDTH, top),
        vec2(MB_CAP_WIDTH, MB_CAP_HEIGHT),
    );
    let corners = CornerRadius {
        nw: 0,
        sw: 0,
        ne: radius(MB_CAP_RADIUS).ne,
        se: radius(MB_CAP_RADIUS).se,
    };
    painter.rect_filled(cap, corners, pal.text_3);
}

/// The text of one small battery: the part's first letter when there are several, and the value.
fn mini_text(
    ui: &Ui,
    part: &BatteryView,
    several: bool,
    stale: bool,
    pal: &Palette,
) -> (Option<Arc<Galley>>, Arc<Galley>) {
    let letter: String = part.label.chars().take(1).collect();
    let (spec, ink) = if stale || part.level == Level::Old {
        (MINIBATT_BOLD_STALE, pal.text_2a)
    } else {
        (MINIBATT_BOLD, pal.text)
    };
    if let Some(word) = part.word {
        // `Battery <strong>low</strong>`, `gap: 5px` between them.
        let who = if several { &letter } else { "Battery" };
        return (
            Some(galley(ui, who, MINIBATT, pal.text_2a, f32::INFINITY)),
            galley(ui, &word.to_lowercase(), spec, ink, f32::INFINITY),
        );
    }
    let Some(percent) = part.percent else {
        // `${label[0]} —` is one text node.
        let text = if several {
            format!("{letter} —")
        } else {
            "Battery —".to_owned()
        };
        return (
            None,
            galley(ui, &text, MINIBATT, pal.text_2a, f32::INFINITY),
        );
    };
    // `${label[0]} ` then `<strong>`: two flex items (the space is dropped).
    (
        several.then(|| galley(ui, &letter, MINIBATT, pal.text_2a, f32::INFINITY)),
        galley(ui, &format!("{percent}%"), spec, ink, f32::INFINITY),
    )
}
