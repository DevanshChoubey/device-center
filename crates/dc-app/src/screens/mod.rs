//! The app's screens. [`shell()`] draws the window, the sidebar and the main bar, and calls the
//! screen of the current route inside the scrolling content.
//!
//! Every screen is one file with an entry point of this shape, so a screen can be built without
//! touching the shell or the other screens:
//!
//! ```text
//! pub fn show(ui: &mut egui::Ui, core: &AppCore, <what the route holds>, svgs: &mut Svgs,
//!             pal: &Palette) -> Option<Intent>
//! ```
//!
//! The shell has already read the route and passes what the screen needs of it: [`home::show`],
//! [`batteries::show`] and [`settings::show`] nothing, [`headphones::show`] the device's `DeviceSnapshot`, [`sub::show`]
//! the `DeviceSnapshot` and the `SubPage`. No screen matches on the route, and none handles a
//! missing device: a page of a device that is not listed is never drawn (the window goes Home).
//! The screen's widgets hang from an id of their own per page (device and sub page), so nothing
//! animates from another page's state.
//!
//! `ui` is the page's column: 700 points wide (`.content-inner`) and wider in a wide window, centred, with the
//! content padding already applied and `item_spacing` zero (the widget kit's block flow). `core`
//! is read only: a screen reads `core.devices()` and draws only what the latest snapshot says. To
//! change the page it returns an [`Intent`]; the shell applies it after drawing, as it does its
//! own clicks.
//!
//! # Writes
//!
//! A screen changes a device by returning [`Intent::Write`] with the new [`Setting`] built from
//! the confirmed value in the snapshot it was given (only while `view::device::can_write` holds
//! for that reading). The shell applies it after drawing, through `AppCore::request_write`:
//!
//! - One request per click. While the device has a request outstanding, a second is refused
//!   there and nothing is sent; the controls are also drawn as pending from the snapshot, so a
//!   second click is not expected. Nothing is retried except by the user's own click ("Try
//!   again" builds a new write from the `NotConfirmed` request).
//! - What a setting shows comes only from its `WriteState` in the snapshot: the confirmed value,
//!   with a write pending or not confirmed beside it. A screen keeps no write state of its own
//!   and never shows the requested value as applied.
//! - A request the manager refuses before it reaches the device (not connected, busy, not on the
//!   model) is read back with [`AppCore::write_refusal`](crate::core::AppCore::write_refusal),
//!   which names the `Setting` it was for: show it only on the control of that setting
//!   (`Setting::Listening` on the mode line). [`AppCore::write_pending`](crate::core::AppCore::write_pending) says a request is
//!   outstanding. Both are read through `&AppCore`.
//! - A refusal belongs to the link it was made on. The app drops a device's refusal when that
//!   device's link changes (it connects, drops or reconnects, or the manager shuts down), and
//!   the device's next request replaces it. A screen never has to expire one itself, and a
//!   refusal never shows on a later link.
//! - A slider sends once, on release (`RangeOutcome::Released`), never while dragging.
//!
//! Task 18 (the sub pages) writes through this variant the same way. `headphones::footnote` and
//! `view::headphones::eq_preset_label` are shared with it.
//!
//! # Dialogs
//!
//! A sensitive action (rule A4) is confirmed in a dialog the shell owns (`AppCore` keeps which one
//! is open). A screen only returns [`Intent::OpenForget`]; the dialog's own
//! screen ([`confirm::show`]) draws it over everything and returns [`Intent::ConfirmDialog`] or
//! [`Intent::CancelDialog`]. The confirmation token is made when the dialog opens, from the
//! device's snapshot at that moment, and a dialog whose device is gone or no longer backs the
//! action is closed with nothing sent. The page shows a forget as pending from
//! `AppCore::forget_pending` and a refusal from `AppCore::forget_refusal`, and the device leaves
//! the list only when the manager stops reporting it.
//!
//! Find my earbuds has its own dialog of the same kind for each brand's mock ([`confirm::show`] for
//! Galaxy earbuds, `oppo::find::dialog`), with one [`FindIntent`] and one state (`crate::finds`):
//! only one dialog is open at a time, and Cancel is [`Intent::CancelDialog`] for both.
//!
//! # A page entered
//!
//! The frame a page is first drawn after a page change, the shell tells the widget kit
//! ([`widgets::set_page_entered`](crate::widgets::set_page_entered)): switches draw their
//! confirmed value at once instead of sliding from the value they had when the page was left,
//! which would show a stale value moving to the current one.

// Layout maths in points and floats, as in the widget kit (rule A8).
#![expect(
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    reason = "layout maths in points; rule A8 allows it in dc-app"
)]

pub mod actions;
pub mod add;
pub mod add_dialogs;
mod bar;
pub mod batteries;
pub mod buds_trial;
pub mod check;
mod chrome;
pub mod confirm;
pub mod connection;
pub mod galaxy;
pub mod galaxy_sub;
pub mod games;
pub mod headphones;
pub mod headset;
mod hero;
pub mod home;
pub mod input;
pub mod kit;
pub mod live_lights;
pub mod microphone;
pub mod mouse_buttons;
pub mod music;
mod notices;
pub mod one_colour;
pub mod oppo;
mod rail;
pub mod report;
pub mod scenes;
pub mod settings;
pub mod settings_keys;
pub mod shell;
mod sidebar;
pub mod sony_touch;
pub mod sound_presets;
pub mod soundfix;
pub mod sub;
pub mod tray;
pub mod tray_batteries;

pub use shell::shell;

use dc_api::Setting;
use dc_core::DeviceId;

use crate::route::Route;

/// What a screen asks the shell to do after it has drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    /// Go to a page (a click on a device card, a row that opens a sub page).
    Go(Route),
    /// Go one page back: a sub page to its device, any other page Home.
    Back,
    /// Change a setting of a device. The setting is built from the confirmed value in the
    /// snapshot; the device's answer comes back through the snapshot (see the module docs).
    Write(DeviceId, Setting),
    /// Choose or drop Device Center's link to AirPods where it is not opened by itself.
    AppleLink(DeviceId, bool),
    /// Change a setting of a headset with a USB dongle. The headset confirms it through its reading.
    WriteHeadset(DeviceId, dc_api::headsets::HeadsetSetting),
    /// Confirm or perform a Virtuoso XT change, or restore normal operation.
    Virtuoso(crate::headsets::VirtuosoIntent),
    /// Send something to a headset with a dongle that nothing can confirm, or have it keep what it has.
    SendHeadset(DeviceId, crate::headsets::SendIntent),
    /// Change a setting of a mouse or keyboard on USB. The device confirms it through its reading.
    WriteInput(DeviceId, dc_api::input_devices::InputSetting),
    /// Write back the settings a mouse had before they were changed here.
    PutSettingsBack(DeviceId),
    /// Keep what such a mouse holds now, and set its saved copy aside.
    KeepSettings(DeviceId),
    /// Choose colours for the keys of a keyboard, save them, or have it show them.
    KeyColours(DeviceId, crate::view::input::key_colours::ColourStep),
    /// Change one of the settings of a kind of their own of a keyboard, or put its original back.
    Extra(DeviceId, crate::view::input::extras::ExtraAsk),
    /// Send a mouse or keyboard to another computer, after a dialog.
    Leave(DeviceId, crate::view::input::extras::LeaveStep),
    /// Send something to a mouse or keyboard that nothing can confirm, or have it keep what it has.
    Unread(DeviceId, crate::view::input::unread::UnreadIntent),
    /// Preview a picture locally, send it temporarily, or request the keyboard's own display.
    Screen(DeviceId, crate::input_devices::ScreenIntent),
    /// Change what a key or button of a mouse or keyboard does, or how deep it must go; the original is one of
    /// the changes. For all of them this only opens the dialog that asks first.
    ChangeKeys(DeviceId, dc_api::input_devices::KeyRequest),
    /// Something about the macros that a mouse stores. Deleting one only opens the dialog that asks first.
    Macro(DeviceId, crate::input_macros::MacroIntent),
    /// Say which copy of what the keys did is the original.
    ChooseKeyCopy(DeviceId, dc_api::input_devices::KeyCopyChoice),
    /// Confirm the dialog "Put every original back?": one request, for the device it names.
    PutKeysBack,
    /// Open the Forget dialog for a device (the page's "Forget This Device…" row). The shell
    /// opens it only if the device's snapshot backs a forget, and makes the
    /// [`Confirmation`](dc_api::Confirmation) then, from the snapshot it shows.
    OpenForget(DeviceId),
    /// Confirm the open Forget dialog: the shell calls `forget` once, with the confirmation made
    /// when the dialog opened.
    ConfirmDialog,
    /// Cancel the open dialog: nothing is sent.
    CancelDialog,
    /// Find my earbuds: a step of it (gaps G129 and G142).
    Find(FindIntent),
    /// A choice on Settings > Appearance. The shell applies it at once: it is the app's own
    /// preference, not a device state, so nothing waits for a device.
    SetAppearance(crate::prefs::Appearance),
    /// The tray switch on Settings: applies at once (only this app keeps it).
    SetTray(bool),
    /// The switch for the batteries at a click on the tray icon on Settings: applies at once.
    SetTrayClick(bool),
    /// The switch for the mark on the tray icon on Settings: applies at once.
    SetTrayMark(bool),
    /// Say when Caps Lock goes on or off, or not.
    SetCapsNote(bool),
    /// Have lights go off with the screen, or not.
    SetDarkWithScreen(bool),
    /// The low-battery alerts switch on Settings: applies at once.
    SetAlerts(bool),
    /// The "Check for updates automatically" switch.
    SetUpdates(bool),
    /// A button of the update rows or of Home's update line.
    Update(dc_api::update::Command),
    /// The open-at-login switch (or its "Try again"): the system confirms by its read-back.
    SetLogin(bool),
    /// Ear Detection's switches: apply at once (the app's own, for every earbud).
    SetEar(crate::prefs::EarPrefs),
    /// Mute microphone or Keep music quality of a headset: the sound system confirms.
    SetMic(DeviceId, crate::view::microphone::Control, bool),
    /// Keep music quality, after the question that there is no other microphone.
    ConfirmKeep,
    /// Turn "Connect to two devices" off, after the question that names what it disconnects.
    ConfirmTwoDevices,
    /// Turn sound correction on or off: this computer does it.
    SetSoundFix(DeviceId, bool),
    /// Something on the Sound presets page of a device.
    SoundPreset(DeviceId, crate::core::PresetIntent),
    /// Choose a profile file to import (the desktop's file chooser).
    ImportProfile(DeviceId),
    /// "Change…": use another imported profile.
    UseProfile(DeviceId, String),
    /// Switch the codec of a headset (a chip, or "Try again"): the sound system confirms.
    SwitchCodec(DeviceId, dc_api::desktop::codec::Offer),
    /// "Show" on a device's Address row: the address is shown at once, until its page is left
    /// (G123 (c)).
    ShowAddress(DeviceId),
    /// "Hide" on the Address row.
    HideAddress,
    /// Something on the Add a device page; the shell forwards it to the flow.
    Add(crate::add::AddIntent),
    /// Open the system's Bluetooth settings (the "Open Bluetooth settings" button of a card or
    /// banner, P0-3). The shell starts it on a worker thread and never waits.
    OpenBluetoothSettings,
    /// Ask the OS to connect the device (a Connect or Try again button). The OS confirms it
    /// through the device's snapshot (rule A5).
    Connect(DeviceId),
    /// Ask the OS to disconnect the device (the Disconnect row, or Try again after a disconnect
    /// that failed). It stays paired, so nothing is asked first (NOTES.md, New features).
    Disconnect(DeviceId),
    /// "Check my device": a step of it.
    Check(check::CheckIntent),
    /// A step of "Try it".
    Trial(crate::view::input::trial::TrialIntent),
    /// A step of "Try it" on earbuds or headphones.
    BudsTrial(crate::view::input::trial::TrialIntent),
    /// The same on a gaming headset.
    HeadsetTrial(crate::view::input::trial::TrialIntent),
    /// Changes a setting that a trial opened on earbuds or headphones.
    SetOpened(DeviceId, dc_api::buds_trials::BudsValue),
    /// Something on a page of the scenes, or their line on Home.
    Scene(scenes::SceneIntent),
    /// Something on the page of one colour on all devices.
    OneColour(crate::one_colour::OneIntent),
    /// Something a page about actions asks for.
    Action(crate::actions::ActionIntent),
    /// A step on the pages of the buttons of mice.
    Buttons(mouse_buttons::ButtonsIntent),
    /// A step on the page of the lights that follow.
    Live(live_lights::LiveIntent),
    /// "Report that it works": a step of it.
    Report(report::ReportIntent),
    /// A change of the shortcuts' keys (Settings, Shortcuts).
    Keys(KeysIntent),
}

/// What a device's find-my-earbuds row, banner or dialog asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindIntent {
    /// Open its dialog. The shell opens it only for a connected device this app rings, and makes
    /// the [`Confirmation`](dc_api::Confirmation) then, from the snapshot it shows.
    Open(DeviceId),
    /// Confirm the open dialog: one start, with that confirmation.
    Confirm,
    /// Stop the sound. Nothing is asked first, and it never waits behind a change of a setting.
    Stop(DeviceId),
}

/// What the Shortcuts group of Settings asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysIntent {
    /// Ask the desktop to choose the shortcuts' keys in its window (Linux).
    Choose,
    /// Start recording the keys of a shortcut (Windows, macOS).
    Record(dc_api::desktop::shortcuts::Action),
    /// Stop recording keys, setting nothing.
    CancelRecord,
    /// The keys recorded for a shortcut: the system accepts or refuses them.
    Set(
        dc_api::desktop::shortcuts::Action,
        dc_api::desktop::shortcuts::Keys,
    ),
}

/// Draws a link or status banner of device `id`, with its buttons; returns the intent a clicked
/// button asks for. Every screen's banner goes through here, so a button reads the same
/// everywhere.
pub(crate) fn note_banner(
    ui: &mut egui::Ui,
    core: &crate::core::AppCore,
    id: DeviceId,
    note: &crate::view::headphones::LinkBanner,
    svgs: &mut crate::paint::svg::Svgs,
    pal: &crate::theme::tokens::Palette,
) -> Option<Intent> {
    use crate::view::headphones::{BannerAction, BannerTone};
    use crate::widgets::banner::{BannerButton, BannerKind, banner_with_actions};
    use crate::widgets::button::BtnKind;
    // A button that cannot act is never drawn (G56): no panel found, no settings button.
    let actions: Vec<BannerAction> = note.shown_actions(core.bluetooth_settings_available());
    let kind = match note.tone {
        BannerTone::Warn => BannerKind::Warn,
        BannerTone::Info => BannerKind::Info,
        BannerTone::Err => BannerKind::Err,
    };
    // "Stop" alone does not say what it stops, so its accessible name has the device's (as the
    // row's button does).
    let stop = core
        .devices()
        .iter()
        .find(|d| d.id == id)
        .map(crate::view::device::stop_sound_name);
    let buttons: Vec<BannerButton<'_>> = actions
        .iter()
        .map(|a| {
            let kind = if a.primary() {
                BtnKind::Primary
            } else {
                BtnKind::Plain
            };
            BannerButton {
                label: a.label(),
                kind,
                name: match a {
                    BannerAction::StopSound => stop.as_deref(),
                    BannerAction::Connect
                    | BannerAction::TryConnect
                    | BannerAction::TryDisconnect
                    | BannerAction::OpenBluetoothSettings => None,
                },
            }
        })
        .collect();
    let (_, clicked) = banner_with_actions(ui, kind, &note.bold, &note.rest, &buttons, svgs, pal);
    clicked
        .and_then(|i| actions.get(i).copied())
        .map(|a| action_intent(id, a))
}

/// What a banner button asks for.
pub(crate) fn action_intent(id: DeviceId, action: crate::view::headphones::BannerAction) -> Intent {
    use crate::view::headphones::BannerAction;
    match action {
        BannerAction::Connect | BannerAction::TryConnect => Intent::Connect(id),
        BannerAction::TryDisconnect => Intent::Disconnect(id),
        BannerAction::OpenBluetoothSettings => Intent::OpenBluetoothSettings,
        BannerAction::StopSound => Intent::Find(FindIntent::Stop(id)),
    }
}

/// Draws the line that says the Bluetooth settings did not open, when the last attempt failed (an
/// error banner naming what failed and what to do, rule B3). Nothing is drawn otherwise.
pub(crate) fn bluetooth_error(
    ui: &mut egui::Ui,
    core: &crate::core::AppCore,
    svgs: &mut crate::paint::svg::Svgs,
    pal: &crate::theme::tokens::Palette,
) {
    if let Some(line) = core.bluetooth_settings_error() {
        crate::widgets::banner::banner(
            ui,
            crate::widgets::banner::BannerKind::Err,
            &line,
            "",
            svgs,
            pal,
        );
    }
}
