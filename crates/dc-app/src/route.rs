//! Where the window is.

use dc_api::input_devices::{MacroId, ReadySet, Trial};
use dc_core::DeviceId;

/// A page of one device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubPage {
    /// Noise control, equalizer and sound settings.
    Sound,
    /// Touch and button controls.
    Controls,
    /// Battery per part.
    Battery,
    /// Model, firmware and the other facts about the device. Shared by the families: the shell
    /// dispatches it by family.
    About,
    /// A Galaxy device's Noise Control page.
    GalaxyNoise,
    /// A Galaxy device's Sound page.
    GalaxySound,
    /// A Galaxy device's Ambient Sound page.
    GalaxyAmbient,
    /// A Galaxy device's Controls & Gestures page.
    GalaxyControls,
    /// A Galaxy device's Ear Detection page: pause when an earbud comes out (feature 3).
    GalaxyEar,
    /// The headset microphone on this computer (feature 4). Shared by the families.
    Microphone,
    /// The headset's connection on this computer: its sound codec (feature 5). Shared by the
    /// families.
    Connection,
    /// The sound presets stored in the headphones themselves (Sony WH-1000XM4).
    SoundPresets,
    /// Sound correction of a headset, done by this computer. Shared by the families.
    SoundCorrection,
    /// A Sony protocol v2 device's Touch Controls page: each earbud's touch sensor function and
    /// the noise control cycle (feature 7, G124).
    SonyTouch,
    /// An OPPO-family device's Touch Controls page: what each gesture of each earbud does (G142).
    OppoTouch,
    /// Trying what the sources leave open on earbuds or headphones.
    TryIt,
}

/// A page about the keys or the macros of a mouse or keyboard on USB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputSub {
    /// What each key or button does.
    Keys,
    /// How deep each magnetic key must go.
    Depth,
    /// What else a magnetic key can do.
    Jobs,
    /// The ready sets for games, or one of them.
    Ready(Option<ReadySet>),
    /// The buttons of a mouse that do actions while the app runs.
    AppButtons,
    /// One of those buttons, by its number.
    AppButton(u16),
    /// Lights that follow the screen, the sound or a sequence.
    FollowLights,
    /// The macros that a mouse stores.
    Macros,
    /// One of them.
    Macro(MacroId),
    /// A new one.
    NewMacro,
    /// What each knob of a keyboard does.
    Knobs,
    /// What the keys do that a keyboard keeps by itself.
    OwnKeys,
    /// The colour of each key.
    Colours,
    /// The rule that lets Device Center open a keyboard on Linux.
    Access,
    /// Trying what the sources leave open.
    Try(Trial),
}

/// The page the window shows. The connection page is not routed to: it is part of the device
/// page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    /// The list of devices.
    Home,
    /// The battery of every wireless device.
    Batteries,
    /// One device.
    Device(DeviceId),
    /// A page of one device.
    Sub(DeviceId, SubPage),
    /// A page about the keys of a mouse or keyboard on USB.
    Input(DeviceId, InputSub),
    /// The app's own settings.
    Settings,
    /// "Check my device": opened on this device's page, or in Settings (`None`), where the device is chosen.
    Check(Option<DeviceId>),
    /// A page of the scenes.
    Scenes(crate::scenes::ScenesPage),
    /// One colour on all mice and keyboards.
    OneColour,
    /// A page of the actions.
    Actions(crate::actions::ActionsPage),
    /// The Add a device page: scan and pair.
    AddDevice,
}
