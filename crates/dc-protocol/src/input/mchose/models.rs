//! The MCHOSE mice and receivers, with where their ids and limits come from.
//!
//! derived-upstream. Ids of the mice by cable, and the numbers they give themselves: the maker's list as read by
//! `HifumiDaisuki01/MchoseBatteryTray` `1e20f9b6`, `src/MouseCatalog.cs` (its `PROTOCOL.md` names the file of M HUB),
//! and by `Fri-eren/MouseNest` `8b186736`, `docs/MCHOSE_PROTOCOL_NOTES.md`, section 3. They agree on every id used
//! here. The first A5 and AX5: `Wangpinglan/mchose-linux` `5f5ad5fa`, `PROTOCOL.md`. More: `docs/input-id-audit.md`.
//!
//! Every known source puts the maker's collection on the third USB interface, and the keys on the second.

use std::time::Duration;

use dc_core::input::InputField;

use super::super::{Channel, Family, Kind, Model, Plug};
use crate::sources;
use crate::wire::Basis;

use super::{A5, G3, HUB, V3, a5, g3, hub, v3};

/// The interface with the maker's collection.
const INTERFACE: u8 = 2;
/// MCHOSE's own vendor id.
pub(super) const OWN: u16 = 0x3837;
/// The older one, of the maker of the chip. Other products have it too.
pub(super) const REALTEK: u16 = 0x5253;
/// The one of the first A5 and AX5.
pub(super) const FIRST: u16 = 0x2023;

const fn model(ids: (u16, u16), name: &'static str, plug: Plug, variant: u8) -> Model {
    let (usage, channel, wait) = match variant {
        HUB => ((0xFF01, 1), Channel::Numbered(hub::REPORTS), hub::WAIT),
        G3 => (
            (0xFF01, 0x10),
            Channel::Interrupt {
                reports: g3::REPORTS,
                limit: g3::LIMIT,
            },
            Duration::ZERO,
        ),
        V3 => (
            (0xFF01, 1),
            Channel::Interrupt {
                reports: v3::REPORTS,
                limit: v3::LIMIT,
            },
            Duration::ZERO,
        ),
        _ => ((0xFFFF, 0), Channel::Feature(a5::LENGTH), a5::WAIT),
    };
    Model {
        vendor: ids.0,
        product: ids.1,
        maker: "MCHOSE",
        name,
        kind: Kind::Mouse,
        plug,
        family: Family::Mchose,
        interface: INTERFACE,
        usage,
        channel,
        variant,
        charging: true,
        wait,
    }
}

const fn cable(vendor: u16, product: u16, name: &'static str, variant: u8) -> Model {
    model((vendor, product), name, Plug::Cable, variant)
}

const fn receiver(vendor: u16, product: u16, name: &'static str, variant: u8) -> Model {
    model((vendor, product), name, Plug::Receiver, variant)
}

/// Every mouse and receiver.
#[rustfmt::skip]
pub const MODELS: &[Model] = &[
    // L7, M7, A7, A7 V2 and K7.
    cable(REALTEK, 0x0010, "A7 Pro", HUB),
    cable(REALTEK, 0x0011, "A7 Ultra", HUB),
    cable(REALTEK, 0x1011, "A7 Ultra", HUB),
    cable(REALTEK, 0x0020, "M7", HUB),
    cable(REALTEK, 0x0030, "M7 Pro", HUB),
    cable(REALTEK, 0x0031, "M7 Ultra", HUB),
    cable(REALTEK, 0x0070, "A7", HUB),
    cable(REALTEK, 0x00A1, "AX5 V2", HUB),
    cable(REALTEK, 0x00B0, "L7 Pro", HUB),
    cable(REALTEK, 0x00B1, "L7 Ultra", HUB),
    cable(REALTEK, 0x00C0, "L7", HUB),
    cable(OWN, 0x1101, "A5 V2 Ultra", HUB),
    cable(OWN, 0x4010, "AX5 V2", HUB),
    cable(OWN, 0x4011, "A7X Ultra", HUB),
    cable(OWN, 0x4015, "L7 Pro+", HUB),
    cable(OWN, 0x4016, "L7 Ultra+", HUB),
    cable(OWN, 0x4018, "A7 V2 Pro", HUB),
    cable(OWN, 0x4019, "A7 V2 Ultra", HUB),
    cable(OWN, 0x4021, "A7 V2 Ultra+", HUB),
    cable(OWN, 0x4022, "A5 V3", HUB),
    cable(OWN, 0x4023, "A7 V2 Pro+", HUB),
    cable(OWN, 0x4110, "A7 Ultra (RE)", HUB),
    cable(OWN, 0x4150, "K7 Ultra", HUB),
    receiver(REALTEK, 0x1020, "8K receiver", HUB),
    receiver(REALTEK, 0x1021, "1K receiver", HUB),
    receiver(OWN, 0x1001, "K7 Ultra receiver", HUB),
    receiver(OWN, 0x1009, "A7X Ultra receiver", HUB),
    receiver(OWN, 0x100A, "1K receiver", HUB),
    receiver(OWN, 0x100B, "8K receiver", HUB),
    receiver(OWN, 0x100C, "receiver", HUB),
    // G3 V2 and A7e.
    cable(OWN, 0x418C, "G3 V2", G3),
    receiver(OWN, 0x4245, "G3 V2", G3),
    cable(OWN, 0x4012, "A7e", G3),
    cable(OWN, 0x4013, "A7e Pro", G3),
    // V3.
    cable(OWN, 0x4026, "A5 V3 Ultra+", V3),
    cable(OWN, 0x4027, "K7 V2 Pro+", V3),
    cable(OWN, 0x4028, "K7 V2 Ultra+", V3),
    cable(OWN, 0x4029, "G3 V3", V3),
    cable(OWN, 0x402A, "V7", V3),
    cable(OWN, 0x4030, "A7 V3", V3),
    cable(OWN, 0x4031, "A7 V3 Pro", V3),
    cable(OWN, 0x4032, "A7 V3 Pro+", V3),
    cable(OWN, 0x4033, "A7 V3 Ultra+", V3),
    cable(OWN, 0x4034, "A5 V3 Ultra+ (3955)", V3),
    cable(OWN, 0x4035, "A5 V3 Pro", V3),
    cable(OWN, 0x4036, "R7 Ultra", V3),
    cable(OWN, 0x4037, "K5 Pro", V3),
    cable(OWN, 0x4038, "K5 Ultra", V3),
    cable(OWN, 0x403A, "A7 V3-X", V3),
    cable(OWN, 0x403B, "K7 V2 Pro", V3),
    cable(OWN, 0x403C, "K7 V2 Ultra", V3),
    cable(OWN, 0x403D, "A7 V3 Ultra", V3),
    cable(OWN, 0x403E, "V7 Pro", V3),
    cable(OWN, 0x403F, "A7 V3 Magnetic", V3),
    cable(OWN, 0x4040, "K5 V2", V3),
    receiver(OWN, 0x1014, "receiver of a V3 mouse", V3),
    receiver(OWN, 0x1016, "1K receiver of a V3 mouse", V3),
    receiver(OWN, 0x1018, "8K receiver of a V3 mouse", V3),
    receiver(OWN, 0x101C, "receiver of a V3 mouse", V3),
    receiver(OWN, 0x101D, "receiver of a V3 mouse", V3),
    // The first A5 and AX5.
    cable(FIRST, 0xF017, "A5 Pro", A5),
    cable(FIRST, 0xF019, "A5 Pro Max", A5),
    cable(FIRST, 0xF026, "AX5 Pro", A5),
    cable(FIRST, 0xF022, "AX5 Pro Max", A5),
    receiver(FIRST, 0xF013, "1K receiver of an A5", A5),
    receiver(FIRST, 0xF015, "4K receiver of an A5", A5),
    receiver(FIRST, 0xF024, "receiver of an AX5", A5),
];

/// The ids of which a source shows what is on interface 2: nothing but the maker's collections, so nothing that is typed.
/// Of every other id it is not known, and `docs/input-id-audit.md` lists them.
#[rustfmt::skip]
pub(super) const WITHOUT_KEYS: &[((u16, u16), &str)] = &[
    ((REALTEK, 0x1020), linux!("PROTOCOL.md#L18")),
    ((REALTEK, 0x1021), "https://github.com/LORQAQ/mchose-tray/blob/a40465a130ed9b33f61ae1283c6cdbb08b7267c7/docs/PROTOCOL.md#L39"),
    ((OWN, 0x1001), "https://github.com/aipno/mchose-linux/blob/6711102e7ef0ffa5784e4d563a247228f98af591/docs/PROTOCOL.md#L21"),
    ((OWN, 0x418C), G3_INTERFACES),
    ((OWN, 0x4245), G3_INTERFACES),
    ((FIRST, 0xF015), wang!("PROTOCOL.md#L195")),
];
/// The receivers that have no rule on Linux, and what shows that each is a mouse's own and not one that keyboards use, too. The
/// program that opens an interface which may have keys on it takes no receiver that is not here (`dc-mouse-helper`). Left out:
/// 101C and 101D, of which there is no more than the number in the list of receivers of M HUB's page for mice.
#[rustfmt::skip]
pub static RECEIVERS: &[(u16, u16, &str)] = &[
    (OWN, 0x1009, "M HUB has it for the A7X Ultra: `MathieuRDG/mchose-linux` `c300c302`, `mchose.py` 56; `Fri-eren/MouseNest` `8b186736`, `docs/MCHOSE_PROTOCOL_NOTES.md` 80"),
    (OWN, 0x100A, "M HUB has it for the A7 V2 Pro: `HifumiDaisuki01/MchoseBatteryTray` `1e20f9b6`, `PROTOCOL.md` 14; the receiver of an A7 V2 Pro: `Fransice/dsh-mchose-battery` `8e1d7485`, `README.md` 39"),
    (OWN, 0x100B, "M HUB has it for the A7 V2 Pro: `HifumiDaisuki01/MchoseBatteryTray` `1e20f9b6`, `PROTOCOL.md` 14; an A7 V2 Ultra+ used behind it: `OpenMouse` `da38edb5`, `docs/mchose-protocol.md` 573"),
    (OWN, 0x100C, "M HUB has it for the A5 V2 Ultra and the G3 Ultra 4K: `Fri-eren/MouseNest` `8b186736`, `docs/MCHOSE_PROTOCOL_NOTES.md` 83, 85"),
    (OWN, 0x1014, "M HUB has it for twelve mice: `Vex9th/mouse-control` `f59925ac`, `docs/MCHOSE_PROTOCOL.md` 42-53; a K7 V2 Ultra+ used behind it: `mitsimi/mchose-tray` `f76a748b`, `PROTOCOL.md` 9"),
    (OWN, 0x1016, "M HUB has it for the V7 and the G3 V3: `Vex9th/mouse-control` `f59925ac`, `docs/MCHOSE_PROTOCOL.md` 54, 55; a V7 used behind it: `daenmax/mchose-v7-tray-battery` `68273e91`, `README.md` 177"),
    (OWN, 0x1018, "M HUB has it for twelve mice: `Vex9th/mouse-control` `f59925ac`, `docs/MCHOSE_PROTOCOL.md` 42-53; an A7 V3 Ultra+ recorded behind it: `OpenMouse` `da38edb5`, `docs/mchose-protocol.md` 743"),
    (FIRST, 0xF013, "MCHOSE's own table has it for the A5 Pro and A5 Pro Max: `Wangpinglan/mchose-linux` `5f5ad5fa`, `PROTOCOL.md` 18, 19; an A5 Pro Max used behind it: `OpenMouse` `da38edb5`, `docs/mchose-a5-gen1.md` 13"),
    (FIRST, 0xF024, "MCHOSE's own table has it for the AX5 Pro and AX5 Pro Max: `Wangpinglan/mchose-linux` `5f5ad5fa`, `PROTOCOL.md` 20, 21"),
];

/// Whether on Linux the helper program asks `model`. Not a G3 mouse: its input reports have no number, so a key could not be
/// told from an answer.
pub(super) fn through_helper(model: &Model) -> bool {
    let ids = (model.vendor, model.product);
    let a_mouse = match model.plug {
        Plug::Cable => true,
        Plug::Receiver => RECEIVERS.iter().any(|r| (r.0, r.1) == ids),
        Plug::Bluetooth => false,
    };
    model.variant != G3 && a_mouse && keys_not_known(model)
}

/// What is on each of the three interfaces of a G3 V2 and of its receiver.
const G3_INTERFACES: &str = "https://github.com/hadoooooouken/M-RustHub/blob/af046a5e94bd7a8bc1897c24fc2b1609f703a496/docs/protocol_buttons.md#L21";

/// Whether no source shows that what is typed stays off the interface of `model`.
pub(super) fn keys_not_known(model: &Model) -> bool {
    let ids = (model.vendor, model.product);
    WITHOUT_KEYS.iter().all(|(known, _)| *known != ids)
}

/// Heights above the pad at which a mouse stops following, as it counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lift {
    /// 1 and 2 are 1 and 2 mm.
    Two,
    /// 0, 1 and 2 are 0.7, 1 and 2 mm.
    Three,
    /// No source settles them.
    Unknown,
}

/// What a mouse whose settings can be changed has.
#[derive(Debug, Clone, Copy)]
pub(super) struct Traits {
    /// Its own number: what it says in its answers, or its USB id.
    pub(super) product: u16,
    /// The highest resolution, when a source says it.
    pub(super) dpi: Option<u16>,
    pub(super) lift: Lift,
    /// What somebody is known to have changed on a real one ([`Tried`]).
    pub(super) tried: Tried,
    /// Where the limits of this model are said ([`Traits::basis`]).
    sources: [&'static str; 2],
}

/// A set of settings and, as [`BUTTONS`], its buttons.
pub(super) type Tried = u16;
const DPI: Tried = 1;
const RATE: Tried = 1 << 1;
const LIFT: Tried = 1 << 2;
const SLEEP: Tried = 1 << 3;
const DEBOUNCE: Tried = 1 << 4;
const STRAIGHT: Tried = 1 << 5;
const SCROLL: Tried = 1 << 6;
/// What its buttons do.
pub(super) const BUTTONS: Tried = 1 << 7;
const SYNC: Tried = 1 << 8;
const RIPPLE: Tried = 1 << 9;
const ANGLE: Tried = 1 << 10;
const MODE: Tried = 1 << 11;
/// All that a G3 V2 has.
const OF_G3: Tried = DPI | RATE | SLEEP | DEBOUNCE | STRAIGHT | SCROLL;
/// All that a mouse of [`HUB`] has, but the angle and the mode of its sensor.
const OF_HUB: Tried = DPI | RATE | LIFT | SLEEP | DEBOUNCE | STRAIGHT | SYNC | RIPPLE;

/// The bit of `field`; 0 for one that these mice do not have.
fn bit(field: InputField) -> Tried {
    let all = [
        (InputField::DpiStages, DPI),
        (InputField::PollingRate, RATE),
        (InputField::LiftOff, LIFT),
        (InputField::SleepAfter, SLEEP),
        (InputField::Debounce, DEBOUNCE),
        (InputField::StraightLines, STRAIGHT),
        (InputField::MotionSync, SYNC),
        (InputField::RippleControl, RIPPLE),
        (InputField::SensorAngle, ANGLE),
        (InputField::SensorMode, MODE),
        (InputField::ScrollReversed, SCROLL),
    ];
    let mut all = all.into_iter();
    all.find(|(f, _)| *f == field).map_or(0, |(_, bit)| bit)
}

impl Traits {
    /// What the limits of this model rest on.
    pub(super) fn basis(&self) -> Basis {
        sources::basis(self.product, "the settings of the model", self.sources)
    }

    /// Whether somebody is known to have changed `field` on a real mouse of this model.
    pub(super) fn is_tried(&self, field: InputField) -> bool {
        self.tried & bit(field) != 0
    }
}

macro_rules! linux {
    ($rest:literal) => {
        concat!(
            "https://github.com/alexfrih/mchose-linux/blob/9d6ee2034274c0233801974e2395352674749746/",
            $rest
        )
    };
}
macro_rules! openmouse {
    ($rest:literal) => {
        concat!(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/",
            $rest
        )
    };
}
macro_rules! wang {
    ($rest:literal) => {
        concat!(
            "https://github.com/Wangpinglan/mchose-linux/blob/5f5ad5fad8f74d001578ce5d9caf304d9622a266/",
            $rest
        )
    };
}
pub(super) use {linux, openmouse, wang};

const L7_PRO: &str = "https://github.com/Bagareal/myL7PRO/blob/3e825fd85e3e933c938569eb5e17d2cb54d16af5/PROTOCOL.md#L27";
const A7_V2_ULTRA: &str = "https://github.com/michalzembron/MCHOSE-Tray/blob/3391b566ac0699c4bb032e49ef56c2110b5a2d11/docs/PROTOCOL.md#L71";
const K7_ULTRA: &str = "https://github.com/aipno/mchose-linux/blob/6711102e7ef0ffa5784e4d563a247228f98af591/docs/PROTOCOL.md#L215";
const A7_PRO: &str = "https://github.com/LORQAQ/mchose-tray/blob/a40465a130ed9b33f61ae1283c6cdbb08b7267c7/src/model_db.cpp#L29";
const A5_V3: &str = "https://github.com/brayanspagnol/OpenMHub/blob/537db3da4e83f07447b684e4cf657f83d4d18a17/app/renderer/drivers/realtek.js#L42";
const NOTES: &str = "https://github.com/Fri-eren/MouseNest/blob/8b18673680bf75b0d6be66605537de64c71add88/docs/MCHOSE_PROTOCOL_NOTES.md#L78";
const V2_TABLE: &str = openmouse!("docs/mchose-protocol.md#L220");
const V3_TABLE: &str = openmouse!("docs/mchose-protocol.md#L706");
const V3_SPEC: &str = linux!("src/v3.rs#L162");
/// "L7 / L7 Pro / L7 Ultra, M7, A7, K7": they speak this protocol. How high their resolution goes only one reading says,
/// without the place in the maker's app.
const FAMILY: &str = linux!("PROTOCOL.md#L6");
const A5_TABLE: &str = wang!("PROTOCOL.md#L95");
const A5_PRO_MAX: &str = openmouse!("docs/mchose-a5-gen1.md#L8");

const fn row(
    product: u16,
    dpi: Option<u16>,
    lift: Lift,
    tried: Tried,
    sources: [&'static str; 2],
) -> Traits {
    Traits {
        product,
        dpi,
        lift,
        tried,
        sources,
    }
}

/// The mice whose settings can be changed. One that is not here only says its battery.
#[rustfmt::skip]
pub(super) const TRAITS: &[Traits] = &[
    row(0x00B0, Some(26000), Lift::Two, OF_HUB | BUTTONS, [L7_PRO, linux!("PROTOCOL.md#L134")]),
    row(0x4015, Some(26000), Lift::Two, DPI | RATE | LIFT | DEBOUNCE | SYNC, [V2_TABLE, openmouse!("captures/mchose-l7-pro-plus/README.md")]),
    row(0x00B1, Some(42000), Lift::Three, DPI, [V2_TABLE, openmouse!("docs/mchose-protocol.md#L293")]),
    row(0x4016, Some(42000), Lift::Three, DPI | RATE | LIFT, [V2_TABLE, openmouse!("docs/mchose-protocol.md#L312")]),
    row(0x4018, Some(26000), Lift::Two, LIFT, [V2_TABLE, openmouse!("src/mchose/index.ts#L575")]),
    // Whether its heights count from 0 or from 1 is not settled.
    row(0x4023, Some(26000), Lift::Unknown, 0, [V2_TABLE, NOTES]),
    row(0x4019, Some(42000), Lift::Three, OF_HUB, [A7_V2_ULTRA, V2_TABLE]),
    row(0x4021, Some(42000), Lift::Three, OF_HUB | BUTTONS | ANGLE | MODE, [V2_TABLE, openmouse!("docs/mchose-protocol.md#L109")]),
    row(0x0011, Some(42000), Lift::Three, RATE, [openmouse!("docs/mchose-protocol.md#L239"), NOTES]),
    row(0x1011, Some(42000), Lift::Three, 0, [openmouse!("docs/mchose-protocol.md#L239"), NOTES]),
    row(0x4150, Some(42000), Lift::Three, DPI | RATE | LIFT | SLEEP | DEBOUNCE, [K7_ULTRA, NOTES]),
    row(0x0010, Some(26000), Lift::Unknown, DPI, [A7_PRO, NOTES]),
    row(0x4022, Some(26000), Lift::Unknown, DPI | RATE | SLEEP | DEBOUNCE | BUTTONS, [A5_V3, NOTES]),
    row(0x0020, None, Lift::Unknown, 0, [FAMILY, NOTES]),
    row(0x0070, None, Lift::Unknown, 0, [FAMILY, NOTES]),
    row(0x00C0, None, Lift::Unknown, 0, [FAMILY, NOTES]),
    row(0x418C, Some(12000), Lift::Unknown, OF_G3, [linux!("src/g3.rs#L45"), linux!("src/g3.rs#L234")]),
    // An A7 V3 Ultra+ was seen to call itself 4026, so its heights are left alone.
    row(0x4026, Some(42000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4027, Some(42000), Lift::Three, 0, [V3_TABLE, V3_SPEC]),
    row(0x4031, Some(42000), Lift::Three, 0, [V3_TABLE, V3_SPEC]),
    row(0x4032, Some(42000), Lift::Three, 0, [V3_TABLE, V3_SPEC]),
    // Where there are two heights, the readings count them from 0 and from 1; five have no row in the app.
    row(0x4028, Some(50000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4029, Some(12000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x402A, Some(26000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4030, Some(26000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4033, Some(50000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4034, Some(50000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4035, Some(26000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4036, Some(50000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4037, Some(26000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    row(0x4038, Some(50000), Lift::Unknown, 0, [V3_TABLE, V3_SPEC]),
    // The highest resolution of the A5 Pro and the AX5 is not said.
    row(0xF017, None, Lift::Two, RATE, [A5_TABLE, wang!("PROTOCOL.md#L123")]),
    row(0xF019, Some(26000), Lift::Two, DPI | RATE, [A5_PRO_MAX, A5_TABLE]),
    row(0xF026, None, Lift::Two, 0, [A5_TABLE, wang!("PROTOCOL.md#L20")]),
    row(0xF022, None, Lift::Two, 0, [A5_TABLE, wang!("PROTOCOL.md#L21")]),
];

/// What the mouse with the number `product` has; `None` when that rests on too little.
pub(super) fn traits(product: u16) -> Option<&'static Traits> {
    let mut all = TRAITS.iter();
    all.find(|t| t.product == product && t.basis().lacks(product).is_none())
}

/// The name of the mouse that says it is `product`, for a receiver.
pub(super) fn name_of(product: u16) -> Option<&'static str> {
    let mut mice = MODELS.iter().filter(|m| m.plug == Plug::Cable);
    mice.find(|m| m.product == product).map(|m| m.name)
}
