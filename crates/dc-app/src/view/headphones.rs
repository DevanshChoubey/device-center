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
    LinkView, Scope, busy_note, display_name, link_view, link_view_for, model_label, refused,
};
use super::galaxy::tone_family;
use super::home::{device_standing, is_live, recognised, standing, tone};
use super::time::{Now, at_phrase, day_time};
use crate::link_requests::LinkRequest;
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
    /// The buttons at the banner's right end, in order (`.f-acts`, design/mock/index.html
    /// `fBanner`); at most two.
    pub actions: Vec<BannerAction>,
    /// Connect was refused because Bluetooth is off or missing: with no settings panel to open
    /// (G56), "Try again" stands in for "Open Bluetooth settings", so the banner is never a dead
    /// end (gap G111).
    pub retry_without_settings: bool,
}

impl LinkBanner {
    /// The buttons to draw: "Open Bluetooth settings" only when this system has a panel to open
    /// (`settings`, G56), and "Try again" in its place where [`LinkBanner::retry_without_settings`]
    /// says so.
    pub fn shown_actions(&self, settings: bool) -> Vec<BannerAction> {
        if settings {
            return self.actions.clone();
        }
        let kept: Vec<BannerAction> = self
            .actions
            .iter()
            .copied()
            .filter(|a| match a {
                BannerAction::OpenBluetoothSettings => false,
                BannerAction::Connect
                | BannerAction::TryConnect
                | BannerAction::TryDisconnect
                | BannerAction::StopSound => true,
            })
            .collect();
        if kept.is_empty() && self.retry_without_settings {
            return vec![BannerAction::TryConnect];
        }
        kept
    }
}

/// What a banner's button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerAction {
    /// Connect the device (design/mock/index.html `cBtn`).
    Connect,
    /// Connect again after a connect that failed (`cBtn` of `connect-failed`).
    TryConnect,
    /// Disconnect again after a disconnect that failed (`disconnect-failed`).
    TryDisconnect,
    /// Open the system's Bluetooth settings (`btBtn`).
    OpenBluetoothSettings,
    /// Stop the sound of find my earbuds (`gxStop`, G129).
    StopSound,
}

impl BannerAction {
    /// The button's label.
    pub fn label(self) -> &'static str {
        match self {
            BannerAction::Connect => "Connect",
            BannerAction::TryConnect | BannerAction::TryDisconnect => "Try again",
            BannerAction::OpenBluetoothSettings => "Open Bluetooth settings",
            BannerAction::StopSound => "Stop",
        }
    }

    /// Whether the button is `.btn.primary` (a Connect and a Stop are; the others are plain).
    pub fn primary(self) -> bool {
        match self {
            BannerAction::Connect | BannerAction::TryConnect | BannerAction::StopSound => true,
            BannerAction::TryDisconnect | BannerAction::OpenBluetoothSettings => false,
        }
    }
}

/// The banner of `snapshot`'s link, if it has one, with `request` (the device's connect or
/// disconnect asked for here, if any).
///
/// design/mock/index.html `fBanner` and `linkBanner` (New features, approved 2026-12-05): a
/// request that still applies to the link speaks first; otherwise the link does, with Connect
/// as the way forward. The busy channel is G8's `.banner.err`, shown only while the link view is
/// Busy.
///
/// The times in its lines come from the readings `scope` draws (`drawn_since`).
pub fn link_banner(
    snapshot: &DeviceSnapshot,
    now: &Now,
    scope: Scope,
    request: Option<LinkRequest>,
) -> Option<LinkBanner> {
    let link = link_view_for(snapshot, scope);
    request
        .and_then(|r| request_banner(snapshot, &link, now, r))
        .or_else(|| plain_banner(snapshot, &link, now))
}

/// The Disconnect row above "Forget This Device…" (design/mock/index.html `discRow`, New
/// features, approved 2026-12-05): drawn only while the device's link is up, so a lost or
/// connecting device never offers it.
pub fn offers_disconnect(snapshot: &DeviceSnapshot) -> bool {
    device_standing(snapshot).is_up()
}

/// The Disconnect row's title.
pub const DISCONNECT_TITLE: &str = "Disconnect";
/// The Disconnect row's line under the title.
pub const DISCONNECT_SUB: &str = "Stops using it on this computer. It stays paired.";
/// What the Disconnect row says while a disconnect waits for the OS.
pub const DISCONNECTING: &str = "Disconnecting\u{2026}";

/// The banner of the connect or disconnect `request` alone, while it still applies to the link
/// (design/mock/index.html `fBanner`'s `switch`); `None` when it does not.
pub fn request_link_banner(
    snapshot: &DeviceSnapshot,
    now: &Now,
    scope: Scope,
    request: LinkRequest,
) -> Option<LinkBanner> {
    request_banner(snapshot, &link_view_for(snapshot, scope), now, request)
}

fn make(tone: BannerTone, bold: &str, rest: String, actions: &[BannerAction]) -> LinkBanner {
    LinkBanner {
        tone,
        bold: bold.to_owned(),
        rest,
        actions: actions.to_vec(),
        retry_without_settings: false,
    }
}

/// The banner of a connect or disconnect the system refused for good (gap G119, copy approved by the
/// coordinator 2026-12-06 in design/mock/NOTES.md): the device is not an audio device (Windows), or Bluetooth is
/// not allowed. `up` picks the disconnect's words.
fn refused_banner(name: &str, up: bool, request: LinkRequest) -> LinkBanner {
    use BannerAction::{OpenBluetoothSettings, TryConnect, TryDisconnect};
    let audio = match request {
        LinkRequest::AudioOnly => true,
        LinkRequest::NotAllowed
        | LinkRequest::Connecting
        | LinkRequest::Disconnecting
        | LinkRequest::ConnectFailed
        | LinkRequest::BluetoothOff
        | LinkRequest::NoAdapter
        | LinkRequest::ServiceGone
        | LinkRequest::NotOnSystem
        | LinkRequest::DisconnectFailed
        | LinkRequest::Disconnected => false,
    };
    match (audio, up) {
        (true, true) => make(
            BannerTone::Info,
            &format!("{name} is still connected."),
            "Windows lets apps disconnect only Bluetooth audio devices. Disconnect it in your Bluetooth settings.".to_owned(),
            &[OpenBluetoothSettings],
        ),
        (true, false) => make(
            BannerTone::Info,
            "Not connected.",
            format!(
                "Windows lets apps connect only Bluetooth audio devices. Connect {name} in your Bluetooth settings."
            ),
            &[OpenBluetoothSettings],
        ),
        (false, true) => make(
            BannerTone::Err,
            NOT_ALLOWED,
            format!("{ALLOW_IT} {name} is still connected."),
            &[TryDisconnect],
        ),
        (false, false) => make(BannerTone::Err, NOT_ALLOWED, ALLOW_IT.to_owned(), &[TryConnect]),
    }
}

/// [`dc_api::SERVICE_GONE`] as its first sentence and the rest.
pub fn service_gone() -> (&'static str, &'static str) {
    let all = dc_api::SERVICE_GONE;
    all.split_once(". ")
        .map_or((all, ""), |(first, rest)| (&all[..=first.len()], rest))
}

/// The bold words when the system's privacy settings refuse Bluetooth (gap G119).
const NOT_ALLOWED: &str = "Device Center is not allowed to use Bluetooth.";
/// What follows them.
const ALLOW_IT: &str = "Allow it in the system's privacy settings, then try again.";

/// The banner of a request that still applies: a connect's while the link is down, a
/// disconnect's while it is up (design/mock/index.html `fBanner`).
fn request_banner(
    snapshot: &DeviceSnapshot,
    link: &LinkView,
    now: &Now,
    request: LinkRequest,
) -> Option<LinkBanner> {
    use BannerAction::{OpenBluetoothSettings, TryConnect, TryDisconnect};
    let name = display_name(snapshot);
    let up = standing(link).is_up();
    match request {
        LinkRequest::Connecting => waiting_banner(&name, link, now),
        LinkRequest::ConnectFailed if !up => Some(make(
            BannerTone::Err,
            &format!("Could not connect to {name}."),
            "It may be switched off, out of range or busy with another device. Device Center cannot tell which.".to_owned(),
            &[TryConnect, OpenBluetoothSettings],
        )),
        LinkRequest::BluetoothOff if !up => Some(LinkBanner {
            retry_without_settings: true,
            ..make(
                BannerTone::Err,
                "Bluetooth is off.",
                "Nothing was connected. Turn Bluetooth on, then connect.".to_owned(),
                &[OpenBluetoothSettings],
            )
        }),
        // Gap G111: the mock has no state for a computer without an adapter.
        LinkRequest::NoAdapter if !up => Some(LinkBanner {
            retry_without_settings: true,
            ..make(
                BannerTone::Err,
                "No Bluetooth adapter found.",
                "Nothing was connected. Device Center needs a Bluetooth adapter to connect devices.".to_owned(),
                &[OpenBluetoothSettings],
            )
        }),
        // Nothing here starts it. The banner goes when it runs again.
        LinkRequest::ServiceGone if !up => {
            let (bold, rest) = service_gone();
            Some(make(BannerTone::Err, bold, rest.to_owned(), &[]))
        }
        LinkRequest::NotOnSystem if !up => Some(make(
            BannerTone::Info,
            "Not connected.",
            format!(
                "Device Center cannot connect devices on this system. Connect {name} in your Bluetooth settings."
            ),
            &[OpenBluetoothSettings],
        )),
        LinkRequest::AudioOnly | LinkRequest::NotAllowed => Some(refused_banner(&name, up, request)),
        LinkRequest::Disconnected => disconnected_banner(link, now),
        LinkRequest::DisconnectFailed if up => Some(make(
            BannerTone::Err,
            &format!("{name} did not disconnect."),
            "It is still connected.".to_owned(),
            &[TryDisconnect],
        )),
        LinkRequest::Disconnecting if up => Some(make(
            BannerTone::Info,
            DISCONNECTING,
            "Waiting for Bluetooth to confirm.".to_owned(),
            &[],
        )),
        LinkRequest::ConnectFailed
        | LinkRequest::BluetoothOff
        | LinkRequest::NoAdapter
        | LinkRequest::ServiceGone
        | LinkRequest::NotOnSystem
        | LinkRequest::DisconnectFailed
        | LinkRequest::Disconnecting => None,
    }
}

/// A connect that waits (`fBanner` case "connecting"). With nothing kept, the page's own
/// "Connecting…" line speaks (mock `d.gs`), so there is none.
fn waiting_banner(name: &str, link: &LinkView, now: &Now) -> Option<LinkBanner> {
    let from = match link {
        LinkView::Connecting {
            earlier: Some(from),
        }
        | LinkView::Reconnecting { values_from: from } => from,
        LinkView::Connecting { earlier: None }
        | LinkView::Live { .. }
        | LinkView::Snapshot { .. }
        | LinkView::Earlier { .. }
        | LinkView::NoValues
        | LinkView::Lost { .. }
        | LinkView::NotResponding { .. }
        | LinkView::NotConnected { .. }
        | LinkView::Busy => return None,
    };
    Some(make(
        BannerTone::Info,
        "Reconnecting\u{2026}",
        format!(
            "Waiting for {name} to answer. Values below are from {}.",
            day_time(*from, now)
        ),
        &[],
    ))
}

/// A device the user disconnected from here (`fBanner` case "down"), while it is not
/// connected; the time is when it was last seen.
fn disconnected_banner(link: &LinkView, now: &Now) -> Option<LinkBanner> {
    let LinkView::NotConnected { last_seen } = link else {
        return None;
    };
    let (bold, then) = match last_seen {
        Some(at) => (
            format!("You disconnected it {}.", at_phrase(*at, now)),
            " Values below are from then.",
        ),
        None => ("You disconnected it.".to_owned(), ""),
    };
    Some(make(
        BannerTone::Info,
        &bold,
        format!("Device Center does not reconnect it by itself.{then}"),
        &[BannerAction::Connect],
    ))
}

/// The banner of the link alone (design/mock/index.html `fBanner`'s last lines and
/// `linkBanner`).
fn plain_banner(snapshot: &DeviceSnapshot, link: &LinkView, now: &Now) -> Option<LinkBanner> {
    use BannerAction::Connect;
    let name = display_name(snapshot);
    match *link {
        LinkView::Lost { at } => Some(make(
            BannerTone::Warn,
            &format!("Connection lost {}.", at_phrase(at, now)),
            format!(
                "Values below are from then. Turn {name} on or bring them closer, then connect."
            ),
            &[Connect],
        )),
        // An attempt is running, so no button.
        LinkView::Reconnecting { values_from } => Some(make(
            BannerTone::Warn,
            "Reconnecting\u{2026}",
            format!(
                "Values below are from {}. Controls come back when {name} answers.",
                day_time(values_from, now)
            ),
            &[],
        )),
        // design/mock/index.html:703: the link is up and nothing reconnects.
        LinkView::NotResponding { values_from } => Some(make(
            BannerTone::Warn,
            "Not responding\u{2026}",
            format!("Values below are from {}.", day_time(values_from, now)),
            &[],
        )),
        // G41: a connection attempt over values kept from an earlier link is the mock's
        // Reconnecting: the values below are old.
        LinkView::Connecting {
            earlier: Some(from),
        } => Some(make(
            BannerTone::Warn,
            "Reconnecting\u{2026}",
            format!(
                "Values below are from {}. Controls come back when {name} answers.",
                day_time(from, now)
            ),
            &[],
        )),
        LinkView::NotConnected {
            last_seen: Some(at),
        } => Some(make(
            BannerTone::Info,
            "Not connected.",
            format!(
                "Last seen {}. Values below are from then.",
                day_time(at, now)
            ),
            &[Connect],
        )),
        // A device never seen has no values from "then" (G37); the mock's unread line.
        LinkView::NotConnected { last_seen: None } => Some(make(
            BannerTone::Info,
            "Not connected.",
            format!(
                "Nothing has been read from {name} since Device Center started, so no battery or settings are shown."
            ),
            &[Connect],
        )),
        // design/mock/NOTES.md "Why a connected device cannot be read" (approved 2026-12-21).
        LinkView::Busy if refused(snapshot) => Some(make(
            BannerTone::Err,
            &format!("{name} refused the connection."),
            format!(
                "Device Center tries again every 30 seconds. Another phone or computer may be using its controls. If so, close the headphone app there, or disconnect {name} from it."
            ),
            &[],
        )),
        // G8: another app holds the control channel; the `ReadError` message.
        LinkView::Busy => busy_note(snapshot)
            .map(|text| make(BannerTone::Err, &sentence(&text), String::new(), &[])),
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
            unsupported(&snapshot.speak_to_chat)
                && unsupported(&snapshot.speak_to_chat_config)
                && unsupported(&snapshot.pause_when_taken_off),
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
    // design/mock/index.html, the XM4's "Connection" row (New features 6), before `fRows`: its
    // line is the sound system's, filled in by the screen (`AppCore::codec_row_sub`).
    rows.push(MoreRow {
        page: SubPage::Connection,
        sub: None,
    });
    // design/mock/index.html `fRows` (New features 2): its line is the sound system's, filled in
    // by the screen (`AppCore::mic_row_sub`).
    rows.push(MoreRow {
        page: SubPage::Microphone,
        sub: None,
    });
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

/// The rows of "More" on a Sony protocol v2 device, whose settings are on its page (G141): Touch
/// Controls on a model that has them (design/mock/index.html `pageWalk`, G124), the Connection row
/// of the WH-1000XM4's page, and About.
pub fn sony_v2_more_rows(snapshot: &DeviceSnapshot, now: &Now) -> Vec<MoreRow> {
    let touch = crate::view::sony_touch::has_page(snapshot).then(|| MoreRow {
        page: SubPage::SonyTouch,
        sub: crate::view::sony_touch::row_sub(snapshot, now),
    });
    touch
        .into_iter()
        .chain([
            // Its line is the sound system's, filled in by the screen (`AppCore::codec_row_sub`).
            MoreRow {
                page: SubPage::Connection,
                sub: None,
            },
            MoreRow {
                page: SubPage::About,
                sub: Some(about_sub(snapshot)),
            },
        ])
        .collect()
}

/// The rows of "More" on an OPPO-family device's page: About (design/mock/index.html
/// `pageOppo`, G105), under Touch Controls on a model whose gestures this app reads (G142).
pub fn about_more_rows(snapshot: &DeviceSnapshot) -> Vec<MoreRow> {
    let touch = crate::view::oppo::touch::row_sub(snapshot).map(|sub| MoreRow {
        page: SubPage::OppoTouch,
        sub: Some(sub),
    });
    let about = MoreRow {
        page: SubPage::About,
        sub: Some(about_sub(snapshot)),
    };
    // AirPods that say where their earbuds are (design/mock/brands/airpods.js `airpods-pause`).
    let ear = crate::view::galaxy::ear::reports_wear(snapshot).then(|| MoreRow {
        page: SubPage::GalaxyEar,
        sub: Some(crate::view::galaxy::ear::ROW_SUB.to_owned()),
    });
    touch.into_iter().chain(ear).chain([about]).collect()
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
    use crate::view::fixtures::{at, commute_buds, live_at, now, studio_cans};

    fn lost(mut s: DeviceSnapshot) -> DeviceSnapshot {
        s.link = dc_core::LinkState::Lost {
            at: at("2026-11-25T14:29:00Z"),
        };
        s.make_stale(at("2026-11-25T14:29:00Z"));
        s
    }

    // derived-doc: design/mock/index.html:1572-1573 `fBanner` (New features, approved
    // 2026-12-05): Connect replaces the Bluetooth settings hand-off of :884-887 (commit 49b3c2b).
    #[test]
    fn the_link_banner_follows_the_mock() {
        assert_eq!(
            link_banner(&studio_cans(72), &now(), Scope::Device, None),
            None
        );
        let b = link_banner(&lost(studio_cans(72)), &now(), Scope::Device, None).unwrap();
        assert_eq!(b.tone, BannerTone::Warn);
        assert_eq!(b.bold, "Connection lost at 14:29.");
        assert_eq!(
            b.rest,
            "Values below are from then. Turn Studio Cans on or bring them closer, then connect."
        );
        assert_eq!(b.actions, [BannerAction::Connect]);
        let mut s = studio_cans(72);
        s.link = dc_core::LinkState::NotConnected {
            last_seen: Some(at("2026-11-25T14:29:00Z")),
        };
        let b = link_banner(&s, &now(), Scope::Device, None).unwrap();
        assert_eq!(b.tone, BannerTone::Info);
        assert_eq!(b.bold, "Not connected.");
        assert_eq!(b.rest, "Last seen 14:29. Values below are from then.");
        assert_eq!(b.actions, [BannerAction::Connect]);
        s.link = dc_core::LinkState::NotConnected { last_seen: None };
        let b = link_banner(&s, &now(), Scope::Device, None).unwrap();
        // The mock's unread line (`fBanner`, :1571), with the device's name for "the earbuds".
        assert_eq!(
            b.rest,
            "Nothing has been read from Studio Cans since Device Center started, so no battery or settings are shown."
        );
        assert_eq!(b.actions, [BannerAction::Connect]);
    }

    // G56 and G111: with no settings panel to open, the banners keep a way forward.
    #[test]
    fn without_a_settings_panel_try_again_stands_in() {
        use BannerAction::TryConnect;
        let mut off = studio_cans(72);
        off.link = dc_core::LinkState::NotConnected {
            last_seen: Some(at("2026-11-25T14:29:00Z")),
        };
        let banner = |s: &DeviceSnapshot, r| link_banner(s, &now(), Scope::Device, Some(r));
        // G56 and G111: with no panel to open, "Try again" stands in, so the banner is never a
        // dead end; the connect that failed loses its settings button only.
        assert_eq!(
            banner(&off, LinkRequest::BluetoothOff).map(|b| b.shown_actions(false)),
            Some(vec![TryConnect])
        );
        assert_eq!(
            banner(&off, LinkRequest::ConnectFailed).map(|b| b.shown_actions(false)),
            Some(vec![TryConnect])
        );
        assert_eq!(
            banner(&off, LinkRequest::NotOnSystem).map(|b| b.shown_actions(false)),
            Some(vec![])
        );
        assert_eq!(
            banner(&off, LinkRequest::NoAdapter).map(|b| b.shown_actions(false)),
            Some(vec![TryConnect])
        );
        assert_eq!(
            banner(&off, LinkRequest::NoAdapter).map(|b| b.shown_actions(true)),
            Some(vec![BannerAction::OpenBluetoothSettings])
        );
    }

    // derived-doc: design/mock/index.html `fBanner` case "noservice", approved 2026-12-27.
    #[test]
    fn without_the_bluetooth_service_nothing_is_offered() {
        let mut off = studio_cans(72);
        off.link = dc_core::LinkState::NotConnected {
            last_seen: Some(at("2026-11-25T14:29:00Z")),
        };
        let banner = |s: &DeviceSnapshot, r| link_banner(s, &now(), Scope::Device, Some(r));
        let b = banner(&off, LinkRequest::ServiceGone).unwrap();
        assert_eq!(
            (b.tone, b.bold.as_str(), b.rest.as_str()),
            (
                BannerTone::Err,
                "The Bluetooth service of this computer is not running.",
                "Devices show up again when it is."
            )
        );
        assert_eq!(b.actions, []);
    }

    // derived-doc: design/mock/index.html:1561-1569 `fBanner`'s `switch` (New features,
    // approved 2026-12-05); NoAdapter is gap G111.
    #[test]
    fn a_request_speaks_first_while_it_applies_to_the_link() {
        use BannerAction::{Connect, OpenBluetoothSettings, TryConnect, TryDisconnect};
        let mut off = studio_cans(72);
        off.link = dc_core::LinkState::NotConnected {
            last_seen: Some(at("2026-11-25T14:29:00Z")),
        };
        let mut connecting = lost(studio_cans(72));
        connecting.link = dc_core::LinkState::Connecting;
        let up = studio_cans(72);
        let banner = |s: &DeviceSnapshot, r| link_banner(s, &now(), Scope::Device, Some(r));
        let b = banner(&connecting, LinkRequest::Connecting).unwrap();
        assert_eq!(
            (b.tone, b.bold.as_str(), b.rest.as_str()),
            (
                BannerTone::Info,
                "Reconnecting…",
                "Waiting for Studio Cans to answer. Values below are from 14:29."
            )
        );
        assert_eq!(b.actions, []);
        let b = banner(&off, LinkRequest::ConnectFailed).unwrap();
        assert_eq!(b.tone, BannerTone::Err);
        assert_eq!(b.bold, "Could not connect to Studio Cans.");
        assert_eq!(
            b.rest,
            "It may be switched off, out of range or busy with another device. Device Center cannot tell which."
        );
        assert_eq!(b.actions, [TryConnect, OpenBluetoothSettings]);
        let b = banner(&off, LinkRequest::BluetoothOff).unwrap();
        assert_eq!(
            (b.bold.as_str(), b.rest.as_str()),
            (
                "Bluetooth is off.",
                "Nothing was connected. Turn Bluetooth on, then connect."
            )
        );
        assert_eq!(b.actions, [OpenBluetoothSettings]);
        let b = banner(&off, LinkRequest::NoAdapter).unwrap();
        assert_eq!(b.bold, "No Bluetooth adapter found.");
        assert_eq!(b.actions, [OpenBluetoothSettings]);
        let b = banner(&off, LinkRequest::NotOnSystem).unwrap();
        assert_eq!(b.tone, BannerTone::Info);
        assert_eq!(
            b.rest,
            "Device Center cannot connect devices on this system. Connect Studio Cans in your Bluetooth settings."
        );
        assert_eq!(b.actions, [OpenBluetoothSettings]);
        let b = banner(&off, LinkRequest::Disconnected).unwrap();
        assert_eq!(b.bold, "You disconnected it at 14:29.");
        assert_eq!(
            b.rest,
            "Device Center does not reconnect it by itself. Values below are from then."
        );
        assert_eq!(b.actions, [Connect]);
        let b = banner(&up, LinkRequest::DisconnectFailed).unwrap();
        assert_eq!(
            (b.tone, b.bold.as_str(), b.rest.as_str()),
            (
                BannerTone::Err,
                "Studio Cans did not disconnect.",
                "It is still connected."
            )
        );
        assert_eq!(b.actions, [TryDisconnect]);
        let b = banner(&up, LinkRequest::Disconnecting).unwrap();
        assert_eq!(
            (b.bold.as_str(), b.rest.as_str()),
            ("Disconnecting…", "Waiting for Bluetooth to confirm.")
        );
        assert_eq!(b.actions, []);
        // A request that no longer applies to the link gives way to the link's own banner.
        assert_eq!(banner(&up, LinkRequest::ConnectFailed), None);
        assert_eq!(
            banner(&off, LinkRequest::DisconnectFailed).map(|b| b.bold),
            Some("Not connected.".to_owned())
        );
    }

    // derived-doc: design/mock/index.html:703 (the `silent` banner, this commit; owner approval
    // 2026-12-01 in design/mock/NOTES.md): a silent device's banner says "Not responding…".
    #[test]
    fn a_silent_device_draws_the_not_responding_banner() {
        let mut s = studio_cans(72);
        s.silence = dc_api::Silence::Silent {
            last_frame: at("2026-11-25T14:29:00Z"),
        };
        let b = link_banner(&crate::core::drawn(&s), &now(), Scope::Device, None).unwrap();
        assert_eq!(b.tone, BannerTone::Warn);
        assert_eq!(b.bold, "Not responding…");
        assert_eq!(b.rest, "Values below are from 14:29.");
        assert!(b.actions.is_empty(), "the link is up: nothing to open");
    }

    // derived-doc: design/mock/index.html:629, commit 2428585 (the Reconnecting banner); G41: a
    // connection attempt over values kept from an earlier link says the same, with their time.
    #[test]
    fn connecting_over_old_values_draws_the_reconnecting_banner() {
        let mut s = lost(studio_cans(72));
        s.link = dc_core::LinkState::Connecting;
        let b = link_banner(&s, &now(), Scope::Device, None).unwrap();
        assert_eq!(b.tone, BannerTone::Warn);
        assert_eq!(b.bold, "Reconnecting…");
        // derived-doc: design/mock/index.html:885, commit 49b3c2b.
        assert_eq!(
            b.rest,
            "Values below are from 14:29. Controls come back when Studio Cans answers."
        );
        assert!(b.actions.is_empty(), "an attempt is running: no button");
        // Nothing kept, nothing to date.
        let mut empty = DeviceSnapshot::not_connected(s.id, None, None, None);
        empty.link = dc_core::LinkState::Connecting;
        assert_eq!(link_banner(&empty, &now(), Scope::Device, None), None);
    }

    #[test]
    fn the_busy_channel_is_a_banner_only_when_the_link_view_is_busy() {
        // One reading blocked, the others readable: not a busy link, no banner.
        let mut s = studio_cans(72);
        s.listening = Reading::Error(ReadError::ControlChannelBusy);
        assert!(!matches!(link_view(&s), LinkView::Busy));
        assert_eq!(link_banner(&s, &now(), Scope::Device, None), None);
        // Every reading blocked: the link view is Busy, and the banner says why, as a sentence.
        s.battery = Vec::new();
        assert!(matches!(link_view(&s), LinkView::Busy));
        let banner =
            link_banner(&s, &now(), Scope::Device, None).expect("a busy link has a banner");
        assert_eq!(banner.tone, BannerTone::Err);
        assert_eq!(
            banner.bold,
            "Another app is using the device's control channel"
        );
        assert_eq!(banner.rest, "");
    }

    #[test]
    fn a_refused_connection_says_so_and_what_may_help() {
        // design/mock/NOTES.md "Why a connected device cannot be read" (approved 2026-12-21).
        let mut s = studio_cans(72);
        s.battery = Vec::new();
        s.listening = Reading::Error(ReadError::ConnectionRefused);
        let banner = link_banner(&s, &now(), Scope::Device, None).expect("a banner");
        assert_eq!(banner.tone, BannerTone::Err);
        assert_eq!(banner.bold, "Studio Cans refused the connection.");
        assert_eq!(
            banner.rest,
            "Device Center tries again every 30 seconds. Another phone or computer may be using its controls. If so, close the headphone app there, or disconnect Studio Cans from it."
        );
        assert_eq!(banner.actions, []);
    }

    // derived-doc: design/mock/index.html:640-644, commit 2428585; Connection after Battery (the
    // XM4 page's row, New features 6, approved 2026-12-05) and Microphone before About from
    // `fRows` (New features 2, approved 2026-12-05).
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
                SubPage::Connection,
                SubPage::Microphone,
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
        // Controls & Gestures also draws pause when taken off (the Wearing group).
        s.pause_when_taken_off = Reading::Unsupported { reason: no() };
        let pages: Vec<SubPage> = more_rows(&s).iter().map(|r| r.page).collect();
        // Connection and Microphone read the sound system, not the device's readings, so they
        // stay.
        assert_eq!(
            pages,
            [SubPage::Connection, SubPage::Microphone, SubPage::About]
        );
    }

    // The Controls page draws the Wearing group for pause when taken off, so a model with that
    // setting alone keeps the row.
    #[test]
    fn pause_when_taken_off_alone_keeps_the_controls_row() {
        let mut s = commute_buds();
        let no = || "not on this model".to_owned();
        s.speak_to_chat = Reading::Unsupported { reason: no() };
        s.speak_to_chat_config = Reading::Unsupported { reason: no() };
        s.pause_when_taken_off = Reading::Value {
            value: WriteState::Confirmed(true),
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        let pages: Vec<SubPage> = more_rows(&s).iter().map(|r| r.page).collect();
        assert!(pages.contains(&SubPage::Controls), "{pages:?}");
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
