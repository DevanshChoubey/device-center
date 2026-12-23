//! Which buttons each mouse has, and which of them are changed.
//!
//! One table for each model, on its own evidence: a model that nobody read is not here, however alike it looks. A
//! button is changed only when two projects that do not depend on each other changed buttons of this model or list
//! it as one to change, and at least one of them did it on a real mouse and read it back. Who and where, for every
//! line: `docs/research/input/remapping.md`.

use crate::input::keys::Layout;

/// A button: its number, its name, and why it is not changed.
pub(super) type Button = (u8, &'static str, Option<&'static str>);

/// Which profile is read and changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Profile {
    /// The stored one in use. The mouse is asked which it is, with this many bytes of arguments.
    Asked(u8),
    /// The mouse stores one, and does not say so when asked.
    Only,
    /// What the mouse does now, wherever that is stored. Such a mouse is only read.
    Now,
}

/// What kind of device it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Mouse,
    /// A keyboard, and how many bytes of arguments its questions and changes announce.
    Keyboard(u8),
}

/// One model: a mouse, or a keyboard, which has keys where a mouse has buttons.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Mouse {
    /// Its USB product ids.
    pub(super) products: &'static [u16],
    /// What its backups are called; `None` when no button of it is changed.
    pub(super) layout: Option<Layout>,
    pub(super) profile: Profile,
    pub(super) kind: Kind,
    /// Its buttons, in the order they are shown.
    pub(super) buttons: &'static [Button],
}

const MAIN: Option<&str> = Some("the main buttons and the wheel stay as they are");
const ONE: Option<&str> = Some("only one source changed this button on this mouse");
const UNSETTLED: Option<&str> = Some("the sources do not agree on what this button is");
const LATE: Option<&str> =
    Some("the sources do not agree on whether a change to this button works at once");
const MODEL: Option<&str> = Some("only one source changed the buttons of this mouse");

pub(super) const YES: Option<&str> = None;

pub(super) static MICE: &[Mouse] = &[
    Mouse {
        products: &[0x00AA, 0x00AB],
        layout: Some(Layout::BasiliskV3Pro),
        profile: Profile::Asked(2),
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", YES),
            (0x04, "Back button", YES),
            (0x05, "Forward button", YES),
            (0x0F, "Thumb button", YES),
            (0x34, "Wheel tilt left", YES),
            (0x35, "Wheel tilt right", YES),
            (0x60, "DPI button", YES),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
            (0x6A, "Wheel mode button", UNSETTLED),
            (0x0E, "Profile button", UNSETTLED),
        ],
    },
    Mouse {
        products: &[0x00CC, 0x00CD],
        layout: Some(Layout::BasiliskV3Pro35k),
        profile: Profile::Asked(1),
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", YES),
            (0x04, "Back button", YES),
            (0x05, "Forward button", YES),
            (0x0F, "Thumb button", YES),
            (0x34, "Wheel tilt left", YES),
            (0x35, "Wheel tilt right", YES),
            (0x60, "Button behind the wheel, rear", UNSETTLED),
            (0x6A, "Button behind the wheel, front", UNSETTLED),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
            (0x0E, "Profile button", UNSETTLED),
        ],
    },
    Mouse {
        products: &[0x008F, 0x0090],
        layout: Some(Layout::NagaPro),
        profile: Profile::Asked(1),
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", YES),
            (0x34, "Wheel tilt left", YES),
            (0x35, "Wheel tilt right", YES),
            (0x05, "2-button plate, front", YES),
            (0x04, "2-button plate, rear", YES),
            (0x50, "6-button plate, 1", YES),
            (0x51, "6-button plate, 2", YES),
            (0x52, "6-button plate, 3", YES),
            (0x53, "6-button plate, 4", YES),
            (0x54, "6-button plate, 5", YES),
            (0x55, "6-button plate, 6", YES),
            (0x40, "12-button plate, 1", YES),
            (0x41, "12-button plate, 2", YES),
            (0x42, "12-button plate, 3", YES),
            (0x43, "12-button plate, 4", YES),
            (0x44, "12-button plate, 5", YES),
            (0x45, "12-button plate, 6", YES),
            (0x46, "12-button plate, 7", YES),
            (0x47, "12-button plate, 8", YES),
            (0x48, "12-button plate, 9", YES),
            (0x49, "12-button plate, 10", YES),
            (0x4A, "12-button plate, 11", YES),
            (0x4B, "12-button plate, 12", YES),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
            (0x0B, "DPI up button", ONE),
            (0x0C, "DPI down button", ONE),
            (0x0E, "Profile button", ONE),
        ],
    },
    Mouse {
        products: &[0x00A7, 0x00A8],
        layout: Some(Layout::NagaV2Pro),
        profile: Profile::Asked(1),
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", YES),
            (0x34, "Wheel tilt left", YES),
            (0x35, "Wheel tilt right", YES),
            (0x05, "2-button plate, front", YES),
            (0x04, "2-button plate, rear", YES),
            (0x50, "6-button plate, 1", YES),
            (0x51, "6-button plate, 2", YES),
            (0x52, "6-button plate, 3", YES),
            (0x53, "6-button plate, 4", YES),
            (0x54, "6-button plate, 5", YES),
            (0x55, "6-button plate, 6", YES),
            (0x40, "12-button plate, 1", YES),
            (0x41, "12-button plate, 2", YES),
            (0x42, "12-button plate, 3", YES),
            (0x43, "12-button plate, 4", YES),
            (0x44, "12-button plate, 5", YES),
            (0x45, "12-button plate, 6", YES),
            (0x46, "12-button plate, 7", YES),
            (0x47, "12-button plate, 8", YES),
            (0x48, "12-button plate, 9", YES),
            (0x49, "12-button plate, 10", YES),
            (0x4A, "12-button plate, 11", YES),
            (0x4B, "12-button plate, 12", YES),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
            (0x60, "DPI button", ONE),
            (0x6D, "Wheel mode button", ONE),
            (0x0E, "Profile button", ONE),
        ],
    },
    Mouse {
        products: &[0x00E7, 0x00E8],
        layout: Some(Layout::NagaV3Pro),
        profile: Profile::Asked(1),
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", YES),
            (0x34, "Wheel tilt left", YES),
            (0x35, "Wheel tilt right", YES),
            (0x40, "12-button plate, 1", YES),
            (0x41, "12-button plate, 2", YES),
            (0x42, "12-button plate, 3", YES),
            (0x43, "12-button plate, 4", YES),
            (0x44, "12-button plate, 5", YES),
            (0x45, "12-button plate, 6", YES),
            (0x46, "12-button plate, 7", YES),
            (0x47, "12-button plate, 8", YES),
            (0x48, "12-button plate, 9", YES),
            (0x49, "12-button plate, 10", YES),
            (0x4A, "12-button plate, 11", YES),
            (0x4B, "12-button plate, 12", YES),
            (0x50, "6-button plate, 1", ONE),
            (0x51, "6-button plate, 2", ONE),
            (0x52, "6-button plate, 3", ONE),
            (0x53, "6-button plate, 4", ONE),
            (0x54, "6-button plate, 5", ONE),
            (0x55, "6-button plate, 6", ONE),
            (0x05, "2-button plate, 1", ONE),
            (0x04, "2-button plate, 2", ONE),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
            (0x0B, "Front button at the left button", ONE),
            (0x0C, "Rear button at the left button", ONE),
            (0x39, "Button 57", UNSETTLED),
            (0x6A, "Front button at the wheel", ONE),
            (0x80, "Rear button at the wheel", ONE),
            (0x0E, "Profile button", ONE),
        ],
    },
    Mouse {
        products: &[0x00B4],
        layout: Some(Layout::NagaV2HyperSpeed),
        profile: Profile::Only,
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", ONE),
            (0x34, "Wheel tilt left", YES),
            (0x35, "Wheel tilt right", YES),
            (0x0B, "Front button at the left button", YES),
            (0x0C, "Rear button at the left button", YES),
            (0x40, "Side button 1", LATE),
            (0x41, "Side button 2", LATE),
            (0x42, "Side button 3", LATE),
            (0x43, "Side button 4", LATE),
            (0x44, "Side button 5", LATE),
            (0x45, "Side button 6", LATE),
            (0x46, "Side button 7", LATE),
            (0x47, "Side button 8", LATE),
            (0x48, "Side button 9", LATE),
            (0x49, "Side button 10", LATE),
            (0x4A, "Side button 11", LATE),
            (0x4B, "Side button 12", LATE),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
        ],
    },
    Mouse {
        products: &[0x00C0, 0x00C1],
        layout: Some(Layout::ViperV3Pro),
        profile: Profile::Only,
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", YES),
            (0x04, "Back button", YES),
            (0x05, "Forward button", YES),
            (0x60, "DPI button", ONE),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
        ],
    },
    Mouse {
        products: &[0x00A5, 0x00A6],
        layout: None,
        profile: Profile::Only,
        kind: Kind::Mouse,
        // Its wheel answers with nothing stored, and scrolls.
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", MODEL),
            (0x04, "Back button", MODEL),
            (0x05, "Forward button", MODEL),
            (0x60, "DPI button", MODEL),
        ],
    },
    // Viper V3 Pro SE, Viper Mini SE by its receiver, Pro Click V2 Vertical by its receiver.
    Mouse {
        products: &[0x00DE, 0x00DF, 0x009F, 0x00C8],
        layout: None,
        profile: Profile::Only,
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", MODEL),
            (0x04, "Back button", MODEL),
            (0x05, "Forward button", MODEL),
            (0x60, "DPI button", MODEL),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
        ],
    },
    // Basilisk V4 HyperSpeed by its receiver.
    Mouse {
        products: &[0x00EA],
        layout: None,
        profile: Profile::Now,
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", MODEL),
            (0x04, "Back button", MODEL),
            (0x05, "Forward button", MODEL),
            (0x80, "Front side button", MODEL),
            (0x39, "Thumb button", MODEL),
            (0x34, "Wheel tilt left", MODEL),
            (0x35, "Wheel tilt right", MODEL),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
            (0x0E, "Button on the underside", MODEL),
        ],
    },
    // Basilisk V3 X HyperSpeed.
    Mouse {
        products: &[0x00B9],
        layout: None,
        profile: Profile::Now,
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", MODEL),
            (0x04, "Back button", MODEL),
            (0x05, "Forward button", MODEL),
            (0x39, "Thumb button", MODEL),
            (0x60, "DPI button", MODEL),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
        ],
    },
    // Basilisk Mobile.
    Mouse {
        products: &[0x00D3, 0x00D4],
        layout: None,
        profile: Profile::Now,
        kind: Kind::Mouse,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", MODEL),
            (0x04, "Back button", MODEL),
            (0x05, "Forward button", MODEL),
            (0x80, "Side button 128", MODEL),
            (0x34, "Wheel tilt left", MODEL),
            (0x35, "Wheel tilt right", MODEL),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
        ],
    },
];
