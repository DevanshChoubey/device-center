//! Which buttons each mouse has, and which of them are changed.
//!
//! One table for each model, on its own evidence. A button is changed when two sources that do not depend on each other
//! agree on its number and on how it is changed, for this model or for a family it belongs to by the maker's own list.
//! One that nobody was seen to change on a real one of the model is not `tried`. Who and where, for every line:
//! `docs/research/input/remapping.md`.

use crate::input::keys::Layout;

/// A button: its number, its name, and why it is not changed.
pub(super) type Button = (u8, &'static str, Option<&'static str>);

/// Which profile is read and changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Profile {
    /// The stored one in use. The mouse is asked which it is, with this many bytes of arguments.
    Asked(u8),
    /// The stored one in use, which the mouse is asked for. Such a mouse may also lack buttons of its table.
    Found(Slots),
    /// The mouse stores one, and does not say so when asked.
    Only,
    /// What the mouse does now, wherever that is stored. Such a mouse is only read.
    Now,
}

/// How many profiles the maker's own list of models lets a mouse store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Slots {
    /// One. A mouse that refuses to say which is in use then uses that one.
    One,
    /// Several. One that refuses is asked which it has: if that is the first alone, it is that one.
    Several,
}

/// The layer that counts while a button for it is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Second {
    /// It is in the copy, and is not shown.
    Kept,
    /// The same, because mice of its kind answered with the other layer, or because reports of that disagree. An answer
    /// does not say which layer it is about.
    Unsure,
    /// It is changed: the maker's own list gives this mouse one, and two sources changed it on others.
    NotTried,
    /// It is changed, and somebody was seen to change it on this model.
    Tried,
}

impl Second {
    /// Whether it is shown and changed.
    pub(super) const fn is_open(self) -> bool {
        match self {
            Self::NotTried | Self::Tried => true,
            Self::Kept | Self::Unsure => false,
        }
    }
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
    /// The transaction id for its buttons, when it is not the one for its battery.
    pub(super) id: Option<u8>,
    /// Whether somebody was seen to change one on this model.
    pub(super) tried: bool,
    /// What is done with its second layer.
    pub(super) second: Second,
    /// Its buttons, in the order they are shown.
    pub(super) buttons: &'static [Button],
}

const MAIN: Option<&str> = Some("the main buttons and the wheel stay as they are");
const ONE: Option<&str> = Some("only one source changed this button on this mouse");
const UNSETTLED: Option<&str> = Some("the sources do not agree on what this button is");
const NO_EFFECT: Option<&str> =
    Some("this mouse stores a change of its buttons and does not use it");
const DROPPED: Option<&str> =
    Some("this mouse says yes to a change of its buttons and does not keep it");

pub(super) const YES: Option<&str> = None;

impl Mouse {
    /// A mouse with these buttons that is called by its first id. `tried` when somebody was seen to change a button of
    /// one.
    pub(super) const fn new(
        products: &'static [u16],
        tried: bool,
        buttons: &'static [Button],
    ) -> Self {
        let layout = match products {
            [first, ..] => Some(Layout::Razer(*first)),
            [] => None,
        };
        Self {
            products,
            layout,
            profile: Profile::Found(Slots::One),
            kind: Kind::Mouse,
            id: None,
            tried,
            second: Second::Kept,
            buttons,
        }
    }

    /// The same, for one whose second layer is changed.
    pub(super) const fn with_second(mut self, second: Second) -> Self {
        self.second = second;
        self
    }

    /// The same, for one whose buttons were changed with this transaction id.
    const fn with_id(mut self, id: u8) -> Self {
        self.id = Some(id);
        self
    }

    /// The same, for one that can store several profiles.
    const fn with_profiles(mut self) -> Self {
        self.profile = Profile::Found(Slots::Several);
        self
    }

    /// A keyboard with these keys, whose questions and changes announce `length` bytes of arguments. All of them can
    /// store several profiles.
    pub(super) const fn with_keys(self, length: u8) -> Self {
        let mut keyboard = self.with_profiles();
        keyboard.kind = Kind::Keyboard(length);
        keyboard
    }

    /// The same, for one that was seen not to know the question for its profile, and has one.
    const fn with_one_profile(mut self) -> Self {
        self.profile = Profile::Only;
        self
    }

    /// The same, for one whose buttons are only shown.
    pub(super) const fn only_read(mut self, profile: Profile) -> Self {
        self.layout = None;
        self.profile = profile;
        self
    }
}

pub(super) const TRIED: bool = true;
pub(super) const NOT_TRIED: bool = false;

const WHEEL_CLICK: Button = (0x03, "Wheel click", YES);
const BACK: Button = (0x04, "Back button", YES);
const FORWARD: Button = (0x05, "Forward button", YES);
const RIGHT_REAR: Button = (0x06, "Rear button on the right side", YES);
const RIGHT_FRONT: Button = (0x07, "Front button on the right side", YES);
const DPI_UP: Button = (0x0B, "DPI up button", YES);
const DPI_DOWN: Button = (0x0C, "DPI down button", YES);
const THUMB: Button = (0x0F, "Thumb button", YES);
const TILT_LEFT: Button = (0x34, "Wheel tilt left", YES);
const TILT_RIGHT: Button = (0x35, "Wheel tilt right", YES);
const DPI: Button = (0x60, "DPI button", YES);

/// The main buttons and the wheel, the buttons of `more`, and the steps of the wheel.
macro_rules! buttons {
    ($($more:expr),* $(,)?) => {
        &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            WHEEL_CLICK,
            $($more),*
        ]
    };
}

const FIVE: &[Button] = buttons![BACK, FORWARD];
const SIX: &[Button] = buttons![BACK, FORWARD, DPI];
const TWO_DPI: &[Button] = buttons![BACK, FORWARD, DPI_UP, DPI_DOWN];
/// For either hand.
const BOTH_SIDES: &[Button] = buttons![BACK, FORWARD, RIGHT_FRONT, RIGHT_REAR, DPI];
const BOTH_SIDES_TWO_DPI: &[Button] =
    buttons![BACK, FORWARD, RIGHT_FRONT, RIGHT_REAR, DPI_UP, DPI_DOWN];
const TILT: &[Button] = buttons![BACK, FORWARD, TILT_LEFT, TILT_RIGHT];
const TILT_DPI: &[Button] = buttons![BACK, FORWARD, TILT_LEFT, TILT_RIGHT, DPI];
const TILT_TWO_DPI: &[Button] = buttons![BACK, FORWARD, TILT_LEFT, TILT_RIGHT, DPI_UP, DPI_DOWN];
const BASILISK: &[Button] = buttons![
    BACK, FORWARD, THUMB, TILT_LEFT, TILT_RIGHT, DPI_UP, DPI_DOWN
];
const BASILISK_V3: &[Button] = buttons![BACK, FORWARD, THUMB, TILT_LEFT, TILT_RIGHT, DPI];
/// The sources do not agree which of the two buttons behind the wheel has which number.
const BASILISK_35K: &[Button] = buttons![
    BACK,
    FORWARD,
    THUMB,
    TILT_LEFT,
    TILT_RIGHT,
    (0x60, "Button behind the wheel, rear", UNSETTLED),
];

#[rustfmt::skip]
const NAGA_LEFT: &[Button] = buttons![
    TILT_LEFT, TILT_RIGHT, DPI_UP, DPI_DOWN,
    (0x40, "Side button 1", YES),
    (0x41, "Side button 2", YES),
    (0x42, "Side button 3", YES),
    (0x43, "Side button 4", YES),
    (0x44, "Side button 5", YES),
    (0x45, "Side button 6", YES),
    (0x46, "Side button 7", YES),
    (0x47, "Side button 8", YES),
    (0x48, "Side button 9", YES),
    (0x49, "Side button 10", YES),
    (0x4A, "Side button 11", YES),
    (0x4B, "Side button 12", YES),
];
#[rustfmt::skip]
const NAGA_CHROMA: &[Button] = buttons![
    BACK, FORWARD, TILT_LEFT, TILT_RIGHT, DPI,
    (0x40, "Side button 1", YES),
    (0x41, "Side button 2", YES),
    (0x42, "Side button 3", YES),
    (0x43, "Side button 4", YES),
    (0x44, "Side button 5", YES),
    (0x45, "Side button 6", YES),
    (0x46, "Side button 7", YES),
    (0x47, "Side button 8", YES),
    (0x48, "Side button 9", YES),
    (0x49, "Side button 10", YES),
    (0x4A, "Side button 11", YES),
    (0x4B, "Side button 12", YES),
];
#[rustfmt::skip]
const NAGA_TRINITY: &[Button] = &[
    (0x01, "Left button", MAIN), (0x02, "Right button", MAIN), (0x03, "Wheel click", DROPPED),
    (0x04, "Back button", DROPPED), (0x05, "Forward button", DROPPED),
    (0x34, "Wheel tilt left", DROPPED), (0x35, "Wheel tilt right", DROPPED),
    (0x40, "12-button plate, 1", DROPPED),
    (0x41, "12-button plate, 2", DROPPED),
    (0x42, "12-button plate, 3", DROPPED),
    (0x43, "12-button plate, 4", DROPPED),
    (0x44, "12-button plate, 5", DROPPED),
    (0x45, "12-button plate, 6", DROPPED),
    (0x46, "12-button plate, 7", DROPPED),
    (0x47, "12-button plate, 8", DROPPED),
    (0x48, "12-button plate, 9", DROPPED),
    (0x49, "12-button plate, 10", DROPPED),
    (0x4A, "12-button plate, 11", DROPPED),
    (0x4B, "12-button plate, 12", DROPPED),
    (0x50, "7-button plate, 1", DROPPED),
    (0x51, "7-button plate, 2", DROPPED),
    (0x52, "7-button plate, 3", DROPPED),
    (0x53, "7-button plate, 4", DROPPED),
    (0x54, "7-button plate, 5", DROPPED),
    (0x55, "7-button plate, 6", DROPPED),
    (0x56, "7-button plate, 7", DROPPED),
];
#[rustfmt::skip]
const NAGA_HEX: &[Button] = buttons![
    TILT_LEFT, TILT_RIGHT,
    (0x50, "Side button 1", YES),
    (0x51, "Side button 2", YES),
    (0x52, "Side button 3", YES),
    (0x53, "Side button 4", YES),
    (0x54, "Side button 5", YES),
    (0x55, "Side button 6", YES),
];
const DEATHADDER_V4: &[Button] = &[
    (0x01, "Left button", MAIN),
    (0x02, "Right button", MAIN),
    (0x03, "Wheel click", NO_EFFECT),
    (0x04, "Back button", NO_EFFECT),
    (0x05, "Forward button", NO_EFFECT),
];

#[rustfmt::skip]
pub(super) static MICE: &[Mouse] = &[
    Mouse {
        products: &[0x00AA, 0x00AB],
        layout: Some(Layout::BasiliskV3Pro),
        profile: Profile::Asked(2),
        kind: Kind::Mouse,
        id: None,
        tried: true,
        second: Second::NotTried,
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
        id: None,
        tried: true,
        second: Second::NotTried,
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
        id: None,
        tried: true,
        second: Second::NotTried,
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
        id: None,
        tried: true,
        second: Second::NotTried,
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
        id: None,
        tried: true,
        second: Second::NotTried,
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
            (0x50, "6-button plate, 1", YES),
            (0x51, "6-button plate, 2", YES),
            (0x52, "6-button plate, 3", YES),
            (0x53, "6-button plate, 4", YES),
            (0x54, "6-button plate, 5", YES),
            (0x55, "6-button plate, 6", YES),
            (0x05, "2-button plate, 1", YES),
            (0x04, "2-button plate, 2", YES),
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
        id: None,
        tried: true,
        second: Second::Tried,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", YES),
            (0x34, "Wheel tilt left", YES),
            (0x35, "Wheel tilt right", YES),
            (0x0B, "Front button at the left button", YES),
            (0x0C, "Rear button at the left button", YES),
            (0x40, "Side button 1", YES),
            (0x41, "Side button 2", YES),
            (0x42, "Side button 3", YES),
            (0x43, "Side button 4", YES),
            (0x44, "Side button 5", YES),
            (0x45, "Side button 6", YES),
            (0x46, "Side button 7", YES),
            (0x47, "Side button 8", YES),
            (0x48, "Side button 9", YES),
            (0x49, "Side button 10", YES),
            (0x4A, "Side button 11", YES),
            (0x4B, "Side button 12", YES),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
        ],
    },
    Mouse {
        products: &[0x00C0, 0x00C1],
        layout: Some(Layout::ViperV3Pro),
        profile: Profile::Only,
        kind: Kind::Mouse,
        id: None,
        tried: true,
        second: Second::Unsure,
        buttons: &[
            (0x01, "Left button", MAIN),
            (0x02, "Right button", MAIN),
            (0x03, "Wheel click", YES),
            (0x04, "Back button", YES),
            (0x05, "Forward button", YES),
            (0x60, "DPI button", YES),
            (0x09, "Wheel up", MAIN),
            (0x0A, "Wheel down", MAIN),
        ],
    },
    // Viper V2 Pro, Viper V3 Pro SE, Viper Mini SE. Pro Click V2 Vertical.
    Mouse::new(&[0x00A5, 0x00A6], TRIED, SIX).with_one_profile().with_second(Second::Unsure),
    Mouse::new(&[0x00DE, 0x00DF], TRIED, SIX).with_one_profile().with_second(Second::Tried),
    Mouse::new(&[0x009E, 0x009F], TRIED, SIX).with_one_profile().with_second(Second::Unsure),
    Mouse::new(&[0x00C7, 0x00C8], TRIED, SIX).with_one_profile().with_second(Second::NotTried),
    // Viper V3 HyperSpeed, Viper V4 Pro, Viper Mini. A real Viper Mini tells the layer that was written last, whichever it is
    // asked for, and one project saw the same on a Viper V3 Pro (OpenMouse da38edb5, `src/razer/codec.ts` L120-L127). freenapse
    // says that its author changed both layers on one. So a Viper has a second layer here only where its owner was seen to change it
    // and nobody saw it fail: the V3 Pro SE and the V4 Pro.
    Mouse::new(&[0x00B8], TRIED, SIX).with_second(Second::Unsure),
    Mouse::new(&[0x00E5, 0x00E6], TRIED, SIX).with_second(Second::Tried),
    Mouse::new(&[0x008A], TRIED, SIX).with_second(Second::Unsure),
    // Viper, Viper Ultimate, Viper 8KHz.
    Mouse::new(&[0x0078], NOT_TRIED, BOTH_SIDES).with_second(Second::Unsure),
    Mouse::new(&[0x007A, 0x007B], TRIED, BOTH_SIDES).with_profiles().with_second(Second::Unsure),
    Mouse::new(&[0x0091], TRIED, BOTH_SIDES).with_profiles().with_second(Second::Unsure),
    // DeathAdder V2, V2 Pro, V2 X HyperSpeed.
    Mouse::new(&[0x0084], NOT_TRIED, TWO_DPI).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x007C, 0x007D], TRIED, TWO_DPI).with_profiles().with_id(0x1F).with_second(Second::NotTried),
    Mouse::new(&[0x009C], TRIED, TWO_DPI).with_second(Second::NotTried),
    // DeathAdder V2 Mini, V3, V3 Pro with its two receivers, V3 HyperSpeed.
    Mouse::new(&[0x008C], NOT_TRIED, SIX).with_second(Second::NotTried),
    Mouse::new(&[0x00B2], TRIED, SIX).with_second(Second::NotTried),
    Mouse::new(&[0x00B6, 0x00B7], TRIED, SIX).with_second(Second::Tried),
    Mouse::new(&[0x00C2, 0x00C3], NOT_TRIED, SIX).with_second(Second::NotTried),
    Mouse::new(&[0x00C4, 0x00C5], NOT_TRIED, SIX).with_second(Second::NotTried),
    // DeathAdder Essential.
    Mouse::new(&[0x0098], TRIED, FIVE).with_second(Second::NotTried),
    // DeathAdder V4 Pro.
    Mouse::new(&[0x00BE, 0x00BF], TRIED, DEATHADDER_V4).only_read(Profile::Now),
    // Cobra, Cobra Pro, Cobra HyperSpeed.
    Mouse::new(&[0x00A3], NOT_TRIED, SIX).with_second(Second::NotTried),
    Mouse::new(&[0x00AF, 0x00B0], NOT_TRIED, FIVE).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x00DA, 0x00DB], NOT_TRIED, FIVE).with_profiles().with_second(Second::NotTried),
    // Basilisk, Basilisk Essential, X HyperSpeed, V2, Ultimate.
    Mouse::new(&[0x0064], NOT_TRIED, buttons![BACK, FORWARD, THUMB, DPI_UP, DPI_DOWN]).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x0065], NOT_TRIED, buttons![BACK, FORWARD, THUMB, DPI_UP]).with_second(Second::NotTried),
    Mouse::new(&[0x0083], NOT_TRIED, SIX).with_second(Second::NotTried),
    Mouse::new(&[0x0085], TRIED, BASILISK).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x0086, 0x0088], NOT_TRIED, BASILISK).with_profiles().with_second(Second::NotTried),
    // Basilisk V3, V3 35K, V3 Pro 35K Phantom Green Edition.
    Mouse::new(&[0x0099], TRIED, BASILISK_V3).with_profiles().with_second(Second::Tried),
    Mouse::new(&[0x00CB], TRIED, BASILISK_35K).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x00D6, 0x00D7], NOT_TRIED, BASILISK_35K).with_profiles().with_second(Second::NotTried),
    // Basilisk V3 X HyperSpeed.
    Mouse::new(&[0x00B9], TRIED, buttons![BACK, FORWARD, DPI, (0x39, "Thumb button", ONE)]).with_second(Second::NotTried),
    // Basilisk Mobile.
    Mouse::new(&[0x00D3, 0x00D4], TRIED, buttons![
        BACK, FORWARD, TILT_LEFT, TILT_RIGHT, (0x80, "Side button 128", ONE),
    ]).with_second(Second::NotTried),
    // Basilisk V4 HyperSpeed, Basilisk V4 Pro.
    Mouse::new(&[0x00EA], TRIED, buttons![
        BACK, FORWARD, (0x80, "Front side button", YES), (0x39, "Thumb button", YES), TILT_LEFT, TILT_RIGHT,
        (0x0E, "Button on the underside", UNSETTLED),
    ]).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x00E2, 0x00E3], TRIED, buttons![
        BACK, FORWARD, (0x80, "Front side button", YES), (0x39, "Thumb button", YES), TILT_LEFT, TILT_RIGHT, DPI,
    ]).with_profiles().with_second(Second::NotTried),
    // Naga Chroma, Naga Hex V2, Naga Trinity, Naga Left Handed Edition.
    Mouse::new(&[0x0053], NOT_TRIED, NAGA_CHROMA).with_second(Second::NotTried),
    Mouse::new(&[0x0050], NOT_TRIED, NAGA_HEX).with_second(Second::NotTried),
    Mouse::new(&[0x0067], TRIED, NAGA_TRINITY).only_read(Profile::Asked(1)),
    Mouse::new(&[0x008D], NOT_TRIED, NAGA_LEFT).with_profiles().with_second(Second::NotTried),
    // Lancehead, its Tournament Edition, Lancehead Wireless.
    Mouse::new(&[0x0059, 0x005A], NOT_TRIED, BOTH_SIDES_TWO_DPI).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x0060], NOT_TRIED, BOTH_SIDES_TWO_DPI).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x006F, 0x0070], NOT_TRIED, BOTH_SIDES_TWO_DPI).with_profiles().with_second(Second::NotTried),
    // Mamba Tournament Edition, Mamba Elite, Mamba Wireless.
    Mouse::new(&[0x0046], NOT_TRIED, TILT_TWO_DPI).with_second(Second::NotTried),
    Mouse::new(&[0x006C], NOT_TRIED, TILT_TWO_DPI).with_profiles().with_second(Second::NotTried),
    Mouse::new(&[0x0072, 0x0073], NOT_TRIED, TWO_DPI).with_profiles().with_second(Second::NotTried),
    // Atheris, Orochi V2 and its later receiver.
    Mouse::new(&[0x0062], NOT_TRIED, buttons![BACK, FORWARD, (0x0B, "DPI button", YES)]).with_second(Second::NotTried),
    Mouse::new(&[0x0094], NOT_TRIED, SIX).with_second(Second::NotTried),
    Mouse::new(&[0x00E0], NOT_TRIED, SIX).with_second(Second::NotTried),
    // Pro Click, Pro Click Mini, Pro Click V2.
    Mouse::new(&[0x0077, 0x0080], NOT_TRIED, TILT_DPI).with_second(Second::NotTried),
    Mouse::new(&[0x009A], NOT_TRIED, TILT).with_second(Second::NotTried),
    Mouse::new(&[0x00D0, 0x00D1], NOT_TRIED, SIX).with_second(Second::NotTried),
];
