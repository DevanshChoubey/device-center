//! The page of a headset with a USB dongle (design/mock/brands/headsets.js, gap G152): the hero, the
//! banner when it cannot be read, and its settings. It is no Bluetooth device, so there is no
//! Disconnect, Forget or About.

mod bands;
pub(super) mod trial;
pub(super) mod virtuoso;

use dc_api::headsets::{HeadsetSnapshot, HeadsetTrial};
use egui::{Color32, Id, Ui};

use super::Intent;
use super::headphones::footnote_of;
use super::hero::{Hero, hero_card};
use super::input::unread::Sends;
use super::kit::draw_page;
use crate::core::AppCore;
use crate::headsets::SendIntent;
use crate::paint::svg::Svgs;
use crate::theme::tokens::Palette;
use crate::view::headset::{self, KEEP_SUB, KEEP_TITLE};
use crate::view::home::recognised;
use crate::view::kit::Page;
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
    let (name, tone) = hero(ui, core, headset, &now, svgs, pal);
    let put_right = trial::banner(ui, core, Some(headset), svgs, pal);
    if let Some(note) = headset::banner(headset, &now) {
        let kind = if note.warn {
            BannerKind::Warn
        } else {
            BannerKind::Info
        };
        banner(ui, kind, &note.title, &note.text, svgs, pal);
    }
    if let Some(xt) = core.headsets.virtuoso.state(id) {
        return virtuoso::show(
            ui,
            &core.headsets,
            (name, tone),
            (headset, xt),
            &now,
            svgs,
            pal,
        );
    }
    let state = core.headsets.send_state(id);
    let mut write = None;
    if let Some(page) = headset::unread_page(headset, state, &now) {
        if page.beside {
            let says = headset::page(headset, core.headsets.ask(id), &now);
            write = draw_page(ui, id, (name.clone(), tone), &says, svgs, pal);
        }
        let draw = Sends {
            id: Id::new(("headset", id)),
            tone,
            pal,
        };
        let sent = draw.rows(ui, &page, svgs).map(SendIntent::Send);
        if let Some(dial) = headset::dial(headset, core.headsets.ask(id)) {
            draw_page(ui, id, (name, tone), &dial, svgs, pal);
        }
        let bands = headset::sent_bands(headset, state, &now)
            .and_then(|bands| draw.bands(ui, &bands, svgs))
            .map(SendIntent::Send);
        let keeps = headset::keep_row(headset, state, &now)
            .is_some_and(|(can, line)| draw.keep(ui, KEEP_TITLE, KEEP_SUB, (can, &line), svgs));
        footnote_of(ui, &page.footnote, pal);
        let sent = sent.or(bands).or(keeps.then_some(SendIntent::AskKeep));
        let write = write.map(|setting| Intent::WriteHeadset(id, setting));
        let sent = sent.map(|step| Intent::SendHeadset(id, step));
        return write.or(sent).or(put_right);
    }
    let mut page = headset::page(headset, core.headsets.ask(id), &now);
    // What can be tried stands above the last line.
    let last = if let Page::Groups { footnote, .. } = &mut page
        && headset.trial != HeadsetTrial::No
    {
        footnote.take()
    } else {
        None
    };
    let write = draw_page(ui, id, (name, tone), &page, svgs, pal);
    let tries = trial::on_page(ui, core, headset, svgs, pal);
    if let Some(last) = &last {
        footnote_of(ui, last, pal);
    }
    write
        .map(|setting| Intent::WriteHeadset(id, setting))
        .or(tries)
        .or(put_right)
}

fn hero(
    ui: &mut Ui,
    core: &AppCore,
    headset: &HeadsetSnapshot,
    now: &Now,
    svgs: &mut Svgs,
    pal: &Palette,
) -> (String, Color32) {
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
        model: headset::model_line(headset),
        fresh: &headset::fresh(headset, now, false),
        batteries: &headset::batteries(headset),
        battery_line: None,
        loading: &[],
        art: headset::art(headset),
        tone,
        off: !headset::is_live(headset),
    };
    hero_card(ui, &hero, svgs, pal);
    (name, tone)
}
