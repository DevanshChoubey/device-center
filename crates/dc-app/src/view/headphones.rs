//! The device page's text: the link banner, the "More" rows and the footnote. Only the hero's tone
//! touches a colour; every line of copy is tested without a window.
//!
//! Each line is worked out from the snapshot it is given. A reading that is `Unsupported` leaves
//! its part out, one in error says why (G8), and a row whose readings are all `Unsupported` is
//! not listed.

use dc_api::{AutoPowerOff, DeviceSnapshot, EqPreset};
use dc_core::{DeviceClass, Reading, WriteState};
use egui::Color32;

use super::device::{
    LinkView, Scope, busy_note, display_name, link_view, link_view_for, model_label,
};
use super::galaxy::tone_family;
use super::home::{is_live, recognised, tone};
use super::time::{Now, at_phrase, day_time};
use crate::route::SubPage;
use crate::theme::tokens::ToneFamily;

/// The tone of the link banner (`.banner.warn`, `.info`, `.err`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerTone {
    /// A warning (`.banner.warn`).
    Warn,
    /// A plain notice (`.banner.info`).
    Info,
    /// An error (`.banner.err`, G8).
    Err,
}

/// The banner under the hero: what the link is doing and what that means for the values below.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkBanner {
    /// Its tone.
    pub tone: BannerTone,
    /// The bold lead.
    pub bold: String,
    /// The rest of the text; empty when the lead says it all.
    pub rest: String,
    /// The button at the banner's right end, if it has one (P0-3).
    pub action: Option<BannerAction>,
}

/// What a banner's button does. dc-api has no connect call (gap G6), so the one action is the
/// hand-off to the system's Bluetooth settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerAction {
    /// Open the system's Bluetooth settings (design/mock/index.html:826 `btBtn`).
    OpenBluetoothSettings,
}

impl BannerAction {
    /// The button's label.
    pub fn label(self) -> &'static str {
        match self {
            BannerAction::OpenBluetoothSettings => "Open Bluetooth settings",
        }
    }
}

/// The banner of `snapshot`'s link, if it has one.
///
/// design/mock/index.html:627-630 (`linkBanner`), without the buttons (G6). The busy channel is
/// G8's `.banner.err`, shown only while the link view is Busy.
///
/// The times in its lines come from the readings `scope` draws (`drawn_since`).
pub fn link_banner(snapshot: &DeviceSnapshot, now: &Now, scope: Scope) -> Option<LinkBanner> {
    let name = display_name(snapshot);
    let banner = |tone, bold: String, rest: String| LinkBanner {
        tone,
        bold,
        rest,
        action: None,
    };
    let settings = |tone, bold: String, rest: String| LinkBanner {
        action: Some(BannerAction::OpenBluetoothSettings),
        ..banner(tone, bold, rest)
    };
    match link_view_for(snapshot, scope) {
        // design/mock/index.html:884 (commit 49b3c2b, UX review P0-3): the way forward is the
        // system's Bluetooth settings; no Connect button until dc-api has one (G6).
        LinkView::Lost { at } => Some(settings(
            BannerTone::Warn,
            format!("Connection lost {}.", at_phrase(at, now)),
            format!(
                "Values below are from then. Turn {name} on or bring them closer, then connect them in your Bluetooth settings."
            ),
        )),
        // design/mock/index.html:885: an attempt is running, so no button.
        LinkView::Reconnecting { values_from } => Some(banner(
            BannerTone::Warn,
            "Reconnecting…".to_owned(),
            format!(
                "Values below are from {}. Controls come back when {name} answers.",
                day_time(values_from, now)
            ),
        )),
        // design/mock/index.html:703: the link is up and nothing reconnects.
        LinkView::NotResponding { values_from } => Some(banner(
            BannerTone::Warn,
            "Not responding…".to_owned(),
            format!("Values below are from {}.", day_time(values_from, now)),
        )),
        // design/mock/index.html:885, G41: a connection attempt over values kept from an earlier
        // link is the mock's Reconnecting: the values below are old.
        LinkView::Connecting {
            earlier: Some(from),
        } => Some(banner(
            BannerTone::Warn,
            "Reconnecting…".to_owned(),
            format!(
                "Values below are from {}. Controls come back when {name} answers.",
                day_time(from, now)
            ),
        )),
        // design/mock/index.html:887; a device never seen has no values from "then" (G37).
        LinkView::NotConnected {
            last_seen: Some(at),
        } => Some(settings(
            BannerTone::Info,
            "Not connected.".to_owned(),
            format!(
                "Last seen {}. Values below are from then. Connect {name} in your Bluetooth settings; this page fills in when it answers.",
                day_time(at, now)
            ),
        )),
        LinkView::NotConnected { last_seen: None } => Some(settings(
            BannerTone::Info,
            "Not connected.".to_owned(),
            format!(
                "Connect {name} in your Bluetooth settings; this page fills in when it answers."
            ),
        )),
        // G8: another app holds the control channel; the `ReadError` message.
        LinkView::Busy => {
            busy_note(snapshot).map(|text| banner(BannerTone::Err, sentence(&text), String::new()))
        }
        LinkView::Live { .. }
        | LinkView::Snapshot { .. }
        | LinkView::Earlier { .. }
        | LinkView::NoValues
        | LinkView::Connecting { earlier: None } => None,
    }
}

/// `text` with its first letter in capitals, for a message that is drawn as a sentence of its own.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// One row of the "More" group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoreRow {
    /// The sub page it opens (and so its title).
    pub page: SubPage,
    /// The line under the title, if it has one.
    pub sub: Option<String>,
}

/// The rows of "More" (design/mock/index.html:640-644): Sound, Controls & Gestures, Battery and
/// About, without the Connection row (G4). A row whose readings are all `Unsupported` is
/// omitted.
pub fn more_rows(snapshot: &DeviceSnapshot) -> Vec<MoreRow> {
    let sound = [
        part(&snapshot.equalizer, |v| {
            format!("Equalizer: {}", eq_preset_label(v.preset))
        }),
        part(&snapshot.dsee, |on| format!("DSEE Extreme {}", on_off(*on))),
    ];
    let controls = [part(&snapshot.speak_to_chat, |on| {
        format!("Speak-to-Chat {}", on_off(*on))
    })];
    let battery = [part(&snapshot.auto_power_off, |a| {
        format!(
            "Auto power off: {}",
            if powers_off(*a) { "On" } else { "Off" }
        )
    })];
    let mut rows = Vec::new();
    for (page, parts, all_unsupported) in [
        (
            SubPage::Sound,
            &sound[..],
            unsupported(&snapshot.equalizer) && unsupported(&snapshot.dsee),
        ),
        (
            SubPage::Controls,
            &controls[..],
            unsupported(&snapshot.speak_to_chat) && unsupported(&snapshot.speak_to_chat_config),
        ),
        (
            SubPage::Battery,
            &battery[..],
            unsupported(&snapshot.auto_power_off),
        ),
    ] {
        if !all_unsupported {
            rows.push(MoreRow {
                page,
                sub: join(parts),
            });
        }
    }
    rows.push(MoreRow {
        page: SubPage::About,
        sub: Some(about_sub(snapshot)),
    });
    rows
}

/// Whether the model does not have the reading's feature.
fn unsupported<T>(reading: &Reading<T>) -> bool {
    matches!(reading, Reading::Unsupported { .. })
}

/// A reading's part of a sub line: its text when it has a value, why it has none when it is in
/// error (G8), nothing when the model does not have it.
fn part<T>(reading: &Reading<WriteState<T>>, text: impl Fn(&T) -> String) -> Option<String> {
    match reading {
        Reading::Value { value, .. } => Some(text(value.shown())),
        Reading::Unsupported { .. } => None,
        Reading::Error(error) => Some(error.to_string()),
    }
}

/// The parts of a sub line joined with the mock's " · "; `None` when there are none.
fn join(parts: &[Option<String>]) -> Option<String> {
    let texts: Vec<&str> = parts.iter().flatten().map(String::as_str).collect();
    (!texts.is_empty()).then(|| texts.join(" · "))
}

/// "on" or "off".
fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// Whether auto power off is on: it powers the device off after a time or when it is taken off.
fn powers_off(setting: AutoPowerOff) -> bool {
    match setting {
        AutoPowerOff::Off => false,
        AutoPowerOff::WhenTakenOff | AutoPowerOff::After(_) => true,
    }
}

/// "Firmware 2.5.0" (design/mock/index.html:644); the model when the firmware has no value, or
/// why it has none when it is in error.
fn about_sub(snapshot: &DeviceSnapshot) -> String {
    match &snapshot.firmware {
        Reading::Value { value, .. } => format!("Firmware {value}"),
        Reading::Unsupported { .. } => model_label(snapshot),
        Reading::Error(error) => format!("Firmware: {error}"),
    }
}

/// An equalizer preset's name as the mock writes it: Off, Bright, Excited, Mellow, and Custom
/// for the first custom slot (design/mock/index.html:449, :640; G3). The other presets the
/// XM4 has are named here too, so the Sound row names the one that is on.
pub fn eq_preset_label(preset: EqPreset) -> String {
    match preset {
        EqPreset::Off => "Off".to_owned(),
        EqPreset::Bright => "Bright".to_owned(),
        EqPreset::Excited => "Excited".to_owned(),
        EqPreset::Mellow => "Mellow".to_owned(),
        EqPreset::Relaxed => "Relaxed".to_owned(),
        EqPreset::Vocal => "Vocal".to_owned(),
        EqPreset::TrebleBoost => "Treble boost".to_owned(),
        EqPreset::BassBoost => "Bass boost".to_owned(),
        EqPreset::Speech => "Speech".to_owned(),
        EqPreset::Manual => "Manual".to_owned(),
        EqPreset::Custom1 => "Custom".to_owned(),
        EqPreset::Custom2 => "Custom 2".to_owned(),
        EqPreset::Unknown(code) => format!("Preset {code:#04x}"),
    }
}

/// The footnote under the device page (design/mock/index.html:648): what every setting shows,
/// and while the device is not live that changes are off. Only a headphones page has it in the
/// mock; another class has none (G37).
pub fn footnote(snapshot: &DeviceSnapshot) -> Option<String> {
    match snapshot.class {
        Some(DeviceClass::Headphones) => {
            let mut text = "Every setting shows what the headphones last confirmed.".to_owned();
            if !is_live(&link_view(snapshot)) {
                text.push_str(" Changes are off while not connected.");
            }
            Some(text)
        }
        Some(
            DeviceClass::Earbuds
            | DeviceClass::Watch
            | DeviceClass::Band
            | DeviceClass::Mic
            | DeviceClass::Ring
            | DeviceClass::Other,
        )
        | None => None,
    }
}

/// The hero's tone: the device's own (by its position among the listed devices, as on Home and in
/// the sidebar) while its values are live, the not-live grey otherwise
/// (design/mock/index.html:210, :216, :624). A device that is not listed has no position, so no
/// tone of its own: grey.
pub fn hero_tone(devices: &[DeviceSnapshot], snapshot: &DeviceSnapshot) -> Color32 {
    let live = is_live(&link_view(snapshot));
    match recognised(devices)
        .into_iter()
        .find(|(_, d)| d.id == snapshot.id)
    {
        Some((position, _)) => tone(tone_family(snapshot), position, live),
        None => tone(ToneFamily::Positional, 0, false),
    }
}

/// Whether the hero is drawn off: dim art and the not-live grey (design/mock/index.html:216).
pub fn hero_is_off(snapshot: &DeviceSnapshot) -> bool {
    !is_live(&link_view(snapshot))
}

#[cfg(test)]
mod tests {
    use dc_core::ReadError;

    use super::*;
    use crate::theme::tokens::{OFF_TONE, tone_for};
    use crate::view::fixtures::{at, commute_buds, now, studio_cans};

    fn lost(mut s: DeviceSnapshot) -> DeviceSnapshot {
        s.link = dc_core::LinkState::Lost {
            at: at("2026-11-25T14:29:00Z"),
        };
        s.make_stale(at("2026-11-25T14:29:00Z"));
        s
    }

    // derived-doc: design/mock/index.html:884-887, commit 49b3c2b (UX review P0-3); replaces
    // :627-630 of commit 2428585 and the Lost words of G37.
    #[test]
    fn the_link_banner_follows_the_mock() {
        assert_eq!(link_banner(&studio_cans(72), &now(), Scope::Device), None);
        let b = link_banner(&lost(studio_cans(72)), &now(), Scope::Device).unwrap();
        assert_eq!(b.tone, BannerTone::Warn);
        assert_eq!(b.bold, "Connection lost at 14:29.");
        assert_eq!(
            b.rest,
            "Values below are from then. Turn Studio Cans on or bring them closer, then connect them in your Bluetooth settings."
        );
        assert_eq!(b.action, Some(BannerAction::OpenBluetoothSettings));
        let mut s = studio_cans(72);
        s.link = dc_core::LinkState::NotConnected {
            last_seen: Some(at("2026-11-25T14:29:00Z")),
        };
        let b = link_banner(&s, &now(), Scope::Device).unwrap();
        assert_eq!(b.tone, BannerTone::Info);
        assert_eq!(b.bold, "Not connected.");
        assert_eq!(
            b.rest,
            "Last seen 14:29. Values below are from then. Connect Studio Cans in your Bluetooth settings; this page fills in when it answers."
        );
        assert_eq!(b.action, Some(BannerAction::OpenBluetoothSettings));
        s.link = dc_core::LinkState::NotConnected { last_seen: None };
        let b = link_banner(&s, &now(), Scope::Device).unwrap();
        assert_eq!(
            b.rest,
            "Connect Studio Cans in your Bluetooth settings; this page fills in when it answers."
        );
        assert_eq!(b.action, Some(BannerAction::OpenBluetoothSettings));
    }

    // derived-doc: design/mock/index.html:703 (the `silent` banner, this commit; owner approval
    // 2026-12-01 in design/mock/NOTES.md): a silent device's banner says "Not responding…".
    #[test]
    fn a_silent_device_draws_the_not_responding_banner() {
        let mut s = studio_cans(72);
        s.silence = dc_api::Silence::Silent {
            last_frame: at("2026-11-25T14:29:00Z"),
        };
        let b = link_banner(&crate::core::drawn(&s), &now(), Scope::Device).unwrap();
        assert_eq!(b.tone, BannerTone::Warn);
        assert_eq!(b.bold, "Not responding…");
        assert_eq!(b.rest, "Values below are from 14:29.");
        assert_eq!(b.action, None, "the link is up: nothing to open");
    }

    // derived-doc: design/mock/index.html:629, commit 2428585 (the Reconnecting banner); G41: a
    // connection attempt over values kept from an earlier link says the same, with their time.
    #[test]
    fn connecting_over_old_values_draws_the_reconnecting_banner() {
        let mut s = lost(studio_cans(72));
        s.link = dc_core::LinkState::Connecting;
        let b = link_banner(&s, &now(), Scope::Device).unwrap();
        assert_eq!(b.tone, BannerTone::Warn);
        assert_eq!(b.bold, "Reconnecting…");
        // derived-doc: design/mock/index.html:885, commit 49b3c2b.
        assert_eq!(
            b.rest,
            "Values below are from 14:29. Controls come back when Studio Cans answers."
        );
        assert_eq!(b.action, None, "an attempt is running: no button");
        // Nothing kept, nothing to date.
        let mut empty = DeviceSnapshot::not_connected(s.id, None, None, None);
        empty.link = dc_core::LinkState::Connecting;
        assert_eq!(link_banner(&empty, &now(), Scope::Device), None);
    }

    #[test]
    fn the_busy_channel_is_a_banner_only_when_the_link_view_is_busy() {
        // One reading blocked, the others readable: not a busy link, no banner.
        let mut s = studio_cans(72);
        s.listening = Reading::Error(ReadError::ControlChannelBusy);
        assert!(!matches!(link_view(&s), LinkView::Busy));
        assert_eq!(link_banner(&s, &now(), Scope::Device), None);
        // Every reading blocked: the link view is Busy, and the banner says why, as a sentence.
        s.battery = Vec::new();
        assert!(matches!(link_view(&s), LinkView::Busy));
        let banner = link_banner(&s, &now(), Scope::Device).expect("a busy link has a banner");
        assert_eq!(banner.tone, BannerTone::Err);
        assert_eq!(
            banner.bold,
            "Another app is using the device's control channel"
        );
        assert_eq!(banner.rest, "");
    }

    // derived-doc: design/mock/index.html:640-644, commit 2428585 (the rows without Connection, G4).
    #[test]
    fn more_lists_the_mocks_rows_from_the_snapshot() {
        let rows = more_rows(&studio_cans(72));
        let pages: Vec<SubPage> = rows.iter().map(|r| r.page).collect();
        assert_eq!(
            pages,
            [
                SubPage::Sound,
                SubPage::Controls,
                SubPage::Battery,
                SubPage::About
            ]
        );
    }

    #[test]
    fn a_row_with_only_unsupported_readings_is_left_out() {
        let mut s = commute_buds();
        let no = || "not on this model".to_owned();
        s.equalizer = Reading::Unsupported { reason: no() };
        s.dsee = Reading::Unsupported { reason: no() };
        s.speak_to_chat = Reading::Unsupported { reason: no() };
        s.speak_to_chat_config = Reading::Unsupported { reason: no() };
        s.auto_power_off = Reading::Unsupported { reason: no() };
        let pages: Vec<SubPage> = more_rows(&s).iter().map(|r| r.page).collect();
        assert_eq!(pages, [SubPage::About]);
    }

    #[test]
    fn preset_labels_name_every_preset_and_keep_unknown_codes() {
        assert_eq!(eq_preset_label(EqPreset::Custom1), "Custom");
        assert_eq!(eq_preset_label(EqPreset::Custom2), "Custom 2");
        assert_eq!(eq_preset_label(EqPreset::Unknown(0x7f)), "Preset 0x7f");
    }

    #[test]
    fn the_footnote_is_the_headphones_one_and_says_when_changes_are_off() {
        let live = footnote(&studio_cans(72)).unwrap();
        assert_eq!(
            live,
            "Every setting shows what the headphones last confirmed."
        );
        let off = footnote(&lost(studio_cans(72))).unwrap();
        assert!(off.ends_with(" Changes are off while not connected."));
        assert_eq!(footnote(&commute_buds()), None);
    }

    #[test]
    fn the_hero_is_grey_when_not_live_and_has_its_own_tone_when_live() {
        let live = studio_cans(72);
        let devices = [live.clone()];
        assert_eq!(hero_tone(&devices, &live), tone_for(0));
        assert!(!hero_is_off(&live));
        let gone = lost(live);
        assert_eq!(hero_tone(std::slice::from_ref(&gone), &gone), OFF_TONE);
        assert!(hero_is_off(&gone));
    }
}
