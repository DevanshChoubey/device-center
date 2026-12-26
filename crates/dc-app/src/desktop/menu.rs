//! The tray's text menu (design/mock/index.html `fMenu`), built from confirmed device state only.
//!
//! First the battery of every connected device, one line each, and "All batteries"
//! (design/mock/tray-batteries.js; [`TrayList`]). Then,
//! per connected pair of headphones or earbuds: its name, its listening modes (the
//! confirmed one ticked, none when it is not known, all greyed out while a change waits), and
//! "Mute microphone" or "Unmute microphone" (mock `fMenuMic`, G118: by the sound system's
//! confirmed reading, left out where it cannot be changed, greyed out while not read or while a
//! change waits), and Disconnect. Then Connect for each device that is not connected,
//! then Open Device Center, Settings… and Quit. A click asks; the device or the system confirms (rule A5).

// The press's helpers are the menu's too: one copy, in dc-api.
pub(crate) use dc_api::desktop::press::{is_pending, is_up, listening};
use dc_api::desktop::tray::{ActionId, IconPlace, TrayEvent, TrayItem};
pub(crate) use dc_api::is_audio;
use dc_api::{DeviceSnapshot, NcAsmSetting, Setting};
use dc_core::{DeviceId, LinkState};

use crate::link_requests::LinkRequest;
use crate::view::device::{can_write, display_name};
use crate::view::labels::mode_label;
use crate::view::microphone::{TrayMic, tray_label};
use crate::view::tray_batteries::TrayList;

/// What a menu line stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrayAction {
    /// Open Device Center (or the icon itself was clicked).
    Open,
    /// Settings…
    Settings,
    /// Quit.
    Quit,
    /// The name of a device the battery list does not show: opens its page.
    Device(DeviceId),
    /// The device's listening modes, picked by index into its `listening_modes`.
    Modes(DeviceId),
    /// Disconnect the device.
    Disconnect(DeviceId),
    /// Connect the device.
    Connect(DeviceId),
    /// Mute or unmute the device's microphone.
    Mic(DeviceId),
    /// "In call quality: …" of the device: asks for Keep music quality.
    KeepMusic(DeviceId),
    /// The name over a device's lines, a heading: does nothing.
    Name(DeviceId),
    /// A device's battery: opens its page, or the Batteries page when it has none.
    Battery(DeviceId),
    /// "All batteries", or "2 more": opens the Batteries page.
    Batteries,
    /// "Scenes", the heading: does nothing.
    Scenes,
    /// Puts on the scene with this number.
    Scene(u32),
    /// Stops the action that is being done.
    StopAction,
}

/// Numbers the actions. A number is never given to another action, so a click on a menu drawn
/// before a change still means what that menu said.
#[derive(Debug, Default)]
pub struct Actions {
    list: Vec<TrayAction>,
}

impl Actions {
    fn id(&mut self, action: TrayAction) -> ActionId {
        let index = self
            .list
            .iter()
            .position(|a| *a == action)
            .unwrap_or_else(|| {
                self.list.push(action);
                self.list.len().saturating_sub(1)
            });
        ActionId(u32::try_from(index).unwrap_or(u32::MAX))
    }

    /// The action a number stands for.
    pub fn get(&self, id: ActionId) -> Option<TrayAction> {
        usize::try_from(id.0)
            .ok()
            .and_then(|i| self.list.get(i))
            .copied()
    }
}

/// What the menu needs besides the devices.
pub struct Facts<'a> {
    /// The devices, as the core has them.
    pub devices: &'a [DeviceSnapshot],
    /// Whether a change of the device waits for its answer.
    pub write_pending: &'a dyn Fn(DeviceId) -> bool,
    /// How the device's last connect or disconnect stands.
    pub link_request: &'a dyn Fn(DeviceId) -> Option<LinkRequest>,
    /// The device's microphone line, if it has one.
    pub mic: &'a dyn Fn(DeviceId) -> Option<TrayMic>,
}

/// The menu, top to bottom.
pub fn items(facts: &Facts<'_>, batteries: &TrayList, actions: &mut Actions) -> Vec<TrayItem> {
    let mut groups = vec![battery_lines(batteries, actions)];
    for d in facts.devices.iter().filter(|d| is_up(d) && is_audio(d)) {
        groups.push(device_group(d, facts, batteries.shows(d.id), actions));
    }
    let down: Vec<TrayItem> = facts
        .devices
        .iter()
        .filter(|d| !is_up(d))
        .map(|d| TrayItem::Action {
            label: format!("Connect {}", display_name(d)),
            action: actions.id(TrayAction::Connect(d.id)),
            enabled: can_connect(d, facts),
        })
        .collect();
    groups.push(down);
    groups.push(vec![
        action("Open Device Center", TrayAction::Open, actions),
        action("Settings\u{2026}", TrayAction::Settings, actions),
        action("Quit", TrayAction::Quit, actions),
    ]);
    let mut out = Vec::new();
    for group in groups.into_iter().filter(|g| !g.is_empty()) {
        if !out.is_empty() {
            out.push(TrayItem::Separator);
        }
        out.extend(group);
    }
    out
}

/// Puts "Scenes", greyed out, and a line per scene over the last group (design/mock/profiles.js `menu`); nothing
/// without a scene. `clickable`: none is being put on now.
pub fn with_scenes(
    items: &mut Vec<TrayItem>,
    scenes: Vec<(u32, String)>,
    clickable: bool,
    actions: &mut Actions,
) {
    if scenes.is_empty() {
        return;
    }
    let mut group = vec![TrayItem::Action {
        label: "Scenes".to_owned(),
        action: actions.id(TrayAction::Scenes),
        enabled: false,
    }];
    group.extend(scenes.into_iter().map(|(number, label)| TrayItem::Action {
        label,
        action: actions.id(TrayAction::Scene(number)),
        enabled: clickable,
    }));
    over_the_app(items, group);
}

/// Puts "Stop Sign-off" over the last group (design/mock/actions.js `menu`), while that action is being done.
pub fn with_stop(items: &mut Vec<TrayItem>, playing: Option<&str>, actions: &mut Actions) {
    if let Some(name) = playing {
        let stop = action(&format!("Stop {name}"), TrayAction::StopAction, actions);
        over_the_app(items, vec![stop]);
    }
}

/// Puts a group over the lines of the app itself, which are the last.
fn over_the_app(items: &mut Vec<TrayItem>, mut group: Vec<TrayItem>) {
    group.push(TrayItem::Separator);
    let last = items.iter().rposition(|i| *i == TrayItem::Separator);
    let at = last.map_or(0, |i| i.saturating_add(1));
    items.splice(at..at, group);
}

/// Puts the line of `device` while it is in call quality (design/mock/music-quality.js) into its
/// part of the menu, above Disconnect: greyed out when a click could do nothing.
pub fn add_call(
    items: &mut Vec<TrayItem>,
    device: DeviceId,
    call: &crate::view::music::Call,
    actions: &mut Actions,
) {
    let end = actions.id(TrayAction::Disconnect(device));
    let is_end = |i: &TrayItem| matches!(i, TrayItem::Action { action, .. } if *action == end);
    if let Some(at) = items.iter().position(is_end) {
        let line = TrayItem::Action {
            label: call.tray.to_owned(),
            action: actions.id(TrayAction::KeepMusic(device)),
            enabled: call.fix.is_some(),
        };
        items.insert(at, line);
    }
}

/// A line per device, "2 more" and "All batteries" (design/mock/tray-batteries.js `menu`); nothing
/// without a device.
fn battery_lines(batteries: &TrayList, actions: &mut Actions) -> Vec<TrayItem> {
    if batteries.shown().is_empty() {
        return Vec::new();
    }
    let mut group = Vec::new();
    for device in batteries.shown() {
        group.push(action(
            &device.line(),
            TrayAction::Battery(device.id),
            actions,
        ));
    }
    if let Some(more) = batteries.more() {
        group.push(action(&more, TrayAction::Batteries, actions));
    }
    group.push(action("All batteries", TrayAction::Batteries, actions));
    group
}

fn action(label: &str, action: TrayAction, actions: &mut Actions) -> TrayItem {
    TrayItem::Action {
        label: label.to_owned(),
        action: actions.id(action),
        enabled: true,
    }
}

/// `listed`: the device has its line among the batteries, which opens its page; its name is only a
/// heading then.
fn device_group(
    d: &DeviceSnapshot,
    facts: &Facts<'_>,
    listed: bool,
    actions: &mut Actions,
) -> Vec<TrayItem> {
    let name = if listed {
        TrayAction::Name(d.id)
    } else {
        TrayAction::Device(d.id)
    };
    let mut group = vec![TrayItem::Action {
        label: display_name(d),
        action: actions.id(name),
        enabled: !listed,
    }];
    if let Some(choice) = modes(d, facts, actions) {
        group.push(choice);
    }
    if let Some(mic) = (facts.mic)(d.id) {
        group.push(TrayItem::Action {
            label: tray_label(mic.muted).to_owned(),
            action: actions.id(TrayAction::Mic(d.id)),
            enabled: mic.enabled,
        });
    }
    let waiting = (facts.link_request)(d.id).is_some_and(LinkRequest::waiting);
    group.push(TrayItem::Action {
        label: "Disconnect".to_owned(),
        action: actions.id(TrayAction::Disconnect(d.id)),
        enabled: !waiting,
    });
    group
}

/// The listening modes, when the device has a current, confirmed mode the app can change.
fn modes(d: &DeviceSnapshot, facts: &Facts<'_>, actions: &mut Actions) -> Option<TrayItem> {
    let state = listening(d)?;
    let confirmed = state.shown().mode;
    let waiting = is_pending(state);
    Some(TrayItem::Choice {
        options: d
            .listening_modes
            .iter()
            .map(|m| mode_label(*m).to_owned())
            .collect(),
        selected: d.listening_modes.iter().position(|m| *m == confirmed),
        enabled: !waiting && !(facts.write_pending)(d.id) && can_write(d, &d.listening),
        action: actions.id(TrayAction::Modes(d.id)),
    })
}

/// Connect can be clicked for a device that is not connected and not being connected.
pub(crate) fn can_connect(d: &DeviceSnapshot, facts: &Facts<'_>) -> bool {
    let idle = match d.link {
        LinkState::NotConnected { .. } | LinkState::Lost { .. } => true,
        LinkState::Connected { .. } | LinkState::Connecting | LinkState::Reconnecting { .. } => {
            false
        }
    };
    idle && !(facts.link_request)(d.id).is_some_and(LinkRequest::waiting)
}

/// What a tray click asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// Open or raise the window.
    Open,
    /// Open the window on Settings.
    Settings,
    /// Open the window on the Batteries page.
    Batteries,
    /// Open the window on the page of this device, or on the Batteries page when it has none.
    Battery(DeviceId),
    /// Open the window on the device's page.
    Device(DeviceId),
    /// Show the batteries beside the icon, which is there (Windows, macOS).
    Beside(IconPlace),
    /// Quit: close the links, then end.
    Quit,
    /// Put on the scene with this number.
    Scene(u32),
    /// Stop the action that is being done.
    StopAction,
    /// Ask the device for this change.
    Write(DeviceId, Setting),
    /// Ask the OS to connect (`true`) or disconnect the device.
    Link(DeviceId, bool),
    /// Ask the sound system to mute (`true`) or unmute the device's microphone.
    Mute(DeviceId, bool),
    /// Ask the sound system to keep music quality.
    KeepMusic(DeviceId),
}

/// What `event` asks for, checked against the devices as they are now: a click on a line that no
/// longer applies (the device went, a change is already waiting, the mode is the one confirmed)
/// asks for nothing.
pub fn click(event: TrayEvent, actions: &Actions, facts: &Facts<'_>) -> Option<Click> {
    let (id, index) = match event {
        TrayEvent::Activate => return Some(Click::Open),
        TrayEvent::ActivateAt(place) => return Some(Click::Beside(place)),
        TrayEvent::HostGone | TrayEvent::HostBack => return None,
        TrayEvent::Action(id) => (id, None),
        TrayEvent::Choose(id, index) => (id, Some(index)),
    };
    let device = |id: DeviceId| facts.devices.iter().find(|d| d.id == id);
    match (actions.get(id)?, index) {
        (TrayAction::Open, None) => Some(Click::Open),
        (TrayAction::Settings, None) => Some(Click::Settings),
        (TrayAction::Quit, None) => Some(Click::Quit),
        // The page is there whether or not the device still is.
        (TrayAction::Batteries, None) => Some(Click::Batteries),
        (TrayAction::Battery(d), None) => Some(Click::Battery(d)),
        (TrayAction::Scene(number), None) => Some(Click::Scene(number)),
        (TrayAction::StopAction, None) => Some(Click::StopAction),
        (TrayAction::Device(d), None) => device(d).map(|_| Click::Device(d)),
        (TrayAction::Disconnect(d), None) => device(d)
            .filter(|s| is_up(s) && !(facts.link_request)(d).is_some_and(LinkRequest::waiting))
            .map(|_| Click::Link(d, false)),
        (TrayAction::Connect(d), None) => device(d)
            .filter(|s| can_connect(s, facts))
            .map(|_| Click::Link(d, true)),
        // The confirmed value decides: a click asks for the other one.
        (TrayAction::Mic(d), None) => (facts.mic)(d)
            .filter(|m| m.enabled)
            .map(|m| Click::Mute(d, !m.muted)),
        (TrayAction::KeepMusic(d), None) => device(d).map(|_| Click::KeepMusic(d)),
        (TrayAction::Modes(d), Some(index)) => {
            let s = device(d)?;
            let state = listening(s)?;
            // The confirmed value, never the requested one.
            let confirmed = *state.shown();
            let waiting = is_pending(state);
            let mode = *s.listening_modes.get(index)?;
            let ok = !waiting && !(facts.write_pending)(d) && can_write(s, &s.listening);
            (ok && mode != confirmed.mode).then_some(Click::Write(
                d,
                Setting::Listening(NcAsmSetting { mode, ..confirmed }),
            ))
        }
        (
            TrayAction::Open
            | TrayAction::Settings
            | TrayAction::Quit
            | TrayAction::Device(_)
            | TrayAction::Disconnect(_)
            | TrayAction::Connect(_)
            | TrayAction::Mic(_)
            | TrayAction::Name(_)
            | TrayAction::KeepMusic(_)
            | TrayAction::Battery(_)
            | TrayAction::Batteries
            | TrayAction::Scenes
            | TrayAction::StopAction
            | TrayAction::Scene(_),
            Some(_),
        )
        // The heading does nothing, and a mode is picked by its index.
        | (TrayAction::Modes(_) | TrayAction::Name(_) | TrayAction::Scenes, None) => None,
    }
}

#[cfg(test)]
mod tests;
