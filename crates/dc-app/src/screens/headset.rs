//! The page of a headset with a USB dongle (design/mock/brands/headsets.js, gap G152): the hero, the
//! banner when it cannot be read, and its settings. It is no Bluetooth device, so there is no
//! Disconnect, Forget or About.

use dc_api::headsets::HeadsetSnapshot;
use egui::Ui;

use super::Intent;
use super::hero::{Hero, hero_card};
use super::kit::draw_page;
use crate::core::AppCore;
use crate::paint::svg::{Art, Svgs};
use crate::screens::columns;
use crate::theme::tokens::Palette;
use crate::view::headset::{self, MODEL_LINE};
use crate::view::home::recognised;
use crate::view::time::Now;
use crate::widgets::banner::{BannerKind, banner};

/// Draws the page into the page's column. Returns the change a click asks for.
pub fn show(
    ui: &mut Ui,
    core: &AppCore,
    headset: &HeadsetSnapshot,
    svgs: &mut Svgs,
    pal: &Palette,
) -> Option<Intent> {
    let (at, tz) = core.now();
    let now = Now { at, tz };
    let id = headset.peripheral.id;
    let name = headset::name(headset);
    // Its place in the sidebar, which gives it its tone.
    let place = core
        .headsets
        .list()
        .iter()
        .position(|s| s.peripheral.id == id)
        .unwrap_or(0)
        .saturating_add(recognised(core.devices()).len());
    let tone = headset::tone_at(headset, place);
    let hero = Hero {
        name: &name,
        model: MODEL_LINE,
        fresh: &headset::fresh(headset, &now, false),
        batteries: &[headset::battery(headset)],
        battery_line: None,
        loading: &[],
        art: Art::Headphones,
        tone,
        off: !headset::is_live(headset),
    };
    columns::begin(ui, columns::Sheet::Device);
    let mut above = columns::top(ui);
    hero_card(&mut above, &hero, svgs, pal);
    if let Some(note) = headset::banner(headset, &now) {
        let kind = if note.warn {
            BannerKind::Warn
        } else {
            BannerKind::Info
        };
        banner(&mut above, kind, &note.title, &note.text, svgs, pal);
    }
    drop(above);
    let page = headset::page(headset, core.headsets.ask(id), &now);
    draw_page(ui, id, (name, tone), &page, svgs, pal)
        .map(|setting| Intent::WriteHeadset(id, setting))
}
