//! The page of a mouse or keyboard on USB (design/mock/inputs.js): the hero, the banner when it cannot be
//! read, and its settings. It is no Bluetooth device, so there is no Disconnect, Forget or About.
//!
//! What only the page itself keeps (the light that is open, a list of stages or a colour that is not sent
//! yet) is in egui's memory, by device; the device is asked about none of it.

mod depth;
mod dpi;
mod keys;
mod light;
mod older;

use dc_api::input_devices::{Colour, InputSetting};
use dc_core::DeviceId;
use egui::{Color32, Id, Ui};

use super::headphones::footnote_of;
use super::hero::{Hero, hero_card};
use super::kit::draw_row;
use super::sony_touch::{note_line, pick_specs, write_line};
use super::{Intent, columns};
use crate::core::AppCore;
use crate::paint::svg::{Icon, Svgs};
use crate::route::{InputSub, Route};
use crate::theme::tokens::Palette;
use crate::view::headset::Banner;
use crate::view::home::recognised;
use crate::view::input::{self, Battery, InputGroup, InputPage, InputRow, KeysRead, Opened, Shown};
use crate::view::kit::{Choice, Opt};
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};
use crate::widgets::chips::ChipSpec;
use crate::widgets::group::{group, group_title};
use crate::widgets::row::{RowLoading, RowSpec, row, row_loading};

/// The widths of the skeleton's values while it is not known which settings there are.
const SKELETON: [f32; 5] = [70.0, 110.0, 60.0, 130.0, 90.0];

/// What the drawing of a row needs.
struct Page<'a> {
    device: DeviceId,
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
    let draw = page_of(core, device, &name, pal);
    let tone = draw.tone;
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
    columns::begin(ui, columns::Sheet::Device);
    let mut above = columns::top(ui);
    hero_card(&mut above, &hero, svgs, pal);
    if let Some(note) = input::banner(device, &now) {
        notice(&mut above, &note, svgs, pal);
    }
    drop(above);
    let keys_read = if hub.reads_keys(id) {
        KeysRead::Reading
    } else {
        KeysRead::Ended(hub.keys_read_ended(id))
    };
    let read = (hub.read_ended(id), keys_read);
    let page = input::page(device, read, hub.ask(id), &now);
    let mut go = None;
    let write = ui
        .push_id(("input", id), |ui| draw.settings(ui, &page, &mut go, svgs))
        .inner;
    let asked = go
        .map(|page| Intent::Go(Route::Input(id, page)))
        .or(write.map(|setting| Intent::WriteInput(id, setting)));
    super::check::check_group(&mut columns::stay(ui), id, svgs, pal).or(asked)
}

/// The tone of the device, by its place in the sidebar, and what else the drawing of its pages needs.
fn page_of<'a>(core: &AppCore, device: &Shown, name: &'a str, pal: &'a Palette) -> Page<'a> {
    let id = device.peripheral.id;
    let place = core
        .input_devices
        .each()
        .iter()
        .position(|s| s.peripheral.id == id)
        .unwrap_or(0)
        .saturating_add(recognised(core.devices()).len())
        .saturating_add(core.headsets.list().len());
    Page {
        device: id,
        id: Id::new(("dc-input", id)),
        name,
        tone: input::tone_at(device, place),
        pal,
    }
}

/// What is open on the pages about keys.
fn opened(ui: &Ui, page: &Page<'_>) -> Opened {
    ui.data(|d| Opened {
        key: d.get_temp(page.id.with("key")),
        layer: d.get_temp(page.id.with("layer")),
    })
}

/// Draws the page of what each key or button does. Returns what a click asks for.
pub fn keys(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let (id, hub) = (device.peripheral.id, &core.input_devices);
    let name = input::name(device);
    let draw = page_of(core, device, &name, pal);
    let read = hub.keys_read_ended(id);
    let page = input::keys_page(device, read, hub.ask_keys(id), opened(ui, &draw), &now);
    begin_drawing(ui, &page);
    if let Some(note) = input::keys_banner(device, &now) {
        notice(&mut columns::top(ui), &note, svgs, pal);
    }
    draw.keys(ui, &page, svgs)
}

/// Draws the page of how deep each key must go. Returns what a click asks for.
pub fn depth(
    ui: &mut Ui,
    core: &AppCore,
    device: &Shown,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let name = input::name(device);
    let draw = page_of(core, device, &name, pal);
    let (id, hub) = (device.peripheral.id, &core.input_devices);
    let read = hub.keys_read_ended(id);
    let page = input::depth_page(device, read, hub.ask_keys(id), opened(ui, &draw), &now);
    begin_drawing(ui, &page);
    if let Some(note) = input::keys_banner(device, &now) {
        notice(&mut columns::top(ui), &note, svgs, pal);
    }
    draw.depth(ui, &page, svgs)
}

/// A page that is only a line of text keeps the width of one column.
fn begin_drawing<T>(ui: &Ui, page: &input::KeysPage<T>) {
    match page {
        input::KeysPage::Loading { .. } | input::KeysPage::Shown(_) => {
            columns::begin(ui, columns::Sheet::Drawing);
        }
        input::KeysPage::Nothing | input::KeysPage::Notice(_) => {}
    }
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

/// A group whose rows are not known yet.
fn skeleton(ui: &mut Ui, title: &str, note: &str, svgs: &mut Svgs, pal: &Palette) {
    let ui = &mut *columns::at(ui, title);
    group_title(ui, title, pal);
    group(ui, pal, |ui| {
        for width in SKELETON {
            let spec = plain("", None, None);
            row_loading(ui, svgs, &spec, RowLoading::Value(width), pal);
        }
    });
    footnote_of(ui, note, pal);
}

fn chip_of(o: &Opt<InputSetting>, dot: Option<Color32>, enabled: bool) -> ChipSpec<'_> {
    ChipSpec {
        label: &o.label,
        on: o.on,
        pending: o.pending,
        enabled,
        dot,
    }
}

impl Page<'_> {
    /// `go` is the page a row leads to, once it is clicked.
    fn settings(
        &self,
        ui: &mut Ui,
        page: &InputPage,
        go: &mut Option<InputSub>,
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        #[cfg(feature = "test-seams")]
        crate::testing::clear_drawn_switches(ui.ctx());
        let pal = self.pal;
        match page {
            InputPage::Nothing => None,
            InputPage::Notice(note) => {
                notice(&mut columns::top(ui), note, svgs, pal);
                None
            }
            InputPage::Loading { title, note } => {
                skeleton(ui, title, note, svgs, pal);
                None
            }
            InputPage::Profile { group, rest } => {
                let write = self.group(ui, group, go, svgs);
                self.settings(ui, rest, go, svgs).or(write)
            }
            InputPage::Groups { groups, footnote } => {
                let mut write = None;
                for g in groups {
                    write = self.group(ui, g, go, svgs).or(write);
                }
                footnote_of(&mut columns::stay(ui), footnote, pal);
                write
            }
        }
    }

    fn group(
        &self,
        ui: &mut Ui,
        g: &InputGroup,
        go: &mut Option<InputSub>,
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        let ui = &mut *columns::at(ui, g.title);
        let mut write = None;
        group_title(ui, g.title, self.pal);
        group(ui, self.pal, |ui| write = self.rows(ui, &g.rows, go, svgs));
        if let Some(note) = g.note {
            footnote_of(ui, note, self.pal);
        }
        write
    }

    /// The profiles of a mouse: one chip each, with the colour of its light.
    fn profiles(
        &self,
        ui: &mut Ui,
        c: &Choice<InputSetting>,
        lights: &[Option<Colour>],
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        row(ui, svgs, &plain(&c.title, c.sub.as_deref(), None), self.pal);
        let dots = lights
            .iter()
            .map(|l| l.map(|c| Color32::from_rgb(c.r, c.g, c.b)));
        let specs: Vec<ChipSpec<'_>> = c
            .options
            .iter()
            .zip(dots)
            .map(|(o, dot)| chip_of(o, dot, c.enabled))
            .collect();
        let name = |o: &Opt<InputSetting>| format!("{}: {}", c.title, o.label);
        let names: Vec<String> = c.options.iter().map(name).collect();
        let write = pick_specs(ui, &specs, &names, self.tone, self.pal).and_then(|i| c.write(i));
        for note in &c.notes {
            note_line(ui, note, self.pal);
        }
        write_line(ui, &c.line, c.retry.as_ref(), self.pal).or(write)
    }

    fn rows(
        &self,
        ui: &mut Ui,
        rows: &[InputRow],
        go: &mut Option<InputSub>,
        svgs: &mut Svgs,
    ) -> Option<InputSetting> {
        let mut write = None;
        for r in rows {
            let asked = match r {
                InputRow::Kit(r) => draw_row(ui, (self.name, self.tone), r, svgs, self.pal),
                InputRow::Profiles(c, lights) => self.profiles(ui, c, lights, svgs),
                InputRow::Dpi(r) => self.dpi(ui, r, svgs),
                InputRow::Stages(r) => self.stages(ui, r, svgs),
                InputRow::Lights(zones) => self.lights(ui, zones, svgs),
                InputRow::Colour(r) => self.colour(ui, r, svgs),
                InputRow::Open { title, sub, page } => {
                    let icon = match page {
                        InputSub::Keys => Icon::Hand,
                        InputSub::Depth => Icon::Depth,
                    };
                    let spec = RowSpec {
                        icon: Some((icon, self.tone)),
                        chevron: true,
                        ..plain(title, Some(sub), None)
                    };
                    if row(ui, svgs, &spec, self.pal).clicked() {
                        *go = Some(*page);
                    }
                    None
                }
                InputRow::Line { line, retry } => write_line(ui, line, retry.as_ref(), self.pal),
            };
            write = asked.or(write);
        }
        write
    }
}
