//! A picture on the small screen of an Apex keyboard, for a while ([`crate::input::screen`]). 128 by 40 dots, each on or off.
//!
//! | Keyboard | Picture (feature report, no number) | Its own screen again (output report) | Order of the dots | Seen on a real one |
//! |---|---|---|---|---|
//! | Apex Pro Gen 3 1640 | `61`, 640 bytes, `00` | `69`, no answer | columns | both (SM README L70, OG) |
//! | Apex Pro 1610 | the same | the same | rows | the picture (an owner, SM README L88) |
//! | Apex Pro TKL 1614 | the same | the same | rows | nobody |
//! | Apex Pro TKL (2023) 1628 | `1F 81`, 640 bytes, `00 00` | `1F 82`, answered with `1F 00 82` | rows | both (MD, SG) |
//! | Apex Pro TKL Gen 3 1642 | the same | the same | columns | nobody; another picture command was (SM README L71-L79) |
//!
//! SM = `milescoviello/steelmc` c3555bcf `apex-oled/`, which read the order and the handler of each firmware (GPL-3.0). SG = `Ven0m0/steelseriesgg-rs` 15572915, a
//! reading of the description of the keyboards in the maker's app, `SteelSeries` GG (`docs/development/gg-keyboard-apis.md` L112-L113, L174, L182: the maker's own words for the four commands).
//! OG = `OpenGG` as SG quotes it, on Windows with firmware 4.16.8. MD = `mdapex` 2d194462 `PROTOCOL.md` L168-L179, firmware 1.19.7. Facts only.
//!
//! "Rows" is 16 bytes a row with the leftmost dot in the highest bit; "columns" is five strips of 128 bytes, each byte eight dots with the top one in the
//! lowest bit. In the wrong order a picture is only noise.
//!
//! **Nothing here stores anything.** The command that does, `38 83`, is on the never-sent list. The keyboard never says what its screen shows.

use super::{analog, apex, models};
use crate::input::Model;
use crate::input::guard::{Proof, Purpose, Sent};
use crate::input::screen::{BYTES, HEIGHT, Picture, Screen, WIDTH};

const SHOW: u8 = 0x61;
const BACK: u8 = 0x69;
const DIRECT: u8 = 0x1F;
const DIRECT_SHOW: u8 = 0x81;
const DIRECT_BACK: u8 = 0x82;
/// The length of the picture report of the first kind.
const LENGTH: usize = 642;

/// In which order a keyboard has the dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Order {
    Rows,
    Columns,
}

/// Which commands it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Plain,
    Direct,
}

struct Known {
    product: u16,
    way: Way,
    order: Order,
    screen: Screen,
}

const fn known(
    product: u16,
    way: Way,
    order: Order,
    shown_by_others: bool,
    given_back_by_others: bool,
) -> Known {
    Known {
        product,
        way,
        order,
        screen: Screen {
            confirms: matches!(way, Way::Direct),
            shown_by_others,
            given_back_by_others,
        },
    }
}

static KNOWN: [Known; 5] = [
    known(0x1640, Way::Plain, Order::Columns, true, true),
    known(0x1610, Way::Plain, Order::Rows, true, false),
    known(0x1614, Way::Plain, Order::Rows, false, false),
    known(apex::PRODUCT, Way::Direct, Order::Rows, true, true),
    known(apex::GEN_3, Way::Direct, Order::Columns, false, false),
];

fn of(product: u16) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.product == product)
}

pub(in crate::input) fn screen(product: u16) -> Option<&'static Screen> {
    of(product).map(|k| &k.screen)
}

/// Whether a keyboard with this firmware takes it, or why not. The first kind was read in one firmware only, as everything of these three.
pub(in crate::input) fn can(product: u16, firmware: Option<u16>) -> Result<(), &'static str> {
    match of(product).map(|k| k.way) {
        Some(Way::Plain) => analog::lights::can(firmware),
        Some(Way::Direct) => Ok(()),
        None => Err("this model has no screen that Device Center knows"),
    }
}

/// The ways to open the interface of these keyboards, for a picture: a feature report, where their own channel is another one.
static PICTURES: [Model; 3] = [
    models::pictures(0x1640, "Apex Pro Gen 3", LENGTH),
    models::pictures(0x1610, "Apex Pro", LENGTH),
    models::pictures(0x1614, "Apex Pro TKL", LENGTH),
];
/// The same for their own screen again: an output report, and its answer.
static BACKS: [Model; 2] = [
    models::answers(apex::PRODUCT, "Apex Pro TKL (2023)"),
    models::answers(apex::GEN_3, "Apex Pro TKL Gen 3"),
];

/// How the interface is opened for a picture, and for its own screen again.
pub(in crate::input) fn ways(model: &'static Model) -> Option<(&'static Model, &'static Model)> {
    let same = |all: &'static [Model]| all.iter().find(|m| m.product == model.product);
    match of(model.product)?.way {
        Way::Plain => Some((same(&PICTURES)?, model)),
        Way::Direct => Some((model, same(&BACKS)?)),
    }
}

fn ordered(order: Order, picture: &Picture) -> [u8; BYTES] {
    let mut out = [0; BYTES];
    match order {
        Order::Rows => out.copy_from_slice(picture.rows()),
        Order::Columns => {
            for y in 0..HEIGHT {
                for x in (0..WIDTH).filter(|x| picture.is_lit(*x, y)) {
                    let at = y.checked_div(8).and_then(|page| page.checked_mul(WIDTH));
                    let at = at.and_then(|first| first.checked_add(x));
                    let bit = 1_u8.checked_shl(u32::try_from(y & 7).unwrap_or(0));
                    if let (Some(byte), Some(bit)) = (at.and_then(|at| out.get_mut(at)), bit) {
                        *byte |= bit;
                    }
                }
            }
        }
    }
    out
}

/// The report with `picture`.
pub(in crate::input) fn show(product: u16, picture: &Picture) -> Option<Vec<u8>> {
    let known = of(product)?;
    let (head, length): (&[u8], _) = match known.way {
        Way::Plain => (&[SHOW], LENGTH),
        Way::Direct => (&[DIRECT, DIRECT_SHOW], apex::LENGTH),
    };
    let mut report = [head, &ordered(known.order, picture)].concat();
    report.resize(length, 0);
    Some(report)
}

/// The report that gives the screen back.
pub(in crate::input) fn give_back(product: u16) -> Option<Vec<u8>> {
    Some(match of(product)?.way {
        Way::Plain => super::packet(&[BACK]),
        Way::Direct => super::packet(&[DIRECT, DIRECT_BACK]),
    })
}

/// Whether `answer` says that the screen was given back.
pub(in crate::input) fn is_back(product: u16, answer: &[u8]) -> bool {
    let direct = of(product).is_some_and(|k| k.way == Way::Direct);
    direct && matches!(answer, [0, DIRECT, 0, DIRECT_BACK, ..])
}

/// The numbers of these commands in the lists: `61` and `69` mean something else to other devices of this maker.
const PLAIN: [u16; 2] = [analog::listed(SHOW), analog::listed(BACK)];
const DIRECTS: [u16; 2] = [
    u16::from_be_bytes([DIRECT, DIRECT_SHOW]),
    u16::from_be_bytes([DIRECT, DIRECT_BACK]),
];

/// The number of `bytes`, when it is exactly a picture for this model, or the report that gives its screen back.
pub(in crate::input) fn command_of(product: u16, bytes: &[u8]) -> Option<u16> {
    let [show_it, back] = match of(product)?.way {
        Way::Plain => PLAIN,
        Way::Direct => DIRECTS,
    };
    if give_back(product).is_some_and(|b| b == bytes) {
        return Some(back);
    }
    // Any 640 bytes are a picture; what is around them is fixed.
    let dark = show(product, &Picture::default())?;
    let head = if show_it == DIRECTS[0] { 2 } else { 1 };
    let end = BYTES.checked_add(head)?;
    let same = bytes.len() == dark.len()
        && bytes.get(..head) == dark.get(..head)
        && bytes.get(end..) == dark.get(end..);
    same.then_some(show_it)
}

macro_rules! steelmc {
    ($at:literal) => {
        concat!(
            "https://github.com/milescoviello/steelmc/blob/c3555bcfa24f039136770b75db4152e506a8bef7/apex-oled/",
            $at
        )
    };
}
macro_rules! ssgg {
    ($at:literal) => {
        concat!(
            "https://github.com/Ven0m0/steelseriesgg-rs/blob/155729155b6bc5f9aabb0b5bbb3cad74a343d38d/",
            $at
        )
    };
}
macro_rules! mdapex {
    ($at:literal) => {
        concat!(
            "https://github.com/Kaan88/mdapex/blob/2d194462407ed979b3a98217c71b27b465b076fd/PROTOCOL.md?plain=1",
            $at
        )
    };
}

const fn sent(command: u16, name: &'static str, proofs: [Proof; 2]) -> Sent {
    Sent {
        command,
        name,
        purpose: Purpose::Unread,
        proofs,
    }
}
const fn proof(url: &'static str, real: bool) -> Proof {
    Proof { url, real }
}

pub(in crate::input) static SENT: [Sent; 4] = [
    sent(
        PLAIN[0],
        "show a picture on the screen, Apex Pro Gen 3, Apex Pro and Apex Pro TKL",
        [
            proof(
                ssgg!("docs/development/gg-keyboard-apis.md?plain=1#L174"),
                false,
            ),
            proof(steelmc!("README.md?plain=1#L70-L89"), true),
        ],
    ),
    sent(
        PLAIN[1],
        "show its own screen again, Apex Pro Gen 3, Apex Pro and Apex Pro TKL",
        [
            proof(
                ssgg!("docs/development/gg-keyboard-apis.md?plain=1#L182"),
                false,
            ),
            proof(ssgg!("src/devices/keyboards/models.rs#L53-L56"), true),
        ],
    ),
    sent(
        DIRECTS[0],
        "show a picture on the screen, Apex Pro TKL (2023) and Gen 3",
        [
            proof(
                ssgg!("docs/development/gg-keyboard-apis.md?plain=1#L112"),
                true,
            ),
            proof(mdapex!("#L68"), true),
        ],
    ),
    sent(
        DIRECTS[1],
        "show its own screen again, Apex Pro TKL (2023) and Gen 3",
        [
            proof(
                ssgg!("docs/development/gg-keyboard-apis.md?plain=1#L113"),
                true,
            ),
            proof(mdapex!("#L69"), true),
        ],
    ),
];
