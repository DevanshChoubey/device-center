//! What of a device page is a skeleton, for a Sony device page and for the parts every page
//! shares: the batteries, the listening mode strip and the "More" rows. Pure functions of the
//! snapshot the screen draws and [`Now`]; the rule is [`super::skeleton::part_in_flight`].
//!
//! Copy and placement follow design/mock/index.html `pageHeadphones` (:772-781, commit c447411).

use dc_api::DeviceSnapshot;
use dc_core::{LinkState, Reading};

use super::device::{LinkView, link_view};
use super::headphones::{BannerTone, LinkBanner};
use super::skeleton::{part_in_flight, reading_in_flight};
use super::time::Now;
use crate::route::SubPage;

/// Whether each battery part of the model is still being read, in the model's order (the order
/// of [`super::device::batteries`]).
pub fn battery_loading(snapshot: &DeviceSnapshot, now: &Now) -> Vec<bool> {
    snapshot
        .parts
        .iter()
        .map(|part| {
            let reading = snapshot
                .battery
                .iter()
                .find(|r| r.part == *part)
                .map(|r| &r.reading);
            part_in_flight(snapshot, reading, now)
        })
        .collect()
}

/// Whether the device's batteries are all still being read, so a row that summarises it (the
/// sidebar's, the Home card) draws blocks for its charge: the mock's `reading(d)`
/// (design/mock/index.html:905, :915, :717, commit c447411).
pub fn first_read(snapshot: &DeviceSnapshot, now: &Now) -> bool {
    // A Galaxy that is not being read (another app holds the channel, or it was never connected)
    // shows its own note, never a shimmer (rule A1).
    if super::galaxy::status(snapshot)
        .is_some_and(|st| st != super::galaxy::GalaxyStatus::Connecting)
    {
        return false;
    }
    let flags = battery_loading(snapshot, now);
    !flags.is_empty() && flags.iter().all(|f| *f)
}

/// Whether the listening mode strip and its status line are a skeleton.
pub fn listening_loading(snapshot: &DeviceSnapshot, now: &Now) -> bool {
    reading_in_flight(snapshot, &snapshot.listening, now)
}

/// Whether every reading of a "More" row that the model has is still being read, so its line is
/// a skeleton. A row with a value among them keeps its words (nothing is half a skeleton).
fn all_loading(flags: &[Option<bool>]) -> bool {
    let present: Vec<bool> = flags.iter().flatten().copied().collect();
    !present.is_empty() && present.iter().all(|f| *f)
}

/// `Some(in flight)` for a reading the model has, `None` for one it does not (`Unsupported`).
fn flag<T>(snapshot: &DeviceSnapshot, reading: &Reading<T>, now: &Now) -> Option<bool> {
    match reading {
        Reading::Unsupported { .. } => None,
        Reading::Value { .. } | Reading::Error(_) => {
            Some(reading_in_flight(snapshot, reading, now))
        }
    }
}

/// Whether the line of the "More" row for `page` is a skeleton (mock `skRow`, :667). Only a
/// Sony device's rows: the Galaxy device page has its own rows.
pub fn more_row_loading(snapshot: &DeviceSnapshot, page: SubPage, now: &Now) -> bool {
    match page {
        SubPage::Sound => all_loading(&[
            flag(snapshot, &snapshot.equalizer, now),
            flag(snapshot, &snapshot.dsee, now),
        ]),
        SubPage::Controls => all_loading(&[flag(snapshot, &snapshot.speak_to_chat, now)]),
        SubPage::Battery => all_loading(&[flag(snapshot, &snapshot.auto_power_off, now)]),
        SubPage::About => reading_in_flight(snapshot, &snapshot.firmware, now),
        SubPage::GalaxyNoise
        | SubPage::GalaxySound
        | SubPage::GalaxyAmbient
        | SubPage::GalaxyControls
        | SubPage::GalaxyEar
        | SubPage::Microphone
        | SubPage::SoundCorrection
        | SubPage::SoundPresets
        | SubPage::Connection
        // `stSub` says "Reading…" in words (`view::sony_touch::row_sub`).
        | SubPage::SonyTouch
        // Its line names the model's gestures, which need no read (`view::oppo::touch::row_sub`).
        | SubPage::OppoTouch
        | SubPage::TryIt => false,
    }
}

/// The width of the subtitle skeleton of a "More" row (mock :779-781).
pub fn more_row_width(page: SubPage) -> f32 {
    match page {
        SubPage::Sound | SubPage::GalaxyAmbient => 200.0,
        SubPage::Controls | SubPage::GalaxyControls => 230.0,
        SubPage::Battery => 120.0,
        SubPage::About => 110.0,
        SubPage::GalaxyNoise | SubPage::GalaxyEar => 210.0,
        SubPage::GalaxySound => 190.0,
        SubPage::Microphone
        | SubPage::SoundCorrection
        | SubPage::SoundPresets
        | SubPage::Connection
        | SubPage::SonyTouch
        | SubPage::OppoTouch
        | SubPage::TryIt => 100.0,
    }
}

/// Whether the device is a first read in flight over a link that is coming up with no value kept
/// from an earlier link: the mock's Connecting page (`d.gs === "connecting"`).
pub fn connecting_first_read(snapshot: &DeviceSnapshot) -> bool {
    matches!(link_view(snapshot), LinkView::Connecting { earlier: None })
        && matches!(snapshot.link, LinkState::Connecting)
}

/// The banner of a Sony device's Connecting page (mock :760): "Connecting…" and what comes next.
/// `None` in every other state.
pub fn connecting_banner(snapshot: &DeviceSnapshot) -> Option<LinkBanner> {
    connecting_first_read(snapshot).then(|| LinkBanner {
        tone: BannerTone::Info,
        bold: "Connecting\u{2026}".to_owned(),
        rest: "Battery and settings appear when the headphones answer.".to_owned(),
        actions: Vec::new(),
        retry_without_settings: false,
    })
}

/// The footnote of a Sony device's Connecting page (mock :781).
pub const CONNECTING_FOOTNOTE: &str = "Changes are off until the headphones answer.";
