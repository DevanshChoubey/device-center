//! The tray popover (design/mock/index.html `trayHtml`, `fTrayBtns`, CSS :390-407 and :547-551;
//! New features approved by the owner 2026-12-05). Built and snapshot-tested, not shown: no Linux
//! tray places a window beside its icon, so Linux shows the text menu (coordinator ruling B,
//! 2026-12-05; gap G114). The mute button comes with the Microphone feature.
//!
//! The painter only reports what was clicked ([`PopClick`]); it sends nothing.

use dc_api::ListeningMode;
use dc_core::DeviceId;
use egui::epaint::{CircleShape, RectShape};
use egui::{
    Color32, CornerRadius, Frame, Margin, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2, vec2,
};

use super::home::{card_button, paint_art};
use crate::link_requests::LinkRequest;
use crate::paint::svg::{Icon, Svgs};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{
    FRESH_DOT, FRESH_DOT_RING, GROUP_BORDER_WIDTH, TRAY_BORDER_RADIUS, TRAY_WIDTH,
};
use crate::theme::text::{TRAY_FOOT_BUTTON, TRAY_NAME, TRAY_OFF, TextSpec};
use crate::theme::tokens::Palette;
use crate::view::batteries::{BatteryRow, TrayOthers};
use crate::view::device::{FreshKind, FreshLine};
use crate::view::home::{Card, CardAction, Standing};
use crate::view::tray::{PopRow, Popover};
use crate::widgets::battery::{mini_batteries_below, mini_batteries_loading};
use crate::widgets::button::{BtnKind, btn};
use crate::widgets::charge::{ChargePlace, Charges};
use crate::widgets::fresh::fresh;
use crate::widgets::modes::{ModesOutcome, modes};
use crate::widgets::{galley_ellipsized, paint_icon};

/// `.tray padding` (design/mock/index.html:390).
const PAD: i8 = 8;
/// `.tray-dev border-radius` (:391).
const DEV_RADIUS: u8 = 20;
/// `.tray-dev padding: 10px 10px 4px` (:391).
const DEV_PAD: Margin = Margin {
    left: 10,
    right: 10,
    top: 10,
    bottom: 4,
};
/// `.tray-dev + .tray-dev { margin-top: 4px }` (:392).
const DEV_GAP: f32 = 4.0;
/// `.tray-top .card-art` width and height (:395).
const ART: f32 = 34.0;
/// `.tray-top gap` (:394).
const TOP_GAP: f32 = 10.0;
/// `.tray .minibatt { margin: 6px 0 0 44px }` (:398).
const MINI_TOP: f32 = 6.0;
/// The same rule's left margin.
const INDENT: f32 = 44.0;
/// The stale device's button: `margin: 6px 0 6px 44px` (`trayHtml`).
const STALE_BTN_MARGIN: f32 = 6.0;
/// `.tray-foot margin-top` (:404).
const FOOT_TOP: f32 = 6.0;
/// `.tray-foot padding: 10px 10px 4px` (:404).
const FOOT_PAD: Margin = Margin {
    left: 10,
    right: 10,
    top: 10,
    bottom: 4,
};
/// `.tray-off padding: 8px 10px` (:406).
const OFF_PAD: Margin = Margin::symmetric(10, 8);
/// `.tray-off .card-art` width and height (:407).
const OFF_ART: f32 = 28.0;
/// `.f-ico` width and height (:547).
const ICO: f32 = 26.0;
/// `.f-ico svg` width and height (:551).
const ICO_SVG: f32 = 14.0;
/// `.f-ico.pending { outline: 2px dashed var(--accent); outline-offset: 1px }` (:550).
const ICO_PENDING_OUTLINE: f32 = 2.0;
/// The outline's offset.
const ICO_PENDING_OFFSET: f32 = 1.0;

/// What a click in the popover asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopClick {
    /// A listening mode button of a device.
    Mode(DeviceId, ListeningMode),
    /// The Disconnect button (`IF.unlink`) of a device.
    Disconnect(DeviceId),
    /// The Connect, Try again or Bluetooth settings button of a device.
    Card(DeviceId, CardAction),
    /// "Add device", with no devices.
    AddDevice,
    /// "All batteries", or "3 more" under the other devices.
    Batteries,
    /// The line of another wireless device that has a page.
    Page(DeviceId),
    /// "Open Device Center".
    Open,
    /// "Settings…".
    Settings,
    /// "Quit".
    Quit,
}

/// Draws `pop`; `settings_available` says whether this system has a Bluetooth settings panel (a
/// button that cannot act is never drawn, G56). Returns what was clicked.
pub fn popover(
    ui: &mut Ui,
    pop: &Popover,
    settings_available: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<PopClick> {
    let mut click = None;
    Frame::new()
        .fill(pal.window)
        .stroke(Stroke::new(GROUP_BORDER_WIDTH, pal.line))
        .corner_radius(CornerRadius::from(TRAY_BORDER_RADIUS))
        .inner_margin(Margin::same(PAD))
        .show(ui, |ui| {
            // A column whatever the parent's layout is.
            ui.vertical(|ui| click = column(ui, pop, settings_available, svgs, pal));
        });
    click
}

/// The popover's rows and foot, one under the other.
fn column(
    ui: &mut Ui,
    pop: &Popover,
    settings_available: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<PopClick> {
    let mut click = None;
    let inner = TRAY_WIDTH - 2.0 * (f32::from(PAD) + GROUP_BORDER_WIDTH);
    ui.set_width(inner);
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    if pop.is_empty() {
        click = click.or(no_devices(ui, svgs, pal));
    }
    let mut first = true;
    for row in &pop.rows {
        let got = match row {
            PopRow::Device {
                card,
                art,
                buttons,
                modes,
            } => {
                if !first {
                    ui.add_space(DEV_GAP);
                }
                device(
                    ui,
                    card,
                    (*art, *buttons),
                    modes.as_ref(),
                    settings_available,
                    svgs,
                    pal,
                )
            }
            PopRow::Off { card, art, line } => {
                off(ui, card, *art, line, settings_available, svgs, pal)
            }
        };
        first = false;
        click = click.or(got);
    }
    if let Some(others) = &pop.others {
        click = click.or(other_devices(ui, others, svgs, pal));
    }
    click = click.or(foot(ui, pal));
    click
}

/// `.bt-rule margin: 6px 10px` (design/mock/index.html:463).
const RULE_MARGIN: egui::Vec2 = vec2(10.0, 6.0);
/// `.bt-head padding: 4px 10px 2px` (:465).
const HEAD_PAD: Margin = Margin {
    left: 10,
    right: 10,
    top: 4,
    bottom: 2,
};
/// `.bt-line`: min-height 32, side padding 10, gap 9 (:459).
const LINE_HEIGHT: f32 = 32.0;
const LINE_PAD_X: f32 = 10.0;
const LINE_GAP: f32 = 9.0;
/// `.bt-ico` (:461).
const LINE_ICON: f32 = 18.0;
/// `.bt-name` (:462).
const LINE_NAME: TextSpec = TextSpec {
    size: 13.0,
    weight: 500,
    letter_spacing_em: 0.0,
    line_height: None,
};
/// `.bt-more padding: 4px 10px 4px 37px` (:467).
const MORE_PAD: Margin = Margin {
    left: 37,
    right: 10,
    top: 4,
    bottom: 4,
};
/// `.bt-note`: padding 7px 10px, gap 8, a 14 px icon (:466).
const NOTE_PAD: Margin = Margin::symmetric(10, 7);
const NOTE_GAP: f32 = 8.0;
const NOTE_ICON: f32 = 14.0;

/// The other wireless devices (design/mock/batteries.js `tray`).
fn other_devices(
    ui: &mut Ui,
    others: &TrayOthers,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<PopClick> {
    let mut click = None;
    let height = GROUP_BORDER_WIDTH + 2.0 * RULE_MARGIN.y;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter()
        .rect_filled(area.shrink2(RULE_MARGIN), 0.0, pal.sep);
    Frame::new().inner_margin(HEAD_PAD).show(ui, |ui| {
        ui.horizontal(|ui| {
            text_line(ui, "Other devices", TRAY_FOOT_BUTTON, pal.text_2a);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if text_button(ui, "All batteries", pal) {
                    click = Some(PopClick::Batteries);
                }
            });
        });
    });
    for row in &others.rows {
        if other_line(ui, row, svgs, pal) {
            click = row.page.map(PopClick::Page);
        }
    }
    if others.more > 0 {
        Frame::new().inner_margin(MORE_PAD).show(ui, |ui| {
            if text_button(ui, &format!("{} more", others.more), pal) {
                click = Some(PopClick::Batteries);
            }
        });
    }
    if let Some((note, warn)) = others.note {
        Frame::new().inner_margin(NOTE_PAD).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = NOTE_GAP;
                if warn {
                    let side = vec2(NOTE_ICON, NOTE_ICON);
                    let (rect, _) = ui.allocate_exact_size(side, Sense::hover());
                    paint_icon(ui, svgs, Icon::Warn, pal.orange_text, rect);
                }
                text_line(ui, note, TRAY_OFF, pal.text_2a);
            });
        });
    }
    click
}

/// One device: its drawing, its name, and its batteries at the right. True when it was clicked, which
/// only one with a page can be.
fn other_line(ui: &mut Ui, row: &BatteryRow, svgs: &mut Svgs, pal: &Palette) -> bool {
    let (sense, kind) = if row.page.is_some() {
        (Sense::click(), WidgetType::Button)
    } else {
        (Sense::hover(), WidgetType::Label)
    };
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), sense);
    response.widget_info(|| WidgetInfo::labeled(kind, true, &row.name));
    let clicked = response.clicked();
    if row.page.is_some() {
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let area = area.shrink2(vec2(LINE_PAD_X, 0.0));
    let icon = Rect::from_center_size(
        pos2(area.left() + LINE_ICON / 2.0, area.center().y),
        vec2(LINE_ICON, LINE_ICON),
    );
    paint_icon(ui, svgs, row.icon, pal.text_2a, icon);
    let charges = Charges::new(ui, &row.charges, ChargePlace::Tray, svgs, pal);
    let right = area.with_min_x(area.right() - charges.width());
    let left = icon.right() + LINE_GAP;
    let room = (right.left() - LINE_GAP - left).max(0.0);
    let name = galley_ellipsized(ui, &row.name, LINE_NAME, pal.text, room);
    let at = pos2(left, area.center().y - name.size().y / 2.0);
    ui.painter().galley(at, name, pal.text);
    charges.paint(ui, right, pal);
    clicked
}

/// A line of text with its own accessible name.
fn text_line(ui: &mut Ui, text: &str, spec: TextSpec, ink: Color32) {
    let line = galley_ellipsized(ui, text, spec, ink, ui.available_width());
    let (rect, response) = ui.allocate_exact_size(line.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    ui.painter().galley(rect.min, line, ink);
}

/// A button that is only its text, as the foot's; true when clicked.
fn text_button(ui: &mut Ui, text: &str, pal: &Palette) -> bool {
    let line = galley_ellipsized(ui, text, TRAY_FOOT_BUTTON, pal.accent, f32::INFINITY);
    let (rect, response) = ui.allocate_exact_size(line.size(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text));
    ui.painter().galley(rect.min, line, pal.accent);
    response.clicked()
}

/// One device (`.tray-dev`).
fn device(
    ui: &mut Ui,
    card: &Card,
    (art, buttons): (crate::paint::svg::Art, bool),
    block: Option<&crate::view::labels::ModeBlock>,
    settings_available: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<PopClick> {
    let mut click = None;
    Frame::new()
        .corner_radius(CornerRadius::same(DEV_RADIUS))
        .inner_margin(DEV_PAD)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui
                .allocate_exact_size(vec2(ui.available_width(), ART), Sense::hover())
                .0;
            let art_rect = Rect::from_min_size(top.min, vec2(ART, ART));
            paint_art(ui, art_rect, (art, false), card, svgs, pal);
            // The right side first, so the name takes what is left (`.tray-name { flex: 1 }`).
            let right = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(top.with_min_x(art_rect.right() + TOP_GAP))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = TOP_GAP;
                        if buttons {
                            let pending = card.request == Some(LinkRequest::Disconnecting);
                            if disconnect(ui, &card.name, pending, svgs, pal) {
                                click = Some(PopClick::Disconnect(card.id));
                            }
                            live_dot(ui, pal);
                        } else {
                            fresh(ui, &card.fresh, false, pal);
                        }
                        ui.min_rect()
                    },
                )
                .inner;
            let name_left = art_rect.right() + TOP_GAP;
            let width = (right.left() - TOP_GAP - name_left).max(0.0);
            let name = galley_ellipsized(ui, &card.name, TRAY_NAME, pal.text, width);
            let at = pos2(name_left, top.center().y - name.size().y / 2.0);
            ui.painter().galley(at, name, pal.text);
            indented(ui, |ui| {
                // While every part is read the pills are blocks, 9 px down as on a card (G94).
                if card.loading {
                    mini_batteries_loading(ui, &card.batteries, pal);
                } else if !card.batteries.is_empty() {
                    mini_batteries_below(
                        ui,
                        &card.batteries,
                        (card.several_parts, card.off),
                        MINI_TOP,
                        pal,
                    );
                }
            });
            if let Some(block) = block {
                // The compact strip has the tray's own margins (`.tray .modes`).
                if let ModesOutcome::Pick(mode) =
                    modes(ui, block, &card.name, card.tone, true, svgs, pal)
                {
                    click = Some(PopClick::Mode(card.id, mode));
                }
            }
            let action = if settings_available {
                card.action()
            } else {
                card.action_without_settings()
            };
            if let Some(action) = action {
                ui.add_space(STALE_BTN_MARGIN);
                indented(ui, |ui| {
                    if let Some(a) = card_button(ui, card, action, pal) {
                        click = Some(PopClick::Card(card.id, a));
                    }
                });
                ui.add_space(STALE_BTN_MARGIN);
            }
        });
    click
}

/// Lays `add` out 44 px in from the left (the name's column).
fn indented(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(INDENT);
        ui.vertical(add);
    });
}

/// The green dot titled "Connected" (`.fresh.live` with no text, `fTrayBtns`).
fn live_dot(ui: &mut Ui, pal: &Palette) {
    let side = FRESH_DOT + 2.0 * FRESH_DOT_RING;
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, "Connected"));
    let circle = |radius, fill| {
        ui.painter().add(Shape::Circle(CircleShape {
            center: rect.center(),
            radius,
            fill,
            stroke: Stroke::NONE,
        }));
    };
    circle(
        FRESH_DOT / 2.0 + FRESH_DOT_RING,
        mix(pal.green, 25, Mix::Transparent),
    );
    circle(FRESH_DOT / 2.0, pal.green);
    response.on_hover_text("Connected");
}

/// The round Disconnect button (`.f-ico`, `IF.unlink`); true when clicked. While a disconnect
/// waits it wears the dashed outline and reports no click (nothing is sent twice).
fn disconnect(ui: &mut Ui, name: &str, pending: bool, svgs: &mut Svgs, pal: &Palette) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ICO, ICO), Sense::click());
    let label = format!("Disconnect {name}");
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, !pending, label.clone()));
    let hovered = response.hovered() && !pending;
    let (fill, ink) = if hovered {
        (pal.fill_2, pal.text)
    } else {
        (pal.fill, pal.text_2a)
    };
    ui.painter().add(RectShape::new(
        rect,
        CornerRadius::from(ICO / 2.0),
        fill,
        Stroke::NONE,
        StrokeKind::Inside,
    ));
    let tex = svgs.icon(ui.ctx(), Icon::Unlink, ink, ICO_SVG);
    ui.painter().image(
        tex.id(),
        Rect::from_center_size(rect.center(), vec2(ICO_SVG, ICO_SVG)),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    if pending {
        let r = ICO / 2.0 + ICO_PENDING_OFFSET + ICO_PENDING_OUTLINE / 2.0;
        let points: Vec<_> = (0..=64_u16)
            .map(|i| {
                let a = std::f32::consts::TAU * f32::from(i) / 64.0;
                rect.center() + r * vec2(a.cos(), a.sin())
            })
            .collect();
        ui.painter().extend(Shape::dashed_line(
            &points,
            Stroke::new(ICO_PENDING_OUTLINE, pal.accent),
            3.0 * ICO_PENDING_OUTLINE,
            2.0 * ICO_PENDING_OUTLINE,
        ));
    }
    let clicked = response.clicked() && !pending;
    response.on_hover_text("Disconnect");
    clicked
}

/// A device that is not connected (`.tray-off`): dim drawing, one line, its button at the right.
fn off(
    ui: &mut Ui,
    card: &Card,
    art: crate::paint::svg::Art,
    line: &str,
    settings_available: bool,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<PopClick> {
    let mut click = None;
    Frame::new().inner_margin(OFF_PAD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = TOP_GAP;
            let (art_rect, _) = ui.allocate_exact_size(vec2(OFF_ART, OFF_ART), Sense::hover());
            paint_art(ui, art_rect, (art, false), card, svgs, pal);
            let action = if settings_available {
                card.action()
            } else {
                card.action_without_settings()
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(action) = action
                    && let Some(a) = card_button(ui, card, action, pal)
                {
                    click = Some(PopClick::Card(card.id, a));
                }
                let text = galley_ellipsized(ui, line, TRAY_OFF, pal.text_2a, ui.available_width());
                let (rect, response) = ui
                    .allocate_exact_size(vec2(ui.available_width(), text.size().y), Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, line));
                ui.painter().galley(
                    pos2(rect.left(), rect.center().y - text.size().y / 2.0),
                    text,
                    pal.text_2a,
                );
            });
        });
    });
    click
}

/// "No devices yet" and Add device (`trayHtml` with no devices).
fn no_devices(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) -> Option<PopClick> {
    let mut click = None;
    Frame::new().inner_margin(OFF_PAD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = TOP_GAP;
            let (art_rect, _) = ui.allocate_exact_size(vec2(OFF_ART, OFF_ART), Sense::hover());
            let placeholder = placeholder(pal);
            paint_art(
                ui,
                art_rect,
                (crate::paint::svg::Art::Headphones, false),
                &placeholder,
                svgs,
                pal,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if btn(ui, "Add device", BtnKind::Primary, true, true, pal).clicked() {
                    click = Some(PopClick::AddDevice);
                }
                let text = galley_ellipsized(
                    ui,
                    "No devices yet",
                    TRAY_OFF,
                    pal.text_2a,
                    ui.available_width(),
                );
                let (rect, response) = ui
                    .allocate_exact_size(vec2(ui.available_width(), text.size().y), Sense::hover());
                response
                    .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, "No devices yet"));
                ui.painter().galley(
                    pos2(rect.left(), rect.center().y - text.size().y / 2.0),
                    text,
                    pal.text_2a,
                );
            });
        });
    });
    click
}

/// A card for the drawing of "No devices yet": dim, in the default tone (`--tone: var(--accent)`,
/// design/mock/index.html:51).
fn placeholder(pal: &Palette) -> Card {
    Card {
        id: DeviceId::from_bytes([0; 16]),
        name: String::new(),
        mode_line: String::new(),
        batteries: Vec::new(),
        several_parts: false,
        fresh: FreshLine {
            kind: FreshKind::Off,
            text: String::new(),
        },
        off: true,
        tone: pal.accent,
        loading: false,
        standing: Standing::NotConnected,
        request: None,
        via: crate::view::home::Via::Bluetooth,
    }
}

/// The foot (`.tray-foot`): a line above, then Open Device Center, Settings… and Quit, spread out.
pub(super) fn foot(ui: &mut Ui, pal: &Palette) -> Option<PopClick> {
    ui.add_space(FOOT_TOP);
    let line = ui
        .allocate_exact_size(
            vec2(ui.available_width(), GROUP_BORDER_WIDTH),
            Sense::hover(),
        )
        .0;
    ui.painter().rect_filled(line, 0.0, pal.sep);
    let mut click = None;
    Frame::new().inner_margin(FOOT_PAD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let items = [
            ("Open Device Center", "Open Device Center", PopClick::Open),
            ("Settings\u{2026}", "Settings\u{2026}", PopClick::Settings),
            ("Quit", "Quit Device Center", PopClick::Quit),
        ];
        let galleys: Vec<_> = items
            .iter()
            .map(|(text, _, _)| {
                galley_ellipsized(ui, text, TRAY_FOOT_BUTTON, pal.accent, f32::INFINITY)
            })
            .collect();
        let height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
        let used: f32 = galleys.iter().map(|g| g.size().x).sum();
        let row = ui
            .allocate_exact_size(vec2(ui.available_width(), height), Sense::hover())
            .0;
        // `justify-content: space-between`.
        let gap = ((row.width() - used) / 2.0).max(0.0);
        let mut x = row.left();
        for ((_, name, what), text) in items.iter().zip(galleys) {
            let rect = Rect::from_min_size(pos2(x, row.top()), text.size());
            x += text.size().x + gap;
            let response = ui.interact(rect, ui.id().with(name), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *name));
            ui.painter().galley(rect.min, text, pal.accent);
            if response.clicked() {
                click = Some(*what);
            }
        }
    });
    click
}
