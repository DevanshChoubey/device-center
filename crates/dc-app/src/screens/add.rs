//! The Add a device page (design/mock/index.html `pageAdd`, :1152-1186, commit ad7aa27).
//!
//! The page draws what [`add_view`] says and returns an [`Intent::Add`]; it never calls the
//! manager. The confirmation and the passkey dialogs are [`super::add_dialogs`].

use egui::{
    Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType,
    pos2, vec2,
};

use super::Intent;
use super::headphones::footnote_of;
use super::home::{HEAD_PAD_TOP, HEAD_SUB_MARGIN_TOP, head_line};
use crate::add::AddIntent;
use crate::core::AppCore;
use crate::paint::gradient::Radial;
use crate::paint::skeleton::paint_block;
use crate::paint::spinner::spinner;
use crate::paint::svg::{Art, ArtStyle, Icon, Svgs, shadow_margin};
use crate::theme::color::{Mix, mix};
use crate::theme::size::{HERO_ART_SIZE, HERO_BORDER_RADIUS};
use crate::theme::text::{FOOTNOTE, HERO_MODEL, HERO_NAME, HOME_SUB, HOME_TITLE};
use crate::theme::tokens::{GALAXY_TONE, OFF_TONE, Palette};
use crate::view::add::{
    AddView, ArtKind, CapsuleKind, FlowButton, FlowPage, HeroView, NoteTone, NoteView,
    PAIRED_TITLE, PairedButton, PairedRow, RowButton, RowView, ToneKind, add_view, list_behind,
    nameless_line, paired_rows, tip_text,
};
use crate::view::device::{FreshKind, FreshLine};
use crate::view::skeleton::{MODEL_NOT_READ_YET, SEARCHING};
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::button::{BtnKind, btn, btn_sized};
use crate::widgets::empty_state::empty_state;
use crate::widgets::fresh::fresh;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowSpec, row, row_with};
use crate::widgets::step_row::step_row;
use crate::widgets::tag::tag;
use crate::widgets::{faded, galley, half_leading_lift, radius};

/// The head's title (design/mock/index.html:1154).
const TITLE: &str = "Add a device";
/// The head's line under the title (design/mock/index.html:1154).
const LEAD: &str = "Put the device in pairing mode. Only devices you choose are paired.";
/// The note under the list (design/mock/index.html:1153).
const NOTE: &str = "Pairing uses your computer's Bluetooth. Scanning stops when you leave this page. Nearby lists only devices seen in this scan. Labels before pairing come from the name alone: Device Center confirms the model once the device is paired, and only then talks to it.";
/// The note right under the list (mock `ADD_HELP`).
const HELP: &str = "Not in the list? It has to be in pairing mode and close to this computer. For most earbuds: open the case and hold its button until the light blinks.";
/// The list's title (design/mock/index.html:1186).
const NEARBY: &str = "Nearby \u{b7} scanning";
/// The list's title once the scan has ended (G76).
const NEARBY_ENDED: &str = "Nearby";
/// The title of the tip group (design/mock/index.html:1140).
const TIP_TITLE: &str = "Put it in pairing mode";
/// The title of the progress group (design/mock/index.html:1162).
const PROGRESS_TITLE: &str = "Progress";

/// Sony's tone in the Add flow (`TARGETS.xm5.tone`, design/mock/index.html:1110).
const SONY_TONE: Color32 = Color32::from_rgb(0x6c, 0x7b, 0xff);
/// The neutral tone (`TARGETS.buds2.tone`, :1111).
const NEUTRAL_TONE: Color32 = Color32::from_rgb(0x93, 0xa0, 0xb8);

/// `.hero margin-top` (:208).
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
/// `.flow-actions` margin-top, gap, button padding (:400-401).
const ACTIONS: (f32, f32, f32) = (18.0, 8.0, 22.0);
/// `.flow-actions .btn` height (:401).
const ACTIONS_HEIGHT: f32 = 38.0;
/// `.row-actions` gap (:373).
const ROW_ACTIONS_GAP: f32 = 10.0;
/// The gap between the title and its spinner (`display:flex;gap:10px`, :1186).
const TITLE_SPIN_GAP: f32 = 10.0;

/// Whether the state is one of the mock's flow pages, which draw no page head.
fn is_flow(view: &AddView) -> bool {
    match view {
        AddView::Pairing { .. }
        | AddView::Success { .. }
        | AddView::NotConnected { .. }
        | AddView::Checking { .. }
        | AddView::NoMatch { .. }
        | AddView::NotReported { .. }
        | AddView::Failed { .. } => true,
        AddView::Confirm { .. }
        | AddView::BtOff
        | AddView::NoAdapter
        | AddView::BtUnavailable { .. }
        | AddView::NotOnThisPlatform
        | AddView::Scanning { .. }
        | AddView::ScanEmpty => false,
    }
}

/// Draws the page into the page's column (see [`super`]).
pub fn show(ui: &mut Ui, core: &AppCore, svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let view = add_view(&core.add);
    // The mock's flow pages return `flowHero(...)` with no head (`pageAdd`, :1152-1185); the
    // hero's own `margin-top` (:207) is all that sits above it.
    if !is_flow(&view) {
        // `.home-head`: the h1 and the line under it (design/mock/index.html:1154).
        ui.add_space(HEAD_PAD_TOP);
        head_line(ui, TITLE, HOME_TITLE, pal.text, true);
        ui.add_space(HEAD_SUB_MARGIN_TOP);
        head_line(ui, LEAD, HOME_SUB, pal.text_2a, false);
    }
    let drawn = match &view {
        // The dialog is over the list.
        AddView::Confirm { .. } => list_behind(&core.add),
        shown @ (AddView::BtOff
        | AddView::NoAdapter
        | AddView::BtUnavailable { .. }
        | AddView::NotOnThisPlatform
        | AddView::Scanning { .. }
        | AddView::ScanEmpty
        | AddView::Pairing { .. }
        | AddView::Success { .. }
        | AddView::NotConnected { .. }
        | AddView::Checking { .. }
        | AddView::NoMatch { .. }
        | AddView::NotReported { .. }
        | AddView::Failed { .. }) => shown.clone(),
    };
    let mut intent = page(ui, &drawn, svgs, pal).map(Intent::Add);
    if matches!(drawn, AddView::Scanning { .. } | AddView::ScanEmpty) {
        let (at, tz) = core.now();
        let rows = paired_rows(core.devices(), &Now { at, tz }, |id| core.link_request(id));
        if !rows.is_empty() {
            intent = paired_group(ui, &rows, svgs, pal).or(intent);
        }
        footnote_of(ui, NOTE, pal);
    }
    intent
}

/// "Already paired with this computer".
fn paired_group(ui: &mut Ui, rows: &[PairedRow], svgs: &mut Svgs, pal: &Palette) -> Option<Intent> {
    let mut intent = None;
    group_title(ui, PAIRED_TITLE, pal);
    group(ui, pal, |ui| {
        for r in rows {
            let spec = RowSpec {
                icon: None,
                title: &r.name,
                sub: Some(&r.sub),
                value: None,
                chevron: false,
                danger: false,
            };
            row_with(ui, svgs, &spec, pal, |ui| {
                ui.spacing_mut().item_spacing.x = ROW_ACTIONS_GAP;
                // Right to left: the button, then the tag before it.
                let button = match r.button {
                    PairedButton::Open => Some(("Open", Intent::Add(AddIntent::Open(r.id)))),
                    PairedButton::Connect => Some(("Connect", Intent::Connect(r.id))),
                    PairedButton::None => None,
                };
                if let Some((text, pressed)) = button {
                    let response = btn(ui, text, BtnKind::Plain, true, true, pal);
                    let named = format!("{text} {}", r.name);
                    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &named));
                    if response.clicked() {
                        intent = Some(pressed);
                    }
                }
                tag(ui, r.tag, r.tag_kind, pal);
            });
        }
    });
    intent
}

/// What the list page draws (see [`AddView::Scanning`]).
#[derive(Clone, Copy)]
struct ScanPage<'a> {
    rows: &'a [RowView],
    all: bool,
    nameless: usize,
    cancelled: Option<&'a str>,
    refused: Option<&'a (String, String)>,
    not_seen: Option<&'a (String, String)>,
    ended: bool,
}

/// "The Bluetooth service is not running", or, for stuck discovery, its own sentence (G91).
fn bt_unavailable(ui: &mut Ui, error: &str, stuck: bool, svgs: &mut Svgs, pal: &Palette) {
    let (title, body, line) = if stuck {
        (
            "Bluetooth discovery is stuck",
            "Restart Device Center, then try again.",
            None,
        )
    } else {
        let (bold, rest) = crate::view::headphones::service_gone();
        (bold.trim_end_matches('.'), rest, Some(error))
    };
    empty_state(ui, svgs, Icon::Warn, title, body, line, pal);
}

/// One state of the page.
fn page(ui: &mut Ui, view: &AddView, svgs: &mut Svgs, pal: &Palette) -> Option<AddIntent> {
    match view {
        AddView::BtOff => {
            empty_state(
                ui,
                svgs,
                Icon::Bt,
                "Bluetooth is off",
                "Turn Bluetooth on in your system settings. This page starts scanning by itself when it is on.",
                None,
                pal,
            );
            None
        }
        AddView::NoAdapter => {
            empty_state(
                ui,
                svgs,
                Icon::Bt,
                "No Bluetooth adapter found",
                "Connect a Bluetooth adapter or check that it is enabled. Device Center looks again when one appears.",
                None,
                pal,
            );
            None
        }
        AddView::BtUnavailable { error, stuck } => {
            bt_unavailable(ui, error, *stuck, svgs, pal);
            None
        }
        AddView::NotOnThisPlatform => {
            banner(
                ui,
                BannerKind::Info,
                crate::view::add::NOT_ON_THIS_PLATFORM,
                "",
                svgs,
                pal,
            );
            None
        }
        AddView::ScanEmpty => {
            scan_empty(ui, svgs, pal);
            None
        }
        AddView::Scanning {
            rows,
            all,
            nameless,
            cancelled,
            refused,
            not_seen,
            ended,
        } => scanning(
            ui,
            &ScanPage {
                rows,
                all: *all,
                nameless: *nameless,
                cancelled: cancelled.as_deref(),
                refused: refused.as_ref(),
                not_seen: not_seen.as_ref(),
                ended: *ended,
            },
            svgs,
            pal,
        ),
        // Dialogs are over the list (see `show`); this arm draws the list with no rows.
        AddView::Confirm { .. } => None,
        AddView::Pairing { .. }
        | AddView::Success { .. }
        | AddView::NotConnected { .. }
        | AddView::Checking { .. }
        | AddView::NoMatch { .. }
        | AddView::NotReported { .. }
        | AddView::Failed { .. } => flow(ui, view, svgs, pal),
    }
}

/// The title of the list with the scanning spinner after it.
fn nearby_title(ui: &mut Ui, pal: &Palette) {
    let response = group_title(ui, NEARBY, pal);
    let rect = response.rect;
    spinner(
        ui.painter(),
        pos2(
            rect.right() + TITLE_SPIN_GAP + crate::theme::size::STATUS_LINE_SPIN / 2.0,
            rect.center().y,
        ),
        pal.accent,
    );
}

/// Nothing to list yet (mock :1160).
fn scan_empty(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) {
    nearby_title(ui, pal);
    group(ui, pal, |ui| {
        row_with(
            ui,
            svgs,
            &RowSpec {
                icon: None,
                title: "No devices found yet",
                sub: Some(
                    "Check that the device is on, close to this computer and in pairing mode. For most earbuds: open the case and hold its button until the light blinks.",
                ),
                value: None,
                chevron: false,
                danger: false,
            },
            pal,
            |ui| {
                let (rect, _) = ui.allocate_exact_size(
                    vec2(
                        crate::theme::size::STATUS_LINE_SPIN,
                        crate::theme::size::STATUS_LINE_SPIN,
                    ),
                    Sense::hover(),
                );
                spinner(ui.painter(), rect.center(), pal.accent);
            },
        );
    });
}

/// The list of devices, the "show all" line and the note (mock :1186-1188).
fn scanning(ui: &mut Ui, page: &ScanPage<'_>, svgs: &mut Svgs, pal: &Palette) -> Option<AddIntent> {
    let ScanPage {
        rows,
        all,
        nameless,
        cancelled,
        refused,
        not_seen,
        ended,
    } = *page;
    if let Some(name) = cancelled {
        banner(
            ui,
            BannerKind::Info,
            "Pairing cancelled.",
            &format!("{name} was not paired."),
            svgs,
            pal,
        );
    }
    if let Some((bold, rest)) = not_seen {
        banner(ui, BannerKind::Info, bold, rest, svgs, pal);
    }
    if let Some((bold, rest)) = refused {
        banner(ui, BannerKind::Err, bold, rest, svgs, pal);
    }
    if ended {
        // Nothing is scanning: no spinner and no "scanning" (G76).
        group_title(ui, NEARBY_ENDED, pal);
    } else {
        nearby_title(ui, pal);
    }
    let mut intent = None;
    if ended {
        group(ui, pal, |ui| {
            row_with(
                ui,
                svgs,
                &RowSpec {
                    icon: None,
                    title: "The scan has ended",
                    sub: Some(
                        "Nothing is scanning, so no devices are listed. Scan again to look for devices nearby.",
                    ),
                    value: None,
                    chevron: false,
                    danger: false,
                },
                pal,
                |ui| {
                    if btn(ui, "Scan again", BtnKind::Primary, true, true, pal).clicked() {
                        intent = Some(AddIntent::ScanAgain);
                    }
                },
            );
        });
    }
    // Everything the scan found is hidden by the audio filter: no rows, but the line below still
    // offers them (gap row for the filtered-empty list).
    // While the scan runs, one more row is a placeholder for the next device found (mock
    // `skAddRow` after the rows, design/mock/index.html:1269, commit c447411).
    if !rows.is_empty() || nameless > 0 || !ended {
        group(ui, pal, |ui| {
            for r in rows {
                if let Some(i) = scan_row(ui, r, svgs, pal) {
                    intent = Some(i);
                }
            }
            nameless_row(ui, nameless, svgs, pal);
            if !ended {
                scan_row_loading(ui, svgs, pal);
            }
        });
    }
    if !ended {
        footnote_of(ui, HELP, pal);
        intent = more_line(ui, all, pal).or(intent);
    }
    intent
}

/// The one row that stands for the devices with no name, if there are any.
fn nameless_row(ui: &mut Ui, nameless: usize, svgs: &mut Svgs, pal: &Palette) {
    if nameless == 0 {
        return;
    }
    let title = nameless_line(nameless);
    let spec = RowSpec {
        icon: None,
        title: &title,
        sub: None,
        value: None,
        chevron: false,
        danger: false,
    };
    row_with(ui, svgs, &spec, pal, |_| {});
}

/// The placeholder row of a scan that is still running (mock `skAddRow`, :1232): a title block
/// (150 x 13), a line block (250 x 10) and the two action blocks (54 x 20 and 64 x 26 pills).
fn scan_row_loading(ui: &mut Ui, svgs: &mut Svgs, pal: &Palette) {
    const TITLE: (f32, f32, f32) = (150.0, 13.0, 6.0);
    const LINE: (f32, f32, f32) = (250.0, 10.0, 5.0);
    const TAG: (f32, f32) = (54.0, 20.0);
    const BUTTON: (f32, f32) = (64.0, 26.0);
    // A blank title and line give the row the height of a scanned device's.
    let spec = RowSpec {
        icon: None,
        title: "\u{a0}",
        sub: Some("\u{a0}"),
        value: None,
        chevron: false,
        danger: false,
    };
    let response = row_with(ui, svgs, &spec, pal, |ui| {
        ui.spacing_mut().item_spacing.x = ROW_ACTIONS_GAP;
        for (w, h) in [BUTTON, TAG] {
            let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            paint_block(ui.painter(), rect, h / 2.0, pal);
        }
    });
    let left = response.rect.left() + crate::theme::size::ROW_PAD_X;
    let top = response.rect.center().y - ROW_LOADING_TEXT_HEIGHT / 2.0;
    for (block, center) in [
        (TITLE, top + ROW_LOADING_TITLE_LINE / 2.0),
        (
            LINE,
            top + ROW_LOADING_TITLE_LINE + ROW_LOADING_SUB_GAP + ROW_LOADING_SUB_LINE / 2.0,
        ),
    ] {
        let rect = Rect::from_min_size(pos2(left, center - block.1 / 2.0), vec2(block.0, block.1));
        paint_block(ui.painter(), rect, block.2, pal);
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, SEARCHING.to_owned()));
}

/// The lines of a scanned device's row: the title's, the gap, the line's (13.5 px and 12 px text
/// at their line heights, `.row-sub` margin 2 px).
const ROW_LOADING_TITLE_LINE: f32 = 16.0;
/// See [`ROW_LOADING_TITLE_LINE`].
const ROW_LOADING_SUB_GAP: f32 = 2.0;
/// See [`ROW_LOADING_TITLE_LINE`].
const ROW_LOADING_SUB_LINE: f32 = 16.2;
/// See [`ROW_LOADING_TITLE_LINE`].
const ROW_LOADING_TEXT_HEIGHT: f32 =
    ROW_LOADING_TITLE_LINE + ROW_LOADING_SUB_GAP + ROW_LOADING_SUB_LINE;

/// One scanned device (mock `addRow`, :1129).
fn scan_row(ui: &mut Ui, r: &RowView, svgs: &mut Svgs, pal: &Palette) -> Option<AddIntent> {
    let mut intent = None;
    row_with(
        ui,
        svgs,
        &RowSpec {
            icon: None,
            title: &r.target.name,
            sub: Some(&r.sub),
            value: None,
            chevron: false,
            danger: false,
        },
        pal,
        |ui| {
            ui.spacing_mut().item_spacing.x = ROW_ACTIONS_GAP;
            // Right to left: the button, then the tag before it.
            let kind = match r.button {
                RowButton::Pair => BtnKind::Primary,
                RowButton::PairAsAudio
                | RowButton::PairOnly
                | RowButton::Open
                | RowButton::None => BtnKind::Plain,
            };
            // A bonded device the manager does not list has no button (G74).
            if r.button != RowButton::None {
                let response = btn(ui, r.button.text(), kind, true, true, pal);
                // Several rows share one button text: the accessible name says which device.
                let named = format!("{} {}", r.button.text(), r.target.name);
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &named));
                if response.clicked() {
                    intent = match r.button {
                        RowButton::Pair | RowButton::PairAsAudio | RowButton::PairOnly => {
                            Some(AddIntent::Pick(r.target.id))
                        }
                        RowButton::Open => Some(AddIntent::Open(r.target.id)),
                        RowButton::None => None,
                    };
                }
            }
            tag(ui, &r.tag, r.tag_kind, pal);
        },
    );
    intent
}

/// The line under the list: the button that shows or hides the other devices (mock :1187-1188).
fn more_line(ui: &mut Ui, all: bool, pal: &Palette) -> Option<AddIntent> {
    ui.add_space(FOOTNOTE_TOP);
    let mut intent = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = MORE_GAP;
        ui.add_space(FOOTNOTE_SIDE);
        let (text, next) = if all {
            ("Show audio devices only", AddIntent::AudioOnly)
        } else {
            ("Show all nearby", AddIntent::ShowAll)
        };
        if btn(ui, text, BtnKind::Plain, true, true, pal).clicked() {
            intent = Some(next);
        }
        if !all {
            let laid = galley(
                ui,
                "\u{b7} other devices seen in this scan are hidden",
                FOOTNOTE,
                pal.text_2a,
                ui.available_width(),
            );
            let (rect, response) = ui.allocate_exact_size(laid.size(), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, laid.text()));
            ui.painter().galley(rect.min, laid, pal.text_2a);
        }
    });
    intent
}

/// `.footnote` margin-top and side (:178).
const FOOTNOTE_TOP: f32 = 9.0;
/// See [`FOOTNOTE_TOP`].
const FOOTNOTE_SIDE: f32 = 16.0;
/// The space between the button and the words after it (a space in a 12 px line).
const MORE_GAP: f32 = 4.0;

/// A page that is not the list: the hero, a note, the progress, the tip and the buttons.
fn flow(ui: &mut Ui, view: &AddView, svgs: &mut Svgs, pal: &Palette) -> Option<AddIntent> {
    let page: FlowPage = crate::view::add::flow_page(view)?;
    hero(ui, &page.hero, svgs, pal);
    if let Some(note) = &page.note {
        note_banner(ui, note, svgs, pal);
    }
    if !page.steps.is_empty() {
        group_title(ui, PROGRESS_TITLE, pal);
        group(ui, pal, |ui| {
            for s in &page.steps {
                step_row(ui, svgs, s.kind, &s.title, s.sub.as_deref(), pal);
            }
        });
    }
    if let Some(tip) = page.tip {
        let (name, text, source) = tip_text(tip);
        group_title(ui, TIP_TITLE, pal);
        group(ui, pal, |ui| {
            row(
                ui,
                svgs,
                &RowSpec {
                    icon: None,
                    title: name,
                    sub: Some(text),
                    value: None,
                    chevron: false,
                    danger: false,
                },
                pal,
            );
        });
        if let Some(source) = source {
            footnote_of(ui, &format!("Source: {source}"), pal);
        }
    }
    let intent = actions(ui, &page.buttons, pal);
    if let Some(text) = page.footnote {
        centred_footnote(ui, text, pal);
    }
    intent
}

/// The banner under the hero.
fn note_banner(ui: &mut Ui, note: &NoteView, svgs: &mut Svgs, pal: &Palette) {
    let kind = match note.tone {
        NoteTone::Info => BannerKind::Info,
        NoteTone::Err => BannerKind::Err,
    };
    banner(ui, kind, &note.bold, &note.rest, svgs, pal);
}

/// `.flow-actions`: the buttons centred, 38 px high.
fn actions(ui: &mut Ui, buttons: &[FlowButton], pal: &Palette) -> Option<AddIntent> {
    let (top, gap, pad) = ACTIONS;
    ui.add_space(top);
    let widths: Vec<f32> = buttons
        .iter()
        .map(|b| {
            galley(
                ui,
                &b.text,
                crate::theme::text::BTN,
                pal.text,
                f32::INFINITY,
            )
            .size()
            .x + 2.0 * pad
        })
        .collect();
    let total =
        widths.iter().sum::<f32>() + gap * crate::widgets::count(buttons.len().saturating_sub(1));
    let (area, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), ACTIONS_HEIGHT), Sense::hover());
    let mut x = area.center().x - total / 2.0;
    let mut intent = None;
    for (b, width) in buttons.iter().zip(widths) {
        let rect = Rect::from_min_size(pos2(x, area.top()), vec2(width, ACTIONS_HEIGHT));
        let kind = if b.primary {
            BtnKind::Primary
        } else {
            BtnKind::Plain
        };
        let clicked = ui
            .scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                btn_sized(ui, &b.text, kind, rect.size(), b.enabled, pal).clicked()
            })
            .inner;
        if clicked {
            intent = Some(b.intent.clone());
        }
        x += width + gap;
    }
    intent
}

/// A footnote with `text-align: center` (mock :1166).
fn centred_footnote(ui: &mut Ui, text: &str, pal: &Palette) {
    ui.add_space(FOOTNOTE_TOP);
    let wrap = ui.available_width() - 2.0 * FOOTNOTE_SIDE;
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        crate::theme::text::format(FOOTNOTE, pal.text_2a),
    );
    job.halign = egui::Align::Center;
    job.wrap.max_width = wrap;
    let laid = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let (area, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), laid.size().y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    ui.painter()
        .galley(pos2(area.center().x, area.top()), laid, pal.text_2a);
}

/// The hero's colour for `tone` (`None`: off).
fn tone_color(tone: Option<ToneKind>) -> Color32 {
    match tone {
        Some(ToneKind::Galaxy) => GALAXY_TONE,
        Some(ToneKind::Sony) => SONY_TONE,
        Some(ToneKind::Neutral) => NEUTRAL_TONE,
        None => OFF_TONE,
    }
}

fn art_of(kind: ArtKind) -> Art {
    match kind {
        ArtKind::Earbuds => Art::Earbuds,
        ArtKind::Headphones => Art::Headphones,
        ArtKind::Mic => Art::Mic,
    }
}

/// The hero of a flow page (mock `flowHero`, :1141; `.hero`, :207-227): the art, the name, the
/// model and the capsule on a card tinted with the tone.
fn hero(ui: &mut Ui, h: &HeroView, svgs: &mut Svgs, pal: &Palette) {
    ui.add_space(HERO_MARGIN_TOP);
    let off = h.tone.is_none();
    let tone = tone_color(h.tone);
    let outer_min = ui.cursor().min;
    let width = ui.available_width();
    let (pad_top, pad_x, pad_bottom) = HERO_PAD;
    let inset = HERO_BORDER + pad_x;
    let content_left = outer_min.x + inset;
    let content_top = outer_min.y + HERO_BORDER + pad_top;
    let text_left = content_left + HERO_ART_SIZE + HERO_COLUMN_GAP;
    let text_width = (width - 2.0 * inset - HERO_ART_SIZE - HERO_COLUMN_GAP).max(0.0);
    let backdrop = ui.painter().add(Shape::Noop);

    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                pos2(text_left, content_top),
                vec2(text_width, f32::INFINITY),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    hero_text(&mut text, h, pal);
    let text_height = text.min_rect().height();

    let content_height = text_height.max(HERO_ART_SIZE);
    let hero_rect = Rect::from_min_max(
        outer_min,
        pos2(
            outer_min.x + width,
            content_top + content_height + pad_bottom + HERO_BORDER,
        ),
    );
    ui.allocate_rect(hero_rect, Sense::hover());
    ui.painter()
        .set(backdrop, backdrop_shape(hero_rect, tone, pal));

    let art_rect = Rect::from_min_size(
        pos2(
            content_left,
            content_top + (content_height - HERO_ART_SIZE) / 2.0,
        ),
        vec2(HERO_ART_SIZE, HERO_ART_SIZE),
    );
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
    let texture = svgs.art(ui.ctx(), art_of(h.art), style, ink, card, HERO_ART_SIZE);
    let tint = if off {
        faded(Color32::WHITE, HERO_ART_OFF_OPACITY)
    } else {
        Color32::WHITE
    };
    ui.painter().with_clip_rect(hero_rect).image(
        texture.id(),
        art_rect.expand(shadow_margin(style)),
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        tint,
    );
}

/// The text column: the name, the model and the capsule.
/// The model block of a device whose model is being checked: width, height, radius
/// (`sk(160, 14, 7)`, design/mock/index.html:1253).
const MODEL_BLOCK: (f32, f32, f32) = (160.0, 14.0, 7.0);

fn hero_text(ui: &mut Ui, h: &HeroView, pal: &Palette) {
    let text_width = ui.available_width();
    let name = galley(&*ui, &h.name, HERO_NAME, pal.text, text_width);
    let (name_rect, name_response) = ui.allocate_exact_size(name.size(), Sense::hover());
    name_response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name.text()));
    let lift = half_leading_lift(&*ui, &h.name, HERO_NAME, &name);
    ui.painter()
        .galley(name_rect.min - vec2(0.0, lift), name, pal.text);
    ui.add_space(HERO_ROW_GAP + HERO_MODEL_MARGIN_TOP);
    if h.model_pending {
        // design/mock/index.html:1253: the model is a block (`sk(160, 14, 7)`) until it is read.
        let line = galley(&*ui, "M", HERO_MODEL, pal.text_2a, text_width);
        let (rect, response) = ui.allocate_exact_size(
            vec2(MODEL_BLOCK.0, line.size().y.max(MODEL_BLOCK.1)),
            Sense::hover(),
        );
        response.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Label, true, MODEL_NOT_READ_YET.to_owned())
        });
        let block = Rect::from_center_size(rect.center(), vec2(MODEL_BLOCK.0, MODEL_BLOCK.1));
        paint_block(ui.painter(), block, MODEL_BLOCK.2, pal);
    } else {
        let model = galley(&*ui, &h.model, HERO_MODEL, pal.text_2a, text_width);
        let (model_rect, model_response) = ui.allocate_exact_size(model.size(), Sense::hover());
        model_response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, model.text()));
        ui.painter().galley(model_rect.min, model, pal.text_2a);
    }
    ui.add_space(HERO_ROW_GAP);
    let kind = match h.capsule_kind {
        CapsuleKind::Live => FreshKind::Live,
        CapsuleKind::Plain => FreshKind::Plain,
        CapsuleKind::Stale => FreshKind::Stale,
    };
    fresh(
        ui,
        &FreshLine {
            kind,
            text: h.capsule.clone(),
        },
        true,
        pal,
    );
}

/// The hero's background: the tone's 14% over the card, two radial glows and a border (:210-214).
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
