//! A sidebar device row (mock `.nav-item`, design/mock/index.html:99-124, :788-790).
//!
//! A 52 px button: the avatar (the battery ring around a tinted chip with the device's drawing,
//! and the green bolt when charging), then the name over one status line. The active row has a
//! `100deg` gradient of the device's tone and a 1 px ring of it; a hovered one is `--fill`.

use std::sync::Arc;

use egui::epaint::RectShape;
use egui::text::LayoutJob;
use egui::{
    Color32, CursorIcon, Galley, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    WidgetType, pos2, vec2,
};

use super::focus;
use super::ring::ring;
use super::{paint_art, paint_icon, radius, square};
use crate::paint::gradient::Linear;
use crate::paint::skeleton::{paint_block, paint_ring};
use crate::paint::svg::{ArtStyle, Icon, Svgs};
use crate::theme::color::{Mix, mix};
use crate::theme::effect::{
    NAV_ACTIVE_ANGLE_DEG, NAV_ACTIVE_FROM_PERCENT, NAV_ACTIVE_RING_PERCENT, NAV_ACTIVE_TO_PERCENT,
    NAV_CHIP_BG_PERCENT, NAV_CHIP_INK_PERCENT,
};
use crate::theme::frame::RAIL_ITEM_PAD_Y;
use crate::theme::size::{
    NAV_ACTIVE_RING, NAV_AVATAR_SIZE, NAV_BOLT, NAV_BOLT_GLYPH, NAV_BOLT_OFFSET, NAV_CHIP_GLYPH,
    NAV_CHIP_SIZE, NAV_ITEM_BORDER_RADIUS, NAV_ITEM_GAP, NAV_ITEM_MIN_HEIGHT, NAV_ITEM_PAD_LEFT,
    NAV_ITEM_PAD_RIGHT, NAV_ITEM_PAD_Y, NAV_TEXT_LINE_HEIGHT,
};
use crate::theme::text::{
    self, NAV_NAME, NAV_NAME_DIM, NAV_SUB, NAV_SUB_BOLD, NAV_SUB_BOLD_DIM, TextSpec,
};
use crate::theme::tokens::Palette;
use crate::view::nav::{NavItem, NavSub};
use crate::view::skeleton::BATTERY_NOT_READ_YET;

/// The block where the charge goes while it is read: width, height, radius (`sk(24, 9, 4)`,
/// design/mock/index.html:915).
const SKELETON_LEAD: (f32, f32, f32) = (24.0, 9.0, 4.0);

/// One line of `text` in `spec` and `color`, cut with an ellipsis at `width` (`white-space:
/// nowrap; overflow: hidden; text-overflow: ellipsis`), its line `1.25` times the size.
fn line(ui: &Ui, text: &str, spec: TextSpec, color: Color32, width: f32) -> Arc<Galley> {
    let mut format = text::format(spec, color);
    format.line_height = Some(NAV_TEXT_LINE_HEIGHT * spec.size);
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

/// The row's background: the active row's tone gradient, lit top edge and ring, or the hover
/// fill.
pub(crate) fn paint_background(
    ui: &Ui,
    rect: Rect,
    tone: Color32,
    active: bool,
    hovered: bool,
    pal: &Palette,
) {
    let painter = ui.painter();
    let corner = radius(NAV_ITEM_BORDER_RADIUS);
    if active {
        Linear {
            angle_deg: NAV_ACTIVE_ANGLE_DEG,
            from: mix(tone, NAV_ACTIVE_FROM_PERCENT, Mix::Transparent),
            to: mix(tone, NAV_ACTIVE_TO_PERCENT, Mix::Transparent),
        }
        .paint(painter, rect, NAV_ITEM_BORDER_RADIUS);
        // The lit top edge, between the corners and under the ring, as on the sidebar's own panel.
        // Not on the ring's line: in the light theme it is nearly solid white and wiped the ring's
        // top out there.
        let y = rect.top() + NAV_ACTIVE_RING + 0.5;
        painter.line_segment(
            [
                pos2(rect.left() + NAV_ITEM_BORDER_RADIUS, y),
                pos2(rect.right() - NAV_ITEM_BORDER_RADIUS, y),
            ],
            Stroke::new(1.0, pal.glass_hi),
        );
        painter.add(RectShape::stroke(
            rect,
            corner,
            Stroke::new(
                NAV_ACTIVE_RING,
                mix(tone, NAV_ACTIVE_RING_PERCENT, Mix::Transparent),
            ),
            StrokeKind::Inside,
        ));
    } else if hovered {
        painter.rect_filled(rect, corner, pal.fill);
    }
}

/// The avatar: the battery ring, the tinted chip with the device's drawing, and the bolt.
fn paint_avatar(
    ui: &Ui,
    svgs: &mut Svgs,
    center: egui::Pos2,
    item: &NavItem,
    reading: bool,
    pal: &Palette,
) {
    let painter = ui.painter();
    if reading {
        paint_ring(painter, center, pal);
    } else {
        ring(painter, center, &item.ring, pal);
    }
    painter.circle_filled(
        center,
        NAV_CHIP_SIZE / 2.0,
        mix(item.tone, NAV_CHIP_BG_PERCENT, Mix::Transparent),
    );
    let chip_ink = mix(item.tone, NAV_CHIP_INK_PERCENT, Mix::Color(pal.text));
    paint_art(
        ui,
        svgs,
        item.art,
        ArtStyle::Chip,
        (chip_ink, Color32::TRANSPARENT),
        Rect::from_center_size(center, square(NAV_CHIP_GLYPH)),
    );
    if item.charging {
        let avatar = Rect::from_center_size(center, square(NAV_AVATAR_SIZE));
        let bolt = pos2(
            avatar.right() - NAV_BOLT_OFFSET - NAV_BOLT / 2.0,
            avatar.bottom() - NAV_BOLT_OFFSET - NAV_BOLT / 2.0,
        );
        painter.circle_filled(bolt, NAV_BOLT / 2.0, pal.green_text);
        paint_icon(
            ui,
            svgs,
            Icon::Bolt,
            pal.on_status,
            Rect::from_center_size(bolt, square(NAV_BOLT_GLYPH)),
        );
    }
}

/// Draws the row, as wide as the space left, and reports clicks.
pub fn nav_item(
    ui: &mut Ui,
    svgs: &mut Svgs,
    item: &NavItem,
    active: bool,
    pal: &Palette,
) -> Response {
    let text_left = NAV_ITEM_PAD_LEFT + NAV_AVATAR_SIZE + NAV_ITEM_GAP;
    let width = ui.available_width();
    let text_width = width - text_left - NAV_ITEM_PAD_RIGHT;
    let name_spec = if item.dim { NAV_NAME_DIM } else { NAV_NAME };
    let name_ink = if item.dim { pal.text_2a } else { pal.text };
    let name = line(ui, &item.name, name_spec, name_ink, text_width);
    // The status line: the lead (the charge) in bold, then the rest; a warning is all orange.
    let (bold, plain) = item.sub.parts();
    let tail_ink = match &item.sub {
        NavSub::Warn(_) => pal.orange_text,
        NavSub::Status { .. } | NavSub::Battery(_) | NavSub::Seen(_) | NavSub::Reading { .. } => {
            pal.text_2a
        }
    };
    // The charge is being read: a block in the lead's place (`sk(24, 9, 4)`, :915).
    let reading = matches!(item.sub, NavSub::Reading { .. });
    let said_lead = if reading {
        BATTERY_NOT_READ_YET.to_owned()
    } else {
        bold.clone().unwrap_or_default()
    };
    let lead = bold.map(|text| {
        let (spec, ink) = if item.dim {
            (NAV_SUB_BOLD_DIM, pal.text_2a)
        } else {
            (NAV_SUB_BOLD, pal.text)
        };
        line(ui, &text, spec, ink, text_width)
    });
    let lead_width = if reading {
        SKELETON_LEAD.0
    } else {
        lead.as_ref().map_or(0.0, |g| g.size().x)
    };
    let tail = line(ui, &plain, NAV_SUB, tail_ink, text_width - lead_width);
    let text_height = name.size().y + tail.size().y;
    let height = NAV_ITEM_MIN_HEIGHT.max(2.0 * NAV_ITEM_PAD_Y + NAV_AVATAR_SIZE.max(text_height));
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| {
        let said = format!("{}, {}{}", item.name, said_lead, plain);
        WidgetInfo::labeled(WidgetType::Button, true, said)
    });
    paint_background(ui, rect, item.tone, active, response.hovered(), pal);
    let center = pos2(
        rect.left() + NAV_ITEM_PAD_LEFT + NAV_AVATAR_SIZE / 2.0,
        rect.center().y,
    );
    paint_avatar(ui, svgs, center, item, reading, pal);
    // The two lines, centred together in the row.
    let left = rect.left() + text_left;
    let top = rect.center().y - text_height / 2.0;
    let painter = ui.painter();
    let sub_top = top + name.size().y;
    painter.galley(pos2(left, top), name, name_ink);
    if reading {
        let block = Rect::from_center_size(
            pos2(left + SKELETON_LEAD.0 / 2.0, sub_top + tail.size().y / 2.0),
            vec2(SKELETON_LEAD.0, SKELETON_LEAD.1),
        );
        paint_block(painter, block, SKELETON_LEAD.2, pal);
        painter.galley(pos2(left + SKELETON_LEAD.0, sub_top), tail, tail_ink);
    } else if let Some(lead) = lead {
        let next = left + lead.size().x;
        painter.galley(pos2(left, sub_top), lead, pal.text);
        painter.galley(pos2(next, sub_top), tail, tail_ink);
    } else {
        painter.galley(pos2(left, sub_top), tail, tail_ink);
    }
    focus::register(&response, NAV_ITEM_BORDER_RADIUS);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The row in the rail: the avatar alone, centred in a 52 px button (`body[data-rail]
/// .nav-item { justify-content: center; padding: 6px 0 }`, design/mock/index.html:455). The
/// name and status are in the hover text and in the accessible name, which is the wide row's.
pub fn rail_item(
    ui: &mut Ui,
    svgs: &mut Svgs,
    item: &NavItem,
    active: bool,
    pal: &Palette,
) -> Response {
    let width = ui.available_width();
    let (bold, plain) = item.sub.parts();
    let reading = matches!(item.sub, NavSub::Reading { .. });
    let said_lead = if reading {
        BATTERY_NOT_READ_YET.to_owned()
    } else {
        bold.unwrap_or_default()
    };
    let said = format!("{}, {}{}", item.name, said_lead, plain);
    let height = NAV_ITEM_MIN_HEIGHT.max(2.0 * RAIL_ITEM_PAD_Y + NAV_AVATAR_SIZE);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, said.clone()));
    paint_background(ui, rect, item.tone, active, response.hovered(), pal);
    paint_avatar(ui, svgs, rect.center(), item, reading, pal);
    focus::register(&response, NAV_ITEM_BORDER_RADIUS);
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(said)
}
