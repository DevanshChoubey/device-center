//! The lights: a button for each part that has one, and the colours of the part that is open.

use dc_api::input_devices::{Colour, InputSetting, LightZone};
use egui::epaint::Mesh;
use egui::{
    Color32, CursorIcon, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2, vec2,
};

use super::{Page, plain};
use crate::paint::svg::Svgs;
use crate::theme::effect::DISABLED_OPACITY;
use crate::theme::size::ROW_PAD_X;
use crate::theme::text::{ROW_SUB, ROW_TITLE};
use crate::theme::tokens::Palette;
use crate::view::input::{COLOURS, ColourRow, Swatch, ZoneLights, colour_name, hex};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::chips::{ChipSpec, chip_here, outline};
use crate::widgets::entry::entry;
use crate::widgets::group::not_a_row;
use crate::widgets::row::row;
use crate::widgets::slider::{RangeOutcome, range_in_words};
use crate::widgets::{count, faded, focus, galley, radius, square};

const ZONE_HEIGHT: f32 = 48.0;
const ZONE_GAP: f32 = 8.0;
const ZONE_RADIUS: f32 = 16.0;
const DOT: f32 = 18.0;
const SWATCH: f32 = 28.0;
const SWATCH_GAP: f32 = 10.0;
/// The colour that is being chosen: the card, its preview, and a channel's line.
const OWN_HEIGHT: f32 = 108.0;
const OWN_SWATCH: f32 = 58.0;
const CHANNEL_HEIGHT: f32 = 28.0;
/// The last place of a channel's slider.
const LAST: i8 = 127;

pub(super) fn ink(c: Colour) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

fn place(channel: u8) -> i8 {
    i8::try_from(channel / 2).unwrap_or(LAST)
}

/// A channel's value at a place: 0 to 255.
fn channel_at(place: i8) -> u8 {
    let place = u8::try_from(place).unwrap_or(0);
    if place >= 127 {
        u8::MAX
    } else {
        place.saturating_mul(2)
    }
}

/// "#34d058" or "34D058" as a colour.
fn parse(text: &str) -> Option<Colour> {
    let text = text.trim();
    let code = text.strip_prefix('#').unwrap_or(text);
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(code, 16).ok()?;
    let [_, r, g, b] = value.to_be_bytes();
    Some(Colour { r, g, b })
}

/// A disc of all colours (`conic-gradient`).
fn wheel(at: Pos2, r: f32) -> Shape {
    let rim: Vec<Color32> = [0_u8, 1, 2, 3, 4, 5, 6, 7]
        .iter()
        .filter_map(|i| COLOURS.get(usize::from(*i)).map(|(c, _)| ink(*c)))
        .collect();
    let mut mesh = Mesh::default();
    let parts = 48_u32;
    #[expect(clippy::cast_precision_loss, reason = "a few dozen parts")]
    let point = |i: u32| {
        let angle = i as f32 / parts as f32 * std::f32::consts::TAU;
        at + r * vec2(angle.cos(), angle.sin())
    };
    for (i, color) in (0..parts).zip(rim.iter().flat_map(|c| [*c; 6])) {
        let first = i * 3;
        for corner in [at, point(i), point(i + 1)] {
            mesh.colored_vertex(corner, color);
        }
        mesh.add_triangle(first, first + 1, first + 2);
    }
    Shape::mesh(mesh)
}

impl Page<'_> {
    fn open_zone(&self) -> Id {
        self.id.with("zone")
    }

    fn own_colour(&self, zone: LightZone) -> Id {
        self.id.with(("colour", zone))
    }

    pub(super) fn lights(
        &self,
        ui: &mut Ui,
        zones: &[ZoneLights],
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        let kept: Option<LightZone> = ui.data(|d| d.get_temp(self.open_zone()));
        let mut open = zones.iter().position(|z| Some(z.zone) == kept).unwrap_or(0);
        if zones.len() > 1
            && let Some(i) = self.zones(ui, zones, open)
            && let Some(zone) = zones.get(i)
        {
            open = i;
            ui.data_mut(|d| d.insert_temp(self.open_zone(), zone.zone));
            ui.ctx().request_repaint();
        }
        let zone = zones.get(open)?;
        ui.push_id(("zone", zone.zone), |ui| {
            self.rows(ui, &zone.rows, &mut None, svgs)
        })
        .inner
    }

    /// `.in-zones`: the one that was clicked.
    fn zones(&self, ui: &mut Ui, zones: &[ZoneLights], open: usize) -> Option<usize> {
        let size = vec2(ui.available_width(), ZONE_HEIGHT + 16.0);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let n = count(zones.len());
        let width = (area.width() - 2.0 * ROW_PAD_X - ZONE_GAP * (n - 1.0)) / n;
        let mut clicked = None;
        for (i, zone) in zones.iter().enumerate() {
            let left = area.left() + ROW_PAD_X + (width + ZONE_GAP) * count(i);
            let at = pos2(left, area.top() + 14.0);
            let rect = Rect::from_min_size(at, vec2(width, ZONE_HEIGHT));
            if self.zone(ui, rect, zone, i == open) {
                clicked = Some(i);
            }
        }
        clicked
    }

    fn zone(&self, ui: &Ui, rect: Rect, zone: &ZoneLights, open: bool) -> bool {
        let pal = self.pal;
        let response = ui.interact(rect, ui.id().with(("dc-zone", zone.zone)), Sense::click());
        let name = format!("{}: {}", zone.name, zone.effect);
        response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, open, name.clone()));
        focus::register(&response, ZONE_RADIUS);
        let (fill, border) = if open {
            (pal.fill_2, pal.text_3a)
        } else if response.hovered() {
            (pal.fill, pal.line)
        } else {
            (Color32::TRANSPARENT, pal.line)
        };
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect(
            rect,
            radius(ZONE_RADIUS),
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let dot = pos2(rect.left() + 12.0 + DOT / 2.0, rect.center().y);
        match zone.swatch {
            Swatch::Empty => {}
            Swatch::Colour(c) => {
                painter.circle_filled(dot, DOT / 2.0, ink(c));
            }
            Swatch::All => {
                painter.add(wheel(dot, DOT / 2.0));
            }
        }
        painter.circle_stroke(dot, DOT / 2.0 + 0.5, Stroke::new(1.0, pal.fill_2));
        let left = dot.x + DOT / 2.0 + 10.0;
        let room = rect.right() - left - 8.0;
        let title = galley(ui, zone.name, ROW_TITLE, pal.text, room);
        let sub = crate::widgets::galley_ellipsized(ui, &zone.effect, ROW_SUB, pal.text_2a, room);
        let top = rect.center().y - f32::midpoint(title.size().y, sub.size().y);
        let below = top + title.size().y;
        painter.galley(pos2(left, top), title, pal.text);
        painter.galley(pos2(left, below), sub, pal.text_2a);
        if !open && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        response.clicked() && !open
    }

    pub(super) fn colour(
        &self,
        ui: &mut Ui,
        r: &ColourRow,
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        let now = r.now().map(colour_name);
        let title = if r.second { "Second colour" } else { "Colour" };
        let value = now.as_deref().unwrap_or("\u{2014}");
        row(
            ui,
            svgs,
            &plain(title, r.sub.as_deref(), Some(value)),
            self.pal,
        );
        let picker = Picker {
            tone: self.tone,
            pal: self.pal,
            title,
            now: r.now(),
            waits: r.waits,
            off: None,
            enabled: r.enabled,
        };
        let id = self.own_colour(r.zone);
        let id = if r.second { id.with("second") } else { id };
        match picker.show(ui, id)? {
            Picked::Colour(colour) => r.write(colour),
            Picked::Off => None,
        }
    }
}

/// The swatches, "Other colour…" and the card in which a colour is made: of one light, and of all devices.
pub(in crate::screens) struct Picker<'a> {
    pub(in crate::screens) tone: Color32,
    pub(in crate::screens) pal: &'a Palette,
    /// What the colour is of, for the name of each swatch.
    pub(in crate::screens) title: &'static str,
    /// The colour that is marked.
    pub(in crate::screens) now: Option<Colour>,
    /// The one a change that waits asks for.
    pub(in crate::screens) waits: Option<Colour>,
    /// A chip for no light at all, and whether it is marked.
    pub(in crate::screens) off: Option<bool>,
    pub(in crate::screens) enabled: bool,
}

/// What was picked.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::screens) enum Picked {
    Colour(Colour),
    Off,
}

impl Picker<'_> {
    /// Draws all of it. `key` is where the colour that is being made is kept between frames.
    pub(in crate::screens) fn show(&self, ui: &mut Ui, key: Id) -> Option<Picked> {
        let mut draft: Option<Colour> = ui.data(|d| d.get_temp(key));
        let (mut picked, toggled) = self.swatches(ui);
        if toggled {
            draft = match draft {
                Some(_) => None,
                None => Some(self.now.unwrap_or(Colour {
                    r: 255,
                    g: 255,
                    b: 255,
                })),
            };
        }
        if let Some(colour) = draft {
            let (next, used) = self.own(ui, colour, self.enabled);
            draft = Some(next);
            if used {
                picked = Some(Picked::Colour(next));
                draft = None;
            }
        }
        ui.data_mut(|d| match draft {
            Some(colour) => {
                d.insert_temp(key, colour);
            }
            None => {
                d.remove::<Colour>(key);
            }
        });
        picked
    }

    /// `.in-colours`: the colour clicked, and whether "Other colour…" was.
    fn swatches(&self, ui: &mut Ui) -> (Option<Picked>, bool) {
        let side = ROW_PAD_X + 2.0;
        let width = ui.available_width();
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    ui.cursor().min + vec2(side, 0.0),
                    vec2(width - 2.0 * side, SWATCH),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        inner.spacing_mut().item_spacing = vec2(SWATCH_GAP, SWATCH_GAP);
        let mut picked = None;
        for (colour, name) in COLOURS {
            let on = self.now == Some(colour);
            if self.swatch(&mut inner, (colour, name), on) {
                picked = Some(Picked::Colour(colour));
            }
        }
        if let Some(on) = self.off {
            let spec = ChipSpec {
                label: "Off",
                on,
                pending: false,
                enabled: self.enabled,
                dot: None,
            };
            if chip_here(&mut inner, &spec, self.tone, self.pal).clicked() {
                picked = Some(Picked::Off);
            }
        }
        let label = "Other colour\u{2026}";
        let toggled = btn(
            &mut inner,
            label,
            BtnKind::Plain,
            true,
            self.enabled,
            self.pal,
        )
        .clicked();
        // One line: nine colours and the button fit in the narrowest window.
        ui.allocate_exact_size(vec2(width, SWATCH + 14.0), Sense::hover());
        not_a_row(ui);
        (picked, toggled)
    }

    fn swatch(&self, ui: &mut Ui, (colour, name): (Colour, &str), on: bool) -> bool {
        let pal = self.pal;
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(square(SWATCH), sense);
        let label = format!("{}: {name}", self.title);
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Checkbox, self.enabled, on, label.clone())
        });
        focus::register(&response, SWATCH / 2.0);
        let waits = self.waits == Some(colour);
        let opacity = if self.enabled || waits {
            1.0
        } else {
            DISABLED_OPACITY
        };
        let at = rect.center();
        let painter = ui.painter();
        painter.circle(
            at,
            SWATCH / 2.0,
            faded(ink(colour), opacity),
            Stroke::new(1.0, faded(pal.text_3, opacity)),
        );
        if on {
            let ring = Stroke::new(2.0, faded(pal.text, opacity));
            painter.circle_stroke(at, SWATCH / 2.0 + 4.0, ring);
        }
        if waits {
            outline(painter, rect, SWATCH / 2.0, self.tone);
        }
        response.on_hover_text(name).clicked()
    }

    /// `.in-own`: a colour being chosen, and whether it is to be used. Nothing is sent before that.
    fn own(&self, ui: &mut Ui, colour: Colour, enabled: bool) -> (Colour, bool) {
        let pal = self.pal;
        let size = vec2(ui.available_width(), OWN_HEIGHT + 14.0);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        not_a_row(ui);
        let card = Rect::from_min_size(
            area.min + vec2(ROW_PAD_X, 0.0),
            vec2(area.width() - 2.0 * ROW_PAD_X, OWN_HEIGHT),
        );
        ui.painter()
            .rect_filled(card, radius(ZONE_RADIUS), pal.fill);
        let preview = Rect::from_center_size(
            pos2(card.left() + 14.0 + OWN_SWATCH / 2.0, card.center().y),
            square(OWN_SWATCH),
        );
        ui.painter().rect(
            preview,
            radius(14.0),
            ink(colour),
            Stroke::new(1.0, pal.text_3),
            StrokeKind::Inside,
        );
        let end = Rect::from_center_size(
            pos2(card.right() - 14.0 - 40.0, card.center().y),
            vec2(80.0, 72.0),
        );
        let lines = Rect::from_min_max(
            pos2(preview.right() + 18.0, card.top() + 12.0),
            pos2(end.left() - 14.0, card.bottom()),
        );
        let mut next = colour;
        for (i, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
            let channel = match i {
                0 => &mut next.r,
                1 => &mut next.g,
                _ => &mut next.b,
            };
            let top = lines.top() + CHANNEL_HEIGHT * count(i);
            let line =
                Rect::from_min_size(pos2(lines.left(), top), vec2(lines.width(), CHANNEL_HEIGHT));
            if let Some(value) = self.channel(ui, line, name, *channel) {
                *channel = value;
            }
        }
        let field = Rect::from_min_size(end.min, vec2(80.0, 32.0));
        let typed = entry(ui, field, "Colour as a code", &hex(next), true, pal);
        if let Some(colour) = typed.as_deref().and_then(parse) {
            next = colour;
        }
        let button =
            Rect::from_min_size(pos2(end.left() + 10.0, end.top() + 40.0), vec2(70.0, 26.0));
        let mut below = ui.new_child(UiBuilder::new().id_salt("dc-own").max_rect(button));
        let used = btn(&mut below, "Use it", BtnKind::Primary, true, enabled, pal).clicked();
        (next, used)
    }

    fn channel(&self, ui: &mut Ui, line: Rect, name: &str, value: u8) -> Option<u8> {
        let pal = self.pal;
        let middle = line.center().y;
        let label = galley(ui, name, ROW_SUB, pal.text_2a, f32::INFINITY);
        ui.painter().galley(
            pos2(line.left(), middle - label.size().y / 2.0),
            label,
            pal.text_2a,
        );
        let number = galley(ui, &value.to_string(), ROW_SUB, pal.text, f32::INFINITY);
        ui.painter().galley(
            pos2(
                line.right() - number.size().x,
                middle - number.size().y / 2.0,
            ),
            number,
            pal.text,
        );
        let track = Rect::from_min_max(
            pos2(line.left() + 50.0, middle - 12.0),
            pos2(line.right() - 38.0, middle + 12.0),
        );
        let mut inner = ui.new_child(
            UiBuilder::new()
                .id_salt(("dc-channel", name))
                .max_rect(track),
        );
        let words = format!("{name} {value}");
        match range_in_words(&mut inner, (place(value), 0, LAST), &words, true, pal) {
            RangeOutcome::Released(to) | RangeOutcome::Dragging(to) if to != place(value) => {
                Some(channel_at(to))
            }
            RangeOutcome::Released(_) | RangeOutcome::Dragging(_) | RangeOutcome::Idle => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_typed_with_or_without_the_sign() {
        let green = Colour {
            r: 0x34,
            g: 0xD0,
            b: 0x58,
        };
        for text in ["#34d058", "34D058", " #34D058 "] {
            assert_eq!(parse(text), Some(green), "{text}");
        }
        for text in ["", "#", "34d05", "34d0588", "+4d058", "gggggg"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_channel_reaches_both_ends() {
        assert_eq!((channel_at(0), channel_at(LAST)), (0, 255));
        assert_eq!((place(0), place(255)), (0, LAST));
    }
}
