//! A page in columns, for a wide window (design/mock/wide.js; NOTES.md, "Wide windows").
//!
//! The one piece of code that all pages use for it. A page says what it is ([`begin`]) and puts its hero and
//! banners in [`top`] and each group in [`at`], [`next`] or [`stay`]. Each gives a [`Part`]: the `Ui` to draw in.
//!
//! - In a window that is not wide a part stands where the page's `Ui` is, so the page is one column.
//! - The order of drawing is the order of the Tab key and of a screen reader. A part goes into the column of
//!   the part before it or the next one, never back, so that order is the one column's.
//! - A part's column comes from the title of its group, or from its place on the page. Its height and its
//!   values have no say, so a group stays where it is when a row or a value changes, and one frame is enough.
//! - A part has the same id in every width, so what the page holds by id (a list that is open, the keyboard
//!   focus, a choice that is half made) outlives a change of the window's width.

use std::ops::{Deref, DerefMut};

use egui::{Id, Pos2, Rect, Ui, UiBuilder, pos2, vec2};

/// The space between two columns.
const GAP: f32 = 24.0;
/// The narrowest and the widest column of groups.
const COLUMN: (f32, f32) = (560.0, 720.0);
/// From this width of content a page has columns.
const WIDE: f32 = 2.0 * COLUMN.0 + GAP;
/// From this width the hero is a column of its own.
const SIDE_FROM: f32 = 1700.0;
/// The narrowest and the widest hero that is a column.
const SIDE: (f32, f32) = (440.0, 520.0);
/// The hero of a window at least this tall stays in view. In a lower one it could have a part that is never seen.
const STAYS_FROM: f32 = 760.0;
/// The narrowest and the widest column beside a drawing, its share of the width, and the widest drawing.
const BESIDE: (f32, f32) = (520.0, 640.0);
const BESIDE_SHARE: f32 = 0.36;
const DRAWING_MAX: f32 = 1180.0;
/// The first group of a column beside the hero starts at the hero's top: its title has 30 above it, the hero 4.
const LIFT: f32 = 26.0;
/// Home's cards: the narrowest and the widest, the space between two and the most in a row.
const CARD: (f32, f32) = (380.0, 440.0);
const CARDS_GAP: f32 = super::home::CARDS_GAP;
const CARDS_MOST: u8 = 6;
/// The most columns of groups.
const MOST: usize = 3;

/// Where the page may draw: what the shell knows of the window.
#[derive(Clone, Copy, Debug)]
pub(super) struct Room {
    /// The page's area between its paddings, from left to right.
    pub(super) left: f32,
    pub(super) width: f32,
    /// Where a page that is not scrolled starts.
    pub(super) top: f32,
    /// The window's height.
    pub(super) window: f32,
}

/// What a page is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sheet {
    /// The page of a device: its hero and its groups.
    Device,
    /// A page of at most this many columns of groups. One group keeps the width of one column.
    Groups(usize),
    /// A drawing, with what belongs to it beside it.
    Drawing,
}

/// The form of the hero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeroForm {
    /// The drawing, and the words with the batteries under them beside it.
    Row,
    /// Across two columns: the batteries are at the right.
    Across,
    /// A column of its own: the drawing is over the words.
    Tall,
}

/// From left to right.
#[derive(Clone, Copy, Debug, Default)]
struct Span {
    left: f32,
    width: f32,
}

/// The columns of the page that is drawn.
#[derive(Clone, Copy, Debug)]
struct Flow {
    form: HeroForm,
    top: Span,
    /// Where the next thing of the top part goes, and how much lower than its place on the page the hero is
    /// drawn so that it stays in view.
    top_y: f32,
    shift: f32,
    columns: [Span; MOST],
    used: usize,
    y: [f32; MOST],
    /// The column of the last group.
    at: Option<usize>,
}

fn room_id() -> Id {
    Id::new("dc-columns-room")
}

fn flow_id() -> Id {
    Id::new("dc-columns-flow")
}

fn flow(ui: &Ui) -> Option<Flow> {
    ui.data(|d| d.get_temp(flow_id()))
}

/// Before a page is drawn, and with `None` after it: without a room there is one column.
pub(super) fn set_room(ctx: &egui::Context, room: Option<Room>) {
    ctx.data_mut(|d| {
        d.remove::<Flow>(flow_id());
        match room {
            Some(room) => {
                d.insert_temp(room_id(), room);
            }
            None => d.remove::<Room>(room_id()),
        }
    });
}

/// The width of Home's column in `available`, when it is wide.
pub(super) fn home_width(available: f32) -> Option<f32> {
    let n = f32::from(cards_across(available));
    (available >= WIDE).then(|| available.min(n * CARD.1 + (n - 1.0) * CARDS_GAP))
}

/// How many cards are in a row of `width`.
pub(super) fn cards_across(width: f32) -> u8 {
    let fits = |n: &u8| f32::from(*n) * (CARD.0 + CARDS_GAP) - CARDS_GAP <= width;
    (3..=CARDS_MOST)
        .rev()
        .find(|n| width >= WIDE && fits(n))
        .unwrap_or(2)
}

fn count(n: usize) -> f32 {
    u8::try_from(n).map_or(0.0, f32::from)
}

/// The spans of the top part and of the columns.
fn plan(sheet: Sheet, room: Room) -> Option<(HeroForm, Span, [Span; MOST], usize)> {
    let width = room.width;
    if width < WIDE || matches!(sheet, Sheet::Groups(0 | 1)) {
        return None;
    }
    let even = |n: usize, room: f32| ((room - (count(n) - 1.0) * GAP) / count(n)).min(COLUMN.1);
    let (form, side, widths, used) = match sheet {
        Sheet::Drawing => {
            let beside = (width * BESIDE_SHARE).round().clamp(BESIDE.0, BESIDE.1);
            let drawing = (width - GAP - beside).min(DRAWING_MAX);
            (HeroForm::Across, None, [drawing, beside, 0.0], 2)
        }
        Sheet::Device if width >= SIDE_FROM => {
            let three = width >= SIDE.0 + 3.0 * (COLUMN.0 + GAP);
            let n = if three { 3 } else { 2 };
            let side = (width - count(n) * (COLUMN.1 + GAP)).clamp(SIDE.0, SIDE.1);
            (
                HeroForm::Tall,
                Some(side),
                [even(n, width - side - GAP); 3],
                n,
            )
        }
        Sheet::Device => (HeroForm::Across, None, [even(2, width); 3], 2),
        Sheet::Groups(most) => {
            let fits = if width >= 3.0 * COLUMN.0 + 2.0 * GAP {
                3
            } else {
                2
            };
            let n = most.min(fits);
            (HeroForm::Across, None, [even(n, width); 3], n)
        }
    };
    let columns: f32 = widths.iter().take(used).map(|w| w + GAP).sum::<f32>() - GAP;
    let whole = columns + side.map_or(0.0, |side| side + GAP);
    let left = (room.left + (width - whole) / 2.0).round();
    let top = Span {
        left,
        width: side.unwrap_or(whole),
    };
    let mut x = side.map_or(left, |side| left + side + GAP);
    let spans = widths.map(|width| {
        let span = Span { left: x, width };
        x += width + GAP;
        span
    });
    Some((form, top, spans, used))
}

/// Starts the page `sheet` where `ui` is.
pub(super) fn begin(ui: &Ui, sheet: Sheet) {
    let room: Option<Room> = ui.data(|d| d.get_temp(room_id()));
    let Some((room, (form, top, columns, used))) =
        room.and_then(|room| Some((room, plan(sheet, room)?)))
    else {
        return;
    };
    let y = ui.cursor().top();
    let tall = form == HeroForm::Tall;
    let shift = if tall && room.window >= STAYS_FROM {
        (room.top - y).max(0.0)
    } else {
        0.0
    };
    let flow = Flow {
        form,
        top,
        top_y: y,
        shift,
        columns,
        used,
        y: [if tall { y - LIFT } else { y }; MOST],
        at: None,
    };
    ui.data_mut(|d| d.insert_temp(flow_id(), flow));
}

/// The form the hero has on this page.
pub(super) fn hero_form(ui: &Ui) -> HeroForm {
    flow(ui).map_or(HeroForm::Row, |flow| flow.form)
}

/// Where a part stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    /// The page is one column.
    Here,
    Top,
    Column(usize),
}

/// A part of the page: draws where it belongs, and gives its room back when it is dropped.
pub(super) struct Part<'a> {
    page: &'a mut Ui,
    ui: Ui,
    slot: Slot,
}

impl Deref for Part<'_> {
    type Target = Ui;

    fn deref(&self) -> &Ui {
        &self.ui
    }
}

impl DerefMut for Part<'_> {
    fn deref_mut(&mut self) -> &mut Ui {
        &mut self.ui
    }
}

impl<'a> Part<'a> {
    fn new(page: &'a mut Ui, slot: Slot, at: Option<(Span, f32)>) -> Self {
        let rect = at.map_or_else(
            || page.available_rect_before_wrap(),
            |(span, y)| {
                let bottom = page.max_rect().bottom().max(y);
                Rect::from_min_max(pos2(span.left, y), pos2(span.left + span.width, bottom))
            },
        );
        let ui = page.new_child(UiBuilder::new().id_salt("dc-part").max_rect(rect));
        Self { page, ui, slot }
    }
}

impl Drop for Part<'_> {
    fn drop(&mut self) {
        let drawn = self.ui.min_rect();
        if drawn.height() <= 0.0 {
            // Nothing in it: it takes no room and no column. The ids after it are as if it had.
            self.page.skip_ahead_auto_ids(1);
            return;
        }
        let mut end = drawn;
        if let (Slot::Top | Slot::Column(_), Some(mut flow)) = (self.slot, flow(self.page)) {
            match self.slot {
                Slot::Here => {}
                Slot::Top => {
                    flow.top_y = drawn.bottom() - flow.shift;
                    if flow.form != HeroForm::Tall {
                        flow.y = [flow.top_y; MOST];
                    }
                }
                Slot::Column(column) => {
                    flow.at = Some(column);
                    if let Some(y) = flow.y.get_mut(column) {
                        *y = drawn.bottom();
                    }
                }
            }
            self.page.data_mut(|d| d.insert_temp(flow_id(), flow));
            // The page goes on under all that is drawn, whichever column it is in.
            let bottom = flow.y.into_iter().fold(flow.top_y, f32::max);
            let start: Pos2 = self.page.cursor().min;
            let height = (bottom - start.y).max(0.0);
            end = Rect::from_min_size(start, vec2(0.0, height));
        }
        self.page.advance_cursor_after_rect(end);
    }
}

/// The hero, and the banners that stand above the groups.
pub(super) fn top(ui: &mut Ui) -> Part<'_> {
    match flow(ui) {
        Some(flow) => Part::new(ui, Slot::Top, Some((flow.top, flow.top_y + flow.shift))),
        None => Part::new(ui, Slot::Here, None),
    }
}

/// A group above the columns, no wider than one: a question that comes before all the rest.
pub(super) fn above(ui: &mut Ui) -> Part<'_> {
    let place = flow(ui).map(|flow| {
        let width = flow.top.width.min(COLUMN.1);
        (Span { width, ..flow.top }, flow.top_y + flow.shift)
    });
    let slot = if place.is_some() {
        Slot::Top
    } else {
        Slot::Here
    };
    Part::new(ui, slot, place)
}

/// The part whose column is `pick`ed from the page's columns and the column of the group before it.
fn part(ui: &mut Ui, pick: impl FnOnce(&Flow) -> usize) -> Part<'_> {
    let Some(flow) = flow(ui) else {
        return Part::new(ui, Slot::Here, None);
    };
    let column = pick(&flow).min(flow.used.saturating_sub(1));
    let place = flow
        .columns
        .get(column)
        .copied()
        .zip(flow.y.get(column).copied());
    Part::new(ui, Slot::Column(column), place)
}

/// The group with this title, in the column that belongs to it.
pub(super) fn at<'a>(ui: &'a mut Ui, title: &str) -> Part<'a> {
    let (of_two, of_three) = column_of(title);
    part(ui, |flow| {
        let column = if flow.used > 2 { of_three } else { of_two };
        flow.at
            .map_or(0, |at| column.clamp(at, at.saturating_add(1)))
    })
}

/// Leaves the first column empty: the groups that belong to it are not there now.
pub(super) fn skip_first(ui: &Ui) {
    if let Some(mut flow) = flow(ui) {
        flow.at = Some(0);
        ui.data_mut(|d| d.insert_temp(flow_id(), flow));
    }
}

/// The next group of a page whose groups have a column each.
pub(super) fn next(ui: &mut Ui) -> Part<'_> {
    part(ui, |flow| flow.at.map_or(0, |at| at.saturating_add(1)))
}

/// What goes on in the column of the group before it: a note, a group that belongs to it.
pub(super) fn stay(ui: &mut Ui) -> Part<'_> {
    part(ui, |flow| flow.at.unwrap_or(0))
}

/// The column of a group, of two and of three (`PLACE` in design/mock/wide.js).
fn column_of(title: &str) -> (usize, usize) {
    match title {
        "Noise control"
        | "Listening mode"
        | "Earbuds"
        | "Microphone"
        | "Readings"
        | "Google Fast Pair"
        | "Settings"
        | "General"
        | "DPI"
        | "Buttons"
        | "Wheel"
        | "Profile"
        | "Keys"
        | "Headphones and earbuds" => (0, 0),
        "Sound" | "Equalizer" | "Custom curve" | "Game and chat" => (0, 1),
        "Controls" | "Touch controls" | "JBL controls" | "Lighting" | "Shortcuts"
        | "Other devices" => (1, 1),
        // Those of a profile that is being read: DPI, the first of them, comes in its place.
        _ if title.starts_with("Settings of profile ") => (0, 0),
        _ => (1, 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(width: f32) -> Room {
        Room {
            left: 300.0,
            width,
            top: 64.0,
            window: 1080.0,
        }
    }

    // derived-doc: design/mock/NOTES.md, "Wide windows": the table of widths.
    #[test]
    fn the_widths_are_those_of_the_mock() {
        let shape = |sheet, width| plan(sheet, room(width)).map(|(form, _, _, used)| (form, used));
        for sheet in [Sheet::Device, Sheet::Groups(3), Sheet::Drawing] {
            assert_eq!(shape(sheet, 1143.0), None, "{sheet:?}");
        }
        assert_eq!(shape(Sheet::Device, 1144.0), Some((HeroForm::Across, 2)));
        assert_eq!(shape(Sheet::Device, 1700.0), Some((HeroForm::Tall, 2)));
        assert_eq!(shape(Sheet::Device, 2192.0), Some((HeroForm::Tall, 3)));
        assert_eq!(shape(Sheet::Groups(1), 3000.0), None);
        assert_eq!(shape(Sheet::Groups(3), 1727.0).map(|s| s.1), Some(2));
        assert_eq!(shape(Sheet::Groups(3), 1728.0).map(|s| s.1), Some(3));
        assert_eq!(shape(Sheet::Groups(2), 3000.0).map(|s| s.1), Some(2));
    }

    // derived-doc: design/mock/NOTES.md, "Wide windows": a column is 560 to 720 wide, 24 apart.
    #[test]
    fn columns_are_neither_narrow_nor_wide_and_stay_in_the_room() {
        for sheet in [
            Sheet::Device,
            Sheet::Groups(2),
            Sheet::Groups(3),
            Sheet::Drawing,
        ] {
            for width in (1144..=5000_u16).step_by(7).map(f32::from) {
                let (form, top, columns, used) = plan(sheet, room(width)).expect("columns");
                let columns = &columns[..used];
                let mut spans = columns.to_vec();
                if form == HeroForm::Tall {
                    assert!((440.0..=520.0).contains(&top.width), "{width}: {top:?}");
                    spans.insert(0, top);
                }
                for pair in spans.windows(2) {
                    let gap = pair[1].left - pair[0].left - pair[0].width;
                    assert!((gap - 24.0).abs() < 0.01, "{width}: {pair:?}");
                }
                let (first, last) = (spans[0], spans[spans.len() - 1]);
                assert!(first.left >= 299.5, "{sheet:?} {width}: {first:?}");
                let right = last.left + last.width;
                assert!(right <= 300.5 + width, "{sheet:?} {width}: {last:?}");
                if sheet != Sheet::Drawing {
                    for c in columns {
                        assert!(
                            (559.9..=720.0).contains(&c.width),
                            "{sheet:?} {width}: {c:?}"
                        );
                    }
                }
            }
        }
    }

    // derived-doc: design/mock/NOTES.md, "Wide windows": cards of 380 to 440, up to six in a row.
    #[test]
    fn home_has_as_many_cards_in_a_row_as_fit() {
        assert_eq!(cards_across(760.0), 2);
        assert_eq!(cards_across(1143.0), 2);
        assert_eq!(home_width(1143.0), None);
        for (available, cards) in [(1272.0, 3), (2232.0, 5), (3112.0, 6), (9000.0, 6)] {
            let width = home_width(available).expect("wide");
            assert!(width <= available);
            assert_eq!(cards_across(width), cards, "{available}");
            let n = f32::from(cards);
            let card = (width - (n - 1.0) * 12.0) / n;
            assert!((380.0..=440.0).contains(&card), "{available}: {card}");
        }
    }

    /// Draws a page of these groups and returns the column of each, from its left edge.
    fn columns_of(titles: &[&str], width: f32) -> Vec<usize> {
        let mut lefts = Vec::new();
        let mut spans = Vec::new();
        egui::__run_test_ui(|ui| {
            lefts.clear();
            set_room(ui.ctx(), Some(room(width)));
            begin(ui, Sheet::Device);
            spans = flow(ui).expect("columns").columns.to_vec();
            for title in titles {
                let mut part = at(ui, title);
                lefts.push(part.max_rect().left());
                part.add_space(10.0);
            }
            set_room(ui.ctx(), None);
        });
        let of = |left: &f32| spans.iter().position(|s| (s.left - left).abs() < 0.5);
        lefts
            .iter()
            .map(|left| of(left).expect("a column"))
            .collect()
    }

    // The coordinator, 2026-12-23: a group whose title is not known here is placed after the one before it.
    #[test]
    fn a_group_with_an_unknown_title_is_placed_after_the_one_before_it() {
        let titles = ["DPI", "Something new", "Lighting", "Another", "More"];
        assert_eq!(columns_of(&titles, 2232.0), [0, 1, 1, 2, 2]);
        assert_eq!(columns_of(&titles, 1272.0), [0, 1, 1, 1, 1]);
        // It can be the first and the only one too.
        assert_eq!(columns_of(&["Something new"], 2232.0), [0]);
        assert_eq!(columns_of(&["Something new", "DPI"], 2232.0), [0, 0]);
    }

    // The coordinator, 2026-12-23: some mice have the group "Profile", before "DPI".
    #[test]
    fn the_profile_of_a_mouse_is_in_the_first_column() {
        let titles = [
            "Profile",
            "DPI",
            "Buttons",
            "Wheel",
            "Lighting",
            "Connection and power",
        ];
        assert_eq!(columns_of(&titles, 2232.0), [0, 0, 0, 0, 1, 2]);
        assert_eq!(columns_of(&titles, 1272.0), [0, 0, 0, 0, 1, 1]);
        assert_eq!(
            columns_of(&["Profile", "Settings of profile 2"], 2232.0),
            [0, 0]
        );
    }
}
