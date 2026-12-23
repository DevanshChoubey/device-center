//! The page of a mouse or keyboard on USB (design/mock/inputs.js): the hero, the banner when it cannot be
//! read, and its settings. It is no Bluetooth device, so there is no Disconnect, Forget or About.
//!
//! What only the page itself keeps (the light that is open, a list of stages or a colour that is not sent
//! yet) is in egui's memory, by device; the device is asked about none of it.

mod dpi;
mod light;

use dc_api::input_devices::InputSetting;
use egui::{Color32, Id, Ui};

use super::Intent;
use super::headphones::{Hero, footnote_of, hero_card};
use super::kit::draw_row;
use super::sony_touch::write_line;
use crate::core::AppCore;
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;
use crate::view::headset::Banner;
use crate::view::home::recognised;
use crate::view::input::{self, Battery, InputPage, InputRow, Shown};
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowLoading, RowSpec, row_loading};

/// The widths of the skeleton's values while it is not known which settings there are.
const SKELETON: [f32; 5] = [70.0, 110.0, 60.0, 130.0, 90.0];

/// What the drawing of a row needs.
struct Page<'a> {
    /// The device, for what the page keeps of it.
    id: Id,
    name: &'a str,
    tone: Color32,
    pal: &'a Palette,
}

/// Draws the page into the page's column. Returns the change a click asks for.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let id = device.peripheral.id;
    let hub = &core.input_devices;
    let name = input::name(device);
    // Its place in the sidebar, which gives it its tone.
    let place = hub
        .each()
        .iter()
        .position(|s| s.peripheral.id == id)
        .unwrap_or(0)
        .saturating_add(recognised(core.devices()).len())
        .saturating_add(core.headsets.list().len());
    let tone = input::tone_at(device, place);
    let battery = input::battery(device);
    let (shown, line) = match &battery {
        Battery::Shown(view) => (std::slice::from_ref(view), None),
        Battery::Line(line) => (&[][..], Some(line.as_str())),
        Battery::None => (&[][..], None),
    };
    let hero = Hero {
        name: &name,
        model: &input::model_line(device),
        fresh: &input::fresh(device, &now, false),
        batteries: shown,
        battery_line: line,
        loading: &[],
        art: input::art(device),
        tone,
        off: !input::is_live(device),
    };
    hero_card(ui, &hero, svgs, pal);
    if let Some(note) = input::banner(device, &now) {
        notice(ui, &note, svgs, pal);
    }
    let read = hub.read_ended(id);
    let page = input::page(device, read, hub.ask(id), &now);
    let draw = Page {
        id: Id::new(("dc-input", id)),
        name: &name,
        tone,
        pal,
    };
    let write = ui
        .push_id(("input", id), |ui| draw.settings(ui, &page, svgs))
        .inner
        .map(|setting| Intent::WriteInput(id, setting));
    super::check::check_group(ui, id, svgs, pal).or(write)
}

fn notice(ui: &mut Ui, note: &Banner, svgs: &mut Svgs, pal: &Palette) {
    let kind = if note.warn {
        BannerKind::Warn
    } else {
        BannerKind::Info
    };
    banner(ui, kind, &note.title, &note.text, svgs, pal);
}

fn plain<'a>(title: &'a str, sub: Option<&'a str>, value: Option<&'a str>) -> RowSpec<'a> {
    RowSpec {
        icon: None,
        title,
        sub,
        value,
        chevron: false,
        danger: false,
    }
}

impl Page<'_> {
    fn settings(&self, ui: &mut Ui, page: &InputPage, svgs: &mut Svgs) -> Option<InputSetting> {
        #[cfg(feature = "test-seams")]
        crate::testing::clear_drawn_switches(ui.ctx());
        let pal = self.pal;
        match page {
            InputPage::Nothing => None,
            InputPage::Notice(note) => {
                notice(ui, note, svgs, pal);
                None
            }
            InputPage::Loading(note) => {
                group_title(ui, crate::view::kit::SETTINGS_GROUP, pal);
                group(ui, pal, |ui| {
                    for width in SKELETON {
                        let spec = plain("", None, None);
                        row_loading(ui, svgs, &spec, RowLoading::Value(width), pal);
                    }
                });
                footnote_of(ui, note, pal);
                None
            }
            InputPage::Groups { groups, footnote } => {
                let mut write = None;
                for g in groups {
                    group_title(ui, g.title, pal);
                    group(ui, pal, |ui| {
                        write = self.rows(ui, &g.rows, svgs).or(write.take());
                    });
                    if let Some(note) = g.note {
                        footnote_of(ui, note, pal);
                    }
                }
                footnote_of(ui, footnote, pal);
                write
            }
        }
    }

    fn rows(&self, ui: &mut Ui, rows: &[InputRow], svgs: &mut Svgs) -> Option<InputSetting> {
        let mut write = None;
        for r in rows {
            let asked = match r {
                InputRow::Kit(r) => draw_row(ui, (self.name, self.tone), r, svgs, self.pal),
                InputRow::Dpi(r) => self.dpi(ui, r, svgs),
                InputRow::Stages(r) => self.stages(ui, r, svgs),
                InputRow::Lights(zones) => self.lights(ui, zones, svgs),
                InputRow::Colour(r) => self.colour(ui, r, svgs),
                InputRow::Line { line, retry } => write_line(ui, line, retry.as_ref(), self.pal),
            };
            write = asked.or(write);
        }
        write
    }
}
